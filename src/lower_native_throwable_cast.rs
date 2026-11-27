//! Checked casts between authenticated native throwable envelopes.
use super::*;

fn owner(ty: &JavaType, env: &ShapeEnv, ctx: LowerCtx) -> Option<&'static str> {
    let JavaType::Named { name, args } = crate::types::without_nullable(ty) else { return None; };
    if !args.is_empty() || java_type_is_in_scope_type_parameter(ty, ctx)
        || env.type_env().is_type_parameter_name(name)
        || env.type_env().local_type_prefix_blocks(name.split('.').next()?)
        || crate::call_plan::java_type_owner_is_parsed_source(name, env.type_env(), ctx.facts)
        || !crate::effective_facts::EffectiveFacts::new(ctx.facts).native_throwable_reference_carrier(ty)
    { return None; }
    crate::stdlib::jdk_exception_binary_name(name)
}

pub(super) fn lower(expr: &Expr, env: &ShapeEnv, ctx: LowerCtx, refinements: &ExprRefinements)
    -> Option<(RustExpr, RustSlotShape)>
{
    let Expr::Cast { ty, expr: source, .. } = expr else { return None; };
    let target = owner(ty, env, ctx)?;
    let actual = physical_call_value_shape(source, env, ctx);
    owner(&actual.java_ty, env, ctx)?;
    owner(actual.nominal_java_type(), env, ctx)?;
    let mut owned = actual.clone();
    owned.ownership = OwnershipShape::Owned;
    owned.borrow_target = crate::slot_shape::BorrowTarget::Carrier;
    let nullable = actual.optional_element_type().is_some();
    let header = rust_type_for_slot_with_facts_and_representations(&owned, ctx.facts, ctx.representations);
    let header = match (&header, nullable) {
        (RustType::Option(inner), true) => inner.as_ref(),
        (_, false) => &header,
        _ => return None,
    };
    if !matches!(header, RustType::Named(name) if name == "JavaException") { return None; }
    let mut produced = crate::shape_projection::storage_shape_for_java_type(ctx.representations, ty.clone());
    produced.ownership = OwnershipShape::Owned;
    produced.borrow_target = crate::slot_shape::BorrowTarget::Carrier;
    produced.view = ViewShape::Native;
    if nullable { produced.java_ty = crate::types::nullable_java_type(produced.java_ty); }
    let expected = if nullable { "Option<JavaException>" } else { "JavaException" };
    if emit::emit_type(&rust_type_for_slot_with_facts_and_representations(&produced, ctx.facts, ctx.representations)) != expected { return None; }
    let value = lower_expr_for_slot_with_refinements(source, env, argument_slot(owned), ctx, refinements);
    let value = apply_result_propagation_policy_from_ctx(value, source, env, ctx);
    // Retain the original header, payload, cause and suppression state. Casting
    // cannot consume an aliased Java local or manufacture a nominal wrapper.
    let value = apply_clone_projection(value);
    let name = env.fresh_local_name("__java_native_throwable_cast");
    let check = |item: RustExpr| RustExpr::If {
        condition: Box::new(receiver_method_call_projection_exact(item.clone(), "is_instance", vec![
            RustExpr::Unary { op: "&".into(), expr: Box::new(RustExpr::ArrayLiteral(vec![rust_string_literal_projection(target)])) }
        ])),
        then_expr: Box::new(function_call_projection(RustExpr::path(["Ok"]), vec![item])),
        else_expr: Box::new(function_call_projection(RustExpr::path(["Err"]), vec![java_class_cast_exception_expr()])),
    };
    let checked = if nullable {
        let mapped = receiver_method_call_projection_exact(RustExpr::Var(name.clone()), "map", vec![
            single_untyped_closure_expr("__java_native_throwable_item", check(RustExpr::Var("__java_native_throwable_item".into())))
        ]);
        receiver_method_call_projection_exact(mapped, "transpose", vec![])
    } else { check(RustExpr::Var(name.clone())) };
    let value = RustExpr::Block {
        stmts: vec![ordered_assignment_let_stmt(&name, value)],
        tail: Some(Box::new(apply_result_value_policy_from_ctx(checked, ctx))),
    };
    Some((RustExpr::shaped_as(RustExprShape::OwnedRecovery, Some(produced.clone()), value), produced))
}
