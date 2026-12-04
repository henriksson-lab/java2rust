//! Lexical Object.toString executes virtual hashCode on the existing SOURCE
//! owner. A borrowed payload, or a newly allocated owner around its clone,
//! cannot implement that Java identity contract.
use super::*;

fn selection(
    expr: &Expr,
    env: &ShapeEnv,
    ctx: LowerCtx,
) -> Option<crate::resolve::NativeObjectSuperTextSelection> {
    if ctx.representations.world_plan().is_jvm() {
        return None;
    }
    let dynamic = ctx.current_type?;
    let lexical = ctx
        .inherited_method_declaring_type
        .map(|owner| owner.name.as_str())
        .unwrap_or(dynamic);
    ctx.source_symbols.native_object_super_text_selection(
        expr,
        lexical,
        dynamic,
        env.type_env(),
        ctx.facts,
    )
}

pub(super) fn shape(expr: &Expr, env: &ShapeEnv, ctx: LowerCtx) -> Option<RustSlotShape> {
    selection(expr, env, ctx)?;
    Some(value_shape(JavaType::String))
}

pub(super) fn lower(
    expr: &Expr,
    env: &ShapeEnv,
    ctx: LowerCtx,
) -> Option<(RustExpr, RustSlotShape)> {
    if ctx.representations.world_plan().is_jvm()
        || !crate::resolve::resolved_native_object_super_text_call(expr, ctx.facts)
    {
        return None;
    }
    let actual = value_shape(JavaType::String);
    let repair = |reason: &str| {
        Some((
            crate::unsupported::compile_error_expr(reason),
            actual.clone(),
        ))
    };
    let Some(selected) = selection(expr, env, ctx) else {
        return repair(
            "native Object.super.toString requires current lexical and dynamic SOURCE lookup authority",
        );
    };
    let Some(owner) = find_context_type_decl_by_erased_name(ctx, &selected.dynamic_owner) else {
        return repair(
            "native Object.super.toString requires its current dynamic SOURCE declaration",
        );
    };
    let placement = source_shared_storage_placement(&owner.name, ctx);
    let Some(handle) = ctx.current_self_handle else {
        return repair(
            "native Object.super.toString requires its original canonical owning receiver",
        );
    };
    if !placement.shared()
        || !placement.is_implemented()
        || !crate::stdlib::source_java_hash_protocol_is_supported(
            owner,
            ctx.support_local_type_program,
            ctx.facts,
            ctx.representations,
            ctx.signatures,
        )
    {
        return repair(
            "native Object.super.toString requires the owning virtual hashCode protocol",
        );
    }
    if ctx.result_propagation_mode != ResultPropagationMode::Propagate {
        return repair(
            "native Object.super.toString virtual hashCode requires a fallible callable completion bridge",
        );
    }
    // The existing owning hash protocol dispatches overrides without retaining
    // a payload guard across callbacks. Never dispatch virtual toString here:
    // this operation selects Object's body and would otherwise recurse.
    let binary = source_object_java_class_name(owner, ctx);
    let formatted = format!("format!(\"{{}}@{{:x}}\", {binary:?}, __java_object_hash as u32)");
    let text = if ctx.facts.java_string_identity_representation {
        format!("JavaString::fresh({formatted})")
    } else {
        formatted
    };
    let result = RustExpr::raw_leaf(format!(
        "JavaHashCode::java_hash_code_result(&{handle}).map(|__java_object_hash| {text})",
    ));
    let value = propagate_result_projection(result);
    Some((
        RustExpr::shaped_as(RustExprShape::PlainValue, Some(actual.clone()), value),
        actual,
    ))
}
