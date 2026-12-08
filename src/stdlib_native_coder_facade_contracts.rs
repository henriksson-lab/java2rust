use super::*;

fn facts() -> FactSet {
    let mut facts = rust_stdlib_signature_facts();
    facts.java_string_identity_representation = true;
    facts
}

#[test]
fn selected_native_coder_values_cannot_acquire_shadow_facades_or_constants() {
    let facts = facts();
    let representations = RepresentationPlan::default();
    let mut support = ExternalApiFacadeSupport {
        native_definition_universe: Some((&facts, &representations)),
        ..Default::default()
    };
    for kind in crate::native_coder_value_provider::Kind::ALL {
        let owner = rust_name_for_java_named_type(kind.owner());
        support.add_java_type(&kind.java_type());
        assert!(!support.opaque_types.contains(&owner), "{owner}");
        // Both independently emitted FIELD inventories must decline the exact
        // current runtime constant; checked original FIELD lowering owns it.
        for field in kind.constants() {
            let row = facts.external_field_for(kind.owner(), field).unwrap();
            support.opaque_types.insert(owner.clone());
            support.add_external_field_surface_fact(&facts, &HashMap::new(), row, false);
            assert!(!support.impls.contains_key(&owner));
            assert!(
                external_static_constant_owner(
                    &Expr::Var(kind.owner().into(), Default::default()),
                    field,
                    &facts,
                    &BTreeMap::new(),
                )
                .is_none()
            );
            support.opaque_types.remove(&owner);
        }
    }
    let calls = BTreeMap::from([
        ("is_error".into(), BTreeSet::from([0])),
        ("to_string".into(), BTreeSet::from([0])),
    ]);
    support.add_used_external_api_facts(
        &facts,
        &facts.external_lookup_index(),
        &representations,
        &calls,
        &BTreeSet::new(),
        &BTreeSet::new(),
        &BTreeSet::new(),
        &BTreeMap::new(),
        &BTreeSet::new(),
    );
    for kind in crate::native_coder_value_provider::Kind::ALL {
        let owner = rust_name_for_java_named_type(kind.owner());
        assert!(!support.opaque_types.contains(&owner));
        assert!(!support.impls.contains_key(&owner));
    }
}

#[test]
fn coder_facade_suppression_requires_current_native_owner_and_field_recipe() {
    let mut facts = facts();
    let kind = crate::native_coder_value_provider::Kind::Result;
    assert!(!native_coder_constant_is_runtime_owned(
        "foreign.CoderResult",
        "UNDERFLOW",
        &facts
    ));
    assert!(!native_coder_constant_is_runtime_owned(
        kind.owner(),
        "FUTURE",
        &facts
    ));
    let mut source = facts.clone();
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
            provenance: FactProvenance::ParsedSource,
        });
    assert!(!native_coder_constant_is_runtime_owned(
        kind.owner(),
        "UNDERFLOW",
        &source
    ));
    let mut field = facts
        .external_field_for(kind.owner(), "UNDERFLOW")
        .unwrap()
        .clone();
    field.provenance = FactProvenance::UserOverride;
    facts.external_field_facts.push(field);
    assert!(!native_coder_constant_is_runtime_owned(
        kind.owner(),
        "UNDERFLOW",
        &facts
    ));
    assert!(
        external_static_constant_owner(
            &Expr::Var(kind.owner().into(), Default::default()),
            "UNDERFLOW",
            &facts,
            &BTreeMap::new(),
        )
        .is_some()
    );
    facts
        .external_crate_type_mapping_facts
        .push(crate::facts::ExternalCrateTypeMappingFact {
            type_name: kind.owner().into(),
            rust_type_name: "ReplacementResult".into(),
            reference_identity_method: None,
            provenance: FactProvenance::UserOverride,
        });
    let representations = RepresentationPlan::default();
    let mut support = ExternalApiFacadeSupport {
        native_definition_universe: Some((&facts, &representations)),
        ..Default::default()
    };
    support.add_java_type(&kind.java_type());
    assert!(
        support
            .opaque_types
            .contains(&rust_name_for_java_named_type(kind.owner()))
    );
}

#[test]
fn selected_native_charset_coder_roots_own_their_surface_without_shadow_shells() {
    let facts = facts();
    let representations = RepresentationPlan::default();
    let mut support = ExternalApiFacadeSupport {
        native_definition_universe: Some((&facts, &representations)),
        ..Default::default()
    };
    for kind in crate::native_charset_coder_provider::Kind::ALL {
        assert!(crate::native_charset_coder_provider::selected(kind.owner(), &facts).is_some());
        for physical in [kind.physical(false), kind.physical(true)] {
            support.add_opaque_type(physical.into());
            assert!(!support.opaque_types.contains(physical), "{physical}");
        }
        support.add_java_type(&kind.java_type());
        assert!(!support.opaque_types.contains(&rust_name_for_java_named_type(kind.owner())));
    }
    let calls = BTreeMap::from([
        ("encode".into(), BTreeSet::from([1, 3])),
        ("decode".into(), BTreeSet::from([1, 3])),
        ("charset".into(), BTreeSet::from([0])),
        ("reset".into(), BTreeSet::from([0])),
    ]);
    support.add_used_external_api_facts(
        &facts, &facts.external_lookup_index(), &representations, &calls,
        &BTreeSet::new(), &BTreeSet::new(), &BTreeSet::new(), &BTreeMap::new(), &BTreeSet::new(),
    );
    for kind in crate::native_charset_coder_provider::Kind::ALL {
        let owner = rust_name_for_java_named_type(kind.owner());
        assert!(!support.opaque_types.contains(&owner), "{owner}");
        assert!(!support.impls.contains_key(&owner), "{owner}");
        let mut overridden = facts.clone();
        overridden.external_crate_type_mapping_facts.push(crate::facts::ExternalCrateTypeMappingFact {
            type_name: kind.owner().into(), rust_type_name: "ForeignCoderHeader".into(),
            reference_identity_method: None, provenance: FactProvenance::UserOverride,
        });
        let mut foreign_support = ExternalApiFacadeSupport {
            native_definition_universe: Some((&overridden, &representations)),
            ..Default::default()
        };
        foreign_support.add_java_type(&kind.java_type());
        assert!(foreign_support.opaque_types.contains(&owner), "replacement owner keeps its own facade: {owner}");
    }
}
