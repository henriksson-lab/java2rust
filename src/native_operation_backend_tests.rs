use super::*;
use crate::facts::{FactProvenance as P, FactSet, HierarchyOverride, HierarchyStrategy,
    ExternalCrateConstructorMappingFact, ExternalCrateTypeMappingFact, ExternalRustResultFact,
    ExternalRustReturnTypeFact, FacadeAbiFact, FacadeSlot, ReceiverAbi, ResultAbi};

fn base() -> FactSet { crate::effective_external_facts_with_stdlib(&FactSet::default(), None) }
fn constructor(owner: &str, provenance: P) -> ExternalCrateConstructorMappingFact {
    ExternalCrateConstructorMappingFact { pack_name: None, type_name: owner.into(), arg_count: 0,
        rust_type_name: Some("JavaException".into()), rust_name: "new".into(), provenance }
}
fn mapping(owner: &str, provenance: P) -> ExternalCrateTypeMappingFact {
    ExternalCrateTypeMappingFact { type_name: owner.into(), rust_type_name: "JavaException".into(),
        reference_identity_method: None, provenance }
}

#[test]
fn source_namespaces_do_not_veto_unrelated_qualified_native_owners() {
    for source_owner in ["Throwable", "shadow.Throwable"] {
        let mut facts = base();
        let mut capability = facts.type_capability_overrides[0].clone();
        capability.type_name = source_owner.into(); capability.provenance = P::ParsedSource;
        facts.type_capability_overrides.push(capability);
        facts.hierarchy_overrides.push(HierarchyOverride { type_name: source_owner.into(),
            strategy: HierarchyStrategy::ConcreteStruct, provenance: P::ParsedSource });
        facts.external_crate_type_mapping_facts.push(mapping(source_owner, P::ParsedSource));
        facts.external_crate_constructor_mapping_facts.push(constructor(source_owner, P::ParsedSource));
        assert!(default_owner("java.lang.Throwable", &facts), "SOURCE {source_owner} is not the selected qualified native owner");
        assert!(!default_owner(source_owner, &facts));
        let emitted = crate::java_naming::rust_name_for_java_named_type(source_owner);
        assert!(!default_owner(&emitted, &facts), "the exact emitted SOURCE owner retains its veto");
    }
    let mut exact = base();
    let mut capability = exact.type_capability_overrides[0].clone();
    capability.type_name = "java.lang.Throwable".into(); capability.provenance = P::ParsedSource;
    exact.type_capability_overrides.push(capability);
    assert!(!default_owner("java.lang.Throwable", &exact));
}

#[test]
fn external_alias_and_same_rust_backend_replacements_still_veto_native_owners() {
    for provenance in [P::UserOverride, P::ExternalLibraryPack] {
        for alias in ["Throwable", "shadow.Throwable", "java.lang.Throwable"] {
            let mut mapped = base();
            mapped.external_crate_type_mapping_facts.push(mapping(alias, provenance));
            assert!(!default_owner("java.lang.Throwable", &mapped));
            let mut constructed = base();
            constructed.external_crate_constructor_mapping_facts.push(constructor(alias, provenance));
            assert!(!default_owner("java.lang.Throwable", &constructed));
            let mut hierarchy = base();
            hierarchy.hierarchy_overrides.push(HierarchyOverride { type_name: alias.into(),
                strategy: HierarchyStrategy::ConcreteStruct, provenance });
            assert!(!default_owner("java.lang.Throwable", &hierarchy));
        }
    }
    let mut constructor_only = FactSet::default();
    constructor_only.external_crate_constructor_mapping_facts.push(constructor("example.Native", P::BuiltinExternalModel));
    assert!(!default_owner("example.Native", &constructor_only), "builtin mapped constructor alone is not the default carrier ABI");
    constructor_only.external_crate_type_mapping_facts.push(mapping("example.Native", P::BuiltinExternalModel));
    assert!(default_owner("example.Native", &constructor_only), "this boolean is only a replacement veto, not class/header authority");
}

#[test]
fn source_member_rows_and_selected_lookup_tails_use_exact_source_namespaces() {
    for family in 0..3 {
        for (provenance, owner, expected) in [
            (P::ParsedSource, "shadow.Throwable", true),
            (P::ParsedSource, "Throwable", true),
            (P::ParsedSource, "java.lang.Throwable", false),
            (P::UserOverride, "Throwable", false),
            (P::ExternalLibraryPack, "shadow.Throwable", false),
        ] {
            let mut facts = base();
            match family {
                0 => facts.external_rust_result_facts.push(ExternalRustResultFact {
                    receiver_type: Some(owner.into()), method_name: "getMessage".into(), arg_count: Some(0), returns_result: true, provenance }),
                1 => facts.external_rust_return_type_facts.push(ExternalRustReturnTypeFact {
                    receiver_type: Some(owner.into()), method_name: "getMessage".into(), arg_count: Some(0), rust_type_name: "Option<JavaString>".into(),
                    return_slot: FacadeSlot::Owned, borrowed_return_recovery: None, provenance }),
                _ => facts.facade_abi_facts.push(FacadeAbiFact {
                    key: crate::facts::CallableKey::method(owner, "getMessage", crate::facts::Staticness::Instance, 0), rust_path: "same_rust_getter".into(),
                    receiver: ReceiverAbi::BorrowedSelf, args: vec![], return_slot: FacadeSlot::Owned, result: ResultAbi::ResultWrapped,
                    borrow_source: None, borrowed_return_recovery: None, provenance }),
            }
            assert_eq!(default_member("java.lang.Throwable", "getMessage", 0, &[], &facts), expected,
                "family={family}, owner={owner}, provenance={provenance:?}");
        }
    }
    let mut unscoped = base();
    unscoped.external_rust_result_facts.push(ExternalRustResultFact { receiver_type: None,
        method_name: "getMessage".into(), arg_count: Some(0), returns_result: true, provenance: P::ParsedSource });
    assert!(default_member("java.lang.Throwable", "getMessage", 0, &[], &unscoped), "an unscoped SOURCE row cannot identify a qualified JDK member");
    unscoped.external_rust_result_facts.last_mut().unwrap().provenance = P::UserOverride;
    assert!(!default_member("java.lang.Throwable", "getMessage", 0, &[], &unscoped), "explicit global configuration retains its veto");
}
