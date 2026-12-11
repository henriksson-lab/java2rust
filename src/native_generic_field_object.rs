//! Checked Object calls on authenticated immutable generic SOURCE fields.

use crate::{
    execution_world::WorldPlan,
    facts::FactSet,
    java_ir::{Expr, JavaType, Member, MethodDecl, Modifier, Program, Stmt, TypeDecl},
    original_java_authority::{
        FieldReceiverRole, InvocationMode, OriginalCallSiteId, OriginalFieldSiteId, OriginalJavaTypeSelection,
        OriginalSelectedTypeOrigin, ReceiverRole, source_declaration_sites,
    },
    original_string_type_binding::{PreparedConstructorBodyScope, PreparedOriginalTypeReplay},
};

const OBJECT: &str = "java.lang.Object";
const OBJECT_ERASURE: &str = "Ljava/lang/Object;";
pub(crate) const COMPARABLE_ERASURE: &str = "Ljava/lang/Comparable;";

fn lexical_owner_type(selected: &OriginalJavaTypeSelection, owner: &TypeDecl) -> bool {
    let Some(names) = owner.source_names.as_ref() else {
        return false;
    };
    let OriginalJavaTypeSelection::Declared {
        binary_name,
        origin: OriginalSelectedTypeOrigin::Source,
        arguments,
        ..
    } = selected
    else {
        return false;
    };
    binary_name == &names.binary
        && arguments.len() == owner.type_params.len()
        && arguments
            .iter()
            .zip(&owner.type_params)
            .all(|(item, binder)| {
                matches!(item, OriginalJavaTypeSelection::TypeVariable { identity }
                if identity == &format!("{}:{binder}", names.binary))
            })
}

fn bounded_cast_local(
    peer: &Expr,
    owner: &TypeDecl,
    method: &MethodDecl,
    scope: &PreparedConstructorBodyScope<'_>,
) -> bool {
    let Expr::FieldAccess(receiver, _, _) = peer else {
        return false;
    };
    let Expr::Var(used, _) = receiver.as_ref() else {
        return false;
    };
    let Some(body) = &method.body else {
        return false;
    };
    let mut matching = body.statements.iter().filter_map(|statement| {
        let Stmt::VarDecl {
            name,
            is_final: true,
            binding: Some(_),
            initializer: Some(cast @ Expr::Cast { .. }),
            ..
        } = statement
        else {
            return None;
        };
        (name == used).then_some(cast)
    });
    let Some(cast) = matching.next() else {
        return false;
    };
    matching.next().is_none()
        && scope
            .written_type_operation_target(owner, cast)
            .is_some_and(|target| lexical_owner_type(&target, owner))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Operation {
    Equals,
    HashCode,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Catalog(Vec<Receipt>);

#[derive(Clone, Debug, PartialEq, Eq)]
struct Receipt {
    call: OriginalCallSiteId,
    operation: Operation,
    bounded_peer: Option<OriginalFieldSiteId>,
}

fn call_parts(expr: &Expr) -> Option<(&Expr, &[Expr], &OriginalCallSiteId, Operation)> {
    let Expr::Call {
        receiver: Some(receiver),
        name,
        args,
        origin,
        type_args,
        ..
    } = expr
    else {
        return None;
    };
    if !type_args.is_empty() {
        return None;
    }
    let operation = match (name.as_str(), args.len()) {
        ("equals", 1) => Operation::Equals,
        ("hashCode" | "hash_code", 0) => Operation::HashCode,
        _ => return None,
    };
    Some((receiver, args, origin.original_site()?, operation))
}

impl Operation {
    fn descriptor(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Self::Equals => ("equals", "(Ljava/lang/Object;)Z", "Z"),
            Self::HashCode => ("hashCode", "()I", "I"),
        }
    }

    fn default_backend(self, facts: &FactSet) -> bool {
        let (name, _, _) = self.descriptor();
        crate::native_operation_backend::default_owner(OBJECT, facts)
            && crate::native_operation_backend::default_member(
                OBJECT,
                name,
                usize::from(self == Self::Equals),
                &[],
                facts,
            )
    }
}

impl Catalog {
    pub(crate) fn extend_from(&mut self, other: Self) {
        for entry in other.0 {
            if !self.0.contains(&entry) {
                self.0.push(entry);
            }
        }
    }

    pub(crate) fn operation(&self, expr: &Expr, facts: &FactSet) -> Option<Operation> {
        let (_, _, site, operation) = call_parts(expr)?;
        (operation.default_backend(facts)
            && self
                .0
                .iter()
                .any(|receipt| &receipt.call == site && receipt.operation == operation))
        .then_some(operation)
    }

    /// This exact peer read returns an erased retained reference, so the
    /// legacy cloned generic getter does not determine the callable bound.
    pub(crate) fn retained_bounded_peer_read(&self, expr: &Expr, facts: &FactSet) -> bool {
        let Expr::FieldAccess(_, _, origin) = expr else { return false; };
        let Some(site) = origin.field_selection_site() else { return false; };
        Operation::Equals.default_backend(facts) && self.0.iter().any(|receipt| {
            receipt.operation == Operation::Equals && receipt.bounded_peer.as_ref() == Some(site)
        })
    }
}

fn observe(
    owner: &TypeDecl,
    method: &MethodDecl,
    expr: &Expr,
    scope: &PreparedConstructorBodyScope<'_>,
    facts: &FactSet,
) -> Option<Receipt> {
    let (receiver, args, site, operation) = call_parts(expr)?;
    if !operation.default_backend(facts) {
        return None;
    }
    let names = owner.source_names.as_ref()?;
    let selection = scope.method_selection(owner, expr).ok().flatten()?;
    let selected = selection.original_selection();
    let (name, descriptor, result) = operation.descriptor();
    if selected.target_binary_owner() != OBJECT
        || selected.target_module() != "java.base"
        || selected.target_origin() != "CLASS"
        || selected.receiver_role() != ReceiverRole::Expression
        || selected.invocation_mode() != InvocationMode::Virtual
        || selected.java_name() != name
        || selected.declared_erasure_descriptor() != descriptor
        || selected.instantiated_descriptor() != descriptor
        || selected.invocation_result_descriptor() != result
        || selected.declared_varargs()
    {
        return None;
    }
    let field_use = scope
        .field_selection_in_context(owner, selected.context(), receiver)
        .ok()
        .flatten()?;
    let field = field_use.original_selection();
    let bounded = field.declared_erasure_descriptor() == COMPARABLE_ERASURE;
    let visibility = if bounded { "PRIVATE" } else { "PUBLIC" };
    if field.target_origin() != "SOURCE_DECLARED"
        || field.target_source_owner() != names.original_declaration.as_ref()
        || field.target_source_declaration().is_none()
        || field.is_volatile()
        || field.is_static()
        || !field.can_view_as_declared_storage()
        || field.declared_type() != field.use_type()
        || !matches!(
            field.declared_erasure_descriptor(),
            OBJECT_ERASURE | COMPARABLE_ERASURE
        )
        || field.use_erasure_descriptor() != field.declared_erasure_descriptor()
        || ![visibility, "FINAL"]
            .iter()
            .all(|wanted| field.modifiers().iter().any(|flag| flag == wanted))
        || (bounded
            && (field.caller_binary_owner() != names.binary
                || !matches!(
                    (receiver, field.receiver_role()),
                    (Expr::Var(..), FieldReceiverRole::Implicit)
                        | (Expr::FieldAccess(_, _, _), FieldReceiverRole::Value)
                )
                || matches!(receiver, Expr::FieldAccess(target, _, _) if !matches!(target.as_ref(), Expr::This))))
    {
        return None;
    }
    let declared = owner.members.iter().find_map(|member| {
        let Member::Field(declared) = member else {
            return None;
        };
        (declared
            .original_type_use
            .as_ref()
            .map(|origin| origin.declaration())
            == field.target_source_declaration())
        .then_some(declared)
    })?;
    let JavaType::Named {
        name,
        args: parameters,
    } = &declared.ty
    else {
        return None;
    };
    if !parameters.is_empty()
        || !owner.type_params.contains(name)
        || !declared.modifiers.contains(&if bounded {
            Modifier::Private
        } else {
            Modifier::Public
        })
        || !declared.modifiers.contains(&Modifier::Final)
        || !matches!(field.declared_type(), OriginalJavaTypeSelection::TypeVariable { identity }
            if identity == &format!("{}:{name}", names.binary))
    {
        return None;
    }
    let mut bounded_peer = None;
    if let [peer_expr] = args {
        let selected_peer = scope
            .field_selection_in_context(owner, selected.context(), peer_expr)
            .ok()
            .flatten()?;
        let peer = selected_peer.original_selection();
        if peer.target_source_declaration() != field.target_source_declaration()
            || peer.receiver_role() != FieldReceiverRole::Value
        {
            return None;
        }
        let peer_read = if bounded {
            peer.can_view_as_declared_storage()
                && peer.use_type() == field.declared_type()
                && peer.use_erasure_descriptor() == COMPARABLE_ERASURE
                && peer
                    .receiver_type()
                    .is_some_and(|ty| lexical_owner_type(ty, owner))
                && bounded_cast_local(peer_expr, owner, method, scope)
        } else {
            !peer.can_view_as_declared_storage()
                && matches!(peer.use_type(), OriginalJavaTypeSelection::TypeVariable { identity }
                    if identity == "#OTHER::<captured wildcard>")
        };
        if !peer_read {
            return None;
        }
        if bounded {
            bounded_peer = Some(peer_expr.value_origin()?.field_selection_site()?.clone());
        }
    }
    Some(Receipt { call: site.clone(), operation, bounded_peer })
}

pub(crate) fn collect(
    program: &Program,
    prepared: Option<&PreparedOriginalTypeReplay>,
    facts: &FactSet,
    world: &WorldPlan,
) -> Catalog {
    if world.is_jvm() {
        return Catalog::default();
    }
    let Some(prepared) =
        prepared.filter(|prepared| prepared.matches_current_declaration_census(program))
    else {
        return Catalog::default();
    };
    let Ok(Some(scope)) = prepared.constructor_body_scope(program) else {
        return Catalog::default();
    };
    let mut proven = Vec::new();
    for declaration in source_declaration_sites(program) {
        let owner = declaration.owner();
        if owner.type_params.is_empty() {
            continue;
        }
        for member in &owner.members {
            let Member::Method(method) = member else {
                continue;
            };
            if let Some(body) = &method.body {
                crate::semantic_analysis::walk_block_exprs(body, &mut |expr| {
                    if let Some(operation) = observe(owner, method, expr, &scope, facts) {
                        proven.push(operation);
                    }
                });
            }
        }
    }
    Catalog(proven)
}
