// Shared typed source-header recipe v3; additive typed-header API from v2/R17.
// Both preflight and emission use this receipt; all context is supplied by lower.
use super::*;

/// An array retains the canonical source header, never an inline payload.
/// The same current header/constructor/coercion receipt is used by preflight
/// and emission. Storage has already been solved before this can be minted.
pub(super) struct SourceReferenceArrayElementPlan {
    pub(super) source: RustSlotShape,
    pub(super) conversion: Option<crate::conversion_plan::ShapeCoercionPlan>,
}

pub(super) fn source_reference_array_element_plan(
    expr: &Expr, target: &RustSlotShape, env: &ShapeEnv, ctx: LowerCtx,
) -> Option<SourceReferenceArrayElementPlan> {
    if target.ownership != OwnershipShape::Owned
        || !crate::effective_facts::EffectiveFacts::new(ctx.facts).native_erased_object_carrier(&target.java_ty)
        || java_type_is_in_scope_type_parameter(&target.java_ty, ctx)
        || !matches!(target.view, ViewShape::Native | ViewShape::ErasedObjectView)
        || target.nominal_java_ty.as_ref().is_some_and(|nominal|
            !crate::effective_facts::EffectiveFacts::new(ctx.facts).native_erased_object_carrier(nominal))
        || !target.nested_native_allocations.is_empty() || !target.nested_collection_views.is_empty()
    { return None; }
    let actual = physical_call_value_shape(expr, env, ctx);
    let base = actual.optional_element_type().unwrap_or_else(|| actual.java_ty.clone());
    if java_type_is_in_scope_type_parameter(&base, ctx) { return None; }
    let JavaType::Named { name, args } = &base else { return None; };
    if !args.is_empty() || !actual.nested_native_allocations.is_empty()
        || !actual.nested_collection_views.is_empty()
        || actual.erased_reference_storage.paths().next().is_some() { return None; }
    let declaration = find_context_type_decl_by_erased_name(ctx, name)?;
    if let Some(nominal) = &actual.nominal_java_ty {
        let JavaType::Named { name, args } = crate::types::without_nullable(nominal) else { return None; };
        if !args.is_empty() || find_context_type_decl_by_erased_name(ctx, name)?.name != declaration.name { return None; }
    }
    if !ctx.source_emission.contains_declaration(declaration) { return None; }
    let header = crate::representation_lowering::source_interface_canonical_header_impl_policy_with_context_and_signatures(
        declaration, ctx.support_local_type_program, ctx.source_summary_type_program, ctx.facts, ctx.representations, ctx.signatures)?;
    if target.native_allocation.sync() && !header.placement.sync() { return None; }
    let mut source = actual.clone();
    source.ownership = OwnershipShape::Owned;
    source.borrow_target = crate::slot_shape::BorrowTarget::Carrier;
    let expected = if actual.optional_element_type().is_some() {
        format!("Option<{}>", header.physical_header)
    } else { header.physical_header.clone() };
    let source_rust = rust_type_for_slot_with_facts_and_representations(&source, ctx.facts, ctx.representations);
    if emit::emit_type(&source_rust) != expected { return None; }
    let actual_rust = rust_type_for_slot_with_facts_and_representations(&actual, ctx.facts, ctx.representations);
    fn header_loan(actual: &RustType, owned: &RustType) -> bool {
        actual == owned || matches!(actual, RustType::Ref { inner, .. } if inner.as_ref() == owned)
            || matches!((actual,owned), (RustType::Option(a),RustType::Option(b)) if header_loan(a,b))
    }
    if !header_loan(&actual_rust, &source_rust)
        || (!matches!(actual.ownership, OwnershipShape::Owned | OwnershipShape::CopyValue)
            && actual.borrow_target != crate::slot_shape::BorrowTarget::Carrier) { return None; }
    if let Expr::New { resolved, body, args, .. } = expr {
        if body.is_some() { return None; }
        if let Some(selected) = resolved {
            let selected_owner = find_context_type_decl_by_erased_name(ctx, &selected.declaring_type)?;
            if selected_owner.name != declaration.name
                || ctx.signatures.constructor_signature_by_rust_name(&selected.declaring_type, &selected.rust_name).is_none() { return None; }
        } else if !args.is_empty() || declaration.members.iter().any(|member| matches!(member, Member::Constructor(_))) {
            return None;
        }
    }
    let conversion = if crate::erased_reference_storage::canonical_header_slot(target, ctx.facts)
        && !target.native_allocation.sync() {
        // Only Local canonical erasure uses this typed factory. Sync Object
        // also has a canonical header, but its proved Sync source must cross
        // the ordinary complete synchronized erasure plan below.
        None
    } else {
        let conversion = crate::conversion_plan::shape_coercion_plan_with_facts(&source, target, ctx.facts);
        if !conversion.unsupported_diagnostics().is_empty() { return None; }
        Some(conversion)
    };
    Some(SourceReferenceArrayElementPlan { source, conversion })
}

pub(super) fn lower_source_reference_array_element(
    expr: &Expr, target: &RustSlotShape, env: &ShapeEnv, ctx: LowerCtx, refinements: &ExprRefinements,
) -> Option<RustExpr> {
    let receipt = source_reference_array_element_plan(expr, target, env, ctx)?;
    let Some(conversion) = receipt.conversion.as_ref() else {
        return lower_canonical_erased_reference_for_slot(expr, env, &Slot::Assignment(target.clone()), ctx, refinements);
    };
    let value = materialize_source_reference_array_element_header(expr, &receipt, env, ctx, refinements);
    Some(crate::coercion::apply_shape_coercion_plan(value, conversion))
}

/// Materialize an owning typed header before erasure using a freshly minted
/// receipt for this exact expression and current lowering context. This grants
/// no display/virtual-operation capability. Consumers prove that separately.
pub(super) fn lower_owned_source_reference_array_element_header(
    expr: &Expr, target: &RustSlotShape, env: &ShapeEnv, ctx: LowerCtx,
    refinements: &ExprRefinements,
) -> Option<(RustExpr, RustSlotShape)> {
    let receipt = source_reference_array_element_plan(expr, target, env, ctx)?;
    let value = materialize_source_reference_array_element_header(expr, &receipt, env, ctx, refinements);
    Some((value, receipt.source))
}

// Private extraction of the existing emitter body. A caller cannot substitute
// a different expression or context for a previously minted public receipt.
fn materialize_source_reference_array_element_header(
    expr: &Expr, receipt: &SourceReferenceArrayElementPlan, env: &ShapeEnv,
    ctx: LowerCtx, refinements: &ExprRefinements,
) -> RustExpr {
    let source_slot = argument_slot(receipt.source.clone());
    let value = lower_expr_for_slot_with_refinements(expr, env, source_slot.clone(), ctx, refinements);
    // Ordinary constructors return a payload and are wrapped once; actual
    // early-publication constructors already return their canonical header.
    // This existing wrapper is idempotent and preserves checked completion.
    let value = if matches!(expr, Expr::New { .. }) {
        wrap_bare_shared_constructor_for_assignment_slot(value, &receipt.source, ctx)
    } else {
        adapt_reused_owned_value_for_slot(value, expr, &source_slot, env, ctx)
    };
    value
}
