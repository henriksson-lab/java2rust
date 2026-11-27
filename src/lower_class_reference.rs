//! Current native Class carrier authority, independent of its phantom marker.
use super::*;

struct Recipe {
    marker: RustType,
    owner: RustSlotShape,
    physical: RustType,
}

fn scope_allows_native_owner(name: &str, env: &crate::types::TypeEnv) -> bool {
    if !matches!(name, "Class" | "java.lang.Class") {
        return false;
    }
    let prefix = name.split('.').next().unwrap();
    if env.is_type_parameter_name(name)
        || env.is_type_parameter_name(prefix)
        || env.local_type_prefix_blocks(prefix)
        || env
            .static_type_alias(name)
            .is_some_and(|owner| !matches!(owner, "Class" | "java.lang.Class"))
    {
        return false;
    }
    if let Some(scope) = env.scoped_type_prefix_bindings() {
        if name.contains('.') && scope.get(prefix).is_some() {
            return false;
        }
        if let Some(selected) = scope.get(name) {
            if selected.is_none_or(|owner| !matches!(owner, "Class" | "java.lang.Class")) {
                return false;
            }
        }
    }
    true
}

fn target(ty: &JavaType, env: &ShapeEnv, ctx: LowerCtx) -> Option<Recipe> {
    let java = crate::types::without_nullable(ty);
    let JavaType::Named { name, .. } = java else {
        return None;
    };
    let prefix = name.split('.').next()?;
    if !scope_allows_native_owner(name, env.type_env())
        || java_type_is_in_scope_type_parameter(java, ctx)
        || java_type_is_in_scope_type_parameter(
            &JavaType::Named {
                name: prefix.into(),
                args: vec![],
            },
            ctx,
        )
    {
        return None;
    }
    let marker = map_default_class_marker(java, env, ctx)?;
    let mut owner =
        crate::shape_projection::storage_shape_for_java_type(ctx.representations, java.clone());
    owner.ownership = OwnershipShape::Owned;
    owner.borrow_target = crate::slot_shape::BorrowTarget::Carrier;
    let physical =
        rust_type_for_slot_with_facts_and_representations(&owner, ctx.facts, ctx.representations);
    if physical
        != (RustType::Generic {
            base: "JavaClass".into(),
            args: vec![marker.clone()],
        })
    {
        return None;
    }
    Some(Recipe {
        marker,
        owner,
        physical,
    })
}

fn value(actual: &RustSlotShape, env: &ShapeEnv, ctx: LowerCtx) -> Option<Recipe> {
    if actual.view != ViewShape::Native
        || actual.dispatch != DispatchShape::Concrete
        || !actual.nested_native_allocations.is_empty()
        || !actual.nested_collection_views.is_empty()
        || actual.erased_reference_storage.has_nested()
    {
        return None;
    }
    if let Some(nominal) = &actual.nominal_java_ty {
        if matches!(
            crate::types::without_nullable(nominal),
            JavaType::Named { .. }
        ) && !java_type_is_in_scope_type_parameter(nominal, ctx)
            && !native_object_erasure_uses_default_backend(nominal, ctx)
            && target(nominal, env, ctx).is_none()
        {
            return None;
        }
    }
    let recipe = target(&actual.java_ty, env, ctx)?;
    let mut payload = actual.clone();
    payload.java_ty = crate::types::without_nullable(&payload.java_ty).clone();
    let physical =
        rust_type_for_slot_with_facts_and_representations(&payload, ctx.facts, ctx.representations);
    match actual.ownership {
        OwnershipShape::Owned if physical == recipe.physical => {}
        OwnershipShape::SharedBorrow | OwnershipShape::MutableBorrow if matches!(&physical, RustType::Ref { inner, .. } if inner.as_ref() == &recipe.physical) =>
            {}
        _ => return None,
    }
    Some(recipe)
}

pub(super) fn retained_capture(actual: &RustSlotShape, env: &ShapeEnv, ctx: LowerCtx) -> bool {
    value(actual, env, ctx).is_some()
}

pub(super) fn capture_copy(
    captured: RustExpr,
    actual: &RustSlotShape,
    env: &ShapeEnv,
    ctx: LowerCtx,
) -> Option<RustExpr> {
    let recipe = value(actual, env, ctx)?;
    Some(retag_native_class_token(
        captured,
        actual.optional_element_type().is_some(),
        recipe.marker,
    ))
}

fn legacy_object(shape: &RustSlotShape, ctx: LowerCtx) -> bool {
    if shape.native_allocation.sync() {
        return false;
    }
    let mut plain = shape.clone();
    plain.java_ty = crate::types::without_nullable(&plain.java_ty).clone();
    plain.ownership = OwnershipShape::Owned;
    plain.borrow_target = crate::slot_shape::BorrowTarget::Carrier;
    emit::emit_type(&rust_type_for_slot_with_facts_and_representations(
        &plain,
        ctx.facts,
        ctx.representations,
    )) == "Box<dyn std::any::Any>"
}

fn object_destination(shape: &RustSlotShape, ctx: LowerCtx) -> bool {
    shape.ownership == OwnershipShape::Owned
        && native_object_erasure_uses_default_backend(&shape.java_ty, ctx)
        && (legacy_object(shape, ctx)
            || crate::erased_reference_storage::canonical_header_slot(shape, ctx.facts))
        && matches!(shape.view, ViewShape::Native | ViewShape::ErasedObjectView)
        && shape.nested_native_allocations.is_empty()
        && shape.nested_collection_views.is_empty()
        && !shape.erased_reference_storage.has_nested()
}

/// Replay every leaf in the full lowering scope before completing a planned
/// destination. A join is never evidence that its input already owns a header.
fn aggregate_plan(
    expr: &Expr,
    env: &ShapeEnv,
    ctx: LowerCtx,
    refinements: &ExprRefinements,
) -> Option<crate::reference_aggregate_join::PlannedJoin> {
    crate::reference_aggregate_join::plan(
        expr,
        env.type_env(),
        ctx.facts,
        ctx.representations,
        |leaf| {
            let shape = read_shape(leaf, env, ctx, refinements);
            if value(&shape, env, ctx).is_some()
                || (native_object_erasure_uses_default_backend(&shape.java_ty, ctx)
                    && !java_type_is_in_scope_type_parameter(&shape.java_ty, ctx))
            {
                Some(shape)
            } else {
                None
            }
        },
    )
}

pub(super) fn object_shape(
    actual: &RustSlotShape,
    env: &ShapeEnv,
    ctx: LowerCtx,
) -> Option<RustSlotShape> {
    value(actual, env, ctx)?;
    erased_destination(actual, ctx)
}

fn erased_destination(actual: &RustSlotShape, ctx: LowerCtx) -> Option<RustSlotShape> {
    let java = JavaType::Named {
        name: "java.lang.Object".into(),
        args: vec![],
    };
    let java = if actual.optional_element_type().is_some() {
        crate::types::nullable_java_type(java)
    } else {
        java
    };
    let mut destination = projected_storage_shape_for_java_type(ctx.representations, java);
    destination.ownership = OwnershipShape::Owned;
    destination.borrow_target = crate::slot_shape::BorrowTarget::Carrier;
    destination.dispatch = DispatchShape::Concrete;
    destination.view = ViewShape::Native;
    destination
        .erased_reference_storage
        .require_canonical_at(&[]);
    object_destination(&destination, ctx).then_some(destination)
}

/// Match the value ordinary expression lowering actually reads. A guarded
/// local is projected to its borrowed nonnull payload; a bare field retains
/// its physical Option shell until that read is independently completed.
pub(super) fn read_shape(
    expr: &Expr,
    env: &ShapeEnv,
    ctx: LowerCtx,
    refinements: &ExprRefinements,
) -> RustSlotShape {
    refine_equality_operand_shape(
        expr,
        physical_call_value_shape(expr, env, ctx),
        env,
        ctx,
        refinements,
    )
}

pub(super) fn compositional(expr: &Expr) -> bool {
    matches!(expr, Expr::Ternary { .. } | Expr::Switch { .. })
}

/// Branch-local conversions and refinements own an aggregate's carrier join.
/// Complete that join before applying a surrounding Class cast/protocol.
fn lower_read(
    expr: &Expr,
    actual: &RustSlotShape,
    env: &ShapeEnv,
    ctx: LowerCtx,
    refinements: &ExprRefinements,
) -> RustExpr {
    if compositional(expr) {
        let mut owned = actual.clone();
        owned.ownership = OwnershipShape::Owned;
        owned.borrow_target = crate::slot_shape::BorrowTarget::Carrier;
        let value = lower_expr_for_slot_with_refinements(
            expr,
            env,
            argument_slot(owned.clone()),
            ctx,
            refinements,
        );
        let value = apply_result_propagation_policy_from_ctx(value, expr, env, ctx);
        RustExpr::shaped_as(RustExprShape::PlainValue, Some(owned), value)
    } else {
        lower_expr_with_refinements(expr, env, ctx, refinements)
    }
}

pub(super) fn materialize_object(
    expr: &Expr,
    actual: &RustSlotShape,
    env: &ShapeEnv,
    ctx: LowerCtx,
    refinements: &ExprRefinements,
) -> Option<(RustExpr, RustSlotShape)> {
    let destination = if compositional(expr) {
        let join = aggregate_plan(expr, env, ctx, refinements)?;
        if join.family != crate::reference_aggregate_join::Family::NativeClass {
            return None;
        }
        erased_destination(&join.owning_shape, ctx)?
    } else {
        let actual = refine_equality_operand_shape(expr, actual.clone(), env, ctx, refinements);
        object_shape(&actual, env, ctx)?
    };
    let lowered = if compositional(expr) {
        let value = lower_expr_for_slot_with_refinements(
            expr,
            env,
            argument_slot(destination.clone()),
            ctx,
            refinements,
        );
        let value = apply_result_propagation_policy_from_ctx(value, expr, env, ctx);
        RustExpr::shaped_as(RustExprShape::PlainValue, Some(destination.clone()), value)
    } else {
        lower_for_slot(
            expr,
            env,
            &argument_slot(destination.clone()),
            ctx,
            refinements,
        )?
    };
    Some((lowered, destination))
}

pub(super) fn get_class(
    receiver: &Expr,
    actual: &RustSlotShape,
    env: &ShapeEnv,
    ctx: LowerCtx,
    refinements: &ExprRefinements,
) -> Option<RustExpr> {
    if !["java.lang.Class", "java.lang.Object"]
        .iter()
        .all(|owner| source_producer_object_calls::native_provider(owner, "getClass", &[], ctx))
    {
        return None;
    }
    let (value, produced) = materialize_object(receiver, actual, env, ctx, refinements)?;
    let name = env.fresh_local_name("__java_class_object_receiver");
    let mut stmts = vec![ordered_assignment_let_stmt(&name, value)];
    if produced.optional_element_type().is_some() {
        stmts.push(RustStmt::Expr(unwrap_required_java_value(
            receiver_method_call_projection_exact(RustExpr::Var(name), "as_ref", vec![]),
            ctx,
        )));
    }
    Some(RustExpr::shaped(
        RustExprShape::PlainValue,
        RustExpr::Block {
            stmts,
            tail: Some(Box::new(function_call_projection(
                java_class_literal_path_projection(RustType::Unit),
                vec![rust_string_literal_projection("java.lang.Class")],
            ))),
        },
    ))
}

pub(super) fn object_text(
    receiver: &Expr,
    actual: &RustSlotShape,
    env: &ShapeEnv,
    ctx: LowerCtx,
    refinements: &ExprRefinements,
) -> Option<RustExpr> {
    let (value, produced) = materialize_object(receiver, actual, env, ctx, refinements)?;
    let name = env.fresh_local_name("__java_class_text_receiver");
    let present = if produced.optional_element_type().is_some() {
        unwrap_required_java_value(
            receiver_method_call_projection_exact(RustExpr::Var(name.clone()), "as_ref", vec![]),
            ctx,
        )
    } else {
        force_shared_borrow_projection(RustExpr::Var(name.clone()))
    };
    let text = function_call_projection(
        RustExpr::path(["java_erased_any_object_string_result"]),
        vec![present],
    );
    let text = apply_result_value_policy_from_ctx(text, ctx);
    let text = receiver_method_call_projection_exact(
        text,
        "expect",
        vec![rust_string_literal_projection(
            "native Class.toString lost its nonnull result",
        )],
    );
    Some(RustExpr::shaped(
        RustExprShape::PlainValue,
        RustExpr::Block {
            stmts: vec![ordered_assignment_let_stmt(&name, value)],
            tail: Some(Box::new(text)),
        },
    ))
}

fn unit_token(token: RustExpr) -> RustExpr {
    function_call_projection(
        RustExpr::generic_path(["JavaClass"], vec![RustType::Unit], Some("from_token")),
        vec![token],
    )
}

pub(super) fn producer_factory(
    actual: &RustSlotShape,
    destination: &RustSlotShape,
    ctx: LowerCtx,
) -> Option<String> {
    if !object_destination(destination, ctx)
        || !crate::erased_reference_storage::canonical_header_slot(destination, ctx.facts)
        || (actual.optional_element_type().is_some()
            && destination.optional_element_type().is_none())
    {
        return None;
    }
    // This consumer has settled physical signature slots, rather than an
    // expression TYPE environment. Current lexical binders and backend still
    // veto selection; a different actual carrier cannot borrow this receipt.
    value(actual, &ShapeEnv::default(), ctx)?;
    let mut payload = actual.clone();
    payload.java_ty = crate::types::without_nullable(&payload.java_ty).clone();
    let parameter = emit::emit_type(&rust_type_for_slot_with_facts_and_representations(
        &payload,
        ctx.facts,
        ctx.representations,
    ));
    let borrow = if actual.ownership == OwnershipShape::Owned {
        "&__java_class_token"
    } else {
        "__java_class_token"
    };
    let factory = if destination.native_allocation.sync() {
        "java_sync_class_object_header"
    } else {
        "java_class_object_header"
    };
    Some(format!(
        "(|__java_class_token: {parameter}| {factory}(JavaClass::<()>::from_token({borrow})))"
    ))
}

pub(super) fn lower_for_slot(
    expr: &Expr,
    env: &ShapeEnv,
    slot: &Slot,
    ctx: LowerCtx,
    refinements: &ExprRefinements,
) -> Option<RustExpr> {
    // A conditional/switch must join already converted branches. Retagging
    // its inferred whole expression first mixes loans, markers and Option.
    if compositional(expr) {
        return None;
    }
    let destination = slot_target_shape(slot)?;
    if let Expr::Cast { ty, expr: source, .. } = expr {
        if let Some(recipe) = target(&destination.java_ty, env, ctx)
            && let Some((value, actual)) = lower_cast(ty, source, env, ctx, refinements)
        {
            let nullable = actual.optional_element_type().is_some();
            let retagged = retag_native_class_token(value, nullable, recipe.marker);
            let mut produced = recipe.owner;
            if nullable {
                produced.java_ty = crate::types::nullable_java_type(produced.java_ty);
            }
            let completed =
                RustExpr::shaped_as(RustExprShape::PlainValue, Some(produced.clone()), retagged);
            return Some(apply_expr_to_slot_via_plan(
                completed, produced, slot, ctx.facts,
            ));
        }
    }
    if let Some(recipe) = target(&destination.java_ty, env, ctx) {
        let actual = read_shape(expr, env, ctx, refinements);
        value(&actual, env, ctx)?;
        let lowered = apply_result_propagation_policy_from_ctx(
            lower_expr_with_refinements(expr, env, ctx, refinements),
            expr,
            env,
            ctx,
        );
        let nullable = actual.optional_element_type().is_some();
        let retagged = retag_native_class_token(lowered, nullable, recipe.marker);
        let mut produced = recipe.owner;
        if nullable {
            produced.java_ty = crate::types::nullable_java_type(produced.java_ty);
        }
        let completed =
            RustExpr::shaped_as(RustExprShape::PlainValue, Some(produced.clone()), retagged);
        return Some(apply_expr_to_slot_via_plan(
            completed, produced, slot, ctx.facts,
        ));
    }
    if !object_destination(destination, ctx) {
        return None;
    }
    let actual = read_shape(expr, env, ctx, refinements);
    value(&actual, env, ctx)?;
    if actual.optional_element_type().is_some() && destination.optional_element_type().is_none() {
        return None;
    }
    let lowered = lower_expr_with_refinements(expr, env, ctx, refinements);
    let lowered = apply_result_propagation_policy_from_ctx(lowered, expr, env, ctx);
    let completion = if crate::coercion::expr_is_result_propagated(&lowered) {
        Some(RustExprShape::ResultPropagated)
    } else if crate::coercion::rust_expr_is_result_panic_recovered(&lowered) {
        Some(RustExprShape::ResultPanicRecovered)
    } else {
        None
    };
    let name = env.fresh_local_name("__java_class_original");
    let factory = if destination.native_allocation.sync() {
        "java_sync_class_object_header"
    } else {
        "java_class_object_header"
    };
    let project = |loan| {
        let header = function_call_projection(RustExpr::path([factory]), vec![unit_token(loan)]);
        if legacy_object(destination, ctx) {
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
    let mut produced = destination.clone();
    produced.java_ty = JavaType::Named {
        name: "java.lang.Object".into(),
        args: vec![],
    };
    let tail = if actual.optional_element_type().is_some() {
        produced.java_ty = crate::types::nullable_java_type(produced.java_ty);
        receiver_method_call_projection_exact(
            receiver_method_call_projection_exact(RustExpr::Var(name.clone()), "as_ref", vec![]),
            "map",
            vec![single_untyped_closure_expr(
                "__java_class_loan",
                project(RustExpr::Var("__java_class_loan".into())),
            )],
        )
    } else {
        project(RustExpr::Var(name.clone()))
    };
    let result = RustExpr::Block {
        stmts: vec![RustStmt::Let {
            mutable: false,
            name,
            ty: None,
            value: Some(force_shared_borrow_projection(lowered)),
        }],
        tail: Some(Box::new(tail)),
    };
    let result = if let Some(completion) = completion {
        RustExpr::shaped(completion, result)
    } else {
        result
    };
    Some(apply_expr_to_slot_via_plan(
        RustExpr::shaped_as(RustExprShape::OwnedRecovery, Some(produced.clone()), result),
        produced,
        slot,
        ctx.facts,
    ))
}

pub(super) fn lower_cast(
    ty: &JavaType,
    source: &Expr,
    env: &ShapeEnv,
    ctx: LowerCtx,
    refinements: &ExprRefinements,
) -> Option<(RustExpr, RustSlotShape)> {
    let recipe = target(ty, env, ctx)?;
    let join = if compositional(source) {
        Some(aggregate_plan(source, env, ctx, refinements)?)
    } else {
        None
    };
    let actual = join
        .as_ref()
        .map(|plan| plan.owning_shape.clone())
        .unwrap_or_else(|| read_shape(source, env, ctx, refinements));
    let mut produced = recipe.owner.clone();
    let nullable = actual.optional_element_type().is_some();
    if nullable {
        produced.java_ty = crate::types::nullable_java_type(produced.java_ty);
    }
    if value(&actual, env, ctx).is_some() {
        let lowered = apply_result_propagation_policy_from_ctx(
            lower_read(source, &actual, env, ctx, refinements),
            source,
            env,
            ctx,
        );
        let retagged = retag_native_class_token(lowered, nullable, recipe.marker);
        return Some((
            RustExpr::shaped_as(
                RustExprShape::OwnedRecovery,
                Some(produced.clone()),
                RustExpr::shaped(RustExprShape::PlainValue, retagged),
            ),
            produced,
        ));
    }
    if !crate::erased_reference_storage::canonical_header_slot(&actual, ctx.facts)
        && !(native_object_erasure_uses_default_backend(&actual.java_ty, ctx)
            && legacy_object(&actual, ctx))
    {
        return None;
    }
    let lowered = apply_result_propagation_policy_from_ctx(
        lower_read(source, &actual, env, ctx, refinements),
        source,
        env,
        ctx,
    );
    let checked = |loan| {
        function_call_projection(
            RustExpr::raw_leaf(format!(
                "java_checked_class_token_cast::<{}, _>",
                emit::emit_type(&recipe.marker)
            )),
            vec![loan],
        )
    };
    let result = if nullable {
        let mapped = receiver_method_call_projection_exact(
            receiver_method_call_projection_exact(lowered, "as_ref", vec![]),
            "map",
            vec![single_untyped_closure_expr(
                "__java_class_source",
                checked(RustExpr::Var("__java_class_source".into())),
            )],
        );
        receiver_method_call_projection_exact(mapped, "transpose", vec![])
    } else {
        checked(force_shared_borrow_projection(lowered))
    };
    let result = apply_result_value_policy_from_ctx(result, ctx);
    Some((
        RustExpr::shaped_as(RustExprShape::OwnedRecovery, Some(produced.clone()), result),
        produced,
    ))
}

pub(super) fn erased_result_projection(
    ty: &JavaType,
    rust_type: &str,
    env: &ShapeEnv,
    ctx: LowerCtx,
) -> Option<String> {
    let recipe = target(ty, env, ctx)?;
    if emit::emit_type(&recipe.physical) != rust_type {
        return None;
    }
    Some(format!(
        "java_checked_class_token_cast::<{}, _>(&__java_erased)",
        emit::emit_type(&recipe.marker)
    ))
}

#[cfg(test)]
mod contracts {
    use super::*;

    #[test]
    fn outer_class_scope_requires_native_selection_without_convenience_aliases() {
        let mut env = crate::types::TypeEnv::default();
        assert!(scope_allows_native_owner("Class", &env));
        assert!(scope_allows_native_owner("java.lang.Class", &env));
        assert!(!scope_allows_native_owner("foreign.Class", &env));
        env.insert_type_param_declaration("Class", None);
        assert!(!scope_allows_native_owner("Class", &env));
        assert!(scope_allows_native_owner("java.lang.Class", &env));
        env.insert_type_param_declaration("java", None);
        assert!(!scope_allows_native_owner("java.lang.Class", &env));
        let parsed = crate::parser::parse_java_source("import foreign.Class; class Host {}");
        let symbols = crate::resolve::source_symbols_from_program(&parsed.program);
        let mut imported = crate::types::TypeEnv::default();
        imported.set_scoped_type_prefix_bindings(
            symbols
                .scoped_type_prefix_bindings("Host", &parsed.program.imports)
                .unwrap(),
        );
        assert!(
            imported.static_type_alias("Class").is_none(),
            "exercise the authoritative TYPE scope alone"
        );
        assert!(!scope_allows_native_owner("Class", &imported));
        assert!(scope_allows_native_owner("java.lang.Class", &imported));
    }

    #[test]
    fn emitted_class_parameter_and_inline_capture_retain_actual_owner_schema() {
        let result = crate::translate_source(
            r#"
import java.util.function.Supplier;
class ClassHeaderLoanProbe {
    static Object retain(Class<?> value) { return value; }
    static Supplier<Object> copy(Class<?> value) { return () -> value; }
    static void call() { retain(null); retain(String.class); copy(null); copy(String.class); }
}
"#,
        );
        assert!(!result.diagnostics.has_errors(), "{:?}", result.diagnostics);
        let start = result
            .rust
            .find("impl ClassHeaderLoanProbe {")
            .expect("actual source owner implementation");
        let owner = &result.rust[start..];
        let retain = owner.find("pub fn retain(").expect("actual source method");
        let signature = owner[retain..].split('{').next().unwrap();
        // The measured signature is owned Option<Class>, not an invented
        // borrowed parameter ABI. Header snapshots still borrow before copying.
        assert!(signature.contains("Option<JavaClass<()>>"), "{signature}");
        let copy = owner
            .find("pub fn copy(")
            .expect("actual escaping source method");
        let copy_body = &owner[copy..owner[copy..]
            .find("pub fn call(")
            .map(|offset| copy + offset)
            .unwrap_or(owner.len())];
        assert!(
            copy_body.contains("JavaClass::<()>::from_token"),
            "creation retains the native token: {copy_body}"
        );
        assert!(
            copy_body.contains("std::clone::Clone::clone"),
            "each invocation retains its own header: {copy_body}"
        );
    }
    #[test]
    fn guarded_class_read_retags_payload_but_does_not_strip_bare_field_storage() {
        let ctx = tests::lower_test_ctx_with_facts(crate::stdlib::rust_stdlib_signature_facts());
        let token = JavaType::Named {
            name: "java.lang.Class".into(),
            args: vec![JavaType::Wildcard(None)],
        };
        let nullable = RustSlotShape::for_storage(crate::types::nullable_java_type(token.clone()));
        let mut env = ShapeEnv::new();
        env.insert_field_shape("value", nullable.clone());
        let expr = Expr::Var("value".into(), Default::default());
        let guard = ExprRefinements::default().with_non_null_local("value");
        assert!(
            read_shape(&expr, &env, ctx, &guard)
                .optional_element_type()
                .is_some(),
            "a bare field retains its Option shell"
        );
        env.insert_local_shape("value", nullable.clone());
        let refined = read_shape(&expr, &env, ctx, &guard);
        assert!(refined.optional_element_type().is_none());
        assert_eq!(
            refined.ownership,
            OwnershipShape::SharedBorrow,
            "nonnull proof does not transfer original ownership"
        );
        let result = lower_for_slot(
            &expr,
            &env,
            &Slot::Assignment(nullable.clone()),
            ctx,
            &guard,
        )
        .unwrap();
        let text = emit::emit_expr(&result);
        assert!(text.contains("JavaClass::<()>::from_token"), "{text}");
        assert!(
            text.contains("as_ref().unwrap()"),
            "read the guarded local payload: {text}"
        );
        assert!(
            !text.contains("unwrap().as_ref().map"),
            "nonnull Class is not another Option: {text}"
        );
        let (object, produced) = materialize_object(&expr, &nullable, &env, ctx, &guard).unwrap();
        assert!(
            produced.optional_element_type().is_none(),
            "object protocol reads the same nonnull payload"
        );
        assert!(!emit::emit_expr(&object).contains("unwrap().as_ref().map"));
    }
    #[test]
    fn nullable_class_ternary_and_guarded_object_cast_keep_completed_shapes() {
        let result = crate::translate_source(
            r#"
class ClassRefinedReadProbe {
 static Class<?> choose(Class<?> value){return value!=null?value:String.class;}
 static Class<?> cast(Object value){return value!=null?(Class<?>)value:null;}
 static void call(){choose(null);choose(String.class);cast(null);cast(String.class);}
}
"#,
        );
        assert!(!result.diagnostics.has_errors(), "{:?}", result.diagnostics);
        let start = result.rust.find("impl ClassRefinedReadProbe {").unwrap();
        let owner = &result.rust[start..];
        let choose = owner.find("pub fn choose(").unwrap();
        let cast = owner[choose..]
            .find("pub fn cast(")
            .map(|offset| choose + offset)
            .unwrap();
        let choose = &owner[choose..cast];
        assert!(choose.contains("JavaClass::<()>::from_token"), "{choose}");
        assert!(!choose.contains("unwrap().as_ref().map"), "{choose}");
        let call = owner[cast..]
            .find("pub fn call(")
            .map(|offset| cast + offset)
            .unwrap();
        let cast = &owner[cast..call];
        assert!(cast.contains("java_checked_class_token_cast"), "{cast}");
        assert!(!cast.contains("unwrap().as_ref().map"), "{cast}");
    }
    #[test]
    fn class_aggregates_defer_to_branch_slots_including_nested_cast_and_object_protocol() {
        let result = crate::translate_source(
            r#"
class ClassAggregateProbe {
 static Class<?> choose(Class<?> value){return value!=null?value:String.class;}
 static Class<?> nested(Object value,boolean select){return (Class<?>)(select?value:String.class);}
 static Object erased(Class<?> value,boolean select){return select?value:String.class;}
 static Class<?> kind(Class<?> value,boolean select){return (select?value:String.class).getClass();}
 static Class<?> checked(boolean fail)throws Exception{if(fail)throw new Exception("expected");return String.class;}
 static Class<?> checkedNested(boolean select,boolean fail)throws Exception{return (Class<?>)(select?checked(fail):String.class);}
 static Class<?> checkedKind(boolean select,boolean fail)throws Exception{return (select?checked(fail):String.class).getClass();}
 static void call()throws Exception{choose(null);nested(String.class,true);erased(String.class,false);kind(String.class,true);checkedNested(true,false);checkedKind(false,true);}
}
"#,
        );
        assert!(!result.diagnostics.has_errors(), "{:?}", result.diagnostics);
        let ctx = tests::lower_test_ctx_with_facts(crate::stdlib::rust_stdlib_signature_facts());
        let env = ShapeEnv::new();
        let token = RustSlotShape::for_storage(JavaType::Named {
            name: "java.lang.Class".into(),
            args: vec![JavaType::Wildcard(None)],
        });
        let parsed = crate::parser::parse_expr("true ? String.class : Integer.class");
        assert!(compositional(&parsed));
        assert!(
            lower_for_slot(
                &parsed,
                &env,
                &Slot::Assignment(token),
                ctx,
                &ExprRefinements::default()
            )
            .is_none()
        );
        let start = result.rust.find("impl ClassAggregateProbe {").unwrap();
        let owner = &result.rust[start..];
        assert!(
            owner.contains("java_checked_class_token_cast"),
            "nested cast remains checked: {owner}"
        );
        assert!(
            owner.contains("java_class_object_header")
                || owner.contains("java_sync_class_object_header"),
            "aggregate Object branches retain actual token: {owner}"
        );
    }
}

fn is_instance_receiver<'e>(expr: &'e Expr, env: &ShapeEnv, ctx: LowerCtx) -> Option<&'e Expr> {
    use crate::facts::{FacadeSlot, FactProvenance, ReceiverAbi, ResultAbi};
    let Expr::Call { receiver:Some(receiver), name, args, resolved, type_args, .. }=expr else{return None;};
    if !matches!(name.as_str(),"isInstance"|"is_instance") || args.len()!=1 || !type_args.is_empty(){return None;}
    value(&read_shape(receiver,env,ctx,&ExprRefinements::default()),env,ctx)?;
    let object=JavaType::Named{name:"java.lang.Object".into(),args:vec![]};
    if !native_object_erasure_uses_default_backend(&object,ctx)
        || java_type_is_in_scope_type_parameter(&object,ctx)
        || !source_producer_object_calls::native_provider("java.lang.Class",name,&[object.clone()],ctx)
    {return None;}
    let abi=ctx.facts.facade_abi_for_external_call("java.lang.Class",name,1,&[object.clone()])?;
    if abi.provenance!=FactProvenance::BuiltinExternalModel || abi.rust_path!="JavaClass::is_instance"
        || abi.receiver!=ReceiverAbi::BorrowedSelf || abi.result!=ResultAbi::Plain
        || abi.args!=vec![FacadeSlot::Optional(Box::new(FacadeSlot::Owned))]
        || abi.return_slot!=FacadeSlot::Owned || abi.borrow_source.is_some() || abi.borrowed_return_recovery.is_some()
    {return None;}
    if let Some(call)=resolved {
        if !call.invocation_is_consistent() || call.kind!=crate::java_ir::CallKind::Instance
            || !matches!(call.declaring_type.as_str(),"Class"|"java.lang.Class")
            || crate::call_plan::java_type_owner_is_parsed_source(&call.declaring_type,env.type_env(),ctx.facts)
            || call.return_type!=JavaType::Primitive(PrimitiveType::Boolean)
            || call.arg_target_types.len()!=1
            || !native_object_erasure_uses_default_backend(&call.arg_target_types[0],ctx)
        {return None;}
        if let Some(invocation)=call.invocation.as_deref() {
            if !matches!(invocation.declaration.java_name.as_str(),"isInstance"|"is_instance")
                || !invocation.declaration.type_params.is_empty()
                || invocation.declaration.declared_params.len()!=1
                || invocation.declaration.declared_params[0].is_varargs
                || !native_object_erasure_uses_default_backend(&invocation.declaration.declared_params[0].ty,ctx)
            {return None;}
        }
    }
    Some(receiver)
}

pub(super) fn is_instance_shape(expr:&Expr,env:&ShapeEnv,ctx:LowerCtx)->Option<RustSlotShape>{
    is_instance_receiver(expr,env,ctx)?;
    Some(value_shape(JavaType::Primitive(PrimitiveType::Boolean)))
}

/// The argument is Java Object even when its source expression is a String,
/// primitive or generic producer. Finish boxing/original-header erasure before
/// invoking the metadata operation. Optional ownership alone is not erasure.
pub(super) fn lower_is_instance(
    expr:&Expr,env:&ShapeEnv,ctx:LowerCtx,refinements:&ExprRefinements,
)->Option<(RustExpr,RustSlotShape)>{
    let receiver=is_instance_receiver(expr,env,ctx)?;
    let Expr::Call{args,..}=expr else{unreachable!()};
    let source=read_shape(receiver,env,ctx,refinements);
    let mut receiver_target=source.clone();
    receiver_target.ownership=OwnershipShape::Owned;
    receiver_target.borrow_target=crate::slot_shape::BorrowTarget::Carrier;
    let receiver_value=if compositional(receiver) {
        let value=lower_expr_for_slot_with_refinements(receiver,env,argument_slot(receiver_target),ctx,refinements);
        apply_result_propagation_policy_from_ctx(value,receiver,env,ctx)
    } else { lower_for_slot(receiver,env,&argument_slot(receiver_target),ctx,refinements)? };
    let receiver_name=env.fresh_local_name("__java_class_instance_receiver");
    let argument_name=env.fresh_local_name("__java_class_instance_argument");
    let mut object=projected_storage_shape_for_java_type(ctx.representations,
        crate::types::nullable_java_type(JavaType::Named{name:"java.lang.Object".into(),args:vec![]}));
    object.ownership=OwnershipShape::Owned;object.borrow_target=crate::slot_shape::BorrowTarget::Carrier;
    object.dispatch=DispatchShape::Concrete;object.view=ViewShape::Native;
    // A declared Object producer can still use the established legacy Any
    // transport. Metadata accepts that transport directly; asking coercion to
    // turn it into a canonical owner would invent a missing birth receipt.
    // Concrete String/primitive arguments still finish their normal Object birth.
    let argument_actual=read_shape(&args[0],env,ctx,refinements);
    let legacy_argument=legacy_object(&argument_actual,ctx);
    if legacy_argument {
        object.erased_reference_storage=Default::default();
    } else { object.erased_reference_storage.require_canonical_at(&[]); }
    if !object_destination(&object,ctx){return None;}
    let argument=if matches!(&args[0],Expr::Literal(Literal::Null)) {
        // Java null has no header to retain. The explicit nullable Object
        // declaration below supplies its physical type without boxing None.
        RustExpr::Var("None".into())
    } else if legacy_argument {
        // Object metadata inspection must not consume a live Box/Option local.
        // Complete the actual producer once, then clone its existing retained
        // transport through the established runtime inventory. No canonical
        // birth is inferred from an arbitrary Any payload here.
        let value=lower_expr_with_refinements(&args[0],env,ctx,refinements);
        let value=apply_result_propagation_policy_from_ctx(value,&args[0],env,ctx);
        if let Some(element)=argument_actual.optional_element_type() {
            let borrowed=optional_element_borrow_lowered_expr_with_ctx(
                value,&argument_actual,element,OwnershipShape::SharedBorrow,ctx)?;
            receiver_method_call_projection_exact(borrowed.into_expr(),"map",vec![single_untyped_closure_expr(
                "__java_instance_argument_original",
                crate::coercion::clone_erased_object_ref_once(RustExpr::shaped(
                    RustExprShape::Borrowed,RustExpr::Var("__java_instance_argument_original".into()))),
            )])
        } else {
            let borrowed=match argument_actual.ownership {
                OwnershipShape::SharedBorrow|OwnershipShape::MutableBorrow=>value,
                _=>force_shared_borrow_projection(value),
            };
            option_some_projection(crate::coercion::clone_erased_object_ref_once(
                RustExpr::shaped(RustExprShape::Borrowed,borrowed)))
        }
    } else if crate::erased_reference_storage::canonical_header_slot(&argument_actual,ctx.facts) {
        // Existing canonical references cross an owned argument boundary with
        // the ordinary liveness-aware header copy. Fresh String/primitive
        // births keep their separate, established materialization path below.
        let value=lower_canonical_owned_argument_boundary(&args[0],&object,env,ctx)?;
        apply_result_propagation_policy_from_ctx(value,&args[0],env,ctx)
    } else {
        let value=lower_expr_for_slot_with_refinements(&args[0],env,argument_slot(object.clone()),ctx,refinements);
        apply_result_propagation_policy_from_ctx(value,&args[0],env,ctx)
    };
    let receiver=if source.optional_element_type().is_some(){
        unwrap_required_java_value(RustExpr::Var(receiver_name.clone()),ctx)
    }else{RustExpr::Var(receiver_name.clone())};
    let call=receiver_method_call_projection_exact(receiver,"is_instance",vec![RustExpr::Var(argument_name.clone())]);
    let actual=value_shape(JavaType::Primitive(PrimitiveType::Boolean));
    let value=RustExpr::Block{stmts:vec![
        ordered_assignment_let_stmt(&receiver_name,receiver_value),
        RustStmt::Let{mutable:false,name:argument_name,
            ty:Some(rust_type_for_slot_with_facts_and_representations(&object,ctx.facts,ctx.representations)),
            value:Some(argument)},
    ],tail:Some(Box::new(call))};
    Some((RustExpr::shaped_as(RustExprShape::ResultPropagated,Some(actual.clone()),value),actual))
}
