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
    enclosing_fields: Vec<OriginalDeclarationId>,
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

    pub(super) fn matches_field_initializer(&self, field: &FieldDecl, current: &Expr) -> bool {
        let Some(declaration) = field.original_type_use.as_ref().map(|origin| origin.declaration())
        else { return false; };
        let mut members = self.members.iter().filter_map(|member| {
            let Member::Field(original) = member else { return None; };
            (original.original_type_use.as_ref()?.declaration() == declaration).then_some(original)
        });
        let Some(original) = members.next() else { return false; };
        members.next().is_none()
            && normalized_field(field) == normalized_field(original)
            && field.initializer.as_ref().is_some_and(|initializer| {
                crate::original_java_authority::exact_expr_image(initializer, current)
            })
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
        if !std::ptr::eq(returned_allocation(method)?, current) {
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
        for field in &shape.fields {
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
        let enclosing_fields = shape.enclosing_fields(enclosing)?;
        Some(Self {
            enclosing_declaration: enclosing_declaration.clone(),
            enclosing_callable: enclosing_callable.clone(),
            binder: binder.clone(),
            members: origin.original_members()?,
            methods,
            enclosing_fields,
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
            && shape.enclosing_fields(enclosing).as_ref() == Some(&self.enclosing_fields)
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
                    (Member::Field(actual), Member::Field(original)) =>
                        normalized_field(actual) == normalized_field(original),
                    (Member::Method(actual), Member::Method(original)) => {
                        method_declaration(actual) == method_declaration(original)
                            && normalized_method(actual) == normalized_method(original)
                    }
                    _ => false,
                })
    }
}

fn normalized_field(field: &FieldDecl) -> FieldDecl {
    let mut field = field.clone();
    if let Some(initializer) = &mut field.initializer {
        super::exclude_resolution_metadata(initializer);
    }
    field
}

pub(super) fn returned_allocation(method: &MethodDecl) -> Option<&Expr> {
    match method.body.as_ref()?.statements.as_slice() {
        [Stmt::Return(Some(allocation @ Expr::New { .. }))] => Some(allocation),
        [
            Stmt::VarDecl {
                ty, name, source_name, initializer: Some(allocation @ Expr::New { .. }),
                ..
            },
            Stmt::Return(Some(Expr::Var(returned, _))),
        ] if ty == &method.return_type && returned == name && name == source_name => {
            Some(allocation)
        }
        _ => None,
    }
}

/// A parser-only gate for retaining an immutable snapshot. The receipt adds
/// original class/base authority, enclosing declaration and lexical checks.
pub(crate) fn snapshot_shape(members: &[Member]) -> bool {
    body_shape(members).is_some()
}

struct BodyShape<'a> {
    binder: &'a str,
    fields: Vec<&'a FieldDecl>,
    methods: [&'a MethodDecl; 3],
    enclosing: EnclosingFields<'a>,
}

enum EnclosingFields<'a> {
    Values { value: &'a str, value_type: &'a JavaType, enabled: &'a str },
    Map(&'a str),
}

impl BodyShape<'_> {
    fn enclosing_fields(&self, owner: &TypeDecl) -> Option<Vec<OriginalDeclarationId>> {
        match self.enclosing {
            EnclosingFields::Values { value, value_type, enabled } => Some(vec![
                direct_enclosing_field(owner, value, value_type)?.clone(),
                direct_enclosing_field(owner, enabled, &BOOLEAN)?.clone(),
            ]),
            EnclosingFields::Map(name) => {
                let id = owner.source_names.as_ref()?.original_declaration.as_ref()?;
                let mut candidates = owner.members.iter().filter_map(|member| {
                    let Member::Field(field) = member else { return None; };
                    (field.name == name).then_some(field)
                });
                let field = candidates.next()?;
                let JavaType::Named { name, args } = &field.ty else { return None; };
                let [JavaType::Named { name: key, args: key_args },
                     JavaType::Named { name: value, args: value_args }] = args.as_slice()
                else { return None; };
                let declaration = field.original_type_use.as_ref()?.declaration();
                (candidates.next().is_none()
                    && crate::native_checked_hash_map_field::declaration_candidate(owner, field)
                    && declaration.is_direct_field_of(id)
                    && matches!(name.as_str(), "Map" | "java.util.Map")
                    && key == self.binder && key_args.is_empty()
                    && matches!(value.as_str(), "Integer" | "java.lang.Integer") && value_args.is_empty())
                    .then(|| vec![declaration.clone()])
            }
        }
    }
}

fn body_shape(members: &[Member]) -> Option<BodyShape<'_>> {
    scalar_body(members).or_else(|| map_body(members))
}

fn scalar_body(members: &[Member]) -> Option<BodyShape<'_>> {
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
        fields: vec![saved, phase],
        methods: [has_next, next, remove],
        enclosing: EnclosingFields::Values { value: outer_value, value_type: &saved.ty, enabled: outer_test },
    })
}

fn map_body(members: &[Member]) -> Option<BodyShape<'_>> {
    let [
        Member::Field(keys),
        Member::Field(saved),
        Member::Field(index),
        Member::Field(count),
        Member::Method(has_next),
        Member::Method(next),
        Member::Method(remove),
    ] = members else { return None; };
    let fields = [keys, saved, index, count];
    if fields.iter().any(|field| field.modifiers != [Modifier::Private])
        || fields.iter().enumerate().any(|(i, field)| {
            fields[..i].iter().any(|previous| previous.name == field.name)
        })
    {
        return None;
    }
    let JavaType::Named { name: binder, args } = &saved.ty else { return None; };
    if !args.is_empty()
        || !is_instantiation(&keys.ty, "Iterator", "java.util.Iterator", binder)
        || index.ty != INT || count.ty != INT
        || !matches!(index.initializer, Some(Expr::Literal(Literal::Int(0))))
    {
        return None;
    }
    let tree = crate::native_checked_map_key_tree::operands(keys.initializer.as_ref()?)?;
    let map = bare_name(tree.map)?;
    if fields.iter().any(|field| field.name == map) {
        return None;
    }
    let Expr::Ternary { condition, then_expr, else_expr, .. } = saved.initializer.as_ref()?
    else { return None; };
    if !call_on(condition, map, "isEmpty", &[])
        || !matches!(then_expr.as_ref(), Expr::Literal(Literal::Null))
        || !call_on(else_expr, &keys.name, "next", &[])
    {
        return None;
    }
    let Expr::Ternary { condition, then_expr, else_expr, .. } = count.initializer.as_ref()?
    else { return None; };
    if !call_on(condition, map, "isEmpty", &[])
        || !matches!(then_expr.as_ref(), Expr::Literal(Literal::Int(0)))
        || !call_on(else_expr, map, "get", &[&saved.name])
        || !map_has_next_matches(has_next, map, &keys.name, &index.name, &count.name)
        || !map_next_matches(next, map, keys, saved, index, count)
        || !remove_matches(remove)
    {
        return None;
    }
    Some(BodyShape {
        binder, fields: fields.to_vec(), methods: [has_next, next, remove],
        enclosing: EnclosingFields::Map(map),
    })
}

fn call_on(expr: &Expr, receiver_name: &str, method: &str, arguments: &[&str]) -> bool {
    matches!(expr, Expr::Call { receiver: Some(receiver), name, args, type_args, .. }
        if bare_name(receiver) == Some(receiver_name) && name == method && type_args.is_empty()
            && args.len() == arguments.len()
            && args.iter().zip(arguments).all(|(value, expected)| bare_name(value) == Some(*expected)))
}

fn binary_operands(expr: &Expr, operation: BinaryOp) -> Option<(&Expr, &Expr)> {
    let Expr::Binary { op, left, right } = expr else { return None; };
    (*op == operation).then_some((left.as_ref(), right.as_ref()))
}

fn map_has_next_matches(method: &MethodDecl, map: &str, keys: &str, index: &str, count: &str) -> bool {
    let Some(body) = &method.body else { return false; };
    let [Stmt::Return(Some(expr))] = body.statements.as_slice() else { return false; };
    let Some((Expr::Unary { op: UnaryOp::Not, expr: map_empty }, rest)) =
        binary_operands(expr, BinaryOp::And)
    else { return false; };
    let Some((cursor, range)) = binary_operands(rest, BinaryOp::Or) else { return false; };
    is_public_instance_method(method, "hasNext")
        && method.return_type == BOOLEAN
        && call_on(map_empty, map, "isEmpty", &[])
        && call_on(cursor, keys, "hasNext", &[])
        && binary_operands(range, BinaryOp::Lt).is_some_and(|(left, right)| {
            bare_name(left) == Some(index) && bare_name(right) == Some(count)
        })
}

fn map_next_matches(
    method: &MethodDecl, map: &str, keys: &FieldDecl, saved: &FieldDecl,
    index: &FieldDecl, count: &FieldDecl,
) -> bool {
    let Some(body) = &method.body else { return false; };
    let [
        Stmt::VarDecl { ty, name, source_name, initializer: Some(original), .. },
        Stmt::Expr(Expr::Unary { op: UnaryOp::PostInc, expr: increment }),
        Stmt::If { condition, then_block, else_block: None },
        Stmt::Return(Some(returned)),
    ] = body.statements.as_slice() else { return false; };
    let [Stmt::If { condition: has_next, then_block: advance, else_block: None }] =
        then_block.statements.as_slice()
    else { return false; };
    let [replace_key, reset_index, replace_count] = advance.statements.as_slice()
    else { return false; };
    is_public_instance_method(method, "next")
        && method.return_type == saved.ty && *ty == saved.ty && name == source_name
        && ![&keys.name, &saved.name, &index.name, &count.name].contains(&name)
        && name != map && bare_name(returned) == Some(name.as_str())
        && bare_name(original) == Some(saved.name.as_str())
        && bare_name(increment) == Some(index.name.as_str())
        && binary_operands(condition, BinaryOp::Eq).is_some_and(|(left, right)| {
            bare_name(left) == Some(index.name.as_str()) && bare_name(right) == Some(count.name.as_str())
        })
        && call_on(has_next, &keys.name, "hasNext", &[])
        && assigned_value(replace_key, &saved.name).is_some_and(|value| call_on(value, &keys.name, "next", &[]))
        && matches!(assigned_value(reset_index, &index.name), Some(Expr::Literal(Literal::Int(0))))
        && assigned_value(replace_count, &count.name).is_some_and(|value| call_on(value, map, "get", &[&saved.name]))
}

fn assigned_value<'a>(stmt: &'a Stmt, name: &str) -> Option<&'a Expr> {
    match stmt {
        Stmt::Assign { target, value } if bare_name(target) == Some(name) => Some(value),
        Stmt::Expr(Expr::Binary { op: BinaryOp::Assign, left, right })
            if bare_name(left) == Some(name) => Some(right),
        _ => None,
    }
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
