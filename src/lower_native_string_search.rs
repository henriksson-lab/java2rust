//! Selected native String searches retain references before evaluating arguments.
use super::*;

/// This bounded route owns native String headers, including Java null. Other
/// CharSequence implementations retain their existing selected lowering path.
pub(super) fn lower(
    expr: &Expr,
    env: &ShapeEnv,
    ctx: LowerCtx,
    _refinements: &ExprRefinements,
) -> Option<RustExpr> {
    let Expr::Call {
        receiver: Some(receiver),
        name,
        args,
        resolved,
        ..
    } = expr
    else {
        return None;
    };
    if args.len() != 1 || !matches!(name.as_str(), "contains" | "startsWith" | "endsWith") {
        return None;
    }
    let CallExprPlan::Target(CallTargetPlan::NativeJavaInstance { method, .. }) =
        plan_call_expr_with_lower_context(Some(receiver), name, args, resolved.as_ref(), ctx, env)
    else {
        return None;
    };
    let helper = match method {
        NativeJavaInstanceMethod::StringContains => "java_string_contains",
        NativeJavaInstanceMethod::StringStartsWith => "java_string_starts_with",
        NativeJavaInstanceMethod::StringEndsWith => "java_string_ends_with",
        _ => return None,
    };
    // Replay the selected default backend against both actual and nominal
    // descriptors. A matching Rust spelling alone is not a header receipt.
    native_string_value_of::transport(&physical_call_value_shape(receiver, env, ctx), env, ctx)?;
    if !matches!(&args[0], Expr::Literal(Literal::Null)) {
        native_string_value_of::transport(
            &physical_call_value_shape(&args[0], env, ctx),
            env,
            ctx,
        )?;
    }
    // Always copy the immutable reference before argument evaluation, even if
    // ordinary liveness calls this the receiver's last use. An argument may
    // rebind its local or replace the field that supplied it. Unrefined nullable
    // storage is essential: presence checking belongs after both operands.
    let receiver = native_string_comparison_operand(receiver, env, ctx);
    let argument = native_string_comparison_operand(&args[0], env, ctx);
    let checked_receiver = env.fresh_local_name("__java_search_receiver");
    let checked_argument = env.fresh_local_name("__java_search_argument");
    let call = crate::coercion::staged_instance_call_projection(
        receiver,
        vec![argument],
        |receiver, arguments| RustExpr::Block {
            stmts: vec![
                ordered_assignment_let_stmt(
                    &checked_receiver,
                    unwrap_required_java_value(receiver, ctx),
                ),
                ordered_assignment_let_stmt(
                    &checked_argument,
                    unwrap_required_java_value(arguments[0].clone(), ctx),
                ),
            ],
            tail: Some(Box::new(function_call_projection(
                RustExpr::path([helper]),
                vec![
                    force_shared_borrow_projection(RustExpr::Var(checked_receiver.clone())),
                    force_shared_borrow_projection(RustExpr::Var(checked_argument.clone())),
                ],
            ))),
        },
    );
    // Required projections already obey the surrounding Java exception policy.
    Some(RustExpr::shaped_as(
        RustExprShape::PlainValue,
        Some(value_shape(JavaType::Primitive(PrimitiveType::Boolean))),
        call,
    ))
}
