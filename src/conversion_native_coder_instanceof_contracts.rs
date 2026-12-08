use super::*;

fn facts() -> FactSet {
    let mut facts = crate::stdlib::rust_stdlib_signature_facts();
    facts.java_string_identity_representation = true;
    facts
}

#[test]
fn native_coder_type_tests_use_owning_headers_and_preserve_optional_evaluation() {
    let facts = facts();
    for kind in crate::native_coder_value_provider::Kind::ALL {
        let target = RustSlotShape::for_storage(kind.java_type());
        for optional in [false, true] {
            let object = crate::parser::parse_hierarchy_type("java.lang.Object");
            let mut erased = RustSlotShape::for_storage(if optional {
                optional_java_type(object)
            } else {
                object
            });
            erased.dispatch = DispatchShape::ErasedObject;
            let check = plan_instanceof_check_with_facts(&erased, &target, &facts);
            let header = match check {
                InstanceOfCheck::ErasedObjectType { target_type } if !optional => target_type,
                InstanceOfCheck::OptionalErasedObjectType { target_type } if optional => {
                    target_type
                }
                other => panic!("{kind:?}: {other:?}"),
            };
            assert_eq!(header, kind.physical());
        }
        let actual = RustSlotShape::for_storage(optional_java_type(kind.java_type()));
        let check = plan_instanceof_check_with_facts(&actual, &target, &facts);
        assert!(matches!(&check, InstanceOfCheck::OptionalPayload { check }
            if matches!(**check, InstanceOfCheck::AlwaysTrue)));
        let emitted = crate::emit::emit_expr(&crate::coercion::instanceof_check_projection(
            crate::rust_ir::RustExpr::Raw("checked_receiver()?".into()),
            &check,
        ));
        assert_eq!(
            emitted.matches("checked_receiver()").count(),
            1,
            "{emitted}"
        );
        assert!(
            emitted.contains("?.as_ref()") || emitted.contains("?).as_ref()"),
            "{emitted}"
        );
        assert!(
            emitted.contains("is_some_and") && emitted.contains("true"),
            "{emitted}"
        );
    }
}

#[test]
fn native_coder_type_tests_refuse_forged_views_namespaces_and_replaced_providers() {
    let facts = facts();
    let kind = crate::native_coder_value_provider::Kind::Result;
    let shape = RustSlotShape::for_storage(kind.java_type());
    let env = crate::types::TypeEnv::default();
    assert!(native_coder_instanceof_header(&shape, &env, &facts).is_some());
    let mut binder = env.clone();
    binder.insert_type_param_declaration("java", None);
    assert!(native_coder_instanceof_header(&shape, &binder, &facts).is_none());
    let short = RustSlotShape::for_storage(crate::parser::parse_hierarchy_type("CoderResult"));
    let mut foreign = env.clone();
    foreign.insert_static_type_alias("CoderResult", "foreign.CoderResult");
    assert!(native_coder_instanceof_header(&short, &foreign, &facts).is_none());
    let mut wrong = shape.clone();
    wrong.view = ViewShape::ReferenceArray;
    assert!(native_coder_instanceof_header(&wrong, &env, &facts).is_none());
    let mut wrong = shape.clone();
    wrong.nominal_java_ty = Some(crate::parser::parse_hierarchy_type("source.CoderResult"));
    assert!(native_coder_instanceof_header(&wrong, &env, &facts).is_none());
    let mut replacement = facts.clone();
    replacement.external_crate_type_mapping_facts.push(
        crate::facts::ExternalCrateTypeMappingFact {
            type_name: kind.owner().into(),
            rust_type_name: "ReplacementResult".into(),
            reference_identity_method: None,
            provenance: crate::facts::FactProvenance::UserOverride,
        },
    );
    assert!(native_coder_instanceof_header(&shape, &env, &replacement).is_none());
    assert_ne!(
        erased_runtime_target_type(&shape, "NominalFallback".into(), &replacement),
        kind.physical()
    );
    let mut source = facts;
    source
        .type_capability_overrides
        .push(crate::facts::TypeCapabilityOverride {
            type_name: kind.owner().into(),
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
    assert!(native_coder_instanceof_header(&shape, &env, &source).is_none());
}
