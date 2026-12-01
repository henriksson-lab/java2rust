use super::*;

fn stream(owner: &str, item: JavaType) -> RustSlotShape {
    RustSlotShape::for_storage(JavaType::Named {
        name: owner.into(),
        args: vec![item],
    })
}

fn borrowed(mut value: RustSlotShape) -> RustSlotShape {
    value.ownership = OwnershipShape::SharedBorrow;
    value.mutability = crate::slot_shape::MutabilityShape::Immutable;
    value
}

#[test]
fn native_stream_alias_reborrows_the_actual_value_without_a_facade_marker() {
    let facts = crate::stdlib::rust_stdlib_signature_facts();
    for (from, to) in [
        ("java.util.stream.Stream", "Stream"),
        ("Stream", "java.util.stream.Stream"),
    ] {
        let actual = stream(from, JavaType::String);
        let target = borrowed(stream(to, JavaType::String));
        assert!(concrete_nominal_rust_abi_is_identical(
            &actual, &target, &facts
        ));
        let shape = shape_coercion_plan_with_facts(&actual, &target, &facts);
        assert!(
            matches!(shape.dispatch(), DispatchCoercionPolicy::NoDispatchChange),
            "{shape:?}"
        );
        let value = crate::conversion_lowering::apply_slot_expr_conversion(
            crate::rust_ir::RustExpr::Var("staged_stream".into()),
            &plan_slot_conversion(actual, Slot::Argument(target), &facts),
        );
        let text = crate::emit::emit_expr(&value);
        assert!(text.contains("&staged_stream"), "{text}");
        assert!(
            !text.contains("_java_value") && !text.contains("&Stream"),
            "{text}"
        );
    }
}

#[test]
fn native_stream_alias_preserves_item_storage_and_independent_null_adapters() {
    let facts = crate::stdlib::rust_stdlib_signature_facts();
    let item = crate::types::nullable_java_type(JavaType::Array(Box::new(JavaType::Named {
        name: "java.lang.Object".into(),
        args: vec![],
    })));
    let mut actual = stream("java.util.stream.Stream", item);
    actual.require_native_allocation_at(
        &[0],
        crate::storage_strategy::StoragePlacement::new(true, true, false),
    );
    actual
        .erased_reference_storage
        .require_canonical_at(&[0, 0]);
    let mut target = borrowed(actual.clone());
    let JavaType::Named { name, .. } = &mut target.java_ty else {
        unreachable!()
    };
    *name = "Stream".into();
    assert!(concrete_nominal_rust_abi_is_identical(
        &actual, &target, &facts
    ));
    for axis in 0..5 {
        let mut changed = target.clone();
        match axis {
            0 => changed.nested_native_allocations.clear(),
            1 => changed.erased_reference_storage = Default::default(),
            2 => changed.view = ViewShape::ErasedObjectView,
            3 => {
                changed.native_allocation =
                    crate::storage_strategy::StoragePlacement::new(true, false, false)
            }
            _ => {
                let JavaType::Named { args, .. } = &mut changed.java_ty else {
                    unreachable!()
                };
                args[0] = crate::types::without_nullable(&args[0]).clone();
            }
        }
        assert!(
            !concrete_nominal_rust_abi_is_identical(&actual, &changed, &facts),
            "axis{axis}: {changed:?}"
        );
    }
    // Outer Java null is a different concern from dispatch identity. The
    // checked unwrap must survive the alias proof instead of borrowing Stream.
    let mut nullable = stream("java.util.stream.Stream", JavaType::String);
    nullable.java_ty = crate::types::nullable_java_type(nullable.java_ty);
    let required = borrowed(stream("Stream", JavaType::String));
    let plan = shape_coercion_plan_with_facts(&nullable, &required, &facts);
    assert!(
        matches!(plan.dispatch(), DispatchCoercionPolicy::NoDispatchChange),
        "{plan:?}"
    );
    let text = crate::emit::emit_expr(&crate::conversion_lowering::apply_slot_expr_conversion(
        crate::rust_ir::RustExpr::Var("maybe_stream".into()),
        &plan_slot_conversion(nullable, Slot::Argument(required), &facts),
    ));
    assert!(
        text.contains("Java null") && !text.contains("_java_value"),
        "{text}"
    );
    assert_eq!(text.matches("maybe_stream").count(), 1, "{text}");
}

#[test]
fn native_stream_alias_refuses_source_raw_binder_foreign_and_replaced_owners() {
    let facts = crate::stdlib::rust_stdlib_signature_facts();
    let actual = stream("java.util.stream.Stream", JavaType::String);
    let target = borrowed(stream("Stream", JavaType::String));
    let parsed = crate::parser::parse_java_source("class Stream<T> {}");
    let mut source = facts.clone();
    source.extend_from(crate::resolve::declaration_facts_from_program(
        &parsed.program,
    ));
    assert!(!concrete_nominal_rust_abi_is_identical(
        &actual, &target, &source
    ));
    for provenance in [
        crate::facts::FactProvenance::UserOverride,
        crate::facts::FactProvenance::ExternalLibraryPack,
    ] {
        let mut replaced = facts.clone();
        replaced.external_crate_type_mapping_facts.push(
            crate::facts::ExternalCrateTypeMappingFact {
                type_name: "java.util.stream.Stream".into(),
                rust_type_name: "JavaStream".into(),
                reference_identity_method: None,
                provenance,
            },
        );
        assert!(!concrete_nominal_rust_abi_is_identical(
            &actual, &target, &replaced
        ));
    }
    // A bare lexical type variable has no instantiated native Item and cannot
    // borrow this proof. TypeEnv scope admission stays with the call planner.
    let raw = RustSlotShape::for_storage(JavaType::Named {
        name: "Stream".into(),
        args: vec![],
    });
    let qualified_raw = RustSlotShape::for_storage(JavaType::Named {
        name: "java.util.stream.Stream".into(),
        args: vec![],
    });
    assert!(!concrete_nominal_rust_abi_is_identical(
        &raw,
        &borrowed(qualified_raw),
        &facts
    ));
    assert!(!concrete_nominal_rust_abi_is_identical(
        &actual,
        &borrowed(stream("foreign.Stream", JavaType::String)),
        &facts
    ));
    assert!(!concrete_nominal_rust_abi_is_identical(
        &actual,
        &borrowed(stream("Stream", JavaType::Primitive(PrimitiveType::Int))),
        &facts
    ));
}
