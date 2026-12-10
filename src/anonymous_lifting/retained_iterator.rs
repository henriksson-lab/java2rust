//! Preparation for a retained anonymous Iterator with a live enclosing instance.
use super::{AnonymousTypeOrigin, normalized_method};
use crate::diagnostics::Span;
use crate::java_ir::*;
use crate::original_java_authority::{OriginalDeclarationId, VerifiedAnonymousClass};
use std::sync::Arc;

const INT: JavaType = JavaType::Primitive(PrimitiveType::Int);
const BOOLEAN: JavaType = JavaType::Primitive(PrimitiveType::Boolean);

#[derive(Clone, Debug, PartialEq)]
pub(super) struct RetainedIteratorReceipt {
    enclosing_declaration: OriginalDeclarationId,
    enclosing_callable: OriginalDeclarationId,
    binder: String,
    members: Arc<Vec<Member>>,
    methods: Vec<OriginalDeclarationId>,
    enclosing_field: OriginalDeclarationId,
    enclosing_test: OriginalDeclarationId,
}

impl RetainedIteratorReceipt {
    pub(super) fn binder(&self) -> &str {
        &self.binder
    }

    pub(super) fn enclosing_declaration(&self) -> &OriginalDeclarationId {
        &self.enclosing_declaration
    }

    pub(super) fn enclosing_callable(&self) -> &OriginalDeclarationId {
        &self.enclosing_callable
    }

    pub(super) fn methods(&self) -> &[OriginalDeclarationId] {
        &self.methods
    }

    pub(super) fn members(&self) -> Arc<Vec<Member>> {
        Arc::clone(&self.members)
    }

    /// The caller holds the complete bound unit and checks the actual named
    /// member frame and the matching owned anonymous observation.
    pub(super) fn prepare(
        enclosing: &TypeDecl,
        method: &MethodDecl,
        current: &Expr,
        verified: &VerifiedAnonymousClass,
    ) -> Option<Self> {
        let names = enclosing.source_names.as_ref()?;
        let enclosing_declaration = names.original_declaration.as_ref()?;
        let [binder] = enclosing.type_params.as_slice() else {
            return None;
        };
        let [interface] = enclosing.implements.as_slice() else {
            return None;
        };
        if enclosing.kind != TypeKind::Class
            || !enclosing_declaration.matches_type_declaration(enclosing)
            || !enclosing.modifiers.contains(&Modifier::Final)
            || enclosing.extends.is_some()
            || enclosing.type_param_bounds != [None]
            || !is_instantiation(
                &crate::parser::parse_hierarchy_type(interface),
                "Iterable",
                "java.lang.Iterable",
                binder,
            )
            || !is_public_instance_method(method, "iterator")
        {
            return None;
        }
        let [Stmt::Return(Some(returned))] = method.body.as_ref()?.statements.as_slice() else {
            return None;
        };
        if returned != current {
            return None;
        }
        let Expr::New {
            origin,
            ty,
            infer_type_arguments: false,
            qualifier: None,
            args,
            body: Some(body),
            resolved: None,
        } = current
        else {
            return None;
        };
        if !args.is_empty()
            || *ty != method.return_type
            || !is_instantiation(ty, "Iterator", "java.util.Iterator", binder)
            || !origin.matches_parsed_structure(current)
            || origin.anonymous_class() != Some(verified.original())
            || !verified.matches_retained_iterator_binder(&names.binary, binder)
        {
            return None;
        }

        let enclosing_callable = method_declaration(method)?;
        let original = verified.original();
        if !original.is_directly_in_method(enclosing_declaration, enclosing_callable) {
            return None;
        }
        let shape = body_shape(body)?;
        if shape.binder != binder {
            return None;
        }
        for field in [shape.saved, shape.phase] {
            if !original.has_direct_field(field.original_type_use.as_ref()?.declaration()) {
                return None;
            }
        }
        let methods = shape
            .methods
            .iter()
            .map(|method| {
                let id = method_declaration(method)?;
                original.has_direct_method(id).then(|| id.clone())
            })
            .collect::<Option<Vec<_>>>()?;
        let enclosing_field =
            direct_enclosing_field(enclosing, shape.outer_value, &shape.saved.ty)?;
        let enclosing_test = direct_enclosing_field(enclosing, shape.outer_test, &BOOLEAN)?;
        Some(Self {
            enclosing_declaration: enclosing_declaration.clone(),
            enclosing_callable: enclosing_callable.clone(),
            binder: binder.clone(),
            members: origin.original_members()?,
            methods,
            enclosing_field: enclosing_field.clone(),
            enclosing_test: enclosing_test.clone(),
        })
    }

    /// Rejoin the actual enclosing declaration after the nested child moves
    /// into a resolver or emission snapshot. Names alone cannot reparent it.
    pub(super) fn matches_enclosing(&self, enclosing: &TypeDecl) -> bool {
        let Some(names) = &enclosing.source_names else {
            return false;
        };
        let Some(shape) = body_shape(&self.members) else {
            return false;
        };
        names.original_declaration.as_ref() == Some(&self.enclosing_declaration)
            && self.enclosing_declaration.matches_type_declaration(enclosing)
            && matches!(enclosing.type_params.as_slice(), [binder] if binder == &self.binder)
            && enclosing.type_param_bounds == [None]
            && enclosing.members.iter().filter(|member| {
                matches!(member, Member::Method(method) if is_public_instance_method(method, "iterator")
                    && method_declaration(method) == Some(&self.enclosing_callable))
            }).count() == 1
            && direct_enclosing_field(enclosing, shape.outer_value, &shape.saved.ty)
                == Some(&self.enclosing_field)
            && direct_enclosing_field(enclosing, shape.outer_test, &BOOLEAN)
                == Some(&self.enclosing_test)
    }

    pub(super) fn build_lifted_type(
        &self,
        wire_owner: &str,
        origin: Arc<AnonymousTypeOrigin>,
    ) -> TypeDecl {
        let mut members = self.members.as_ref().clone();
        members.push(Member::Constructor(generated_constructor(wire_owner)));
        TypeDecl {
            kind: TypeKind::Class,
            name: wire_owner.into(),
            source_names: None,
            original_declaration: None,
            compiler_anonymous_origin: Some(origin),
            type_params: Vec::new(),
            type_param_bounds: Vec::new(),
            modifiers: vec![Modifier::Private, Modifier::Final],
            extends: None,
            implements: vec![self.iterator_interface()],
            permits: Vec::new(),
            members,
            static_init_blocks: Vec::new(),
            span: Span::default(),
        }
    }

    fn iterator_interface(&self) -> String {
        format!("java.util.Iterator<{}>", self.binder)
    }

    pub(super) fn matches_current(&self, ty: &TypeDecl, wire_owner: &str) -> bool {
        let binder_surface = match ty.type_params.as_slice() {
            [] => ty.type_param_bounds.is_empty(),
            [captured] => captured == &self.binder && ty.type_param_bounds == [None],
            _ => false,
        };
        if !binder_surface
            || ty.name != wire_owner
            || ty.kind != TypeKind::Class
            || ty.source_names.is_some()
            || ty.original_declaration.is_some()
            || ty.modifiers != [Modifier::Private, Modifier::Final]
            || ty.extends.is_some()
            || ty.implements != [self.iterator_interface()]
            || !ty.permits.is_empty()
            || !ty.static_init_blocks.is_empty()
            || ty.span != Span::default()
        {
            return false;
        }
        let Some((Member::Constructor(ctor), members)) = ty.members.split_last() else {
            return false;
        };
        *ctor == generated_constructor(wire_owner)
            && members.len() == self.members.len()
            && members
                .iter()
                .zip(self.members.iter())
                .all(|(actual, original)| match (actual, original) {
                    (Member::Field(actual), Member::Field(original)) => actual == original,
                    (Member::Method(actual), Member::Method(original)) => {
                        method_declaration(actual) == method_declaration(original)
                            && normalized_method(actual) == normalized_method(original)
                    }
                    _ => false,
                })
    }
}

/// A parser-only gate for retaining an immutable snapshot. The receipt adds
/// original class/base authority, enclosing declaration and lexical checks.
pub(crate) fn snapshot_shape(members: &[Member]) -> bool {
    body_shape(members).is_some()
}

struct BodyShape<'a> {
    binder: &'a str,
    saved: &'a FieldDecl,
    phase: &'a FieldDecl,
    methods: [&'a MethodDecl; 3],
    outer_value: &'a str,
    outer_test: &'a str,
}

fn body_shape(members: &[Member]) -> Option<BodyShape<'_>> {
    let [
        Member::Field(saved),
        Member::Field(phase),
        Member::Method(has_next),
        Member::Method(next),
        Member::Method(remove),
    ] = members
    else {
        return None;
    };
    let JavaType::Named { name: binder, args } = &saved.ty else {
        return None;
    };
    let outer_value = bare_name(saved.initializer.as_ref()?)?;
    let outer_test = has_next_outer_test(has_next, &phase.name)?;
    if !args.is_empty()
        || !saved.modifiers.is_empty()
        || !phase.modifiers.is_empty()
        || phase.ty != INT
        || !matches!(phase.initializer, Some(Expr::Literal(Literal::Int(_))))
        || phase.name == saved.name
        || [outer_value, outer_test]
            .iter()
            .any(|name| *name == saved.name || *name == phase.name)
        || !next_matches(next, saved, phase, outer_value)
        || !remove_matches(remove)
    {
        return None;
    }
    Some(BodyShape {
        binder,
        saved,
        phase,
        methods: [has_next, next, remove],
        outer_value,
        outer_test,
    })
}

fn has_next_outer_test<'a>(method: &'a MethodDecl, phase: &str) -> Option<&'a str> {
    let [
        Stmt::Return(Some(Expr::Binary {
            op: BinaryOp::And,
            left,
            right,
        })),
    ] = method.body.as_ref()?.statements.as_slice()
    else {
        return None;
    };
    let Expr::Binary {
        op: BinaryOp::Lt,
        left: index,
        right: limit,
    } = right.as_ref()
    else {
        return None;
    };
    if !is_public_instance_method(method, "hasNext")
        || method.return_type != BOOLEAN
        || bare_name(index) != Some(phase)
        || !matches!(limit.as_ref(), Expr::Literal(Literal::Int(_)))
    {
        return None;
    }
    bare_name(left)
}

fn next_matches(
    method: &MethodDecl,
    saved: &FieldDecl,
    phase: &FieldDecl,
    outer_value: &str,
) -> bool {
    let Some(body) = &method.body else {
        return false;
    };
    let [
        Stmt::VarDecl {
            ty,
            name,
            source_name,
            initializer: Some(initializer),
            ..
        },
        Stmt::Expr(Expr::Unary {
            op: UnaryOp::PostInc,
            expr: index,
        }),
        assignment,
        Stmt::Return(Some(result)),
    ] = body.statements.as_slice()
    else {
        return false;
    };
    let (destination, source) = match assignment {
        Stmt::Assign { target, value } => (target, value),
        Stmt::Expr(Expr::Binary {
            op: BinaryOp::Assign,
            left,
            right,
        }) => (left.as_ref(), right.as_ref()),
        _ => return false,
    };
    is_public_instance_method(method, "next")
        && method.return_type == saved.ty
        && *ty == saved.ty
        && name == source_name
        && name != &saved.name
        && name != &phase.name
        && name != outer_value
        && bare_name(initializer) == Some(saved.name.as_str())
        && bare_name(index) == Some(phase.name.as_str())
        && bare_name(destination) == Some(saved.name.as_str())
        && bare_name(source) == Some(outer_value)
        && bare_name(result) == Some(name.as_str())
}

fn remove_matches(method: &MethodDecl) -> bool {
    let Some(body) = &method.body else {
        return false;
    };
    let [
        Stmt::Throw(Expr::New {
            ty: JavaType::Named { name, args: types },
            args,
            infer_type_arguments: false,
            qualifier: None,
            body: None,
            ..
        }),
    ] = body.statements.as_slice()
    else {
        return false;
    };
    // This ordinary New is preserved for the normal constructor planner.
    // Its spelling limits the grammar and does not grant platform authority.
    is_public_instance_method(method, "remove")
        && method.return_type == JavaType::Void
        && args.is_empty()
        && types.is_empty()
        && matches!(
            name.as_str(),
            "UnsupportedOperationException" | "java.lang.UnsupportedOperationException"
        )
}

fn direct_enclosing_field<'a>(
    owner: &'a TypeDecl,
    name: &str,
    ty: &JavaType,
) -> Option<&'a OriginalDeclarationId> {
    let owner_id = owner.source_names.as_ref()?.original_declaration.as_ref()?;
    let mut fields = owner.members.iter().filter_map(|member| match member {
        Member::Field(field) if field.name == name => Some(field),
        _ => None,
    });
    let field = fields.next()?;
    let id = field.original_type_use.as_ref()?.declaration();
    (fields.next().is_none()
        && field.ty == *ty
        && field.modifiers.is_empty()
        && id.is_direct_field_of(owner_id))
    .then_some(id)
}

fn method_declaration(method: &MethodDecl) -> Option<&OriginalDeclarationId> {
    method
        .original_type_context
        .as_ref()?
        .named_declaration_at(method.span, "method_declaration")
}

fn is_public_instance_method(method: &MethodDecl, name: &str) -> bool {
    method.name == name
        && method.modifiers == [Modifier::Public]
        && method.params.is_empty()
        && method.type_params.is_empty()
        && method.type_param_bounds.is_empty()
        && method.throws.is_empty()
}

fn is_instantiation(ty: &JavaType, simple: &str, qualified: &str, binder: &str) -> bool {
    matches!(ty, JavaType::Named { name, args } if (name == simple || name == qualified)
        && matches!(args.as_slice(), [JavaType::Named { name, args }]
            if name == binder && args.is_empty()))
}

fn bare_name(expr: &Expr) -> Option<&str> {
    let Expr::Var(name, _) = expr else {
        return None;
    };
    Some(name.as_str())
}

fn generated_constructor(wire_owner: &str) -> ConstructorDecl {
    ConstructorDecl {
        original_type_context: None,
        name: wire_owner.into(),
        rust_name: Some("new".into()),
        type_params: Vec::new(),
        type_param_bounds: Vec::new(),
        params: Vec::new(),
        throws: Vec::new(),
        modifiers: vec![Modifier::Private],
        body: Some(Block::default()),
        span: Span::default(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SOURCE: &str = r#"
        import java.util.Iterator;
        final class Owner<T> implements Iterable<T> {
            T value;
            boolean enabled;
            public Iterator<T> iterator() {
                return new Iterator<T>() {
                    T saved = value;
                    int count = 0;
                    public boolean hasNext() { return enabled && count < 2; }
                    public T next() {
                        T result = saved;
                        count++;
                        saved = value;
                        return result;
                    }
                    public void remove() { throw new UnsupportedOperationException(); }
                };
            }
        }
    "#;

    fn with_body(source: &str, check: impl FnOnce(&[Member])) {
        let parsed = crate::parser::parse_java_source(source);
        assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
        let method = parsed.program.types[0]
            .members
            .iter()
            .find_map(|member| match member {
                Member::Method(method) => Some(method),
                _ => None,
            })
            .expect("original iterator method");
        let [
            Stmt::Return(Some(Expr::New {
                body: Some(body), ..
            })),
        ] = method.body.as_ref().unwrap().statements.as_slice()
        else {
            panic!("expected direct New")
        };
        check(body);
    }

    #[test]
    fn retained_iterator_snapshot_preserves_the_closed_capture_shape() {
        with_body(SOURCE, |body| {
            let shape = body_shape(body).expect("closed retained Iterator grammar");
            assert_eq!(shape.binder, "T");
            assert_eq!(shape.saved.name, "saved");
            assert_eq!(shape.phase.name, "count");
            assert_eq!(shape.outer_value, "value");
            assert_eq!(shape.outer_test, "enabled");
        });
    }

    #[test]
    fn retained_iterator_snapshot_declines_shadowing_and_extra_operations() {
        for (original, changed) in [
            ("T result = saved", "T value = saved"),
            (
                "saved = value;\n                        return",
                "saved = result;\n                        return",
            ),
            ("count++;", "count++; count++;"),
            (
                "new UnsupportedOperationException()",
                "new UnsupportedOperationException() {}",
            ),
        ] {
            let source = SOURCE.replace(original, changed);
            assert_ne!(source, SOURCE);
            with_body(&source, |body| assert!(!snapshot_shape(body)));
        }
    }
}
