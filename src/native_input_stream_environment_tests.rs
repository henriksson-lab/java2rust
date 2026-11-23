//! The local runtime InputStream environment is independent of provider erasure.
use super::*;
use crate::facts::{ExternalCrateTypeMappingFact, FacadeSlot, ReceiverAbi, ResultAbi};

fn facts() -> FactSet { crate::stdlib::rust_stdlib_signature_facts() }
fn ty(name: &str) -> JavaType { crate::parser::parse_type(name) }
fn admitted(facts: &FactSet) -> bool {
    EffectiveFacts::new(facts).native_input_stream_reference_environment(&ty("InputStream"))
}

#[test]
fn local_runtime_input_stream_retains_its_intrinsic_reference_environment_only() {
    let facts = facts();
    let effective = EffectiveFacts::new(&facts);
    for actual in [ty("InputStream"), crate::types::nullable_java_type(ty("InputStream"))] {
        assert!(effective.native_input_stream_reference_environment(&actual));
        assert!(effective.native_shared_reference_carrier(&actual));
        assert!(crate::external_original_reference_provider::selected(
            &actual, &crate::types::TypeEnv::default(), &facts).is_none(),
            "local state retention grants no universal original/Class/erasure provider");
    }
    let mut shape = crate::slot_shape::RustSlotShape::for_storage(ty("InputStream"));
    shape.ownership = crate::slot_shape::OwnershipShape::Owned;
    assert_eq!(crate::emit::emit_type(&crate::slot_render::rust_type_for_slot_with_facts(&shape, &facts)), "InputStream");
    shape.native_allocation = crate::storage_strategy::StoragePlacement::new(true, true, false);
    assert_eq!(crate::emit::emit_type(&crate::slot_render::rust_type_for_slot_with_facts(&shape, &facts)),
        "InputStream", "local Rc state is already internal to the selected runtime carrier");
}

#[test]
fn qualified_opaque_base_and_foreign_or_parameterized_names_are_not_runtime_aliases() {
    let facts = facts();
    let effective = EffectiveFacts::new(&facts);
    for actual in [ty("java.io.InputStream"), ty("q.InputStream"), ty("JavaIoInputStream"),
                   ty("InputStream<String>"), ty("FileInputStream")] {
        assert!(!effective.native_input_stream_reference_environment(&actual), "{actual:?}");
    }
    assert!(!effective.native_shared_reference_carrier(&ty("java.io.InputStream")),
        "the qualified slot currently has a distinct opaque physical representation");
}

#[test]
fn local_stream_environment_requires_positive_builtin_read_zero_abi() {
    assert!(!admitted(&FactSet::default()));
    let mut missing = facts();
    missing.facade_abi_facts.retain(|row|
        !(matches!(row.key.owner_type(), "InputStream" | "java.io.InputStream")
            && row.key.member_name() == "read" && row.key.arity() == 0));
    assert!(!admitted(&missing), "absence of overrides does not grant a runtime environment");
    let baseline = facts();
    let selected = baseline.facade_abi_for_external_call("InputStream", "read", 0, &[]).unwrap().clone();
    assert_eq!(selected.rust_path, "InputStream::read_0");
    assert_eq!(selected.result, ResultAbi::ResultWrapped);
    assert_eq!(selected.receiver, ReceiverAbi::BorrowedSelf);
    for changed in 0..6 {
        let mut altered = baseline.clone();
        altered.facade_abi_facts.retain(|row|
            !(matches!(row.key.owner_type(), "InputStream" | "java.io.InputStream")
                && row.key.member_name() == "read" && row.key.arity() == 0));
        let mut row = selected.clone();
        match changed {
            0 => row.rust_path = "OtherStream::read_0".into(),
            1 => row.result = ResultAbi::Plain,
            2 => row.receiver = ReceiverAbi::OwnedSelf,
            3 => row.return_slot = FacadeSlot::Borrowed,
            4 => row.args = vec![FacadeSlot::Owned],
            _ => row.provenance = FactProvenance::UserOverride,
        }
        altered.facade_abi_facts.push(row);
        assert!(!admitted(&altered), "changed builtin read ABI axis {changed}");
    }
}

#[test]
fn actual_source_owner_blocks_simple_runtime_environment() {
    let parsed = crate::parser::parse_java_source("class InputStream {}");
    let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
    assert!(resolved.facts.type_capability_overrides.iter().any(|row|
        row.type_name == "InputStream" && row.provenance == FactProvenance::ParsedSource));
    let mut facts = facts();
    facts.extend_from(resolved.facts);
    assert!(!admitted(&facts));
    assert!(!EffectiveFacts::new(&facts).native_shared_reference_carrier(&ty("InputStream")));
}

#[test]
fn replacement_backend_hierarchy_and_read_operations_veto_local_runtime_environment() {
    for owner in ["InputStream", "java.io.InputStream"] {
        let mut mapped = facts();
        mapped.external_crate_type_mapping_facts.push(ExternalCrateTypeMappingFact {
            type_name: owner.into(), rust_type_name: "InputStream".into(),
            reference_identity_method: None, provenance: FactProvenance::UserOverride,
        });
        assert!(!admitted(&mapped), "same Rust spelling does not select default backend: {owner}");
        let mut hierarchy = facts();
        hierarchy.hierarchy_overrides.push(HierarchyOverride {
            type_name: owner.into(), strategy: HierarchyStrategy::ConcreteStruct,
            provenance: FactProvenance::UserOverride,
        });
        assert!(!admitted(&hierarchy), "hierarchy {owner}");
        let mut overridden = facts();
        let mut read = overridden.facade_abi_for_external_call(owner, "read", 0, &[]).unwrap().clone();
        read.provenance = FactProvenance::UserOverride;
        read.rust_path = "replacement::read".into();
        overridden.facade_abi_facts.push(read);
        assert!(!admitted(&overridden), "selected read override {owner}");
    }
}
