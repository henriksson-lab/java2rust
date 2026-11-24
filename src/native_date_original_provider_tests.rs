use super::*;
use crate::{
    facts::{CallableKey, ExternalCrateTypeMappingFact},
    java_ir::JavaType,
    types::TypeEnv,
};
fn ty(name: &str) -> JavaType {
    crate::parser::parse_hierarchy_type(name)
}
fn getter(owner: &str) -> crate::facts::FacadeAbiFact {
    crate::facts::FacadeAbiFact {
        key: CallableKey::method(owner, "getTime", Staticness::Instance, 0),
        rust_path: "JavaUtilDate::get_time".into(),
        receiver: ReceiverAbi::BorrowedSelf,
        args: vec![],
        return_slot: FacadeSlot::Owned,
        result: ResultAbi::Plain,
        borrow_source: None,
        borrowed_return_recovery: None,
        provenance: FactProvenance::BuiltinExternalModel,
    }
}
fn facts() -> FactSet {
    let mut f = crate::stdlib::rust_stdlib_signature_facts();
    f.java_string_identity_representation = true;
    f.facade_abi_facts
        .retain(|r| !owns(r.key.owner_type()) || r.key.member_name() != "getTime");
    // The production builtin row is added centrally; this receipt makes the
    // admission tests independent of that pending integration step.
    f.facade_abi_facts.push(getter("java.util.Date"));
    f
}
fn selected_type(name: &str, env: &TypeEnv, facts: &FactSet) -> bool {
    crate::external_original_reference_provider::selected(&ty(name), env, facts)
        .is_some_and(|r| r.is_default_native_date())
}

#[test]
fn date_requires_exact_positive_current_instance_getter_abi() {
    let base = facts();
    assert!(selected("Date", &base).is_some());
    assert!(selected("java.util.Date", &base).is_some());
    for name in ["q.Date", "Outer.Date", "JavaUtilDate", "SimpleDateFormat"] {
        assert!(selected(name, &base).is_none());
    }
    assert!(selected("Date", &FactSet::default()).is_none());
    let mut absent = base.clone();
    absent
        .facade_abi_facts
        .retain(|r| r.key.member_name() != "getTime");
    assert!(selected("Date", &absent).is_none());
    absent.facade_abi_facts.push(getter("q.Date"));
    assert!(
        selected("Date", &absent).is_none(),
        "foreign getter cannot supply positive receipt"
    );
    for axis in 0..8 {
        let mut altered = base.clone();
        let r = altered.facade_abi_facts.last_mut().unwrap();
        match axis {
            0 => r.rust_path = "Other::get_time".into(),
            1 => r.receiver = ReceiverAbi::OwnedSelf,
            2 => r.args = vec![FacadeSlot::Owned],
            3 => r.return_slot = FacadeSlot::Borrowed,
            4 => r.result = ResultAbi::ResultWrapped,
            5 => r.provenance = FactProvenance::UserOverride,
            6 => r.key = CallableKey::method("java.util.Date", "getTime", Staticness::Static, 0),
            _ => r.key = CallableKey::method("java.util.Date", "getTime", Staticness::Unknown, 0),
        }
        assert!(selected("Date", &altered).is_none(), "ABI axis {axis}");
    }
}

#[test]
fn unrelated_foreign_date_rows_do_not_revoke_native_java_util_date() {
    let base = facts();
    for provenance in [
        FactProvenance::ParsedSource,
        FactProvenance::ExternalLibraryPack,
        FactProvenance::UserOverride,
    ] {
        let mut enriched = base.clone();
        for owner in ["q.Date", "Outer.Date", "q.Outer.Date"] {
            enriched
                .hierarchy_overrides
                .push(crate::facts::HierarchyOverride {
                    type_name: owner.into(),
                    strategy: crate::facts::HierarchyStrategy::ErasedObject,
                    provenance,
                });
            enriched
                .type_capability_overrides
                .push(crate::facts::TypeCapabilityOverride {
                    type_name: owner.into(),
                    copy: None,
                    clone: Some(true),
                    string_like: None,
                    sequence_like: None,
                    implements: vec![],
                    extends: None,
                    final_type: Some(true),
                    object_safe_trait: None,
                    provenance,
                });
            enriched
                .external_crate_type_mapping_facts
                .push(ExternalCrateTypeMappingFact {
                    type_name: owner.into(),
                    rust_type_name: "ForeignDate".into(),
                    reference_identity_method: None,
                    provenance,
                });
            enriched.external_crate_api_mapping_facts.push(
                crate::facts::ExternalCrateApiMappingFact {
                    receiver_type: owner.into(),
                    method_name: "getTime".into(),
                    arg_count: Some(0),
                    rust_name: "foreign_time".into(),
                    provenance,
                },
            );
            let mut row = getter(owner);
            row.provenance = provenance;
            row.rust_path = "ForeignDate::time".into();
            enriched.facade_abi_facts.push(row);
        }
        assert!(
            selected("java.util.Date", &enriched).is_some(),
            "unrelated exact namespace {provenance:?}"
        );
        assert!(
            selected_type("java.util.Date", &TypeEnv::default(), &enriched),
            "full selected-owner route"
        );
    }
}

#[test]
fn real_date_replacements_and_parent_package_backends_remain_vetoes() {
    let base = facts();
    for owner in ["Date", "java.util.Date"] {
        let mut mapped = base.clone();
        mapped
            .external_crate_type_mapping_facts
            .push(ExternalCrateTypeMappingFact {
                type_name: owner.into(),
                rust_type_name: "ReplacementDate".into(),
                reference_identity_method: None,
                provenance: FactProvenance::UserOverride,
            });
        assert!(selected("java.util.Date", &mapped).is_none());
        let mut mapped = base.clone();
        mapped
            .external_crate_api_mapping_facts
            .push(crate::facts::ExternalCrateApiMappingFact {
                receiver_type: owner.into(),
                method_name: "getTime".into(),
                arg_count: Some(0),
                rust_name: "replacement_time".into(),
                provenance: FactProvenance::UserOverride,
            });
        assert!(selected("java.util.Date", &mapped).is_none());
    }
    for package in ["Date", "java.util.Date", "java.util", "java"] {
        let mut mapped = base.clone();
        mapped
            .external_library_packs
            .push(crate::facts::ExternalLibraryPackFact {
                pack_name: "replacement".into(),
                package_prefix: package.into(),
                mode: crate::facts::ExternalLibraryMode::RustCrateMapping,
                coverage: crate::facts::ExternalApiCoverage::Mapped,
                rust_target: Some("replacement".into()),
                string_abi: crate::facts::ExternalStringAbi::Utf16,
                provenance: FactProvenance::UserOverride,
            });
        assert!(
            selected("java.util.Date", &mapped).is_none(),
            "package {package}"
        );
    }
}

#[test]
fn source_and_binder_receipts_never_acquire_native_date_header() {
    let base = facts();
    assert!(selected_type("Date", &TypeEnv::default(), &base));
    let mut env = TypeEnv::default();
    env.insert_type_param_declaration("Date", None);
    assert!(!selected_type("Date", &env, &base));
    let mut env = TypeEnv::default();
    env.insert_type_param_declaration("java", None);
    assert!(!selected_type("java.util.Date", &env, &base));
    let mut env = TypeEnv::default();
    env.insert_static_type_alias("Date", "q.Date");
    assert!(!selected_type("Date", &env, &base));
    let parsed = crate::parser::parse_java_source(
        "package q; class Date { Date(){} long getTime(){return 7;} } class Child extends java.util.Date {}",
    );
    let mut source = base.clone();
    source.extend_from(crate::resolve::declaration_facts_from_program(
        &parsed.program,
    ));
    assert!(!selected_type("q.Date", &TypeEnv::default(), &source));
    assert!(!selected_type("q.Child", &TypeEnv::default(), &source));
    assert!(
        selected_type("java.util.Date", &TypeEnv::default(), &source),
        "unrelated SOURCE Date cannot replace qualified native Date"
    );
}

#[test]
fn foreign_mapping_packs_cannot_claim_native_namespace() {
    for package in ["q.Date", "q.Outer.Date", "java.time"] {
        let mut f = facts();
        f.external_library_packs
            .push(crate::facts::ExternalLibraryPackFact {
                pack_name: "foreign".into(),
                package_prefix: package.into(),
                mode: crate::facts::ExternalLibraryMode::RustCrateMapping,
                coverage: crate::facts::ExternalApiCoverage::Mapped,
                rust_target: Some("foreign".into()),
                string_abi: crate::facts::ExternalStringAbi::Utf16,
                provenance: FactProvenance::UserOverride,
            });
        assert!(
            selected("java.util.Date", &f).is_some(),
            "unrelated mapping package {package}"
        );
    }
}
