//! The selected native constructor operation is the effect authority. Neither
//! an actual Throwable operand nor an external owner/arity key selects it.
use super::*;
use crate::native_throwable_constructor_operation::{self as operation,
    NativeThrowableConstructorStateSelection};
use crate::original_java_authority::ConstructorEdgeKind;
use crate::original_string_type_binding::{PreparedConstructorBodyScope, PreparedOriginalTypeReplay};

pub(super) fn callables(
    program: &Program, facts: &FactSet,
    signatures: Option<&crate::signature::SignaturePlan>,
    representations: Option<&crate::representation::RepresentationPlan>,
    prepared: Option<&PreparedOriginalTypeReplay>,
) -> Vec<CallableKey> {
    let (Some(representations), Some(prepared)) = (representations, prepared) else { return vec![]; };
    let Ok(Some(scope)) = prepared.constructor_body_scope(program) else { return vec![]; };
    let mut types = Vec::new();
    for owner in &program.types { collect_type_decls(owner, &mut types); }
    let mut result = Vec::new();
    for owner in types {
        let expression = |expr: &Expr, env: &TypeEnv| {
            let mut found = false;
            crate::semantic_analysis::walk_expr_outside_lambdas(expr, &mut |expr| {
                found |= new_has_virtual_text(&scope, owner, expr, facts, representations);
                found |= scope.method_selection(owner, expr).ok().flatten()
                    .is_some_and(|selected| crate::resolve::native_throwable_text_operation(
                        selected.original_selection(), facts,
                    ).is_some());
                found |= init_cause_callback_effect(expr, owner, env, facts, signatures, program);
            });
            found
        };
        let effect = ExpressionEffect {
            expression: &expression,
            handles: &|catches| catches_intrinsic_exception(catches, "Throwable"),
            learn: Some(&|stmt, env: &mut TypeEnv| env.learn_stmt(stmt)),
        };
        for member in &owner.members {
            let (key, body, chain, env) = match member {
                Member::Method(method) | Member::InstanceInitializer(crate::java_ir::InstanceInitializerDecl { frame: method, .. }) => (
                    CallableKey::source_method_for_type(owner, method), method.body.as_ref(), false,
                    callable_integer_div_rem_type_env(owner, &method.params),
                ),
                Member::Constructor(ctor) => {
                    // A chain is not an argument expression. Its selected
                    // constructor body can execute a virtual callback too.
                    let chain = ctor.original_type_context.as_ref().and_then(|index|
                        index.named_declaration_at(ctor.span, "constructor_declaration")
                    ).and_then(|caller| scope.chain_selection(caller, ctor, ConstructorEdgeKind::Super).ok().flatten())
                        .is_some_and(|selected| matches!(operation::select(&selected, facts, representations.world_plan()),
                            NativeThrowableConstructorStateSelection::Operation(plan) if plan.requires_virtual_cause_text()));
                    (CallableKey::source_constructor_for_type(owner, ctor), ctor.body.as_ref(), chain,
                        callable_integer_div_rem_type_env(owner, &ctor.params))
                }
                Member::Field(field) => {
                    if field.initializer.as_ref().is_some_and(|expr| expression(expr, &callable_integer_div_rem_type_env(owner, &[]))) {
                        result.push(CallableKey::FieldInitializer {
                            type_name: crate::java_signature::JavaOwnerKey::source_type(owner),
                            field_name: field.name.clone(),
                        });
                    }
                    continue;
                }
                _ => continue,
            };
            if chain || body.is_some_and(|body| block_has_unhandled_expression_effect(body, &env, &effect)) {
                result.push(key);
            }
        }
    }
    result
}

/// Conservative Java completion analysis, not a physical native execution
/// grant. The lowering selector still validates owning capture, overrides and
/// the actual provider ABI. A compatible Throwable virtual call can propagate
/// arbitrary callback errors even when its validation exceptions are caught.
fn init_cause_callback_effect(
    expr: &Expr, owner: &TypeDecl, env: &TypeEnv, facts: &FactSet,
    signatures: Option<&crate::signature::SignaturePlan>, program: &Program,
) -> bool {
    let Expr::Call { receiver, name, args, type_args, resolved, .. } = expr else { return false; };
    if name != "initCause" || args.len() != 1 || !type_args.is_empty()
        || !crate::native_operation_backend::default_owner("java.lang.Throwable", facts)
        || !crate::native_operation_backend::default_member("java.lang.Throwable", "initCause", 1, &[], facts)
    { return false; }
    let native = |ty: &JavaType| {
        let JavaType::Named { name, args } = crate::types::without_nullable(ty) else { return false; };
        args.is_empty() && !env.is_type_parameter_name(name)
            && !crate::call_plan::java_type_owner_is_parsed_source(name, env, facts)
            && crate::effective_facts::EffectiveFacts::new(facts).native_throwable_reference_carrier(ty)
    };
    let family = |ty: &JavaType| {
        if native(ty) { return true; }
        let JavaType::Named { name, args } = crate::types::without_nullable(ty) else { return false; };
        if !args.is_empty() { return false; }
        let mut declarations = Vec::new();
        for root in &program.types { collect_type_decls(root, &mut declarations); }
        declarations.into_iter().any(|declaration| {
            (declaration.name == *name || declaration.source_names.as_ref().is_some_and(|names|
                names.canonical == *name || names.binary == *name))
                && signatures.is_some_and(|signatures| signatures.native_contract_inventory()
                    .source_throwable_owners.iter().any(|proof| proof.owner() == declaration.name))
        })
    };
    if let Some(call) = resolved {
        if call.kind != crate::java_ir::CallKind::Instance || !call.invocation_is_consistent()
            || !call.type_args.is_empty() || call.arg_target_types.len() != 1
            || !native(&call.arg_target_types[0]) || !native(&call.return_type)
        { return false; }
        return family(&JavaType::Named { name: call.declaring_type.clone(), args: vec![] });
    }
    let receiver = receiver.as_deref().map(|receiver| {
        if matches!(receiver, Expr::This | Expr::Super) {
            JavaType::Named { name: owner.name.clone(), args: vec![] }
        } else { crate::types::infer_expr_type(receiver, env) }
    }).unwrap_or_else(|| JavaType::Named { name: owner.name.clone(), args: vec![] });
    family(&receiver)
}

fn new_has_virtual_text(
    scope: &PreparedConstructorBodyScope<'_>, owner: &TypeDecl, expr: &Expr,
    facts: &FactSet, representations: &crate::representation::RepresentationPlan,
) -> bool {
    let Ok(Some(selected)) = scope.new_selection_for_type(owner, expr) else { return false; };
    matches!(operation::select(&selected, facts, representations.world_plan()),
        NativeThrowableConstructorStateSelection::Operation(plan) if plan.requires_virtual_cause_text())
}
