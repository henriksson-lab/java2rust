//! A copied optional header has become a completed owned value before the
//! argument liveness pass revisits the original nullable Java binding.
use super::*;

fn copied_string() -> (RustExpr, RustSlotShape, RustSlotShape, LowerCtx<'static>) {
    let mut facts = crate::stdlib::rust_stdlib_signature_facts();
    facts.java_string_identity_representation = true;
    let ctx = tests::lower_test_ctx_with_facts(facts);
    let mut actual = RustSlotShape::for_storage(crate::types::optional_java_type(JavaType::String));
    actual.ownership = OwnershipShape::Owned;
    let mut env = ShapeEnv::new();
    env.insert_local_shape("header", actual.clone());
    let (read, produced) = lower_native_string_owned_reference_read(
        &Expr::Var("header".into(), Default::default()), &env, ctx, &ExprRefinements::default(),
    ).expect("actual native String header-copy producer");
    let mut expected = actual;
    expected.borrow_target = crate::slot_shape::BorrowTarget::Carrier;
    assert_eq!(produced, expected, "only the actual copied header's borrow target changes");
    assert_eq!(read.recorded_slot_shape(), Some(&produced));
    assert_eq!(read.recorded_shape(), Some(RustExprShape::OwnedRecovery));
    let mut target = produced.clone();
    target.java_ty = target.optional_element_type().unwrap();
    (read, produced, target, ctx)
}

#[test]
fn copied_optional_string_retains_ownership_through_conversion_and_argument_reuse() {
    let (read, actual, target, ctx) = copied_string();
    let plan = crate::conversion_plan::shape_coercion_plan_with_facts(&actual, &target, ctx.facts);
    assert!(matches!(plan.optional(), crate::conversion_plan::OptionalShapeCoercionPolicy::Unwrap { .. }));
    let completed = crate::coercion::apply_shape_coercion_plan(read, &plan);
    assert_eq!(completed.recorded_slot_shape(), Some(&target));
    assert!(completed.is_plain_value(), "conversion still produces a plain Java value");
    assert!(crate::coercion::rust_expr_has_clone_recovery(&completed), "ownership is independent of the PlainValue ABI marker");
    let before = emit::emit_expr(&completed);
    let after = apply_clone_recovery_decision(completed.clone(), CloneRecoveryDecision::CloneOptionalBeforeConsumingUnwrap {
        name: "header".into(), erased_object: false,
    });
    assert_eq!(after, completed, "a completed header is not an Option to recover twice");
    assert_eq!(emit::emit_expr(&after), before);
    assert_eq!(before.matches("Clone>::clone(&header)").count(), 1, "{before}");
    assert_eq!(before.matches(".expect(").count(), 1, "{before}");
    assert!(!before.contains(".as_ref().cloned()"), "{before}");
}

#[test]
fn copied_optional_header_recovery_survives_slot_retag_without_erasing_fences() {
    let (read, actual, target, ctx) = copied_string();
    let plan = crate::conversion_plan::shape_coercion_plan_with_facts(&actual, &target, ctx.facts);
    let completed = crate::coercion::apply_shape_coercion_plan(read, &plan);
    let retagged = RustExpr::shaped_as(RustExprShape::SlotAdapted, Some(target.clone()), completed);
    assert_eq!(retagged.recorded_slot_shape(), Some(&target));
    assert!(crate::coercion::rust_expr_has_clone_recovery(&retagged));
    fn marker(value: &RustExpr, wanted: RustExprShape) -> bool {
        match value {
            RustExpr::Shaped { shape, expr, .. } => *shape == wanted || marker(expr, wanted),
            RustExpr::MethodCall { receiver, .. } => marker(receiver, wanted),
            _ => false,
        }
    }
    assert!(marker(&retagged, RustExprShape::ConversionValueShell));
    assert!(marker(&retagged, RustExprShape::ConversionNullCheck));
    assert!(marker(&retagged, RustExprShape::CompletedConversionOperand));
    let after = apply_clone_recovery_decision(retagged.clone(), CloneRecoveryDecision::CloneOptionalBeforeConsumingUnwrap {
        name: "header".into(), erased_object: false,
    });
    assert_eq!(after, retagged);
}

#[test]
fn nullable_owned_header_without_completed_unwrap_still_needs_recovery() {
    let (read, actual, _, _) = copied_string();
    assert!(read.recorded_slot_shape().unwrap().optional_element_type().is_some());
    let after = apply_clone_recovery_decision(read.clone(), CloneRecoveryDecision::CloneOptionalBeforeConsumingUnwrap {
        name: "header".into(), erased_object: false,
    });
    assert_ne!(after, read, "an optional carrier must not be passed as its nonnullable element");
    assert_eq!(actual.optional_element_type(), Some(JavaType::String));
}

#[test]
fn exact_csv_header_source_preserves_the_completed_map_key() {
    let source = include_str!("../tests/corpus/callback/HeaderProjectionProbe.java");
    let mut facts = FactSet::default();
    facts.java_string_identity_representation = true;
    let translated = crate::translate_source_with_facts(source, &facts);
    assert!(!translated.diagnostics.has_errors(), "{:?}", translated.diagnostics);
    let owner = translated.rust.split("impl HeaderProjectionProbe {").nth(1)
        .expect("actual source owner, not a runtime helper");
    let method = owner.split("pub fn collect").nth(1).expect("actual source method")
        .split("\n    }").next().unwrap();
    assert!(method.contains("insert("), "actual Map.put path: {method}");
    assert!(method.contains("__java_owned_string_read"), "actual header-copy producer: {method}");
    assert!(!method.contains(".expect(\"Java null receiver\").as_ref().cloned()"), "{method}");
    assert!(!method.contains("compile_error!"), "{method}");
}

#[test]
fn completed_owned_header_keeps_the_new_null_check_catchable_in_propagate_mode() {
    let (read, actual, target, ctx) = copied_string();
    let plan = crate::conversion_plan::shape_coercion_plan_with_facts(&actual, &target, ctx.facts);
    let completed = crate::coercion::apply_shape_coercion_plan(read, &plan);
    let catchable = make_java_null_expect_catchable_in_propagating_ctx(completed, LowerCtx {
        result_propagation_mode: ResultPropagationMode::Propagate,
        ..ctx
    });
    assert_eq!(catchable.recorded_slot_shape(), Some(&target));
    let text = emit::emit_expr(&catchable);
    assert!(text.contains("ok_or_else"), "new null failure must propagate as JavaException: {text}");
    assert!(!text.contains(".expect(\"Java null receiver\")"), "{text}");
    assert_eq!(text.matches("Clone>::clone(&header)").count(), 1, "{text}");
}
