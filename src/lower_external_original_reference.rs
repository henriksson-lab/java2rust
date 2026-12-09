//! Original native owners enter Object storage only through the current
//! complete provider ABI and an exact physical owning-header match.
use super::*;
use crate::external_original_reference_provider::{self, Recipe};
use crate::types::TypeEnv;

#[cfg(test)]
#[path = "lower_native_coder_reference_contracts.rs"]
mod native_coder_contracts;

pub(super) fn header<'a>(actual: &RustSlotShape, env: &TypeEnv, ctx: LowerCtx<'a>,
) -> Option<Recipe<'a>> {
    let java = actual
        .optional_element_type()
        .unwrap_or_else(|| actual.java_ty.clone());
    let java = crate::types::without_nullable(&java);
    if java_type_is_in_scope_type_parameter(java, ctx)
        || actual.view != ViewShape::Native
        || actual.dispatch != DispatchShape::Concrete
        || !actual.nested_native_allocations.is_empty()
        || !actual.nested_collection_views.is_empty()
        // A complete typed provider header is not an erased Object carrier,
        // even when a renderer happens to preserve the same nominal spelling.
        // Reject root canonical-erasure requirements as well as nested ones.
        || actual.erased_reference_storage.paths().next().is_some()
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
    if recipe.is_default_native_file() || recipe.is_default_native_file_input_stream() || (recipe.is_default_native_unix_path() || recipe.is_default_native_print_writer() || recipe.is_default_native_byte_buffer() || recipe.is_default_native_charset() || recipe.is_default_native_date() || recipe.is_default_native_url())
        || matches!(recipe, Recipe::DefaultNativeCoderValue(_))
        || recipe.charset_coder().is_some()
    {
        if crate::stdlib::programs_declare_java_platform_facade_support_type(&[
            ctx.program,
            ctx.support_local_type_program,
            ctx.source_summary_type_program,
        ]) {
            return None;
        }
        if let Some(nominal) = &actual.nominal_java_ty {
            if recipe.charset_coder().is_some()
                && (java_type_is_in_scope_type_parameter(nominal, ctx)
                    || external_original_reference_provider::selected(nominal, env, ctx.facts)
                        != Some(recipe))
            {
                return None;
            }
            if !java_type_is_in_scope_type_parameter(nominal, ctx)
                && !native_object_erasure_uses_default_backend(nominal, ctx)
                && !external_original_reference_provider::selected(nominal, env, ctx.facts)
                    .is_some_and(|nominal| nominal == recipe)
            {
                return None;
            }
        }
    }
    let mut owner = actual.clone();
    owner.java_ty = java.clone();
    owner.ownership = OwnershipShape::Owned;
    owner.borrow_target = crate::slot_shape::BorrowTarget::Carrier;
    if !recipe.matches_emitted_owner_for_domain(&emit::emit_type(&rust_type_for_slot_with_facts_and_representations(
        &owner,
        ctx.facts,
        ctx.representations,
    )),
        actual.native_allocation.sync(),
    )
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
            if !matches!(physical, RustType::Ref { inner, .. } if recipe.matches_emitted_owner_for_domain(&emit::emit_type(&inner), actual.native_allocation.sync()))
            {
                return None;
            }
        }
        _ => return None,
    }
    Some(recipe)
}

/// A current native File slot owns (or loans) its complete original owner.
/// This is not constructor selection, subtype membership or a payload clone.
pub(super) fn native_file_header(actual: &RustSlotShape, env: &TypeEnv, ctx: LowerCtx) -> bool {
    header(actual, env, ctx).is_some_and(Recipe::is_default_native_file)
}

pub(super) fn native_character_header(actual: &RustSlotShape, env: &TypeEnv, ctx: LowerCtx,
) -> bool {
    header(actual, env, ctx).is_some_and(Recipe::is_default_native_character)
}
/// Positive physical proof of one of the finite immutable native providers.
pub(super) fn native_builtin_header(actual: &RustSlotShape, env: &TypeEnv, ctx: LowerCtx) -> bool {
    header(actual, env, ctx).is_some_and(|recipe| {
        recipe.is_default_native_file() || recipe.is_default_native_character()
            || recipe.is_default_native_file_input_stream() || (recipe.is_default_native_unix_path() || recipe.is_default_native_print_writer() || recipe.is_default_native_byte_buffer() || recipe.is_default_native_charset() || recipe.is_default_native_date() || recipe.is_default_native_url())
            || matches!(recipe, Recipe::DefaultNativeCoderValue(_))
            || recipe.charset_coder().is_some()
    })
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
    if recipe.charset_coder().is_some() && source.native_allocation.sync() {
        actual.native_allocation = source.native_allocation;
    }
    if source.optional_element_type().is_some() {
        actual.java_ty = crate::types::nullable_java_type(actual.java_ty);
    }
    let physical = rust_type_for_slot_with_facts_and_representations(
        &actual, ctx.facts, ctx.representations);
    let header = match (&physical, source.optional_element_type().is_some()) {
        (RustType::Option(inner), true) => inner.as_ref(),
        (_, false) => &physical,
        _ => return None,
    };
    recipe.matches_emitted_owner(&emit::emit_type(header)).then_some(actual)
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
    if recipe.charset_coder().is_some()
        && target.native_allocation.sync()
        && !actual.native_allocation.sync()
    {
        return None;
    }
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
    if recipe.is_default_native_file() {
        crate::call_plan::native_file_string_constructor(
            ty,
            resolved.as_ref(),
            args,
            env.type_env(),
            ctx.facts,
        )?;
        if selected.external_crate().is_some()
            || selected.native_collection().is_some()
            || selected.native_string().is_some()
            || selected.rust_name() != "new_1"
        {
            return None;
        }
    } else if recipe.is_default_native_file_input_stream() {
        if !crate::native_file_input_stream_original_provider::selected_constructor(
            ty, resolved.as_ref(), args, env.type_env(), ctx.facts,
        )
            || selected.external_crate().is_some() || selected.native_collection().is_some()
            || selected.native_string().is_some() || selected.rust_name() != "new"
        { return None; }
    } else if recipe.is_default_native_date() {
        native_date::constructor_kind(expr, env, ctx)?;
        if selected.external_crate().is_some() || selected.native_collection().is_some()
            || selected.native_string().is_some() { return None; }
    } else if recipe.is_default_native_url() {
        crate::native_url_constructor::selected(expr, env.type_env(), ctx.facts)?;
        if selected.external_crate().is_some() || selected.native_collection().is_some()
            || selected.native_string().is_some() { return None; }
    } else if recipe.is_default_native_print_writer() {
        crate::native_print_writer_original_provider::selected_constructor(
            ty,resolved.as_ref(),args,env.type_env(),ctx.facts,
        )?;
        if selected.external_crate().is_some() || selected.native_collection().is_some()
            || selected.native_string().is_some() { return None; }
    } else if recipe.is_default_native_character() {
        crate::call_plan::plan_native_character_constructor(ty, resolved.as_ref(), args, env.type_env(), ctx.facts,
        )?;
        if selected.external_crate().is_some() || selected.native_collection().is_some() || selected.native_string().is_some() { return None; }
    } else {
        let external = selected.external_crate()?;
        if external.crate_name() != recipe.operations().rust_target
            || external.type_name() != recipe.operations().rust_type_name
        {
            return None;
        }
    }
    let mut actual =
        crate::shape_projection::value_shape_for_java_type(ctx.representations, ty.clone());
    actual.ownership = OwnershipShape::Owned;
    header(&actual, env.type_env(), ctx)?;
    Some(actual)
}

enum OriginalObjectTransport<'a> {
    NativeProvider { original_method: &'a str, factory: String },
    CharsetFactoryView { builtin_factory: String, erase_method: &'static str },
}

fn charset_factory_object_transport(
    actual: &RustSlotShape, target: &RustSlotShape, env: &TypeEnv, ctx: LowerCtx<'_>,
) -> Option<OriginalObjectTransport<'static>> {
    let ViewShape::NativeCharsetReference(witness) = &actual.view else { return None; };
    if !witness.has_factory_view()
        || ctx.representations.world_plan().is_jvm()
        || java_type_is_in_scope_type_parameter(&actual.java_ty, ctx)
        || java_type_is_in_scope_type_parameter(actual.nominal_java_type(), ctx)
        || crate::conversion_plan::charset_access_physical(actual, ctx.facts).is_none()
        || (target.native_allocation.sync() && !actual.native_allocation.sync())
    {
        return None;
    }
    let ty = crate::types::without_nullable(&actual.java_ty);
    let recipe = external_original_reference_provider::selected(ty, env, ctx.facts)
        .filter(|recipe| recipe.is_default_native_charset())?;
    let sync = target.native_allocation.sync();
    Some(OriginalObjectTransport::CharsetFactoryView {
        builtin_factory: crate::external_original_reference_runtime::factory_path(recipe, ctx.facts, sync)?,
        erase_method: if sync { "charset_sync_erased_reference" } else { "charset_erased_reference" },
    })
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
    let transport = match charset_factory_object_transport(&actual, target, env.type_env(), ctx) {
        Some(transport) => transport,
        None => {
            let recipe = header(&actual, env.type_env(), ctx)?;
            if recipe.charset_coder().is_some()
                && target.native_allocation.sync()
                && !actual.native_allocation.sync()
            {
                return None;
            }
            OriginalObjectTransport::NativeProvider {
                original_method: recipe.operations().original,
                factory: crate::external_original_reference_runtime::factory_path(
                    recipe, ctx.facts, target.native_allocation.sync(),
                )?,
            }
        }
    };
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
        let header = match &transport {
            OriginalObjectTransport::NativeProvider { original_method, factory } => {
                let original = receiver_method_call_projection_exact(value, original_method, vec![]);
                function_call_projection(RustExpr::path([factory.as_str()]), vec![original])
            }
            OriginalObjectTransport::CharsetFactoryView { builtin_factory, erase_method } => {
                receiver_method_call_projection_exact(value, erase_method,
                    vec![RustExpr::path([builtin_factory.as_str()])])
            }
        };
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

#[cfg(test)]
mod native_file_contracts {
    use super::*;
    fn context() -> LowerCtx<'static> {
        let mut facts = crate::stdlib::rust_stdlib_signature_facts();
        facts.java_string_identity_representation = true;
        tests::lower_test_ctx_with_facts(facts)
    }
    #[test]
    fn native_file_header_requires_current_real_owned_or_whole_header_loan() {
        let ctx = context();
        let mut shape = RustSlotShape::for_storage(crate::parser::parse_type("java.io.File"));
        assert!(native_file_header(&shape, &TypeEnv::default(), ctx));
        shape.ownership = OwnershipShape::SharedBorrow;
        assert!(native_file_header(&shape, &TypeEnv::default(), ctx));
        shape.view = ViewShape::Str;
        assert!(!native_file_header(&shape, &TypeEnv::default(), ctx));
        let mut shape = RustSlotShape::for_storage(crate::parser::parse_type("java.io.File"));
        shape.nominal_java_ty = Some(crate::parser::parse_type("SourceFileSubclass"));
        assert!(
            !native_file_header(&shape, &TypeEnv::default(), ctx),
            "no nominal SOURCE base slicing"
        );
    }
    #[test]
    fn constructor_shape_requires_selected_string_member_and_never_arity_alone() {
        let ctx = context();
        let mut env = ShapeEnv::new();
        env.insert_local("uri", crate::parser::parse_type("java.net.URI"));
        let exact = crate::parser::parse_expr("new java.io.File(\"x\")");
        let shape =
            constructor_shape(&exact, &env, ctx).expect("native String member actual header");
        assert!(native_file_header(&shape, env.type_env(), ctx));
        for expression in [
            "new java.io.File(uri)",
            "new java.io.File(1)",
            "new java.io.File(\"x\",\"y\")",
        ] {
            assert!(
                constructor_shape(&crate::parser::parse_expr(expression), &env, ctx).is_none(),
                "{expression}"
            );
        }
    }
}

/// The same complete current native owner supplies typed getClass.
pub(super) fn native_file_class_path(
    actual: &RustSlotShape,
    env: &TypeEnv,
    ctx: LowerCtx,
) -> Option<String> {
    let recipe = header(actual, env, ctx)?;
    if !recipe.is_default_native_file() {
        return None;
    }
    crate::external_original_reference_runtime::class_path(recipe, ctx.facts)
}

/// Object upcasts may retain a typed native String physically. Complete its
/// existing canonical header before a checked provider cast inspects it.
pub(super) fn materialize_string_object_cast_source(
    source: &Expr,
    env: &ShapeEnv,
    ctx: LowerCtx,
    refinements: &ExprRefinements,
) -> Option<(RustExpr, RustSlotShape)> {
    let Expr::Cast { ty, expr: inner, .. } = source else {
        return None;
    };
    if let JavaType::Named { name, .. } = crate::types::without_nullable(ty) {
        let prefix = name.split('.').next()?;
        let types = env.type_env();
        if types.is_type_parameter_name(name)
            || types.is_type_parameter_name(prefix)
            || types.local_type_prefix_blocks(prefix)
            || types
                .static_type_alias(name)
                .is_some_and(|owner| !matches!(owner, "Object" | "java.lang.Object"))
            || crate::call_plan::java_type_owner_is_parsed_source(name, types, ctx.facts)
            || types.scoped_type_prefix_bindings().is_some_and(|scope| {
                (name.contains('.') && scope.get(prefix).is_some())
                    || scope.get(name).is_some_and(|selected| {
                        selected.is_none_or(|owner| !matches!(owner, "Object" | "java.lang.Object"))
                    })
            })
        {
            return None;
        }
    }
    if !native_object_erasure_uses_default_backend(ty, ctx)
        || !crate::effective_facts::EffectiveFacts::new(ctx.facts).native_erased_object_carrier(ty)
        || java_type_is_in_scope_type_parameter(ty, ctx)
    {
        return None;
    }
    let actual = physical_call_value_shape(inner, env, ctx);
    if !native_string_erasure_actual_header_supported(&actual, ctx, false) {
        return None;
    }
    let (value, produced) =
        lower_owned_native_string_reference_value(inner, &actual, env, ctx, refinements);
    let value = apply_result_propagation_policy_from_ctx(value, inner, env, ctx);
    let mut erased = RustSlotShape::for_storage(crate::parser::parse_type("java.lang.Object"));
    erased.ownership = OwnershipShape::Owned;
    erased.erased_reference_storage.require_canonical_at(&[]);
    if produced.optional_element_type().is_some() {
        erased.java_ty = crate::types::nullable_java_type(erased.java_ty);
    }
    let factory = source_producer_bridge_canonical_factory(&produced, &erased, None, ctx)?;
    let convert =
        |value| function_call_projection(RustExpr::raw_leaf(factory.clone()), vec![value]);
    let value = if produced.optional_element_type().is_some() {
        receiver_method_call_projection_exact(
            value,
            "map",
            vec![single_untyped_closure_expr(
                "__java_cast_string_owner",
                convert(RustExpr::Var("__java_cast_string_owner".into())),
            )],
        )
    } else {
        convert(value)
    };
    Some((
        RustExpr::shaped_as(RustExprShape::OwnedRecovery, Some(erased.clone()), value),
        erased,
    ))
}

#[cfg(test)]
#[path = "lower_charset_coder_original_contracts.rs"]
mod charset_coder_original_contracts;
