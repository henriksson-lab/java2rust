use super::*;
use crate::java_ir::JavaType;
fn analyzed_fixture() -> FactSet {
    let source = include_str!("../tests/fixtures/NativeFileOriginalProbe.java");
    let parsed = crate::parser::parse_java_source(source);
    let external = crate::stdlib::rust_stdlib_signature_facts();
    let resolved = crate::resolve::resolve_program_with_source_program_and_facts(
        &parsed.program,
        parsed.diagnostics,
        &parsed.program,
        &external,
    );
    assert!(
        !resolved.diagnostics.has_errors(),
        "{:?}",
        resolved.diagnostics
    );
    crate::semantic_analysis::analyze_program(&resolved.program, &resolved.facts, &external).facts
}
fn shared(facts: &FactSet) -> bool {
    EffectiveFacts::new(facts)
        .native_shared_reference_carrier(&crate::parser::parse_type("java.io.File"))
}
#[test]
fn analyzed_real_fixture_informational_getter_does_not_replace_native_provider() {
    let facts = analyzed_fixture();
    assert!(facts.java_string_identity_representation);
    let row = facts
        .external_api_effect_for_call(Some("java.io.File"), "getPath", &[])
        .unwrap();
    assert_eq!(
        row.provenance,
        FactProvenance::ConservativeFallback,
        "this is the actual semantic-pass regression gate"
    );
    assert!(selected("java.io.File", &facts).is_some());
    assert!(
        shared(&facts),
        "actual immutable owner alias must be retained"
    );
}
#[test]
fn authoritative_effects_and_source_owner_still_veto_native_header() {
    let facts = analyzed_fixture();
    for provenance in [
        FactProvenance::ParsedSource,
        FactProvenance::ExternalLibraryPack,
        FactProvenance::UserOverride,
    ] {
        let mut replaced = facts.clone();
        let mut effect = replaced
            .external_api_effect_for_call(Some("java.io.File"), "getPath", &[])
            .unwrap()
            .clone();
        effect.provenance = provenance;
        replaced.external_api_effect_facts.retain(|row| {
            !matches!(row.receiver_type.as_deref(), Some("File" | "java.io.File"))
                || !matches!(row.method_name.as_str(), "getPath" | "get_path")
        });
        replaced.external_api_effect_facts.push(effect);
        assert!(
            selected("java.io.File", &replaced).is_none(),
            "{provenance:?}"
        );
        assert!(!shared(&replaced), "{provenance:?}");
    }
    let mut source = facts;
    source
        .type_capability_overrides
        .push(crate::facts::TypeCapabilityOverride {
            type_name: "java.io.File".into(),
            copy: None,
            clone: Some(true),
            string_like: None,
            sequence_like: None,
            implements: vec![],
            extends: None,
            final_type: None,
            object_safe_trait: None,
            provenance: FactProvenance::ParsedSource,
        });
    assert!(selected("java.io.File", &source).is_none());
    assert!(!shared(&source));
}
#[test]
fn informational_constructor_schema_does_not_authorize_an_override_or_replace_builtin_abi() {
    let mut facts = analyzed_fixture();
    facts
        .external_constructor_facts
        .retain(|row| !matches!(row.type_name.as_str(), "File" | "java.io.File"));
    facts
        .external_constructor_facts
        .push(crate::facts::ExternalConstructorFact {
            type_name: "java.io.File".into(),
            arg_types: vec![JavaType::String],
            provenance: FactProvenance::ConservativeFallback,
        });
    assert!(selected("java.io.File", &facts).is_some());
    for provenance in [
        FactProvenance::ParsedSource,
        FactProvenance::ExternalLibraryPack,
        FactProvenance::UserOverride,
    ] {
        let mut replaced = facts.clone();
        replaced
            .external_constructor_facts
            .last_mut()
            .unwrap()
            .provenance = provenance;
        assert!(selected("java.io.File", &replaced).is_none());
    }
    let mut abi = facts
        .facade_abi_for_external_call("java.io.File", "getPath", 0, &[])
        .unwrap()
        .clone();
    abi.provenance = FactProvenance::UserOverride;
    facts.facade_abi_facts.push(abi);
    assert!(selected("java.io.File", &facts).is_none());
    assert!(!shared(&facts));
}
#[test]
fn header_retention_requires_complete_builtin_provider_not_clone_or_name() {
    let facts = analyzed_fixture();
    let mut replaced = facts.clone();
    replaced
        .external_crate_type_mapping_facts
        .push(crate::facts::ExternalCrateTypeMappingFact {
            type_name: "java.io.File".into(),
            rust_type_name: "File".into(),
            reference_identity_method: None,
            provenance: FactProvenance::UserOverride,
        });
    assert!(selected("java.io.File", &replaced).is_none());
    assert!(!shared(&replaced));
    let mut incomplete = facts;
    incomplete
        .facade_abi_facts
        .retain(|row| row.rust_path != "File::get_path");
    assert!(selected("java.io.File", &incomplete).is_none());
    assert!(!shared(&incomplete));
    assert!(
        !EffectiveFacts::new(&incomplete)
            .native_shared_reference_carrier(&crate::parser::parse_type("foreign.File"))
    );
}
