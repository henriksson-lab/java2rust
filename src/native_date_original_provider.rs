//! Finite compiler-owned retained java.util.Date ABI. This grants neither a
//! SOURCE subclass adapter nor arbitrary Date/SimpleDateFormat implementations.
use crate::{
    effective_facts::EffectiveFacts,
    facts::{
        CallableKind, FacadeSlot, FactProvenance, FactSet, ReceiverAbi, ResultAbi, Staticness,
    },
};
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct NativeDateRecipe {
    _private: (),
}
fn builtin(provenance: FactProvenance) -> bool {
    provenance == FactProvenance::BuiltinExternalModel
}
fn replaces(provenance: FactProvenance) -> bool {
    !matches!(
        provenance,
        FactProvenance::BuiltinExternalModel | FactProvenance::ConservativeFallback
    )
}
fn owns(name: &str) -> bool {
    matches!(name, "Date" | "java.util.Date")
}

/// Provider authority is exact. General external fact discovery deliberately
/// supports foreign/nested leaf aliases; those aliases cannot replace this ABI.
fn controls(selected_owner: &str, name: &str, provenance: FactProvenance) -> bool {
    owns(name)
        && !(selected_owner == "java.util.Date"
            && name == "Date"
            && provenance == FactProvenance::ParsedSource)
}
fn current(selected_owner: &str, facts: &FactSet) -> bool {
    if facts
        .external_crate_type_mapping_facts
        .iter()
        .any(|r| controls(selected_owner, &r.type_name, r.provenance) && !builtin(r.provenance))
        || facts.external_library_packs.iter().any(|r| {
            r.mode == crate::facts::ExternalLibraryMode::RustCrateMapping
                && (owns(&r.package_prefix)
                    || "java.util.Date"
                        .strip_prefix(r.package_prefix.as_str())
                        .is_some_and(|suffix| suffix.starts_with('.')))
        })
    {
        return false;
    }
    !facts
        .hierarchy_overrides
        .iter()
        .any(|r| controls(selected_owner, &r.type_name, r.provenance) && !builtin(r.provenance))
        && !facts
            .type_capability_overrides
            .iter()
            .any(|r| controls(selected_owner, &r.type_name, r.provenance) && replaces(r.provenance))
        && !facts
            .external_original_reference_provider_facts
            .iter()
            .any(|r| controls(selected_owner, &r.type_name, r.provenance) && !builtin(r.provenance))
        && !facts.external_api_effect_facts.iter().any(|r| {
            r.receiver_type
                .as_deref()
                .is_some_and(|name| controls(selected_owner, name, r.provenance))
                && replaces(r.provenance)
        })
        && !facts.external_api_argument_effect_facts.iter().any(|r| {
            r.receiver_type
                .as_deref()
                .is_some_and(|name| controls(selected_owner, name, r.provenance))
                && replaces(r.provenance)
        })
        && !facts.facade_abi_facts.iter().any(|r| {
            controls(selected_owner, r.key.owner_type(), r.provenance) && !builtin(r.provenance)
        })
        && !facts.external_rust_return_type_facts.iter().any(|r| {
            r.receiver_type
                .as_deref()
                .is_some_and(|name| controls(selected_owner, name, r.provenance))
                && !builtin(r.provenance)
        })
        && !facts.external_rust_result_facts.iter().any(|r| {
            r.receiver_type
                .as_deref()
                .is_some_and(|name| controls(selected_owner, name, r.provenance))
                && !builtin(r.provenance)
        })
        && !facts.external_crate_api_mapping_facts.iter().any(|r| {
            controls(selected_owner, &r.receiver_type, r.provenance) && !builtin(r.provenance)
        })
        && !facts
            .external_constructor_facts
            .iter()
            .any(|r| controls(selected_owner, &r.type_name, r.provenance) && replaces(r.provenance))
        && !facts
            .external_constructor_argument_effect_facts
            .iter()
            .any(|r| controls(selected_owner, &r.type_name, r.provenance) && !builtin(r.provenance))
        && !facts
            .external_constructor_rust_result_facts
            .iter()
            .any(|r| controls(selected_owner, &r.type_name, r.provenance) && !builtin(r.provenance))
        && !facts
            .external_crate_constructor_mapping_facts
            .iter()
            .any(|r| controls(selected_owner, &r.type_name, r.provenance) && !builtin(r.provenance))
}
pub(crate) fn selected(owner: &str, facts: &FactSet) -> Option<NativeDateRecipe> {
    if !owns(owner) || !facts.java_string_identity_representation || !current(owner, facts) {
        return None;
    }
    EffectiveFacts::new(facts).native_jdk_string_owner(&crate::java_ir::JavaType::String)?;
    // A discoverable alias row is not a compiled owner receipt. Require the
    // exact native Java method descriptor and all of its physical ABI axes.
    let getter = facts.facade_abi_facts.iter().rev().find(|r| {
        controls(owner, r.key.owner_type(), r.provenance)
            && r.key.member_name() == "getTime"
            && r.key.arity() == 0
    })?;
    if !builtin(getter.provenance)
        || getter.key.kind() != CallableKind::Method
        || getter.key.staticness() != Staticness::Instance
        || !getter.key.params().is_empty()
        || getter.rust_path != "JavaUtilDate::get_time"
        || getter.receiver != ReceiverAbi::BorrowedSelf
        || !getter.args.is_empty()
        || getter.return_slot != FacadeSlot::Owned
        || getter.result != ResultAbi::Plain
        || getter.borrow_source.is_some()
        || getter.borrowed_return_recovery.is_some()
    {
        return None;
    }
    Some(NativeDateRecipe { _private: () })
}

#[cfg(test)]
#[path = "native_date_original_provider_tests.rs"]
mod tests;
