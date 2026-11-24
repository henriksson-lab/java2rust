use super::*;
fn named(name: &str) -> JavaType {
    JavaType::Named {
        name: name.into(),
        args: vec![],
    }
}
fn slot(ty: JavaType) -> RustSlotShape {
    let mut shape = RustSlotShape::conservative(ty);
    shape.dispatch = DispatchShape::JvmReference;
    shape.ownership = OwnershipShape::Owned;
    shape.borrow_target = crate::slot_shape::BorrowTarget::Carrier;
    shape.view = ViewShape::Native;
    shape.native_allocation = Default::default();
    shape.nested_native_allocations.clear();
    shape.nested_collection_views.clear();
    shape.erased_reference_storage = Default::default();
    shape
}
fn assert_header_identity(actual: RustSlotShape, target: RustSlotShape, facts: &FactSet) {
    let plan = shape_coercion_plan_with_facts(&actual, &target, facts);
    assert!(
        plan.unsupported_diagnostics().is_empty(),
        "{:?}",
        plan.unsupported_diagnostics()
    );
    assert_eq!(plan.dispatch(), &DispatchCoercionPolicy::NoDispatchChange);
    assert_eq!(plan.optional(), &OptionalShapeCoercionPolicy::NoChange);
    assert_eq!(plan.view(), &ViewCoercionPolicy::NoViewChange);
    assert_eq!(
        plan.ownership(),
        &OwnershipCoercionPolicy::NoOwnershipChange
    );
    let input = crate::rust_ir::RustExpr::shaped_as(
        crate::rust_ir::RustExprShape::ResultPropagated,
        Some(actual.clone()),
        crate::rust_ir::RustExpr::Var("original_header".into()),
    );
    let output =
        crate::coercion::apply_slot_conversion_plan(input, &SlotConversionPlan::Shape(plan));
    assert_eq!(crate::emit::emit_expr(&output), "original_header");
    assert!(crate::coercion::expr_is_result_propagated(&output));
}
#[test]
fn genuine_string_alias_and_nullable_storage_keep_one_jvm_header() {
    let facts = FactSet::default();
    assert_header_identity(
        slot(JavaType::String),
        slot(named("java.lang.String")),
        &facts,
    );
    assert_header_identity(
        slot(named("java.lang.String")),
        slot(JavaType::Nullable(Box::new(JavaType::String))),
        &facts,
    );
    assert_header_identity(
        slot(JavaType::String),
        slot(named("java.lang.Object")),
        &facts,
    );
}
#[test]
fn recorded_source_ancestry_and_object_upcasts_need_no_native_payload_adapter() {
    let parsed = crate::parser::parse_java_source(
        "class Parent {} class Child extends Parent {} class Other {}",
    );
    let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
    let semantic = crate::semantic_analysis::analyze_program(
        &resolved.program,
        &resolved.facts,
        &FactSet::default(),
    );
    assert_header_identity(slot(named("Child")), slot(named("Parent")), &semantic.facts);
    assert_header_identity(
        slot(named("Child")),
        slot(named("java.lang.Object")),
        &semantic.facts,
    );
    for (actual, target) in [
        ("Parent", "Child"),
        ("Other", "Child"),
        ("Unknown", "java.lang.Object"),
    ] {
        assert!(
            !shape_coercion_plan_with_facts(
                &slot(named(actual)),
                &slot(named(target)),
                &semantic.facts
            )
            .unsupported_diagnostics()
            .is_empty(),
            "{actual}->{target}"
        );
    }
}
#[test]
fn generic_ancestry_requires_the_instantiated_receipt() {
    let generic = |name: &str, arg: JavaType| JavaType::Named {
        name: name.into(),
        args: vec![arg],
    };
    let source = generic("Child", JavaType::String);
    let target = generic("Parent", JavaType::String);
    let mut facts = FactSet::default();
    assert!(
        !shape_coercion_plan_with_facts(&slot(source.clone()), &slot(target.clone()), &facts)
            .unsupported_diagnostics()
            .is_empty()
    );
    facts
        .source_interface_upcast_facts
        .push(crate::facts::SourceInterfaceUpcastFact {
            source_type: source.clone(),
            target_type: target.clone(),
            type_params: vec![],
        });
    assert_header_identity(slot(source.clone()), slot(target), &facts);
    assert!(
        !shape_coercion_plan_with_facts(
            &slot(source),
            &slot(generic("Parent", named("java.lang.Object"))),
            &facts
        )
        .unsupported_diagnostics()
        .is_empty()
    );
}
#[test]
fn jvm_array_covariance_preserves_array_object_and_primitive_domains() {
    let facts = FactSet::default();
    let array = |ty| JavaType::Array(Box::new(ty));
    assert_header_identity(
        slot(array(JavaType::String)),
        slot(array(named("java.lang.Object"))),
        &facts,
    );
    assert_header_identity(
        slot(array(JavaType::Primitive(PrimitiveType::Char))),
        slot(named("java.lang.Object")),
        &facts,
    );
    assert!(
        !shape_coercion_plan_with_facts(
            &slot(array(JavaType::Primitive(PrimitiveType::Char))),
            &slot(array(JavaType::Primitive(PrimitiveType::Int))),
            &facts
        )
        .unsupported_diagnostics()
        .is_empty()
    );
}
#[test]
fn mixed_worlds_unknowns_dirty_views_and_primitive_reference_conversions_decline() {
    let facts = FactSet::default();
    let string = slot(JavaType::String);
    let mut borrowed = string.clone();
    borrowed.ownership = OwnershipShape::SharedBorrow;
    let mut native_view = string.clone();
    native_view.view = ViewShape::Slice;
    let mut nominal_source = string.clone();
    nominal_source.retain_nominal_java_type(&named("p.String"));
    for actual in [
        borrowed,
        native_view,
        nominal_source,
        slot(JavaType::Unknown("null".into())),
        slot(named("java.fake.UnknownException")),
        RustSlotShape::conservative(JavaType::Primitive(PrimitiveType::Int)),
        RustSlotShape::conservative(JavaType::String),
    ] {
        assert!(
            !shape_coercion_plan_with_facts(&actual, &string, &facts)
                .unsupported_diagnostics()
                .is_empty(),
            "{actual:?}"
        );
    }
    assert!(
        !shape_coercion_plan_with_facts(
            &string,
            &RustSlotShape::conservative(JavaType::Primitive(PrimitiveType::Int)),
            &facts
        )
        .unsupported_diagnostics()
        .is_empty()
    );
}

#[test]
fn native_primitive_conversion_uses_the_existing_default_policy() {
    let actual = RustSlotShape::conservative(JavaType::Primitive(PrimitiveType::Char));
    let target = RustSlotShape::conservative(JavaType::Primitive(PrimitiveType::Int));
    assert!(jvm_reference_shape_coercion_plan(&actual, &target, &FactSet::default()).is_none());
    let plan = shape_coercion_plan_with_facts(&actual, &target, &FactSet::default());
    assert!(plan.unsupported_diagnostics().is_empty());
    assert!(plan.primitive_widening().is_some());
}
