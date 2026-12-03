use super::*;

fn qualified() -> JavaType {
    JavaType::Named {
        name: "java.lang.String".into(),
        args: vec![],
    }
}

fn erased(optional: bool) -> RustSlotShape {
    let object = crate::parser::parse_hierarchy_type("java.lang.Object");
    let mut actual = RustSlotShape::for_storage(if optional {
        optional_java_type(object)
    } else {
        object
    });
    actual.dispatch = DispatchShape::ErasedObject;
    actual
}

#[test]
fn qualified_native_string_instanceof_uses_the_selected_owning_header_for_both_null_shells() {
    for managed in [false, true] {
        let mut facts = crate::stdlib::rust_stdlib_signature_facts();
        facts.java_string_identity_representation = managed;
        let target = RustSlotShape::for_storage(qualified());
        let physical = crate::emit::emit_type(&crate::slot_render::rust_type_for_slot_with_facts(
            &RustSlotShape::for_storage(JavaType::String),
            &facts,
        ));
        assert_eq!(physical, if managed { "JavaString" } else { "String" });
        for optional in [false, true] {
            let check = plan_instanceof_check_with_facts(&erased(optional), &target, &facts);
            match check {
                InstanceOfCheck::ErasedObjectType { target_type } if !optional => {
                    assert_eq!(target_type, physical)
                }
                InstanceOfCheck::OptionalErasedObjectType { target_type } if optional => {
                    assert_eq!(target_type, physical)
                }
                other => panic!(
                    "the exact owning String test must preserve its actual null shell: {other:?}"
                ),
            }
        }
    }
}

#[test]
fn qualified_native_string_instanceof_does_not_override_source_layout_or_backend_guards() {
    let mut facts = crate::stdlib::rust_stdlib_signature_facts();
    facts.java_string_identity_representation = true;
    let target = RustSlotShape::for_storage(qualified());
    let fallback = "JavaLangString".to_string();
    let mut incompatible = target.clone();
    incompatible.view = ViewShape::ReferenceArray;
    assert_eq!(
        erased_runtime_target_type(&incompatible, fallback.clone(), &facts),
        fallback
    );
    let mut contradictory = target.clone();
    contradictory.nominal_java_ty = Some(JavaType::Named {
        name: "source.String".into(),
        args: vec![],
    });
    assert_eq!(
        erased_runtime_target_type(&contradictory, fallback.clone(), &facts),
        fallback
    );

    let mut mapped = facts.clone();
    mapped
        .external_crate_type_mapping_facts
        .push(crate::facts::ExternalCrateTypeMappingFact {
            type_name: "java.lang.String".into(),
            rust_type_name: "MappedString".into(),
            reference_identity_method: None,
            provenance: crate::facts::FactProvenance::UserOverride,
        });
    assert!(crate::native_jdk_string::owner(&qualified(), &EffectiveFacts::new(&mapped)).is_none());
    assert_ne!(
        erased_runtime_target_type(&target, fallback.clone(), &mapped),
        "JavaString"
    );

    let mut source = facts;
    source
        .type_capability_overrides
        .push(crate::facts::TypeCapabilityOverride {
            type_name: "java.lang.String".into(),
            copy: None,
            clone: None,
            string_like: None,
            sequence_like: None,
            implements: vec![],
            extends: None,
            final_type: None,
            object_safe_trait: None,
            provenance: crate::facts::FactProvenance::ParsedSource,
        });
    assert!(crate::native_jdk_string::owner(&qualified(), &EffectiveFacts::new(&source)).is_none());
    assert_ne!(
        erased_runtime_target_type(&target, fallback, &source),
        "JavaString"
    );
}
