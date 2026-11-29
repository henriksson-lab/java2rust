use super::*;
use super::current_source_alias_discovery_completion_contracts::planned;

fn display_fact(owner: &str) -> ExternalApiEffectFact {
    ExternalApiEffectFact {
        method_name: "toString".into(), receiver_type: Some(owner.into()), arg_count: Some(0),
        parameter_patterns: None, role: ExternalApiRole::Getter,
        receiver_mutability: ReceiverMutabilityFact::ReadOnly,
        return_type: Some(JavaType::String), return_nullability: NullabilityState::DefinitelyNonNull,
        thrown: Vec::new(), provenance: FactProvenance::ExternalLibraryPack,
    }
}

#[test]
fn canonical_source_display_uses_owned_protocol_not_external_facade() {
    let (program, mut facts, _symbols, reps) = planned("package p; class FP64 { public String toString(){return \"owned\";} p.FP64 self(p.FP64 x){return x;} }");
    facts.external_api_effect_facts.push(display_fact("p.FP64"));
    assert!(program_owns_external_java_identity(&program, "p.FP64", &facts, Some(&reps)));
    assert!(external_erased_object_to_string_downcasts(&[&program], &facts, Some(&reps), false).is_empty());
    let source = source_erased_object_to_string_downcasts(&[&program], &facts, Some(&reps));
    assert!(source.contains("FP64"), "source dispatch must remain available: {source}");
    assert!(!program_owns_external_java_identity(&program, "p.FP64", &facts, None),
        "raw parser identity is not a prepared-source lease");
}

#[test]
fn source_display_identity_does_not_capture_foreign_leaf_or_binder() {
    let (_current, mut facts, _symbols, reps) = planned("package p; class FP64 {}");
    let parsed = crate::parser::parse_java_source("package p; class FP64 {} class Host<Foreign> { q.FP64 foreign(q.FP64 x){return x;} }");
    assert!(!parsed.diagnostics.has_errors());
    assert!(!program_owns_external_java_identity(&parsed.program, "q.FP64", &facts, Some(&reps)));
    assert!(!program_owns_external_java_identity(&parsed.program, "Foreign", &facts, Some(&reps)));
    facts.external_api_effect_facts.push(display_fact("q.FP64"));
    assert!(!external_erased_object_to_string_downcasts(&[&parsed.program], &facts, Some(&reps), false).is_empty());
}

#[test]
fn source_display_identity_requires_unique_real_declaration() {
    let (program, facts, _symbols, reps) = planned("package p; class FP64 {}");
    let mut duplicate = program.clone(); duplicate.types.push(duplicate.types[0].clone());
    assert!(!program_owns_external_java_identity(&duplicate, "p.FP64", &facts, Some(&reps)));
    let mut missing = program.clone();
    missing.types[0].source_names.as_mut().unwrap().original_declaration = None;
    assert!(!program_owns_external_java_identity(&missing, "p.FP64", &facts, Some(&reps)));
}

#[test]
fn source_display_identity_accepts_exact_nested_binary_owner() {
    let (program, facts, _symbols, reps) = planned("package p; class Outer { static class Inner {} }");
    assert!(program_owns_external_java_identity(&program, "p.Outer.Inner", &facts, Some(&reps)));
    assert!(program_owns_external_java_identity(&program, "p.Outer$Inner", &facts, Some(&reps)));
    assert!(!program_owns_external_java_identity(&program, "q.Outer$Inner", &facts, Some(&reps)));
}

#[test]
fn source_display_current_lease_rejects_changed_names_and_foreign_original_id() {
    let (program, mut facts, _symbols, reps) = planned("package p; class Real {} class FP64 { p.FP64 self(p.FP64 x){return x;} }");
    let index = program.types.iter().position(|ty|ty.source_names.as_ref().unwrap().canonical == "p.FP64").unwrap();
    let real = program.types.iter().find(|ty|ty.source_names.as_ref().unwrap().canonical == "p.Real").unwrap();
    for (canonical, binary) in [("q.FP64", "p.FP64"), ("p.FP64", "q.FP64"), ("q.FP64", "q.FP64")] {
        let mut changed = program.clone();
        let names = changed.types[index].source_names.as_mut().unwrap();
        names.canonical = canonical.into(); names.binary = binary.into();
        assert!(!program_owns_external_java_identity(&changed, "q.FP64", &facts, Some(&reps)));
        assert!(!program_owns_external_java_identity(&changed, "p.FP64", &facts, Some(&reps)),
            "each original identity spelling is retained independently");
    }
    let mut foreign = program.clone();
    foreign.types[index].source_names.as_mut().unwrap().original_declaration =
        real.source_names.as_ref().unwrap().original_declaration.clone();
    assert!(!program_owns_external_java_identity(&foreign, "p.FP64", &facts, Some(&reps)),
        "an otherwise admitted QName cannot substitute another declaration's syntax identity");
    facts.external_api_effect_facts.push(display_fact("p.FP64"));
    assert!(!external_erased_object_to_string_downcasts(&[&foreign], &facts, Some(&reps), false).is_empty(),
        "stale identity cannot authorize the new canonical source exclusion");
}

#[test]
fn source_display_selected_mapping_and_hierarchy_override_keep_external_route() {
    let (program, mut facts, _symbols, reps) = planned("package p; class FP64 { p.FP64 self(p.FP64 x){return x;} }");
    facts.external_api_effect_facts.push(display_fact("p.FP64"));
    let mut mapped = facts.clone();
    mapped.external_crate_type_mapping_facts.push(crate::facts::ExternalCrateTypeMappingFact {
        type_name: "p.FP64".into(), rust_type_name: "CustomFp64".into(), reference_identity_method: None,
        provenance: FactProvenance::UserOverride,
    });
    assert!(!program_owns_external_java_identity(&program, "p.FP64", &mapped, Some(&reps)));
    assert!(!external_erased_object_to_string_downcasts(&[&program], &mapped, Some(&reps), false).is_empty());
    let mut overridden = facts.clone();
    overridden.hierarchy_overrides.push(crate::facts::HierarchyOverride {
        type_name: "p.FP64".into(), strategy: HierarchyStrategy::ErasedObject,
        provenance: FactProvenance::UserOverride,
    });
    assert!(!program_owns_external_java_identity(&program, "p.FP64", &overridden, Some(&reps)));
    assert!(!external_erased_object_to_string_downcasts(&[&program], &overridden, Some(&reps), false).is_empty());
}

#[test]
fn external_upcast_endpoint_requires_external_identity_in_current_universe() {
    let (_program, facts, _symbols, reps) =
        super::current_source_alias_discovery_completion_contracts::planned(
            "package p; class Outer { static class Inner {} }");
    let support = ExternalApiFacadeSupport {
        native_definition_universe: Some((&facts, &reps)), ..Default::default()
    };
    for owner in ["Outer.Inner", "p.Outer.Inner", "p.Outer$Inner"] {
        assert!(reps.current_parsed_source_owner_with_facts(owner, &facts).is_some(), "{owner}");
        assert!(support.plan_conversion_definition_endpoint(owner, owner).is_none());
    }
    assert!(support.plan_conversion_definition_endpoint("foreign.Inner", "foreign.Inner").is_some());
    let raw = ExternalApiFacadeSupport::default();
    assert!(raw.plan_conversion_definition_endpoint("p.Outer$Inner", "p.Outer$Inner").is_some(),
        "no prepared receipt cannot acquire current source exclusion");
    let mut mapped = facts.clone();
    mapped.external_crate_type_mapping_facts.push(crate::facts::ExternalCrateTypeMappingFact {
        type_name: "p.Outer$Inner".into(), rust_type_name: "CustomInner".into(),
        reference_identity_method: None, provenance: FactProvenance::UserOverride,
    });
    let overridden = ExternalApiFacadeSupport {
        native_definition_universe: Some((&mapped, &reps)), ..Default::default()
    };
    assert!(reps.current_parsed_source_owner_with_facts("p.Outer$Inner", &mapped).is_none());
    assert!(overridden.plan_conversion_definition_endpoint("p.Outer$Inner", "p.Outer$Inner").is_some());
}
