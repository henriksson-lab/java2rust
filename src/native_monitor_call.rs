//! Exact original Object monitor operations on the synchronized receiver.
use crate::{
    facts::FactSet,
    java_ir::{Expr, Member, MethodDecl, Modifier, Program, Stmt},
    original_java_authority::{InvocationMode, PreparedOriginalMethodSelection, ReceiverRole},
    original_string_type_binding::PreparedOriginalTypeReplay,
    storage_strategy::StoragePlacement,
};
use std::collections::BTreeMap;

const OBJECT: &str = "java.lang.Object";

pub(crate) fn synchronized_instance_method(method: &MethodDecl) -> bool {
    method.modifiers.contains(&Modifier::Synchronized)
        && !method.modifiers.contains(&Modifier::Static)
}

pub(crate) fn is_wait_selection(
    selection: &PreparedOriginalMethodSelection,
    facts: &FactSet,
) -> bool {
    selection.target_binary_owner() == OBJECT
        && selection.target_module() == "java.base"
        && selection.target_origin() == "CLASS"
        && selection.java_name() == "wait"
        && selection.declared_erasure_descriptor() == "()V"
        && selection.invocation_mode() == InvocationMode::Virtual
        && matches!(
            selection.receiver_role(),
            ReceiverRole::None | ReceiverRole::Expression
        )
        && crate::native_operation_backend::default_owner(OBJECT, facts)
        && crate::native_operation_backend::default_member(OBJECT, "wait", 0, &[], facts)
}

pub(crate) fn is_original_wait(
    expression: &Expr,
    prepared: Option<&PreparedOriginalTypeReplay>,
    facts: &FactSet,
) -> bool {
    let Expr::Call {
        receiver,
        name,
        args,
        origin,
        ..
    } = expression
    else {
        return false;
    };
    if name != "wait"
        || !args.is_empty()
        || !receiver
            .as_deref()
            .is_none_or(|receiver| matches!(receiver, Expr::This)
                || matches!(receiver, Expr::Var(name, _) if name == "this"))
    {
        return false;
    }
    prepared
        .and_then(|prepared| prepared.method_selections())
        .and_then(|selections| {
            selections
                .selection_for_call_snapshot(origin.original_site()?)
                .ok()?
        })
        .is_some_and(|selection| is_wait_selection(selection, facts))
}

pub(crate) fn method_waits(
    method: &MethodDecl,
    prepared: Option<&PreparedOriginalTypeReplay>,
    facts: &FactSet,
) -> bool {
    if prepared.is_none() || !synchronized_instance_method(method) {
        return false;
    }
    let Some(body) = &method.body else {
        return false;
    };
    let mut waits = false;
    crate::semantic_analysis::walk_block_stmts(body, &mut |statement| {
        waits |= matches!(statement, Stmt::Expr(expression)
            if is_original_wait(expression, prepared, facts));
    });
    waits
}

pub(crate) fn extend_storage_requirements(
    program: &Program,
    prepared: Option<&PreparedOriginalTypeReplay>,
    facts: &FactSet,
    requirements: &mut BTreeMap<String, StoragePlacement>,
) {
    let Some(prepared) = prepared else {
        return;
    };
    if !prepared.matches_current_declaration_census(program) {
        return;
    }
    for declaration in crate::original_java_authority::source_declaration_sites(program) {
        let owner = declaration.owner();
        if owner.members.iter().any(|member| {
            matches!(member, Member::Method(method) if method_waits(method, Some(prepared), facts))
        }) {
            let placement = StoragePlacement::new(true, true, true);
            requirements.entry(owner.name.clone())
                .and_modify(|previous| *previous = previous.join(placement))
                .or_insert(placement);
        }
    }
}

/// Primitive array operands can be observed through their aliases while the
/// receiver waits. Keep their actual header through the whole source ABI.
pub(crate) fn require_canonical_array_arguments(
    program: &Program,
    prepared: Option<&PreparedOriginalTypeReplay>,
    facts: &FactSet,
    representations: &mut crate::representation::RepresentationPlan,
) {
    if representations.world_plan().is_jvm()
        || !prepared.is_some_and(|prepared| prepared.matches_current_declaration_census(program))
    {
        return;
    }
    for declaration in crate::original_java_authority::source_declaration_sites(program) {
        for member in &declaration.owner().members {
            let Member::Method(method) = member else { continue; };
            if method_waits(method, prepared, facts) {
                for parameter in &method.params {
                    representations.require_canonical_native_primitive_array(&parameter.ty);
                }
            }
        }
    }
}
