//! A checked Consumer invocation on a genuine retained Java Optional.
use super::*;
use crate::original_java_authority::{InvocationMode, PreparedOriginalMethodSelection, ReceiverRole};

const OPTIONAL: &str = "java.util.Optional";
const CONSUMER: &str = "java.util.function.Consumer";
const DESCRIPTOR: &str = "(Ljava/util/function/Consumer;)V";

pub(crate) fn operands(expr: &Expr) -> Option<(&Expr, &Expr)> {
    let Expr::Call { receiver: Some(receiver), name, args, .. } = expr else { return None; };
    let [action] = args.as_slice() else { return None; };
    matches!(name.as_str(), "ifPresent" | "if_present").then_some((receiver, action))
}

pub(crate) fn is_selected(call: &PreparedOriginalMethodSelection, facts: &FactSet) -> bool {
    call.target_binary_owner() == OPTIONAL && call.target_module() == "java.base"
        && call.target_origin() == "CLASS" && call.java_name() == "ifPresent"
        && call.invocation_mode() == InvocationMode::Virtual && call.receiver_role() == ReceiverRole::Expression
        && call.declared_erasure_descriptor() == DESCRIPTOR && call.instantiated_descriptor() == DESCRIPTOR
        && call.invocation_result_descriptor() == "V" && call.argument_descriptors().len() == 1
        && !call.declared_varargs()
        && crate::native_operation_backend::default_owner(OPTIONAL, facts)
        && crate::native_operation_backend::default_member(OPTIONAL, "ifPresent", 1, &[], facts)
        && crate::native_operation_backend::default_owner(CONSUMER, facts)
        && crate::native_operation_backend::default_member(CONSUMER, "accept", 1, &[], facts)
}

/// A selected invocation may throw even when its creator has no other checked
/// expression. This query does not authorize emitting a callback ABI.
pub(crate) fn has_checked_effect(
    expr: &Expr, facts: &FactSet,
    prepared: Option<&crate::original_string_type_binding::PreparedOriginalTypeReplay>,
) -> bool {
    let Expr::Call { origin, .. } = expr else { return false; };
    if operands(expr).is_none() {
        return false;
    }
    origin.original_site().and_then(|site| prepared?.method_selections()?
        .selection_for_call_snapshot(site).ok().flatten())
        .is_some_and(|call| is_selected(call, facts))
}

pub(super) fn lower(
    expr: &Expr, env: &ShapeEnv, ctx: LowerCtx<'_>, refinements: &ExprRefinements,
) -> Option<RustExpr> {
    if ctx.representations.world_plan().is_jvm() {
        return None;
    }
    let (receiver, action) = operands(expr)?;
    let call = original_platform_call::selected(expr, ctx)?;
    if !is_selected(call, ctx.facts) {
        return None;
    }
    Some(lower_checked(receiver, action, env, ctx, refinements).unwrap_or_else(|| {
        crate::unsupported::compile_error_expr(
            "selected Optional.ifPresent requires its retained Optional payload and checked Consumer input",
        )
    }))
}

fn lower_checked(
    receiver: &Expr, action: &Expr, env: &ShapeEnv, ctx: LowerCtx<'_>, refinements: &ExprRefinements,
) -> Option<RustExpr> {
    let (receiver_value, container) = lower_native_optional_receiver_snapshot(receiver, env, ctx, refinements)?;
    let receiver_value = apply_result_propagation_policy_from_ctx(receiver_value, receiver, env, ctx);
    let payload = crate::expr_shape::native_optional_get_value_shape_from_container(
        &container, ctx.expr_shape_context(),
    )?;
    let actual = preferred_planned_or_external_call_result_shape(action, env, ctx)
        .unwrap_or_else(|| physical_call_value_shape(action, env, ctx));
    let action_type = crate::types::without_nullable(&actual.java_ty);
    let typed_consumer = matches!(action_type, JavaType::Named { name, .. }
        if matches!(name.as_str(), "Consumer" | CONSUMER))
        && crate::effective_facts::EffectiveFacts::new(ctx.facts).native_functional_carrier(action_type)
            .is_some_and(|sam| matches!(sam.inputs(),
                [crate::stdlib::FunctionalTypeSource::TypeArgument(0)]) && sam.returns().is_none());
    let mut consumer = if typed_consumer {
        let mut consumer = actual.clone();
        consumer.java_ty = action_type.clone();
        consumer
    } else {
        crate::expr_shape::native_cursor_shape_with_element(CONSUMER, payload.clone())
    };
    consumer.ownership = OwnershipShape::Owned;
    consumer.borrow_target = crate::slot_shape::BorrowTarget::Carrier;
    let mut input = crate::shape_projection::retained_native_functional_input_shapes(
        &consumer, ctx.facts, ctx.representations,
    )?.into_iter().next()?;
    input.ownership = OwnershipShape::Owned;
    let mut nullable_consumer = consumer.clone();
    nullable_consumer.java_ty = crate::types::nullable_java_type(consumer.java_ty.clone());
    nullable_consumer.retain_nominal_java_type(consumer.nominal_java_type());
    let action_value = lower_expr_for_slot_with_refinements(
        action, env, Slot::Assignment(nullable_consumer.clone()), ctx, refinements,
    );
    let action_value = adapt_reused_owned_argument(
        action_value, action, &nullable_consumer, Some(&actual), env, ctx,
    );
    let action_value = apply_result_propagation_policy_from_ctx(action_value, action, env, ctx);

    let receiver_name = env.fresh_local_name("__java_if_present_receiver");
    let action_name = env.fresh_local_name("__java_if_present_action");
    let value_name = env.fresh_local_name("__java_if_present_value");
    let receiver_ref = RustExpr::Var(receiver_name.clone());
    let receiver_ref = if crate::shape_projection::has_synthetic_outer_optional(&container) {
        unwrap_required_java_value(receiver_ref, ctx)
    } else {
        receiver_ref
    };
    let action_ref = unwrap_required_java_value(RustExpr::Var(action_name.clone()), ctx);
    let item = apply_expr_to_slot_via_plan(
        RustExpr::Var(value_name.clone()), payload, &Slot::Argument(input), ctx.facts,
    );
    let invoke = receiver_method_call_projection_exact(action_ref, "accept_result", vec![item]);
    let completion = match ctx.result_propagation_mode {
        ResultPropagationMode::Propagate => RustExprShape::ResultPropagated,
        ResultPropagationMode::UncaughtPanic => RustExprShape::ResultPanicRecovered,
    };
    let block = RustExpr::Block {
        stmts: vec![
            ordered_assignment_let_stmt(&receiver_name, receiver_value),
            ordered_assignment_let_stmt(&action_name, action_value),
            RustStmt::IfLet {
                pattern: format!("Some({value_name})"),
                expr: receiver_ref,
                then_body: vec![expr_stmt(apply_result_value_policy_from_ctx(invoke, ctx))],
                else_body: vec![],
            },
        ],
        tail: None,
    };
    Some(crate::runtime_support::RuntimeNeeds::one(crate::runtime_support::RuntimeNeed::NativeConsumer)
        .preserve(RustExpr::shaped(completion, block)))
}
