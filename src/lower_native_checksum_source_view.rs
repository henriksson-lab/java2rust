//! Convert a proved source Checksum implementation without changing identity.
use super::*;

pub(super) fn lower_for_slot(
    expr: &Expr,
    env: &ShapeEnv,
    ctx: LowerCtx<'_>,
    refinements: &ExprRefinements,
    target: &RustSlotShape,
) -> Option<(RustExpr, RustSlotShape)> {
    if !ctx.call_graph.uses_checksum_bootstrap()
        || !super::native_checksum_calls::checksum_nominal(target.nominal_java_type(), env, ctx)
    {
        return None;
    }
    let mut actual = physical_call_value_shape(expr, env, ctx);
    let this_handle = matches!(expr, Expr::This).then_some(ctx.current_self_handle).flatten();
    let source_type = if matches!(expr, Expr::This) {
        current_self_java_type(ctx)?
    } else {
        actual.optional_element_type().unwrap_or_else(|| actual.java_ty.clone())
    };
    let source = find_context_type_decl_by_erased_name(ctx, concrete_java_type_name(&source_type)?)?;
    let plan = crate::native_checksum_plan::SourcePlan::new(
        ctx.support_local_type_program, ctx.facts, ctx.prepared_original_types,
    )?;
    if !plan.is_member(source) {
        return None;
    }
    if this_handle.is_none() && matches!(expr, Expr::This) {
        return Some((crate::unsupported::compile_error_expr(
            "source Checksum call has no owning instance header",
        ), target.clone()));
    }

    actual.ownership = OwnershipShape::Owned;
    let value = if let Some(handle) = this_handle {
        apply_clone_projection(RustExpr::Var(handle.into()))
    } else {
        let value = lower_expr_for_slot_with_refinements(
            expr, env, Slot::Assignment(actual.clone()), ctx, refinements,
        );
        if matches!(expr, Expr::Var(_, _) | Expr::FieldAccess(_, _, _))
            && !crate::coercion::rust_expr_has_clone_recovery(&value)
        {
            apply_clone_projection(value)
        } else {
            value
        }
    };
    let nullable = this_handle.is_none() && actual.optional_element_type().is_some();
    let convert = |receiver| {
        if this_handle.is_none() && matches!(actual.dispatch, DispatchShape::ClosedEnum { .. }) {
            receiver_method_call_projection_exact(receiver, "__java_checksum_view", vec![])
        } else {
            function_call_projection(RustExpr::path(["JavaChecksum", "from_provider"]), vec![receiver])
        }
    };
    let value = if nullable {
        receiver_method_call_projection_exact(
            value,
            "map",
            vec![single_untyped_closure_expr(
                "__java_checksum_owner",
                convert(RustExpr::Var("__java_checksum_owner".into())),
            )],
        )
    } else {
        convert(value)
    };
    let mut produced = target.clone();
    produced.java_ty = target.optional_element_type().unwrap_or_else(|| target.java_ty.clone());
    if nullable {
        produced.java_ty = crate::types::optional_java_type(produced.java_ty);
    }
    produced.ownership = OwnershipShape::Owned;
    Some((value, produced))
}
