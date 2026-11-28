//! Actual SOURCE-header assignment-place contracts. These are compiler units,
//! not native execution or a substitute for the unchanged callback fixtures.
use super::*;

const SOURCE: &str = r#"
class CapturedOwner {
    static Node saved;
    static class Node { int value; }
    static void run(Node node) {
        saved = node;
        if (node != null) {
            node.value = 1;
            node.value += 10;
        }
    }
}
"#;

fn setup() -> (LowerCtx<'static>, ShapeEnv, Expr) {
    let base = tests::planned_source_header_test_ctx(SOURCE);
    let owner = &base.program.types[0];
    let method = base.current_method_decl.expect("current source run");
    let signature = base.signatures.required_method_signature(owner, method);
    let mut env = shape_env_for_method(owner, method, signature, base.signatures);
    seed_primary_type_fields(&mut env, base.program, base.signatures);
    assert!(
        env.local_shape("node")
            .unwrap()
            .optional_element_type()
            .is_some(),
        "actual nullable Java parameter, not a guessed nullable shape"
    );
    let stored = env.local_shape("node").unwrap();
    let required = stored.optional_element_type().unwrap();
    let JavaType::Named { name, .. } = &required else { panic!("actual SOURCE reference"); };
    let placement = source_shared_storage_placement(name, base);
    assert!(placement.shared() && placement.interior_mutable(),
        "the actual source sharing and plain field-write witnesses select a mutable header: {placement:?}");
    let ctx = LowerCtx {
        current_method: Some(&method.name),
        current_local_shapes: signature.locals(),
        result_propagation_mode: ResultPropagationMode::Propagate,
        ..base
    };
    let target = Expr::FieldAccess(
        Box::new(Expr::Var("node".into(), Default::default())),
        "value".into(),
        Default::default(),
    );
    (ctx, env, target)
}
fn refined() -> ExprRefinements {
    let mut result = ExprRefinements::default();
    result.non_null_locals.insert("node".into());
    result
}
fn captured_text(place: &CapturedAssignmentPlace) -> String {
    emit::emit_statements(&place.prelude, 0)
}
fn assert_nullable_header_capture(place: &CapturedAssignmentPlace, text: &str) {
    let Expr::FieldAccess(receiver, _, _) = &place.target else {
        panic!("captured field");
    };
    let Expr::Var(name, _) = receiver.as_ref() else {
        panic!("captured owner");
    };
    assert!(
        place
            .env
            .local_shape(name)
            .unwrap()
            .optional_element_type()
            .is_some(),
        "captured synthetic owner keeps the actual nullable carrier"
    );
    assert!(
        text.contains(".as_ref().map("),
        "nullable header map: {text}"
    );
    assert!(
        !text.contains(".unwrap()"),
        "no refinement unwrap before map: {text}"
    );
    assert!(
        !text.contains("borrow().clone()") && !text.contains("lock().clone()"),
        "copy the owner, never the payload: {text}"
    );
}

#[test]
fn refined_nullable_source_owner_keeps_carrier_before_plain_and_compound_assignment() {
    let (ctx, env, target) = setup();
    let proof = refined();
    let place = capture_source_field_assignment_place(&target, &env, ctx, &proof)
        .expect("actual selected source header and mutable field");
    assert_nullable_header_capture(&place, &captured_text(&place));
    let rhs = Expr::Literal(Literal::Int(10));
    for mode in [
        AssignmentEvaluationMode::Plain,
        AssignmentEvaluationMode::Compound(crate::java_ir::CompoundAssignmentOp::Add),
    ] {
        let (value, _) =
            lower_captured_assignment_value(&target, &rhs, mode, false, &env, ctx, &proof)
                .expect("actual assignment entry");
        let text = emit::emit_expr(&value);
        assert!(!text.contains("compile_error!"), "{text}");
        assert!(
            !text.contains("node.as_ref().unwrap()"),
            "staged nullable owner must not first become a nonnull payload: {text}"
        );
        assert!(text.contains(".as_ref().map("), "{text}");
        assert_eq!(
            text.matches("let __java_assignment_source_owner").count(),
            1,
            "one receiver staging evaluation: {text}"
        );
    }
}

#[test]
fn unrefined_nullable_owner_uses_the_same_header_carrier_recipe() {
    let (ctx, env, target) = setup();
    let plain =
        capture_source_field_assignment_place(&target, &env, ctx, &ExprRefinements::default())
            .expect("unrefined nullable owner");
    let proven = capture_source_field_assignment_place(&target, &env, ctx, &refined())
        .expect("nonnull flow proof does not change storage");
    let text = captured_text(&plain);
    assert_nullable_header_capture(&plain, &text);
    assert_eq!(
        text,
        captured_text(&proven),
        "flow proof must not change the physical pure header-copy prelude"
    );
}

#[test]
fn nonnullable_source_header_copies_without_an_optional_adapter() {
    let (ctx, mut env, target) = setup();
    let mut required = env.local_shape("node").unwrap().clone();
    required.java_ty = required.optional_element_type().unwrap();
    required.nominal_java_ty = required.nominal_java_ty.take().map(|ty| match ty {
        JavaType::Nullable(inner) => *inner,
        ty => ty,
    });
    env.insert_local_shape("node", required);
    let place = capture_source_field_assignment_place(&target, &env, ctx, &refined())
        .expect("same authenticated current SOURCE header without a null shell");
    let text = captured_text(&place);
    assert!(text.contains("Clone"), "retain original allocation: {text}");
    assert!(
        !text.contains(".map(") && !text.contains(".unwrap()"),
        "{text}"
    );
    let Expr::FieldAccess(receiver, _, _) = &place.target else {
        panic!("field");
    };
    let Expr::Var(name, _) = receiver.as_ref() else {
        panic!("owner");
    };
    assert!(place
        .env
        .local_shape(name)
        .unwrap()
        .optional_element_type()
        .is_none());
}

#[test]
fn admitted_nullable_borrowed_source_header_keeps_its_original_carrier() {
    let (ctx, mut env, target) = setup();
    let mut borrowed = env.local_shape("node").unwrap().clone();
    borrowed.ownership = OwnershipShape::SharedBorrow;
    borrowed.borrow_target = crate::slot_shape::BorrowTarget::Payload;
    env.insert_local_shape("node", borrowed.clone());
    for proof in [ExprRefinements::default(), refined()] {
        assert!(capture_source_field_assignment_place(&target, &env, ctx, &proof).is_none(),
            "a payload loan cannot retain the owning Java reference header");
    }
    // Exercise a selected carrier-loan schema, rather than claiming that the
    // Java method naturally has a borrowed parameter. Keep its real SOURCE
    // placement and independently verify the exact header ABI before capture.
    borrowed.borrow_target = crate::slot_shape::BorrowTarget::Carrier;
    let mut required = borrowed.clone();
    required.ownership = OwnershipShape::Owned;
    required.java_ty = required.optional_element_type().unwrap();
    let header = rust_type_for_slot_with_facts_and_representations(
        &required, ctx.facts, ctx.representations);
    let rendered = rust_type_for_slot_with_facts_and_representations(
        &borrowed, ctx.facts, ctx.representations);
    assert_eq!(rendered, RustType::Option(Box::new(RustType::Ref {
        mutable: false, lifetime: None, inner: Box::new(header),
    })));
    env.insert_local_shape("node", borrowed);
    let plain =
        capture_source_field_assignment_place(&target, &env, ctx, &ExprRefinements::default())
            .expect("existing matching_header_loan admission");
    let proven = capture_source_field_assignment_place(&target, &env, ctx, &refined())
        .expect("refinement must not change an admitted borrowed carrier");
    assert_nullable_header_capture(&proven, &captured_text(&proven));
    assert_eq!(captured_text(&plain), captured_text(&proven));
}
