//! Native completion envelopes and SOURCE unions have distinct physical casts.
use super::*;

pub(super) fn lower(
    expr: &Expr,
    env: &ShapeEnv,
    ctx: LowerCtx,
    refinements: &ExprRefinements,
) -> Option<(RustExpr, RustSlotShape)> {
    let Expr::Cast { ty, expr: inner, .. } = expr else {
        return None;
    };
    if !source_throwable::authenticated(ty, ctx) {
        return None;
    }
    let original = native_platform_object_upcast_operand(inner, env, ctx);
    let actual = physical_call_value_shape(original, env, ctx);
    let mut owned = actual.clone();
    owned.ownership = OwnershipShape::Owned;
    owned.borrow_target = crate::slot_shape::BorrowTarget::Carrier;
    let physical =
        rust_type_for_slot_with_facts_and_representations(&owned, ctx.facts, ctx.representations);
    let header = if actual.optional_element_type().is_some() {
        let RustType::Option(inner) = &physical else {
            return None;
        };
        inner.as_ref()
    } else {
        &physical
    };
    let mut produced = source_throwable::recovery_shape(ty, ctx)?;
    if matches!(header, RustType::Named(name) if name == "JavaException") {
        let value = lower_expr_for_slot_with_refinements(
            original,
            env,
            argument_slot(owned),
            ctx,
            refinements,
        );
        let value = apply_result_propagation_policy_from_ctx(value, original, env, ctx);
        let value = apply_clone_projection(value);
        let name = env.fresh_local_name("__java_throwable_cast_source");
        let recover = |value| {
            let result = source_throwable::recover(ty, &value, ctx)
                .expect("admitted SOURCE target recovery");
            receiver_method_call_projection_exact(
                result,
                "ok_or_else",
                vec![zero_arg_class_cast_exception_closure_expr()],
            )
        };
        let checked = if actual.optional_element_type().is_some() {
            produced.java_ty = crate::types::nullable_java_type(produced.java_ty.clone());
            produced.retain_nominal_java_type(ty);
            let mapped = receiver_method_call_projection_exact(
                receiver_method_call_projection_exact(
                    RustExpr::Var(name.clone()),
                    "as_ref",
                    vec![],
                ),
                "map",
                vec![single_untyped_closure_expr(
                    "__java_throwable_cast_item",
                    recover(RustExpr::Var("__java_throwable_cast_item".into())),
                )],
            );
            receiver_method_call_projection_exact(mapped, "transpose", vec![])
        } else {
            recover(RustExpr::Var(name.clone()))
        };
        let checked = apply_result_value_policy_from_ctx(checked, ctx);
        let value = RustExpr::Block {
            stmts: vec![ordered_assignment_let_stmt(&name, value)],
            tail: Some(Box::new(checked)),
        };
        return Some((
            RustExpr::shaped_as(RustExprShape::OwnedRecovery, Some(produced.clone()), value),
            produced,
        ));
    }
    // An Object upcast does not erase a SOURCE union's physical value. Reuse
    // the ordinary real-variant cast, including its nullable shell and CCE.
    if !std::ptr::eq(original, inner.as_ref()) {
        let base = actual
            .optional_element_type()
            .unwrap_or_else(|| actual.java_ty.clone());
        if source_throwable::authenticated(&base, ctx)
            && matches!(actual.dispatch, DispatchShape::ClosedEnum { .. })
        {
            let value = lower_expr_for_slot_with_refinements(
                original,
                env,
                argument_slot(owned.clone()),
                ctx,
                refinements,
            );
            let value = apply_result_propagation_policy_from_ctx(value, original, env, ctx);
            let value = apply_clone_projection(value);
            let plan = plan_cast_conversion_from_actual(owned, ty, ctx.expr_shape_context());
            let converted = make_java_null_expect_catchable_in_propagating_ctx(
                apply_cast_conversion(value, &plan),
                ctx,
            );
            if actual.optional_element_type().is_some() {
                produced.java_ty = crate::types::nullable_java_type(produced.java_ty.clone());
                produced.retain_nominal_java_type(ty);
            }
            return Some((
                RustExpr::shaped_as(
                    RustExprShape::OwnedRecovery,
                    Some(produced.clone()),
                    converted,
                ),
                produced,
            ));
        }
    }
    None
}
