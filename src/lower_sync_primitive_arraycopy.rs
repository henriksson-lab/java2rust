//! Checked System.arraycopy on retained synchronized primitive arrays.
use super::*;
use crate::original_java_authority::{InvocationMode, ReceiverRole};

pub(super) fn lower(
    expression: &Expr,
    env: &ShapeEnv,
    ctx: LowerCtx<'_>,
    refinements: &ExprRefinements,
) -> Option<RustExpr> {
    const SYSTEM: &str = "java.lang.System";
    let Expr::Call { name, args, .. } = expression else {
        return None;
    };
    let [source, from, destination, to, length] = args.as_slice() else {
        return None;
    };
    if name != "arraycopy"
        || !crate::native_operation_backend::default_owner(SYSTEM, ctx.facts)
        || !crate::native_operation_backend::default_member(SYSTEM, name, 5, &[], ctx.facts)
    {
        return None;
    }
    let source_shape = physical_call_value_shape(source, env, ctx);
    let destination_shape = physical_call_value_shape(destination, env, ctx);
    let descriptor = crate::native_primitive_array_policy::descriptor(&source_shape.java_ty)?;
    if crate::native_primitive_array_policy::descriptor(&destination_shape.java_ty)? != descriptor
        || !ctx
            .representations
            .canonical_native_primitive_array_allocation(&source_shape.java_ty)?
            .sync()
    {
        return None;
    }
    let prepared = ctx.prepared_original_types?;
    let owner = ctx
        .current_type
        .and_then(|name| find_context_type_decl_by_erased_name(ctx, name))?;
    if ![ctx.support_local_type_program, ctx.program]
        .into_iter()
        .any(|program| {
            prepared
                .constructor_body_scope(program)
                .ok()
                .flatten()
                .is_some_and(|scope| {
                    scope
                        .method_selection(owner, expression)
                        .ok()
                        .flatten()
                        .is_some_and(|selected| {
                            let original = selected.original_selection();
                            original.target_binary_owner() == SYSTEM
                                && original.target_module() == "java.base"
                                && original.target_origin() == "CLASS"
                                && original.declared_erasure_descriptor()
                                    == "(Ljava/lang/Object;ILjava/lang/Object;II)V"
                                && original.invocation_mode() == InvocationMode::Static
                                && matches!(
                                    original.receiver_role(),
                                    ReceiverRole::Type | ReceiverRole::None
                                )
                                && original.argument_descriptors()
                                    == [descriptor, "I", descriptor, "I", "I"]
                        })
                })
        })
    {
        return None;
    }

    let copy_header = |expression, shape: &RustSlotShape| {
        let value = lower_expr_with_refinements(expression, env, ctx, refinements);
        ctx.render_runtime_expr(&value).map_text(|value| {
            if shape.optional_element_type().is_some() {
                format!("({value}).as_ref().map(std::sync::Arc::clone)")
            } else {
                format!("Some(std::sync::Arc::clone(&({value})))")
            }
        })
    };
    let integer = |expression| {
        let slot = Slot::Argument(RustSlotShape::for_storage(JavaType::Primitive(
            PrimitiveType::Int,
        )));
        let value = lower_expr_for_slot_with_refinements(expression, env, slot, ctx, refinements);
        ctx.render_runtime_expr(&value)
    };
    let source = copy_header(source, &source_shape);
    let from = integer(from);
    let destination = copy_header(destination, &destination_shape);
    let to = integer(to);
    let length = integer(length);
    let args = [&source, &from, &destination, &to, &length];
    let value = crate::runtime_support::RenderedFragment::combine(
        format!(
            "{{ let __java_copy_source = {}; let __java_copy_from = {}; \
                let __java_copy_destination = {}; let __java_copy_to = {}; \
                let __java_copy_length = {}; java_native_sync_primitive_arraycopy(\
                    __java_copy_source, __java_copy_from, __java_copy_destination, \
                    __java_copy_to, __java_copy_length) }}",
            source.text(),
            from.text(),
            destination.text(),
            to.text(),
            length.text(),
        ),
        &args,
    )
    .requiring(crate::runtime_support::RuntimeNeed::SyncPrimitiveArrayCopy)
    .into_expr();
    Some(apply_result_value_policy_from_ctx(value, ctx))
}
