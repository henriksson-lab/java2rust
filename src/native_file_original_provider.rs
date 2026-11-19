//! Finite compiler-owned ABI of the genuine default java.io.File runtime.
//! This is not an external pack and grants no SOURCE subclass/base adapter.
use crate::{
    effective_facts::EffectiveFacts,
    facts::{FactProvenance, FactSet},
};
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct NativeFileRecipe {
    _private: (),
}
fn builtin(provenance: FactProvenance) -> bool {
    provenance == FactProvenance::BuiltinExternalModel
}
// Analysis guesses describe call effects; they do not replace the compiled
// member body. Concrete provider/ABI rows below still require builtin authority.
fn replaces_native_member(provenance: FactProvenance) -> bool {
    !matches!(
        provenance,
        FactProvenance::BuiltinExternalModel | FactProvenance::ConservativeFallback
    )
}
pub(super) fn selected(owner: &str, facts: &FactSet) -> Option<NativeFileRecipe> {
    if !matches!(owner, "File" | "java.io.File") || !facts.java_string_identity_representation {
        return None;
    }
    let effective = EffectiveFacts::new(facts);
    for owner in [owner, "java.io.File"] {
        if !effective.allows_platform_hierarchy_fallback(owner)
            || crate::native_jdk_string::replacement_backend_selected(owner, &effective)
            || facts
                .hierarchy_overrides
                .iter()
                .any(|row| row.type_name == owner && !builtin(row.provenance))
        {
            return None;
        }
        for name in [
            "getPath",
            "get_path",
            "toString",
            "to_string",
            "hashCode",
            "hash_code",
            "equals",
            "getClass",
            "get_class",
        ] {
            let args = if name == "equals" {
                vec![crate::java_ir::JavaType::Named {
                    name: "java.lang.Object".into(),
                    args: vec![],
                }]
            } else {
                vec![]
            };
            let arity = args.len();
            if facts
                .external_api_effect_for_call(Some(owner), name, &args)
                .is_some_and(|row| replaces_native_member(row.provenance))
                || facts
                    .facade_abi_for_external_call(owner, name, arity, &args)
                    .is_some_and(|row| !builtin(row.provenance))
                || facts
                    .external_rust_return_type_for_receiver(Some(owner), name, Some(arity))
                    .is_some_and(|row| !builtin(row.provenance))
                || facts
                    .external_rust_result_for_receiver(Some(owner), name, Some(arity))
                    .is_some_and(|row| !builtin(row.provenance))
                || facts
                    .external_crate_api_mapping_for_receiver(owner, name, Some(arity))
                    .is_some_and(|row| !builtin(row.provenance))
            {
                return None;
            }
        }
        let string = [crate::java_ir::JavaType::String];
        if facts
            .external_constructor_for(owner, &string)
            .is_some_and(|row| replaces_native_member(row.provenance))
            || facts
                .external_constructor_argument_effect_for(owner, 1, 0)
                .is_some_and(|row| !builtin(row.provenance))
            || facts
                .external_constructor_rust_result_for(owner, 1)
                .is_some_and(|row| !builtin(row.provenance))
            || facts
                .external_crate_constructor_mapping_for(owner, 1)
                .is_some_and(|row| !builtin(row.provenance))
            || facts
                .facade_abi_for_external_call(owner, "new", 1, &string)
                .is_some_and(|row| !builtin(row.provenance))
            || facts
                .facade_abi_for_external_call(owner, "new_1", 1, &string)
                .is_some_and(|row| !builtin(row.provenance))
        {
            return None;
        }
    }
    // A current builtin declaration selects this compiled finite native ABI.
    // Absence of overrides or an arbitrary Rust Clone is not that authority.
    let getter = facts.facade_abi_for_external_call("java.io.File", "getPath", 0, &[])?;
    if !builtin(getter.provenance)
        || getter.rust_path != "File::get_path"
        || getter.receiver != crate::facts::ReceiverAbi::BorrowedSelf
        || getter.return_slot != crate::facts::FacadeSlot::Owned
        || getter.result != crate::facts::ResultAbi::Plain
        || !getter.args.is_empty()
    {
        return None;
    }
    Some(NativeFileRecipe { _private: () })
}

#[cfg(test)]
#[path = "native_file_original_admission_tests.rs"]
mod admission_contracts;
