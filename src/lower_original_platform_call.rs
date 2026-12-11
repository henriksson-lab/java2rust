//! Lower selected receiverless java.lang.Math calls without a synthetic qualifier.
use super::*;
use crate::call_plan::NativeJavaStaticMethod;
use crate::original_java_authority::{
    InvocationMode, OriginalExecutableContext, PreparedOriginalMethodSelection, ReceiverRole,
};

/// Resolve the exact original call in its current named executable. A
/// synthesized receiver or an import list is not a selection receipt.
pub(super) fn selected<'a>(
    expr: &Expr,
    ctx: LowerCtx<'a>,
) -> Option<&'a PreparedOriginalMethodSelection> {
    let owner = ctx.inherited_method_declaring_type.map(|ty| ty.name.as_str()).or(ctx.current_type)?;
    let method = ctx.current_inherited_method_decl.or(ctx.current_method_decl)
        .and_then(|method| method.original_type_context.as_ref()
            .and_then(|syntax| syntax.named_declaration_at(method.span, "method_declaration")));
    let constructor = ctx.current_constructor_decl.and_then(|constructor|
        constructor.original_type_context.as_ref().and_then(|syntax|
            syntax.named_declaration_at(constructor.span, "constructor_declaration")));
    let expected = method.or(constructor)?;
    let prepared = ctx.prepared_original_types?;
    for program in [ctx.support_local_type_program, ctx.program] {
        let Some(scope) = prepared.constructor_body_scope(program).ok()? else { continue; };
        let Some(owner) = find_context_type_by_key(scope.current_program(), owner) else { continue; };
        if let Some(current) = scope.method_selection(owner, expr).ok()? {
            let original = current.original_selection();
            return matches!(original.context(), OriginalExecutableContext::NamedCallable(actual)
                if actual == expected).then_some(original);
        }
    }
    None
}

pub(super) fn lower_math(
    expr: &Expr,
    env: &ShapeEnv,
    ctx: LowerCtx<'_>,
    refinements: &ExprRefinements,
) -> Option<(RustExpr, RustSlotShape)> {
    if ctx.representations.world_plan().is_jvm() {
        return None;
    }
    let Expr::Call { receiver: None, name, args, .. } = expr else { return None; };
    if !matches!(name.as_str(), "pow" | "abs" | "log" | "exp") {
        return None;
    }
    let call = selected(expr, ctx)?;
    const MATH: &str = "java.lang.Math";
    if call.target_binary_owner() != MATH || call.target_module() != "java.base"
        || call.target_origin() != "CLASS" || call.invocation_mode() != InvocationMode::Static
        || call.receiver_role() != ReceiverRole::None || call.declared_varargs()
        || call.instantiated_descriptor() != call.declared_erasure_descriptor()
    {
        return None;
    }
    use PrimitiveType::{Double, Float, Int, Long};
    let (method, primitive, count) = match (call.java_name(), call.declared_erasure_descriptor()) {
        ("pow", "(DD)D") => (NativeJavaStaticMethod::MathPow, Double, 2),
        ("log", "(D)D") => (NativeJavaStaticMethod::MathLog, Double, 1),
        ("exp", "(D)D") => (NativeJavaStaticMethod::MathExp, Double, 1),
        ("abs", "(D)D") => (NativeJavaStaticMethod::MathAbs { source: Double }, Double, 1),
        ("abs", "(F)F") => (NativeJavaStaticMethod::MathAbs { source: Float }, Float, 1),
        ("abs", "(I)I") => (NativeJavaStaticMethod::MathAbs { source: Int }, Int, 1),
        ("abs", "(J)J") => (NativeJavaStaticMethod::MathAbs { source: Long }, Long, 1),
        _ => return None,
    };
    let allowed_operand = |actual: &str| match primitive {
        Double => matches!(actual, "B" | "S" | "C" | "I" | "J" | "F" | "D"),
        Float => matches!(actual, "B" | "S" | "C" | "I" | "J" | "F"),
        Long => matches!(actual, "B" | "S" | "C" | "I" | "J"),
        Int => matches!(actual, "B" | "S" | "C" | "I"),
        _ => false,
    };
    let ty = JavaType::Primitive(primitive);
    if args.len() != count || call.argument_descriptors().len() != count
        || !crate::native_operation_backend::default_owner(MATH, ctx.facts)
        || !crate::native_operation_backend::default_member(MATH, name, count, &vec![ty.clone(); count], ctx.facts)
    {
        return None;
    }
    let shape = value_shape(ty);
    if !call.argument_descriptors().iter().all(|actual| allowed_operand(actual)) {
        return Some((crate::unsupported::compile_error_expr(
            "selected static-import Math overload requires native argument adaptation",
        ), shape));
    }
    let lowered = args.iter().map(|operand| {
        let value = lower_expr_for_slot_with_refinements(
            operand, env, Slot::Argument(shape.clone()), ctx, refinements,
        );
        apply_result_propagation_policy_from_ctx(value, operand, env, ctx)
    }).collect();
    let value = crate::call_lowering::apply_call_target_with_facts(
        &CallTargetPlan::NativeJavaStatic { method }, None, lowered, ctx.facts,
    );
    Some((RustExpr::shaped_as(RustExprShape::SlotAdapted, Some(shape.clone()), value), shape))
}
