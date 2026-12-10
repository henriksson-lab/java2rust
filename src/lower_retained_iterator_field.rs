//! Invoke checked JDK Iterator slots on the stored original cursor.
use super::*;
use crate::original_java_authority::{InvocationMode, ReceiverRole};

const OWNER: &str = "java.util.Iterator";

fn selection(
    expression: &Expr,
    env: &ShapeEnv,
    ctx: LowerCtx<'_>,
) -> Option<(RustSlotShape, &'static str)> {
    let Expr::Call { receiver: Some(receiver), name, args, type_args, .. } = expression else {
        return None;
    };
    let (descriptor, endpoint) = match name.as_str() {
        "hasNext" => ("()Z", "has_next_result"),
        "next" => ("()Ljava/lang/Object;", "next_result"),
        "remove" => ("()V", "remove_result"),
        _ => return None,
    };
    if ctx.representations.world_plan().is_jvm() || !args.is_empty() || !type_args.is_empty()
        || !crate::native_operation_backend::default_owner(OWNER, ctx.facts)
        || !crate::native_operation_backend::default_member(OWNER, name, 0, &[], ctx.facts)
    {
        return None;
    }
    let field = current_instance_field_shape_with_env(receiver, env, ctx)?;
    let physical = rust_type_for_slot_with_facts_and_representations(&field, ctx.facts, ctx.representations);
    let carrier = match &physical { RustType::Option(inner) => inner.as_ref(), other => other };
    if !matches!(carrier, RustType::Generic { base, .. } if base == "JavaIterator") {
        return None;
    }
    let prepared = ctx.prepared_original_types?;
    let owner = ctx.current_type.and_then(|name| find_context_type_decl_by_erased_name(ctx, name))?;
    [ctx.support_local_type_program, ctx.program].into_iter().any(|program| {
        prepared.constructor_body_scope(program).ok().flatten()
            .and_then(|scope| scope.method_selection(owner, expression).ok().flatten())
            .is_some_and(|selected| {
                let original = selected.original_selection();
                original.target_binary_owner() == OWNER
                    && original.target_module() == "java.base" && original.target_origin() == "CLASS"
                    && original.invocation_mode() == InvocationMode::Interface
                    && original.receiver_role() == ReceiverRole::Expression
                    && original.java_name() == name && !original.declared_varargs()
                    && original.declared_erasure_descriptor() == descriptor
                    && original.argument_descriptors().is_empty()
            })
    }).then_some((field, endpoint))
}

pub(super) fn selects_next(receiver: &Expr, env: &ShapeEnv, ctx: LowerCtx<'_>) -> bool {
    let Some(body) = ctx.current_method_decl.and_then(|method| method.body.as_ref()) else {
        return false;
    };
    let mut matched = false;
    crate::semantic_analysis::walk_block_exprs(body, &mut |expression| {
        if matches!(expression, Expr::Call { receiver: Some(actual), name, args, .. }
            if name == "next" && args.is_empty() && crate::original_java_authority::exact_expr_image(actual, receiver))
        {
            matched |= selection(expression, env, ctx).is_some();
        }
    });
    matched
}

pub(super) fn lower(
    expression: &Expr,
    env: &ShapeEnv,
    ctx: LowerCtx<'_>,
) -> Option<(RustExpr, RustSlotShape)> {
    let Expr::Call { receiver: Some(receiver), .. } = expression else { return None; };
    let (field, endpoint) = selection(expression, env, ctx)?;
    let result_ty = match endpoint {
        "has_next_result" => JavaType::Primitive(PrimitiveType::Boolean),
        "next_result" => crate::effective_facts::EffectiveFacts::new(ctx.facts)
            .native_cursor_element_type(crate::types::without_nullable(&field.java_ty))?,
        _ => JavaType::Void,
    };
    let value = lower_expr(receiver, env, ctx);
    let value = ctx.render_runtime_expr(&value);
    let lexical = source_parameter_null_diagnostic(expression, env, ctx);
    let failure = source_invocation_null_failure(expression, env, ctx, lexical.as_ref())
        .unwrap_or_else(|| RustExpr::raw_leaf("JavaException::from_constructor(\"NullPointerException\", None, None)"));
    let failure = ctx.render_runtime_expr(&failure);
    let retained = if field.optional_element_type().is_some() {
        format!("({}).as_ref().cloned()", value.text())
    } else {
        format!("Some(({}).clone())", value.text())
    };
    let binding = if endpoint == "has_next_result" { "cursor" } else { "mut cursor" };
    let checked = crate::runtime_support::RenderedFragment::combine(format!(
        "{{ let __java_iterator = {retained}; \
          __java_iterator.ok_or_else(|| {}).and_then(|{binding}| cursor.{endpoint}()) }}",
        failure.text(),
    ), &[&value, &failure]).into_expr();
    Some((apply_result_value_policy_from_ctx(checked, ctx), RustSlotShape::for_storage(result_ty)))
}
