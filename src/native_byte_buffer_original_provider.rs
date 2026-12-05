//! Complete finite original-owner operations for the compiled native buffer.
//! The retained buffer state selects one of four concrete classes; this receipt
//! does not grant class loading, initialization or reflective construction.
use crate::facts::{FactProvenance, FactSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct NativeByteBufferRecipe {
    _private: (),
}

pub(crate) const RUNTIME_CLASSES: &[&str] = &[
    "java.nio.HeapByteBuffer",
    "java.nio.HeapByteBufferR",
    "java.nio.DirectByteBuffer",
    "java.nio.DirectByteBufferR",
];

/// Replay the current executable ByteBuffer carrier authority, then veto
/// replacements of the classes/operations whose complete native ABI is used.
/// Namespace and lexical shadowing are checked by the owning provider selector
/// before this finite owner receipt can be requested.
pub(crate) fn selected(owner: &str, facts: &FactSet) -> Option<NativeByteBufferRecipe> {
    if !matches!(owner, "ByteBuffer" | "java.nio.ByteBuffer")
        || !crate::native_byte_buffer_class_evidence::selected(facts)
    {
        return None;
    }
    let parents = [
        "java.nio.ByteBuffer",
        "java.nio.MappedByteBuffer",
        "java.nio.Buffer",
        "java.lang.Object",
        "java.lang.Comparable",
        "sun.nio.ch.DirectBuffer",
    ];
    for owner in RUNTIME_CLASSES.iter().copied().chain(parents) {
        if !crate::native_operation_backend::default_owner(owner, facts)
            || facts
                .external_original_reference_provider_facts
                .iter()
                .any(|row| {
                    crate::facts::external_type_name_matches(&row.type_name, owner)
                        && row.provenance != FactProvenance::BuiltinExternalModel
                })
        {
            return None;
        }
    }
    for owner in ["java.nio.ByteBuffer", "java.lang.Object"] {
        for (method, arity) in [
            ("equals", 1),
            ("hashCode", 0),
            ("toString", 0),
            ("getClass", 0),
        ] {
            if !crate::native_operation_backend::default_member(owner, method, arity, &[], facts) {
                return None;
            }
        }
    }
    Some(NativeByteBufferRecipe { _private: () })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        external_original_reference_provider::{self, Recipe, RuntimeClassPolicy, TextKind},
        facts::{ExternalCrateTypeMappingFact, ExternalRustResultFact},
        java_ir::JavaType,
        types::TypeEnv,
    };

    fn ty(name: &str) -> JavaType {
        crate::parser::parse_hierarchy_type(name)
    }
    fn builtin() -> FactSet {
        crate::stdlib::rust_stdlib_signature_facts()
    }

    #[test]
    fn native_buffer_provider_has_complete_operations_and_finite_actual_classes() {
        let facts = builtin();
        for owner in ["ByteBuffer", "java.nio.ByteBuffer"] {
            let recipe = external_original_reference_provider::selected(
                &ty(owner),
                &TypeEnv::default(),
                &facts,
            )
            .expect("current executable native buffer provider");
            assert!(matches!(recipe, Recipe::DefaultNativeByteBuffer(_)));
            assert_eq!(recipe.owner(), "java.nio.ByteBuffer");
            assert_eq!(recipe.physical_owner(), "JavaNioByteBuffer");
            assert_eq!(
                recipe.runtime_class_policy(),
                RuntimeClassPolicy::Finite(RUNTIME_CLASSES)
            );
            let op = recipe.operations();
            assert_eq!(op.original, "java_original_reference");
            assert_eq!(op.identity, "java_reference_identity");
            assert_eq!(op.equals, "java_object_equals");
            assert_eq!(op.hash, "java_object_hash_code");
            assert_eq!(op.class, "java_original_class_name");
            assert_eq!(op.parents, "java_original_class_parents");
            assert_eq!(op.sync_original, Some("java_sync_original_reference"));
            assert_eq!(op.text_kind, TextKind::Utf16Value);
            assert!(op.number.is_none());
        }
        for owner in [
            "q.ByteBuffer",
            "JavaNioByteBuffer",
            "java.nio.Buffer",
            "java.nio.DirectByteBuffer",
        ] {
            assert!(selected(owner, &facts).is_none(), "{owner}");
        }
        assert!(selected("ByteBuffer", &FactSet::default()).is_none());
    }

    #[test]
    fn buffer_provider_refuses_missing_executable_and_selected_operation_authority() {
        let facts = builtin();
        let mut missing = facts.clone();
        missing.facade_abi_facts.retain(|row| {
            !matches!(row.key.owner_type(), "ByteBuffer" | "java.nio.ByteBuffer")
                || row.key.member_name() != "remaining"
        });
        assert!(selected("ByteBuffer", &missing).is_none());
        for owner in [
            "java.nio.ByteBuffer",
            "java.nio.HeapByteBuffer",
            "java.nio.DirectByteBufferR",
            "java.nio.Buffer",
        ] {
            let mut changed = facts.clone();
            changed
                .external_crate_type_mapping_facts
                .push(ExternalCrateTypeMappingFact {
                    type_name: owner.into(),
                    rust_type_name: "JavaNioByteBuffer".into(),
                    reference_identity_method: None,
                    provenance: FactProvenance::UserOverride,
                });
            assert!(
                selected("ByteBuffer", &changed).is_none(),
                "replacement {owner}"
            );
        }
        for method in ["equals", "hashCode", "toString", "getClass"] {
            let mut changed = facts.clone();
            changed
                .external_rust_result_facts
                .push(ExternalRustResultFact {
                    receiver_type: Some("java.nio.ByteBuffer".into()),
                    method_name: method.into(),
                    arg_count: Some(if method == "equals" { 1 } else { 0 }),
                    returns_result: true,
                    provenance: FactProvenance::UserOverride,
                });
            assert!(
                selected("ByteBuffer", &changed).is_none(),
                "operation {method}"
            );
        }
    }

    #[test]
    fn owning_buffer_provider_selection_respects_lexical_and_source_namespaces() {
        let facts = builtin();
        let mut bound = TypeEnv::default();
        bound.insert_type_param_declaration("ByteBuffer", None);
        assert!(
            external_original_reference_provider::selected(&ty("ByteBuffer"), &bound, &facts)
                .is_none()
        );
        let mut alias = TypeEnv::default();
        alias.insert_static_type_alias("ByteBuffer", "foreign.ByteBuffer");
        assert!(
            external_original_reference_provider::selected(&ty("ByteBuffer"), &alias, &facts)
                .is_none()
        );
        for source in [
            "class ByteBuffer {}",
            "package java.nio; class ByteBuffer {}",
            "package java.nio; class DirectByteBufferR {}",
        ] {
            let parsed = crate::parser::parse_java_source(source);
            let mut changed = facts.clone();
            changed.extend_from(crate::resolve::declaration_facts_from_program(
                &parsed.program,
            ));
            assert!(
                external_original_reference_provider::selected(
                    &ty("java.nio.ByteBuffer"),
                    &TypeEnv::default(),
                    &changed
                )
                .is_none(),
                "{source}"
            );
        }
        assert!(
            external_original_reference_provider::selected(
                &ty("ByteBuffer<Object>"),
                &TypeEnv::default(),
                &facts
            )
            .is_none()
        );
    }
}
