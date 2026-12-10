//! Erase a retained Native Iterator through its original Object header.
use super::*;

pub(super) fn lower(
    expression: &Expr,
    env: &ShapeEnv,
    slot: &Slot,
    ctx: LowerCtx<'_>,
    refinements: &ExprRefinements,
) -> Option<RustExpr> {
    if ctx.representations.world_plan().is_jvm() {
        return None;
    }
    let target = slot_target_shape(slot)?;
    let facts = crate::effective_facts::EffectiveFacts::new(ctx.facts);
    if target.ownership != OwnershipShape::Owned
        || target.native_allocation.sync()
        || !facts.native_erased_object_carrier(&target.java_ty)
    {
        return None;
    }

    let actual = physical_call_value_shape(expression, env, ctx);
    let JavaType::Named { name, .. } = crate::types::without_nullable(&actual.java_ty) else {
        return None;
    };
    if !matches!(name.as_str(), "Iterator" | "java.util.Iterator")
        || facts
            .native_cursor_element_type(crate::types::without_nullable(&actual.java_ty))
            .is_none()
    {
        return None;
    }
    let render_type = |shape| {
        rust_type_for_slot_with_facts_and_representations(shape, ctx.facts, ctx.representations)
    };
    let physical = render_type(&actual);
    fn leaf(ty: &RustType) -> &RustType {
        match ty {
            RustType::Option(inner) | RustType::Ref { inner, .. } => leaf(inner),
            ty => ty,
        }
    }
    if !matches!(leaf(&physical), RustType::Generic { base, .. }
        if base.rsplit("::").next() == Some("JavaIterator"))
    {
        return None;
    }

    let nullable = actual.optional_element_type().is_some();
    let target_nullable = target.optional_element_type().is_some();
    if nullable && !target_nullable {
        return None;
    }
    let physical_target = render_type(target);
    let original = "java_native_iterator_object(__java_iterator)";
    let converted = match leaf(&physical_target) {
        RustType::Named(name) if name == "JavaErasedValue" => original.to_string(),
        ty if *ty == erased_object_rust_type() => {
            format!("Box::new({original}) as Box<dyn std::any::Any>")
        }
        _ => return None,
    };
    let value = lower_expr_with_refinements(expression, env, ctx, refinements);
    let value = ctx.render_runtime_expr(&value);
    let operand = value.text();
    let complete = if nullable {
        format!("({operand}).as_ref().map(|__java_iterator| {converted})")
    } else {
        let view = format!("{{ let __java_iterator = &({operand}); {converted} }}");
        if target_nullable {
            format!("Some({view})")
        } else {
            view
        }
    };
    // Finish the Object copy at this statement, before an outer source call
    // can invoke a delegate that re-enters the field's owner.
    let complete = format!("{{ let __java_iterator_object = {complete}; __java_iterator_object }}");
    let value = crate::runtime_support::RenderedFragment::combine(complete, &[&value])
        .requiring(crate::runtime_support::RuntimeNeed::NativeIteratorObject)
        .into_expr();
    Some(RustExpr::shaped_as(
        RustExprShape::SlotAdapted,
        Some(target.clone()),
        value,
    ))
}
