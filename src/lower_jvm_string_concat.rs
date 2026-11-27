//! Typed closed JDK recipe for a certified dynamic String/String source `+`.
use super::*;
use crate::jvm_operation_plan::StringConcatPlan;

pub(super) fn lower(
    plan:&BoundBodyPlan<'_, '_>, selected:&StringConcatPlan, expr:&Expr,
    env:&ShapeEnv, ctx:LowerCtx, refinements:&ExprRefinements,
)->Result<(RustExpr,RustSlotShape),Frontier> {
    let Expr::Binary {op:BinaryOp::Add,left,right}=expr else {
        return Err(Frontier::new("jvm_string_concat","recipe attached to a non-add expression"));
    };
    let mut names=CallNames::new(env);
    let left_name=names.fresh("__jvm_concat_left");
    let right_name=names.fresh("__jvm_concat_right");
    let builder=names.fresh("__jvm_concat_builder");
    let text=names.fresh("__jvm_concat_text");
    // Complete both original operands in source order before introducing the
    // platform recipe. Neither String operand invokes Object conversion.
    let mut statements=vec![
        stage(left_name.clone(),lower_expr_with_refinements(left,env,ctx,refinements)),
        stage(right_name.clone(),lower_expr_with_refinements(right,env,ctx,refinements)),
    ];
    let keys=selected.members();
    let builder_ctor=plan.metadata().constructor_index(&keys[0])?;
    statements.push(stage(builder.clone(),checked(indexed(plan,"constructors",builder_ctor),"new_object",
        vec![borrowed(RustExpr::ArrayLiteral(vec![]))])));
    let string=ValueType::Reference("Ljava/lang/String;".into());
    let append=plan.metadata().method_index(&keys[1])?;
    let actual_receiver=||function_call_projection(RustExpr::path(["Some"]),
        vec![borrowed(RustExpr::Var(builder.clone()))]);
    for operand in [left_name,right_name] {
        // Java append(String) accepts null and preserves arbitrary UTF16 units.
        statements.push(RustStmt::Expr(checked(indexed(plan,"methods",append),"invoke_virtual",
            vec![actual_receiver(),borrowed(RustExpr::ArrayLiteral(vec![argument(RustExpr::Var(operand),&string)?]))])));
    }
    let to_string=plan.metadata().method_index(&keys[2])?;
    let value=unwrap_value(checked(indexed(plan,"methods",to_string),"invoke_virtual",
        vec![actual_receiver(),borrowed(RustExpr::ArrayLiteral(vec![]))]),&string)?;
    statements.push(stage(text.clone(),value));
    // A nonconstant source concat is a fresh String even for empty operands.
    let string_ctor=plan.metadata().constructor_index(&keys[3])?;
    let created=checked(indexed(plan,"constructors",string_ctor),"new_object",
        vec![borrowed(RustExpr::ArrayLiteral(vec![argument(RustExpr::Var(text),&string)?]))]);
    let value=function_call_projection(RustExpr::path(["Some"]),vec![created]);
    Ok((block(statements,value),shape(&string,ctx)?))
}
