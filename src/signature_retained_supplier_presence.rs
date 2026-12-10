//! Nullable ingress and results of an original retained Supplier of a class binder.

use super::*;
use crate::original_java_authority::{
    FieldReceiverRole, InvocationMode, OriginalExecutableContext, OriginalJavaTypeSelection,
    OriginalSelectedTypeOrigin, ReceiverRole,
};
use crate::original_string_type_binding::{PreparedConstructorBodyScope, named_executable_context};
use crate::storage_strategy::{StoragePlacement, effective_storage_placement};

const SUPPLIER: &str = "java.util.function.Supplier";
const GET: &str = "()Ljava/lang/Object;";

pub(super) fn seed(
    program: &Program,
    facts: &FactSet,
    prepared: Option<&PreparedOriginalTypeReplay>,
    representations: &RepresentationPlan,
    constraints: &mut SignatureConstraintState,
) {
    for_each_store(program, facts, prepared, |owner, scope, supplier, cache| {
        let nullable = SignatureConstraint::RequiredStorageNullability(NullabilityState::MaybeNull);
        let mut supplier_constraints = vec![SignatureConstraint::NullableValueAtPath(vec![0])];
        let placement = effective_storage_placement(
            facts.storage_placement_for(&owner.name),
            representations.storage_placement_for(&owner.name),
        );
        if placement.sync() {
            supplier_constraints.push(SignatureConstraint::RequiredNativeAllocation(
                StoragePlacement::new(true, false, true),
            ));
        }
        let forwarded: Vec<_> = owner
            .members
            .iter()
            .filter_map(|member| forwarding_constructor(owner, scope, member, supplier))
            .collect();
        if !forwarded.is_empty() {
            supplier_constraints.push(nullable.clone());
        }
        if let Some(slot) = constraints
            .fields
            .get_mut(&FieldKey::source_field(owner, supplier))
        {
            push_unique_signature_constraints(slot, &supplier_constraints);
        }
        if let Some(slot) = constraints
            .fields
            .get_mut(&FieldKey::source_field(owner, cache))
        {
            push_unique_signature_constraints(slot, &[nullable]);
        }
        for (key, param) in forwarded {
            for requirement in &supplier_constraints {
                add_constructor_param_constraint(
                    constraints,
                    &key,
                    &param.name,
                    requirement.clone(),
                );
            }
        }
    });
}

pub(super) fn synchronized_owners(
    program: &Program,
    facts: &FactSet,
    prepared: Option<&PreparedOriginalTypeReplay>,
) -> std::collections::BTreeSet<String> {
    let mut owners = std::collections::BTreeSet::new();
    for_each_store(program, facts, prepared, |owner, _, _, _| {
        owners.insert(owner.name.clone());
    });
    owners
}

fn for_each_store<'a>(
    program: &'a Program,
    facts: &FactSet,
    prepared: Option<&'a PreparedOriginalTypeReplay>,
    mut visit: impl FnMut(&'a TypeDecl, &PreparedConstructorBodyScope<'a>, &'a FieldDecl, &'a FieldDecl),
) {
    let Some(prepared) = prepared else {
        return;
    };
    if !crate::native_operation_backend::default_owner(SUPPLIER, facts)
        || !crate::native_operation_backend::default_member(SUPPLIER, "get", 0, &[], facts)
    {
        return;
    }
    let candidates: Vec<_> = crate::original_java_authority::source_declaration_sites(program)
        .into_iter()
        .flat_map(|site| {
            let owner = site.owner();
            owner.members.iter().filter_map(move |member| {
                let Member::Method(method) = member else {
                    return None;
                };
                (!owner.type_params.is_empty()
                    && method.type_params.is_empty()
                    && method.modifiers.contains(&Modifier::Public)
                    && method.modifiers.contains(&Modifier::Synchronized)
                    && !method.modifiers.contains(&Modifier::Static))
                .then_some((owner, member, method.body.as_ref()?))
            })
        })
        .collect();
    if candidates.is_empty() {
        return;
    }
    let Some(scope) = prepared.constructor_body_scope(program).ok().flatten() else {
        return;
    };
    for (owner, member, body) in candidates {
        let Some(context) = named_executable_context(member) else {
            continue;
        };
        crate::semantic_analysis::walk_block_stmts(body, &mut |stmt| {
            let Some((target, value)) = assignment(stmt) else {
                return;
            };
            let Some((supplier, cache)) =
                retained_supplier_store(owner, &scope, &context, target, value)
            else {
                return;
            };
            visit(owner, &scope, supplier, cache);
        });
    }
}

pub(super) fn assignment(stmt: &Stmt) -> Option<(&Expr, &Expr)> {
    match stmt {
        Stmt::Assign { target, value } => Some((target, value)),
        Stmt::Expr(Expr::Binary {
            op: BinaryOp::Assign,
            left,
            right,
        }) => Some((left, right)),
        _ => None,
    }
}

pub(super) fn original_instance_field<'a>(
    owner: &'a TypeDecl,
    scope: &PreparedConstructorBodyScope<'_>,
    context: &OriginalExecutableContext,
    expr: &Expr,
) -> Option<(&'a FieldDecl, OriginalJavaTypeSelection)> {
    let receiver_role = match expr {
        Expr::Var(name, _) if name.starts_with("this.") => FieldReceiverRole::Value,
        Expr::Var(..) => FieldReceiverRole::Implicit,
        Expr::FieldAccess(receiver, ..) if is_this_receiver_expr(receiver) => {
            FieldReceiverRole::Value
        }
        _ => return None,
    };
    let selection = scope
        .field_selection_in_context(owner, context, expr)
        .ok()
        .flatten()?;
    let selection = selection.original_selection();
    let names = owner.source_names.as_ref()?;
    if selection.target_binary_owner() != names.binary
        || selection.target_source_owner() != names.original_declaration.as_ref()
        || selection.target_origin() != "SOURCE_DECLARED"
        || selection.receiver_role() != receiver_role
        || selection.is_static()
        || !selection.can_view_as_declared_storage()
        || selection.declared_type() != selection.use_type()
    {
        return None;
    }
    let original_field = selection.target_source_declaration()?;
    let field = owner.members.iter().find_map(|member| match member {
        Member::Field(field)
            if field
                .original_type_use
                .as_ref()
                .is_some_and(|origin| origin.declaration() == original_field) =>
        {
            Some(field)
        }
        _ => None,
    })?;
    Some((field, selection.declared_type().clone()))
}

fn retained_supplier_store<'a>(
    owner: &'a TypeDecl,
    scope: &PreparedConstructorBodyScope<'_>,
    context: &OriginalExecutableContext,
    target: &Expr,
    value: &Expr,
) -> Option<(&'a FieldDecl, &'a FieldDecl)> {
    let Expr::Call {
        receiver: Some(receiver),
        args,
        type_args,
        ..
    } = value
    else {
        return None;
    };
    if !args.is_empty() || !type_args.is_empty() {
        return None;
    }
    let method = scope.method_selection(owner, value).ok().flatten()?;
    let method = method.original_selection();
    if method.context() != context
        || method.target_binary_owner() != SUPPLIER
        || method.target_module() != "java.base"
        || method.target_origin() != "CLASS"
        || method.java_name() != "get"
        || method.invocation_mode() != InvocationMode::Interface
        || method.receiver_role() != ReceiverRole::Expression
        || method.declared_varargs()
        || method.declared_erasure_descriptor() != GET
        || method.instantiated_descriptor() != GET
        || method.invocation_result_descriptor() != "Ljava/lang/Object;"
    {
        return None;
    }
    let (supplier, supplier_type) = original_instance_field(owner, scope, context, receiver)?;
    let (cache, cache_type) = original_instance_field(owner, scope, context, target)?;
    let OriginalJavaTypeSelection::Declared {
        binary_name,
        module,
        origin: OriginalSelectedTypeOrigin::Class,
        enclosing: None,
        arguments,
    } = supplier_type
    else {
        return None;
    };
    let [argument] = arguments.as_slice() else {
        return None;
    };
    let JavaType::Named { name: binder, args } = crate::types::without_nullable(&cache.ty) else {
        return None;
    };
    if binary_name != SUPPLIER
        || module != "java.base"
        || argument != &cache_type
        || !matches!(cache_type, OriginalJavaTypeSelection::TypeVariable { .. })
        || !args.is_empty()
        || !owner.type_params.contains(binder)
        || !supplier.modifiers.contains(&Modifier::Final)
        || supplier.initializer.is_some()
    {
        return None;
    }
    Some((supplier, cache))
}

fn forwarding_constructor<'a>(
    owner: &TypeDecl,
    scope: &PreparedConstructorBodyScope<'_>,
    member: &'a Member,
    supplier: &FieldDecl,
) -> Option<(ConstructorKey, &'a Param)> {
    let Member::Constructor(ctor) = member else {
        return None;
    };
    let [param] = ctor.params.as_slice() else {
        return None;
    };
    let [stmt] = ctor.body.as_ref()?.statements.as_slice() else {
        return None;
    };
    if !ctor.modifiers.contains(&Modifier::Public)
        || !ctor.type_params.is_empty()
        || param.is_varargs()
        || crate::types::without_nullable(&param.ty) != crate::types::without_nullable(&supplier.ty)
    {
        return None;
    }
    let (left, right) = assignment(stmt)?;
    let Expr::Var(_, origin) = right else {
        return None;
    };
    let context = named_executable_context(member)?;
    let formal = ctor
        .original_type_context
        .as_ref()?
        .parameter_at(ctor.span, 0)?;
    let use_site = origin.field_selection_site()?;
    if use_site.executable_context() != &context
        || use_site.original_name() != formal.declaration().original_name()
    {
        return None;
    }
    let (target, _) = original_instance_field(owner, scope, &context, left)?;
    std::ptr::eq(target, supplier).then(|| (ConstructorKey::source_constructor(owner, ctor), param))
}
