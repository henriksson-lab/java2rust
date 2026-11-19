use super::*;
fn class(arg: JavaType) -> JavaType {
    JavaType::Named {
        name: "java.lang.Class".into(),
        args: vec![arg],
    }
}
#[test]
fn current_intrinsic_header_satisfies_object_domains_without_outer_payload_allocation() {
    let mut facts = crate::stdlib::rust_stdlib_signature_facts();
    let mut nonclone = facts.type_capability_overrides[0].clone();
    nonclone.type_name = "NonCloneMarker".into();
    nonclone.clone = Some(false);
    nonclone.provenance = FactProvenance::ParsedSource;
    facts.type_capability_overrides.push(nonclone);
    let reps = RepresentationPlan::default();
    let ty = class(JavaType::Named {
        name: "NonCloneMarker".into(),
        args: vec![],
    });
    for sync in [false, true] {
        for interior in [false, true] {
            let mut shape = RustSlotShape::for_storage(ty.clone());
            shape.native_allocation =
                crate::storage_strategy::StoragePlacement::new(true, interior, sync);
            let header = physical(&shape, &facts, &reps).expect("exact immutable intrinsic header");
            assert!(
                matches!(header.physical_type,RustType::Generic{ref base,..}if base=="JavaClass")
            );
            assert!(!crate::slot_render::native_allocation_has_outer_carrier(
                &shape.java_ty,
                &EffectiveFacts::new(&facts)
            ));
            assert!(at_path(&shape, &[], &facts, &reps).is_some());
        }
    }
}
#[test]
fn source_foreign_binder_and_same_rust_backend_cannot_borrow_class_header() {
    let facts = crate::stdlib::rust_stdlib_signature_facts();
    let reps = RepresentationPlan::default();
    let mut source = facts.clone();
    let mut cap = source.type_capability_overrides[0].clone();
    cap.type_name = "Class".into();
    cap.provenance = FactProvenance::ParsedSource;
    source.type_capability_overrides.push(cap);
    let short = JavaType::Named {
        name: "Class".into(),
        args: vec![],
    };
    assert!(owner(&short, &EffectiveFacts::new(&source)).is_none());
    assert!(
        owner(&class(JavaType::String), &EffectiveFacts::new(&source)).is_some(),
        "qualified native survives lexical SOURCE Class"
    );
    let foreign = JavaType::Named {
        name: "foreign.Class".into(),
        args: vec![],
    };
    assert!(owner(&foreign, &EffectiveFacts::new(&facts)).is_none());
    let mut env = TypeEnv::default();
    env.insert_type_param_declaration("Class", None);
    assert!(selected_in_env(&short, &env, &facts).is_none());
    let mut changed = facts.clone();
    changed
        .external_crate_type_mapping_facts
        .push(crate::facts::ExternalCrateTypeMappingFact {
            type_name: "java.lang.Class".into(),
            rust_type_name: "JavaClass".into(),
            reference_identity_method: None,
            provenance: FactProvenance::UserOverride,
        });
    assert!(
        physical(
            &RustSlotShape::for_storage(class(JavaType::String)),
            &changed,
            &reps
        )
        .is_none()
    );
    let mut wrong = RustSlotShape::for_storage(class(JavaType::String));
    wrong.nominal_java_ty = Some(foreign);
    assert!(physical(&wrong, &facts, &reps).is_none());
}
#[test]
fn allocation_paths_reach_stored_class_but_never_its_phantom_array_marker() {
    let facts = crate::stdlib::rust_stdlib_signature_facts();
    let reps = RepresentationPlan::default();
    let marker = JavaType::Array(Box::new(JavaType::Primitive(
        crate::java_ir::PrimitiveType::Int,
    )));
    let token = RustSlotShape::for_storage(class(marker));
    assert!(at_path(&token, &[], &facts, &reps).is_some());
    assert!(at_path(&token, &[0], &facts, &reps).is_none());
    assert!(crosses_phantom_marker(&token.java_ty, &[0], &facts));
    let list = RustSlotShape::for_storage(JavaType::Named {
        name: "java.util.List".into(),
        args: vec![token.java_ty.clone()],
    });
    assert!(at_path(&list, &[0], &facts, &reps).is_some());
    assert!(at_path(&list, &[0, 0], &facts, &reps).is_none());
    assert!(crosses_phantom_marker(&list.java_ty, &[0, 0], &facts));
}

#[test]
fn stored_token_parent_requires_selected_native_container_not_same_leaf() {
    let facts = crate::stdlib::rust_stdlib_signature_facts();
    let reps = RepresentationPlan::default();
    let token = class(JavaType::Wildcard(None));
    let list = |owner: &str| {
        RustSlotShape::for_storage(JavaType::Named {
            name: owner.into(),
            args: vec![token.clone()],
        })
    };
    assert!(at_path(&list("java.util.List"), &[0], &facts, &reps).is_some());
    assert!(at_path(&list("List"), &[0], &facts, &reps).is_some());
    assert!(at_path(&list("foreign.List"), &[0], &facts, &reps).is_none());
    let map = |owner: &str| {
        RustSlotShape::for_storage(JavaType::Named {
            name: owner.into(),
            args: vec![JavaType::String, token.clone()],
        })
    };
    assert!(at_path(&map("java.util.Map"), &[1], &facts, &reps).is_some());
    assert!(at_path(&map("foreign.Map"), &[1], &facts, &reps).is_none());
    let array = RustSlotShape::for_storage(JavaType::Array(Box::new(token.clone())));
    assert!(at_path(&array, &[0], &facts, &reps).is_some());
    let mut replaced = facts.clone();
    replaced
        .external_crate_type_mapping_facts
        .push(crate::facts::ExternalCrateTypeMappingFact {
            type_name: "java.util.List".into(),
            rust_type_name: "Vec".into(),
            reference_identity_method: None,
            provenance: FactProvenance::UserOverride,
        });
    assert!(at_path(&list("java.util.List"), &[0], &replaced, &reps).is_none());
}
