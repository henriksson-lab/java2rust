//! Export a proved SOURCE allocation to a native Throwable reference slot.
//! The envelope retains the original owner; this is not a base-payload copy.
use super::*;

fn native_target(ty: &JavaType, env: &ShapeEnv, ctx: LowerCtx<'_>) -> Option<&'static str> {
    let JavaType::Named { name, args } = crate::types::without_nullable(ty) else { return None; };
    if !args.is_empty() || java_type_is_in_scope_type_parameter(ty, ctx)
        || env.type_env().is_type_parameter_name(name)
        || env.type_env().local_type_prefix_blocks(name.split('.').next()?)
        || crate::call_plan::java_type_owner_is_parsed_source(name, env.type_env(), ctx.facts)
        || !crate::effective_facts::EffectiveFacts::new(ctx.facts).native_throwable_reference_carrier(ty)
        || !crate::native_operation_backend::default_owner(name, ctx.facts)
    { return None; }
    crate::stdlib::jdk_exception_binary_name(name)
}

pub(super) fn lower(
    expr: &Expr, env: &ShapeEnv, slot: &Slot, ctx: LowerCtx<'_>, refinements: &ExprRefinements,
) -> Option<RustExpr> {
    if ctx.representations.world_plan().is_jvm() { return None; }
    let target = slot_target_shape(slot)?;
    let target_owner = native_target(&target.java_ty, env, ctx)?;
    let (input, explicit_owner) = if let Expr::Cast { ty, expr: input, .. } = expr {
        (input.as_ref(), Some(native_target(ty, env, ctx)?))
    } else { (expr, None) };
    if native_target(target.nominal_java_type(), env, ctx)? != target_owner
        || target.dispatch != DispatchShape::Concrete || target.view != ViewShape::Native
        || !target.nested_native_allocations.is_empty() || !target.nested_collection_views.is_empty()
        || target.erased_reference_storage.paths().next().is_some()
    { return None; }
    let original = if matches!(input, Expr::This | Expr::Super) {
        crate::shape_projection::storage_shape_for_java_type(ctx.representations, current_self_java_type(ctx)?)
    } else { physical_call_value_shape(input, env, ctx) };
    let source_ty = crate::types::without_nullable(&original.java_ty);
    if !source_throwable::authenticated(source_ty, ctx) { return None; }
    let source = find_context_type_decl_by_erased_name(ctx, concrete_java_type_name(source_ty)?)?;
    let proof = ctx.signatures.native_contract_inventory().source_throwable_owners.iter()
        .find(|proof| proof.owner() == source.name)?;
    // Both names come from positive owner selections. Physical JavaException
    // equality alone cannot prove a Java widening conversion.
    if !crate::stdlib::is_known_java_subtype(proof.native_binary_name(), target_owner) { return None; }
    if explicit_owner.is_some_and(|cast_owner|
        !crate::stdlib::is_known_java_subtype(proof.native_binary_name(), cast_owner)
            || !crate::stdlib::is_known_java_subtype(cast_owner, target_owner))
    { return None; }
    let refuse = |reason: &str| Some(crate::unsupported::compile_error_expr(reason));
    if proof.native_binary_name() == "java.nio.charset.IllegalCharsetNameException" {
        // ICNE adds a fourth nonfinal getter beyond ordinary Throwable text.
        // Its current contract explicitly refuses known SOURCE overrides
        // until that checked endpoint exists. Do not erase such an owner into
        // a native envelope whose getter would silently read only the base.
        match source_throwable_virtual_text::prepare_current_contract(source, ctx) {
            Ok(Some(_)) => {},
            Ok(None) => return refuse("native SOURCE IllegalCharsetNameException export lacks its current getter contract"),
            Err(reason) => return refuse(&reason),
        }
    }
    if !source_throwable::ready(source, ctx)
        || !source_throwable::authenticated(crate::types::without_nullable(original.nominal_java_type()), ctx)
        || original.dispatch != DispatchShape::Concrete || original.view != ViewShape::Native
        || !original.nested_native_allocations.is_empty() || !original.nested_collection_views.is_empty()
        || original.erased_reference_storage.paths().next().is_some()
    {
        return refuse("native SOURCE Throwable export requires its current original owning header; implementation repair required");
    }
    // A guarded local read has already projected its Option; a field read has
    // not. Use exactly the physical read schema consumed by the capture helper.
    let actual = refine_equality_operand_shape(input, original, env, ctx, refinements);
    let nullable = actual.optional_element_type().is_some();
    let Some(captured) = native_throwable_init_cause::capture(input, &actual, env, ctx, refinements) else {
        return refuse("native SOURCE Throwable export cannot complete its canonical owning producer; implementation repair required");
    };
    let value = if nullable { captured } else {
        receiver_method_call_projection_exact(captured, "expect", vec![rust_string_literal_projection(
            "required SOURCE Throwable capture returned null",
        )])
    };
    let mut produced = target.clone();
    produced.ownership = OwnershipShape::Owned;
    produced.borrow_target = crate::slot_shape::BorrowTarget::Carrier;
    produced.java_ty = crate::types::without_nullable(&target.java_ty).clone();
    produced.retain_nominal_java_type(crate::types::without_nullable(target.nominal_java_type()));
    if nullable { produced.java_ty = crate::types::nullable_java_type(produced.java_ty); }
    let expected = if nullable { RustType::Option(Box::new(RustType::Named("JavaException".into()))) }
        else { RustType::Named("JavaException".into()) };
    if rust_type_for_slot_with_facts_and_representations(&produced, ctx.facts, ctx.representations) != expected {
        return refuse("native SOURCE Throwable export target has no native owning envelope schema");
    }
    // Complete the owned envelope first. Borrowing occurs outside this block,
    // so no reference to a block-local envelope escapes into the Java call.
    let value = RustExpr::shaped_as(RustExprShape::ResultPropagated, Some(produced.clone()), value);
    Some(apply_expr_to_slot_via_plan(value, produced, slot, ctx.facts))
}
