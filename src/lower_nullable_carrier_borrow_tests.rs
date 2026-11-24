//! Carrier borrowing plans from the stored Option, even when ordinary Java
//! expression lowering can expose its proven-present payload.
use super::*;

fn context() -> LowerCtx<'static> {
    let mut facts = crate::stdlib::rust_stdlib_signature_facts();
    facts.java_string_identity_representation = true;
    tests::lower_test_ctx_with_facts(facts)
}
fn string_shape(nullable: bool, ownership: OwnershipShape) -> RustSlotShape {
    let mut shape = RustSlotShape::for_storage(JavaType::String);
    if nullable { shape.java_ty = crate::types::optional_java_type(shape.java_ty); }
    shape.ownership = ownership;
    shape.borrow_target = crate::slot_shape::BorrowTarget::Carrier;
    shape
}

#[test]
fn refined_nullable_string_borrows_the_original_option_once() {
    let ctx = context();
    for ownership in [OwnershipShape::Owned, OwnershipShape::SharedBorrow, OwnershipShape::MutableBorrow] {
        let mut env = ShapeEnv::new();
        env.insert_local_shape("header", string_shape(true, ownership));
        let expr = Expr::Var("header".into(), Default::default());
        let target = string_shape(true, OwnershipShape::SharedBorrow);
        let slot = Slot::Argument(target.clone());
        let mut refinements = ExprRefinements::default();
        refinements.non_null_locals.insert("header".into());
        let plain = lower_generic_carrier_borrow(&expr, &env, &slot, ctx, &ExprRefinements::default()).unwrap();
        let refined = lower_generic_carrier_borrow(&expr, &env, &slot, ctx, &refinements).unwrap();
        assert_eq!(plain, refined, "the slot consumes the original stored carrier: {ownership:?}");
        assert_eq!(refined.recorded_slot_shape(), Some(&target));
        assert!(refined.is_plain_value());
        let text = emit::emit_expr(&refined);
        assert!(!text.contains("unwrap()"), "{text}");
        assert!(!text.contains(".expect("), "{text}");
        assert_eq!(text.matches("header").count(), 1, "{text}");
    }
}

#[test]
fn refined_required_header_loan_keeps_null_policy_at_one_carrier_projection() {
    let base = context();
    let mut env = ShapeEnv::new(); env.insert_local_shape("header", string_shape(true, OwnershipShape::Owned));
    let expr = Expr::Var("header".into(), Default::default());
    let target = string_shape(false, OwnershipShape::SharedBorrow);
    let mut refinements = ExprRefinements::default(); refinements.non_null_locals.insert("header".into());
    for mode in [ResultPropagationMode::Propagate, ResultPropagationMode::UncaughtPanic] {
        let ctx = LowerCtx { result_propagation_mode: mode, ..base };
        let output = lower_generic_carrier_borrow(&expr, &env, &Slot::Argument(target.clone()), ctx, &refinements).unwrap();
        assert_eq!(output.recorded_slot_shape(), Some(&target));
        let text = emit::emit_expr(&output);
        assert_eq!(text.matches("header.as_ref()").count(), 1, "{text}");
        assert!(!text.contains("unwrap().as_ref()"), "{text}");
        if matches!(mode, ResultPropagationMode::Propagate) { assert!(text.contains("ok_or_else"), "{text}"); }
        else { assert!(text.contains(".expect("), "{text}"); assert!(!output.has_unbound_try()); }
    }
}

#[test]
fn borrowed_carrier_permission_and_mutability_do_not_expand() {
    let ctx = context();
    let mut env = ShapeEnv::new(); env.insert_local_shape("header", string_shape(true, OwnershipShape::SharedBorrow));
    let expr = Expr::Var("header".into(), Default::default());
    let mut refinements = ExprRefinements::default(); refinements.non_null_locals.insert("header".into());
    let mutable = string_shape(true, OwnershipShape::MutableBorrow);
    assert!(lower_generic_carrier_borrow(&expr, &env, &Slot::Argument(mutable), ctx, &refinements).is_none(), "a shared loan never becomes mutable");
    let mut foreign = string_shape(true, OwnershipShape::SharedBorrow);
    foreign.java_ty = crate::types::optional_java_type(crate::parser::parse_type("ForeignHeader"));
    assert!(lower_generic_carrier_borrow(&expr, &env, &Slot::Argument(foreign), ctx, &refinements).is_none(), "the exact physical header still must match");
}

#[test]
fn actual_effects_owner_identity_keeps_the_optional_header_carrier() {
    let source = include_str!("../tests/corpus/callback/HeaderRecoveryEffectsAudit.java");
    let mut facts = FactSet::default(); facts.java_string_identity_representation = true;
    let output = crate::translate_source_with_facts(source, &facts);
    assert!(!output.diagnostics.has_errors(), "{:?}", output.diagnostics);
    let owner = output.rust.split("impl HeaderRecoveryEffectsAudit {").nth(1).expect("actual source owner");
    let run = owner.split("pub fn run").nth(1).expect("actual run").split("\n    pub fn ").next().unwrap();
    assert!(run.contains("__java_identity_text_header"), "actual owning identity producer: {run}");
    assert!(run.contains("java_reference_equals"), "{run}");
    assert!(!run.contains("header.as_ref().unwrap().as_ref()"), "{run}");
    assert!(!run.contains("compile_error!"), "{run}");
}
