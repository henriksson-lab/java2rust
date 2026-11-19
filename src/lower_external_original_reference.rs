//! Original native owners enter Object storage only through the current
//! complete provider ABI and an exact physical owning-header match.
use super::*;
use crate::external_original_reference_provider::{self, Recipe};
use crate::types::TypeEnv;

fn header<'a>(actual: &RustSlotShape, env: &TypeEnv, ctx: LowerCtx<'a>) -> Option<Recipe<'a>> {
    let java = actual
        .optional_element_type()
        .unwrap_or_else(|| actual.java_ty.clone());
    let java = crate::types::without_nullable(&java);
    if java_type_is_in_scope_type_parameter(java, ctx)
        || actual.view != ViewShape::Native
        || actual.dispatch != DispatchShape::Concrete
        || !actual.nested_native_allocations.is_empty()
        || !actual.nested_collection_views.is_empty()
        || actual.erased_reference_storage.has_nested()
    {
        return None;
    }
    let JavaType::Named { name, .. } = java else {
        return None;
    };
    if find_context_type_decl_by_erased_name(ctx, name).is_some() {
        return None;
    }
    let recipe = external_original_reference_provider::selected(java, env, ctx.facts)?;
    let mut owner = actual.clone();
    owner.java_ty = java.clone();
    owner.ownership = OwnershipShape::Owned;
    owner.borrow_target = crate::slot_shape::BorrowTarget::Carrier;
    if emit::emit_type(&rust_type_for_slot_with_facts_and_representations(
        &owner,
        ctx.facts,
        ctx.representations,
    )) != recipe.physical_owner()
    {
        return None;
    }
    match actual.ownership {
        OwnershipShape::Owned => {}
        OwnershipShape::SharedBorrow | OwnershipShape::MutableBorrow => {
            // A Payload-role loan is permitted only when its actual physical
            // target is the complete immutable provider owner, never payload data.
            let mut loan = actual.clone();
            loan.java_ty = java.clone();
            let physical = rust_type_for_slot_with_facts_and_representations(
                &loan,
                ctx.facts,
                ctx.representations,
            );
            if !matches!(physical, RustType::Ref { inner, .. } if emit::emit_type(&inner) == recipe.physical_owner())
            {
                return None;
            }
        }
        _ => return None,
    }
    Some(recipe)
}

fn legacy_destination(target: &RustSlotShape, ctx: LowerCtx) -> bool {
    if target.native_allocation.sync() {
        return false;
    }
    let mut plain = target.clone();
    plain.java_ty = crate::types::without_nullable(&plain.java_ty).clone();
    emit::emit_type(&rust_type_for_slot_with_facts_and_representations(
        &plain,
        ctx.facts,
        ctx.representations,
    )) == "Box<dyn std::any::Any>"
}

fn destination(actual: &RustSlotShape, target: &RustSlotShape, ctx: LowerCtx) -> bool {
    target.ownership == OwnershipShape::Owned
        && (crate::erased_reference_storage::canonical_header_slot(target, ctx.facts)
            || legacy_destination(target, ctx))
        && matches!(target.view, ViewShape::Native | ViewShape::ErasedObjectView)
        && native_object_erasure_uses_default_backend(&target.java_ty, ctx)
        && !native_string_array_type_is_in_scope_parameter(&target.java_ty, ctx)
        && target.nested_native_allocations.is_empty()
        && target.nested_collection_views.is_empty()
        && !target.erased_reference_storage.has_nested()
        && (actual.optional_element_type().is_none() || target.optional_element_type().is_some())
}

pub(super) fn cast_recipe<'a>(
    ty: &JavaType,
    env: &TypeEnv,
    ctx: LowerCtx<'a>,
) -> Option<Recipe<'a>> {
    let mut actual = crate::shape_projection::storage_shape_for_java_type(
        ctx.representations,
        crate::types::without_nullable(ty).clone(),
    );
    actual.ownership = OwnershipShape::Owned;
    let recipe = header(&actual, env, ctx)?;
    crate::external_original_reference_runtime::factory_path(recipe, ctx.facts, false)?;
    Some(recipe)
}

pub(super) fn cast_actual_shape(
    ty: &JavaType,
    source: &RustSlotShape,
    ctx: LowerCtx,
) -> Option<RustSlotShape> {
    let recipe = cast_recipe(ty, &TypeEnv::default(), ctx)?;
    let mut actual = crate::shape_projection::storage_shape_for_java_type(
        ctx.representations,
        crate::types::without_nullable(ty).clone(),
    );
    actual.ownership = OwnershipShape::Owned;
    actual.borrow_target = crate::slot_shape::BorrowTarget::Carrier;
    if source.optional_element_type().is_some() {
        actual.java_ty = crate::types::nullable_java_type(actual.java_ty);
    }
    let expected = if source.optional_element_type().is_some() {
        format!("Option<{}>", recipe.physical_owner())
    } else {
        recipe.physical_owner()
    };
    (emit::emit_type(&rust_type_for_slot_with_facts_and_representations(
        &actual,
        ctx.facts,
        ctx.representations,
    )) == expected)
        .then_some(actual)
}

pub(super) fn number_cast_source(actual: &RustSlotShape, env: &ShapeEnv, ctx: LowerCtx) -> bool {
    let java = actual
        .optional_element_type()
        .unwrap_or_else(|| actual.java_ty.clone());
    if !crate::effective_facts::EffectiveFacts::new(ctx.facts)
        .native_number_reference_carrier(&java)
        || java_type_is_in_scope_type_parameter(&java, ctx)
        || actual.view != ViewShape::Native
        || actual.dispatch != DispatchShape::Concrete
        || !actual.nested_native_allocations.is_empty()
        || !actual.nested_collection_views.is_empty()
        || actual.erased_reference_storage.has_nested()
    {
        return false;
    }
    let JavaType::Named { name, .. } = crate::types::without_nullable(&java) else {
        return false;
    };
    let effective = crate::effective_facts::EffectiveFacts::new(ctx.facts);
    if [name.as_str(), "Number", "java.lang.Number"]
        .into_iter()
        .any(|owner| {
            effective
                .external_rust_crate_mapping_pack_for_type(owner)
                .is_some()
                || effective.external_crate_rust_type_name_for(owner).is_some()
        })
    {
        return false;
    }
    if crate::call_plan::java_type_owner_is_parsed_source(name, env.type_env(), ctx.facts)
        || find_context_type_decl_by_erased_name(ctx, name).is_some()
    {
        return false;
    }
    let mut owner = actual.clone();
    owner.java_ty = java.clone();
    owner.ownership = OwnershipShape::Owned;
    let physical =
        rust_type_for_slot_with_facts_and_representations(&owner, ctx.facts, ctx.representations);
    if !matches!(
        emit::emit_type(&physical).as_str(),
        "JavaLocalNumber" | "JavaSyncNumber"
    ) {
        return false;
    }
    match actual.ownership {
        OwnershipShape::Owned => true,
        OwnershipShape::SharedBorrow | OwnershipShape::MutableBorrow => {
            let mut loan = actual.clone();
            loan.java_ty = java;
            matches!(rust_type_for_slot_with_facts_and_representations(&loan, ctx.facts, ctx.representations), RustType::Ref { inner, .. } if *inner == physical)
        }
        _ => false,
    }
}

pub(super) fn producer_factory(
    actual: &RustSlotShape,
    target: &RustSlotShape,
    ctx: LowerCtx,
) -> Option<String> {
    if !crate::erased_reference_storage::canonical_header_slot(target, ctx.facts)
        || !destination(actual, target, ctx)
    {
        return None;
    }
    let recipe = header(actual, &TypeEnv::default(), ctx)?;
    let factory = crate::external_original_reference_runtime::factory_path(
        recipe,
        ctx.facts,
        target.native_allocation.sync(),
    )?;
    if actual.ownership == OwnershipShape::Owned {
        return Some(factory);
    }
    let mut payload = actual.clone();
    payload.java_ty = crate::types::without_nullable(&payload.java_ty).clone();
    let ty = emit::emit_type(&rust_type_for_slot_with_facts_and_representations(
        &payload,
        ctx.facts,
        ctx.representations,
    ));
    Some(format!(
        "(|__java_original_header: {ty}| {factory}(__java_original_header.{}()))",
        recipe.operations().original
    ))
}

/// A native constructor keeps its provider header as its actual successful
/// type. It has no SOURCE constructor authority and no scalar-return ABI.
pub(super) fn constructor_shape(
    expr: &Expr,
    env: &ShapeEnv,
    ctx: LowerCtx,
) -> Option<RustSlotShape> {
    if !crate::call_plan::new_expression_is_plain(expr) {
        return None;
    }
    let Expr::New {
        ty, args, resolved, ..
    } = expr
    else {
        return None;
    };
    let recipe = external_original_reference_provider::selected(ty, env.type_env(), ctx.facts)?;
    let selected = plan_new_target_for_args_with_facts(
        ty,
        resolved.as_ref(),
        ctx.representations,
        ctx.facts,
        args,
        env.type_env(),
    );
    let external = selected.external_crate()?;
    if external.crate_name() != recipe.operations().rust_target
        || external.type_name() != recipe.operations().rust_type_name
    {
        return None;
    }
    let mut actual =
        crate::shape_projection::value_shape_for_java_type(ctx.representations, ty.clone());
    actual.ownership = OwnershipShape::Owned;
    header(&actual, env.type_env(), ctx)?;
    Some(actual)
}

pub(super) fn lower_boundary(
    expr: &Expr,
    env: &ShapeEnv,
    slot: &Slot,
    ctx: LowerCtx,
    _refinements: &ExprRefinements,
) -> Option<RustExpr> {
    let target = slot_target_shape(slot)?;
    if !crate::erased_reference_storage::canonical_header_slot(target, ctx.facts)
        && !legacy_destination(target, ctx)
    {
        return None;
    }
    let actual = if matches!(expr, Expr::New { .. }) {
        constructor_shape(expr, env, ctx)?
    } else {
        physical_call_value_shape(expr, env, ctx)
    };
    if !destination(&actual, target, ctx) {
        return None;
    }
    let recipe = header(&actual, env.type_env(), ctx)?;
    let factory = crate::external_original_reference_runtime::factory_path(
        recipe,
        ctx.facts,
        target.native_allocation.sync(),
    )?;
    // Evaluate the typed producer once, then borrow its complete header and
    // explicitly retain the owner. In particular a reusable Fn cannot consume
    // a captured nullable header merely to return it as Object.
    let value = lower_argument_for_explicit_slot(expr, env, Slot::Argument(actual.clone()), ctx);
    let value = apply_result_propagation_policy_from_ctx(value, expr, env, ctx);
    let completion = if crate::coercion::expr_is_result_propagated(&value) {
        Some(RustExprShape::ResultPropagated)
    } else if crate::coercion::rust_expr_is_result_panic_recovered(&value) {
        Some(RustExprShape::ResultPanicRecovered)
    } else {
        None
    };
    let name = env.fresh_local_name("__java_external_original");
    let convert = |value| {
        let original =
            receiver_method_call_projection_exact(value, &recipe.operations().original, vec![]);
        let header = function_call_projection(RustExpr::path([factory.as_str()]), vec![original]);
        if legacy_destination(target, ctx) {
            RustExpr::Cast {
                expr: Box::new(function_call_projection(
                    RustExpr::path(["Box", "new"]),
                    vec![header],
                )),
                ty: "Box<dyn std::any::Any>".into(),
            }
        } else {
            header
        }
    };
    let mut produced = target.clone();
    produced.java_ty = JavaType::Named {
        name: "java.lang.Object".into(),
        args: vec![],
    };
    let adapted = if actual.optional_element_type().is_some() {
        produced.java_ty = crate::types::nullable_java_type(produced.java_ty);
        receiver_method_call_projection_exact(
            receiver_method_call_projection_exact(RustExpr::Var(name.clone()), "as_ref", vec![]),
            "map",
            vec![single_untyped_closure_expr(
                "__java_external_header",
                convert(RustExpr::Var("__java_external_header".into())),
            )],
        )
    } else {
        convert(RustExpr::Var(name.clone()))
    };
    let value = RustExpr::Block {
        stmts: vec![RustStmt::Let {
            mutable: false,
            name,
            ty: None,
            value: Some(force_shared_borrow_projection(value)),
        }],
        tail: Some(Box::new(adapted)),
    };
    let value = if let Some(completion) = completion {
        RustExpr::shaped(completion, value)
    } else {
        value
    };
    let value = RustExpr::shaped_as(RustExprShape::OwnedRecovery, Some(produced.clone()), value);
    Some(apply_expr_to_slot_via_plan(
        value, produced, slot, ctx.facts,
    ))
}
