//! Complete original-reference ABI for the selected finite native Charset
//! descriptor. Metadata is not a class-loading or provider-execution grant.
use crate::{
    effective_facts::EffectiveFacts,
    facts::{
        CallableKind, FacadeSlot, FactProvenance, FactSet, ReceiverAbi, ResultAbi, Staticness,
    },
    java_ir::JavaType,
};
use std::{collections::BTreeSet, sync::OnceLock};

const OWNER: &str = "java.nio.charset.Charset";
const PHYSICAL: &str = "JavaNioCharsetCharset";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct NativeCharsetRecipe {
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
fn logical_owner(owner: &str) -> bool {
    matches!(owner, "Charset" | OWNER)
}

// The metadata packet is immutable compiled data. Index its exact binary
// owners once; never infer authority for a foreign class from a leaf spelling.
// This also avoids scanning every fact once for each of the 173 profiles.
fn native_owners() -> &'static BTreeSet<&'static str> {
    static OWNERS: OnceLock<BTreeSet<&'static str>> = OnceLock::new();
    OWNERS.get_or_init(|| {
        let mut owners = BTreeSet::from([OWNER, "Charset", PHYSICAL]);
        for row in crate::native_charset_class_metadata::charset_rows() {
            owners.insert(row.actual_class);
            owners.extend(row.parents.iter().copied());
        }
        owners
    })
}
fn controls(_selected_owner: &str, name: &str, provenance: FactProvenance) -> bool {
    native_owners().contains(name)
        // Raw declaration facts publish ty.name, which can still be only a
        // leaf even when Program.package names a native metadata owner. Such
        // a ParsedSource row cannot prove that the qualified native class is
        // unrelated. Refuse ambiguous ownership; this is a veto, never a grant
        // of native class/call authority inferred from a leaf spelling.
        || (provenance == FactProvenance::ParsedSource
            && !name.contains('.')
            && native_owners()
                .iter()
                .any(|owner| owner.rsplit('.').next() == Some(name)))
}
fn operation(name: &str) -> bool {
    matches!(
        crate::parser::to_snake_case(name).as_str(),
        "name" | "can_encode" | "equals" | "hash_code" | "to_string" | "get_class"
    )
}
fn receiver_controls(
    selected_owner: &str,
    receiver: Option<&str>,
    method: &str,
    provenance: FactProvenance,
) -> bool {
    receiver.map_or_else(
        || operation(method),
        |name| controls(selected_owner, name, provenance),
    )
}
fn current(selected_owner: &str, facts: &FactSet) -> bool {
    if facts
        .external_crate_type_mapping_facts
        .iter()
        .any(|r| !builtin(r.provenance) && controls(selected_owner, &r.type_name, r.provenance))
        || facts.external_library_packs.iter().any(|r| {
            r.mode == crate::facts::ExternalLibraryMode::RustCrateMapping
                && native_owners().iter().any(|owner| {
                    *owner == r.package_prefix
                        || owner
                            .strip_prefix(r.package_prefix.as_str())
                            .is_some_and(|suffix| suffix.starts_with('.'))
                })
        })
    {
        return false;
    }
    !facts
        .hierarchy_overrides
        .iter()
        .any(|r| !builtin(r.provenance) && controls(selected_owner, &r.type_name, r.provenance))
        && !facts
            .type_capability_overrides
            .iter()
            .any(|r| replaces(r.provenance) && controls(selected_owner, &r.type_name, r.provenance))
        && !facts
            .external_original_reference_provider_facts
            .iter()
            .any(|r| !builtin(r.provenance) && controls(selected_owner, &r.type_name, r.provenance))
        && !facts.external_api_effect_facts.iter().any(|r| {
            replaces(r.provenance)
                && receiver_controls(
                    selected_owner,
                    r.receiver_type.as_deref(),
                    &r.method_name,
                    r.provenance,
                )
        })
        && !facts.external_api_argument_effect_facts.iter().any(|r| {
            replaces(r.provenance)
                && receiver_controls(
                    selected_owner,
                    r.receiver_type.as_deref(),
                    &r.method_name,
                    r.provenance,
                )
        })
        && !facts.facade_abi_facts.iter().any(|r| {
            !builtin(r.provenance) && controls(selected_owner, r.key.owner_type(), r.provenance)
        })
        && !facts.external_rust_return_type_facts.iter().any(|r| {
            !builtin(r.provenance)
                && receiver_controls(
                    selected_owner,
                    r.receiver_type.as_deref(),
                    &r.method_name,
                    r.provenance,
                )
        })
        && !facts.external_rust_result_facts.iter().any(|r| {
            !builtin(r.provenance)
                && receiver_controls(
                    selected_owner,
                    r.receiver_type.as_deref(),
                    &r.method_name,
                    r.provenance,
                )
        })
        && !facts.external_crate_api_mapping_facts.iter().any(|r| {
            !builtin(r.provenance) && controls(selected_owner, &r.receiver_type, r.provenance)
        })
        && !facts
            .external_constructor_facts
            .iter()
            .any(|r| replaces(r.provenance) && controls(selected_owner, &r.type_name, r.provenance))
        && !facts
            .external_constructor_argument_effect_facts
            .iter()
            .any(|r| !builtin(r.provenance) && controls(selected_owner, &r.type_name, r.provenance))
        && !facts
            .external_constructor_rust_result_facts
            .iter()
            .any(|r| !builtin(r.provenance) && controls(selected_owner, &r.type_name, r.provenance))
        && !facts
            .external_crate_constructor_mapping_facts
            .iter()
            .any(|r| !builtin(r.provenance) && controls(selected_owner, &r.type_name, r.provenance))
}

/// Positive executable carrier selection, independent of shared-reference
/// classification. The latter consumes this receipt, so calling it here would
/// create a recursive spelling-based grant. Owning callers replay TYPE scope.
pub(crate) fn selected(owner: &str, facts: &FactSet) -> Option<NativeCharsetRecipe> {
    if !logical_owner(owner) || !current(owner, facts) {
        return None;
    }
    let effective = EffectiveFacts::new(facts);
    effective.native_jdk_string_owner(&JavaType::String)?;
    let mapping = facts.external_crate_type_mapping_for(OWNER)?;
    if !builtin(mapping.provenance)
        || mapping.rust_type_name != PHYSICAL
        || mapping.reference_identity_method.as_deref() != Some("java_identity_eq")
    {
        return None;
    }
    let ty = JavaType::Named {
        name: OWNER.into(),
        args: vec![],
    };
    if !effective
        .type_capability_overrides_for(&ty)
        .any(|row| builtin(row.provenance) && row.clone == Some(true))
    {
        return None;
    }
    let getter = facts.facade_abi_facts.iter().rev().find(|row| {
        row.key.owner_type() == OWNER && row.key.member_name() == "name" && row.key.arity() == 0
    })?;
    if !builtin(getter.provenance)
        || getter.key.kind() != CallableKind::Method
        || !matches!(
            getter.key.staticness(),
            Staticness::Instance | Staticness::Unknown
        )
        || !getter.key.params().is_empty()
        || getter.rust_path != "JavaNioCharsetCharset::name"
        || getter.receiver != ReceiverAbi::BorrowedSelf
        || !getter.args.is_empty()
        || getter.return_slot != FacadeSlot::Owned
        || getter.result != ResultAbi::Plain
        || getter.borrow_source.is_some()
        || getter.borrowed_return_recovery.is_some()
    {
        return None;
    }
    Some(NativeCharsetRecipe { _private: () })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        external_original_reference_provider::{self, Recipe, RuntimeClassPolicy, TextKind},
        facts::{
            ExternalCrateTypeMappingFact, ExternalOriginalOperationAbi, ExternalRustResultFact,
        },
        types::TypeEnv,
    };

    fn ty(name: &str) -> JavaType {
        crate::parser::parse_hierarchy_type(name)
    }
    fn facts() -> FactSet {
        crate::stdlib::rust_stdlib_signature_facts()
    }

    #[test]
    fn native_charset_provider_uses_complete_original_and_cached_logical_text_contracts() {
        let facts = facts();
        let classes = crate::native_charset_class_metadata::charset_runtime_classes();
        assert_eq!(classes.len(), 173);
        assert!(
            !classes.contains(&OWNER),
            "abstract Charset is not an actual profile class"
        );
        for owner in ["Charset", OWNER] {
            let recipe = external_original_reference_provider::selected(
                &ty(owner),
                &TypeEnv::default(),
                &facts,
            )
            .expect("current executable native charset receipt");
            assert!(matches!(recipe, Recipe::DefaultNativeCharset(_)));
            assert_eq!(recipe.owner(), OWNER);
            assert_eq!(recipe.physical_owner(), PHYSICAL);
            assert_eq!(
                recipe.runtime_class_policy(),
                RuntimeClassPolicy::Finite(classes)
            );
            let op = recipe.operations();
            assert_eq!(op.original, "java_original_reference");
            assert_eq!(op.sync_original, Some("java_sync_original_reference"));
            assert_eq!(op.identity, "java_reference_identity");
            assert_eq!(op.equals, "java_object_equals");
            assert_eq!(op.hash, "java_object_hash_code");
            assert_eq!(op.class, "java_original_class_name");
            assert_eq!(op.parents, "java_original_class_parents");
            assert_eq!(op.equals_abi, ExternalOriginalOperationAbi::Value);
            assert_eq!(op.hash_abi, ExternalOriginalOperationAbi::Value);
            // Charset.toString returns its cached name String. Rebuilding the
            // result from UTF16 here would destroy observable reference identity.
            assert_eq!(op.text_kind, TextKind::LogicalStringHeader);
            assert_eq!(op.text, "java_object_to_string");
            assert!(op.number.is_none());
            assert!(EffectiveFacts::new(&facts).native_shared_reference_carrier(&ty(owner)));
            assert!(
                EffectiveFacts::new(&facts)
                    .native_shared_reference_carrier(&JavaType::Nullable(Box::new(ty(owner))))
            );
        }
        for owner in [
            "foreign.Charset",
            PHYSICAL,
            "java.nio.charset.StandardCharsets",
            "sun.nio.cs.UTF_8",
        ] {
            assert!(selected(owner, &facts).is_none(), "{owner}");
        }
        assert!(selected(OWNER, &FactSet::default()).is_none());
    }

    #[test]
    fn charset_provider_requires_current_executable_abi_and_identity_layout() {
        let facts = facts();
        let mut missing = facts.clone();
        missing
            .facade_abi_facts
            .retain(|row| row.key.owner_type() != OWNER || row.key.member_name() != "name");
        assert!(selected(OWNER, &missing).is_none());
        assert!(!EffectiveFacts::new(&missing).native_shared_reference_carrier(&ty(OWNER)));
        let mut missing = facts.clone();
        missing
            .external_crate_type_mapping_facts
            .retain(|row| !matches!(row.type_name.as_str(), "Charset" | OWNER | PHYSICAL));
        assert!(selected(OWNER, &missing).is_none());
        let mut missing = facts.clone();
        missing
            .type_capability_overrides
            .retain(|row| !matches!(row.type_name.as_str(), "Charset" | OWNER | PHYSICAL));
        assert!(selected(OWNER, &missing).is_none());
        for axis in 0..7 {
            let mut changed = facts.clone();
            let getter = changed
                .facade_abi_facts
                .iter_mut()
                .rev()
                .find(|row| row.key.owner_type() == OWNER && row.key.member_name() == "name")
                .unwrap();
            match axis {
                0 => getter.rust_path = "ForeignCharset::name".into(),
                1 => getter.receiver = ReceiverAbi::AssociatedFunction,
                2 => getter.return_slot = FacadeSlot::Borrowed,
                3 => getter.result = ResultAbi::ResultWrapped,
                4 => getter.args.push(FacadeSlot::Owned),
                5 => {
                    getter.key =
                        crate::facts::CallableKey::method(OWNER, "name", Staticness::Static, 0)
                }
                _ => {
                    getter.key =
                        crate::facts::CallableKey::method(OWNER, "name", Staticness::Instance, 1)
                }
            }
            assert!(selected(OWNER, &changed).is_none(), "ABI axis {axis}");
        }
        let mut changed = facts.clone();
        for row in &mut changed.external_crate_type_mapping_facts {
            if row.type_name == OWNER {
                row.reference_identity_method = None;
            }
        }
        assert!(selected(OWNER, &changed).is_none());
    }

    #[test]
    fn charset_provider_rejects_replaced_profile_ancestry_and_operations() {
        let facts = facts();
        for owner in [
            OWNER,
            "sun.nio.cs.UTF_8",
            "java.lang.Comparable",
            "java.lang.Object",
        ] {
            let mut changed = facts.clone();
            changed
                .external_crate_type_mapping_facts
                .push(ExternalCrateTypeMappingFact {
                    type_name: owner.into(),
                    rust_type_name: PHYSICAL.into(),
                    reference_identity_method: None,
                    provenance: FactProvenance::UserOverride,
                });
            assert!(
                selected(OWNER, &changed).is_none(),
                "same-path replacement {owner}"
            );
        }
        for method in ["name", "equals", "hashCode", "toString", "getClass"] {
            for receiver_type in [Some(OWNER.into()), None] {
                let mut changed = facts.clone();
                changed
                    .external_rust_result_facts
                    .push(ExternalRustResultFact {
                        receiver_type,
                        method_name: method.into(),
                        arg_count: Some(if method == "equals" { 1 } else { 0 }),
                        returns_result: true,
                        provenance: FactProvenance::UserOverride,
                    });
                assert!(
                    selected(OWNER, &changed).is_none(),
                    "operation replacement {method}"
                );
            }
        }
    }

    #[test]
    fn owning_charset_selection_replays_lexical_and_source_identity() {
        let facts = facts();
        let mut bound = TypeEnv::default();
        bound.insert_type_param_declaration("Charset", None);
        assert!(
            external_original_reference_provider::selected(&ty("Charset"), &bound, &facts)
                .is_none()
        );
        let mut alias = TypeEnv::default();
        alias.insert_static_type_alias("Charset", "foreign.Charset");
        assert!(
            external_original_reference_provider::selected(&ty("Charset"), &alias, &facts)
                .is_none()
        );
        assert!(
            external_original_reference_provider::selected(
                &ty("Charset<Object>"),
                &TypeEnv::default(),
                &facts
            )
            .is_none()
        );
        for source in [
            "class Charset {}",
            "package java.nio.charset; class Charset {}",
            "package sun.nio.cs; class UTF_8 {}",
        ] {
            let parsed = crate::parser::parse_java_source(source);
            let mut changed = facts.clone();
            let raw = crate::resolve::declaration_facts_from_program(&parsed.program);
            let leaf = if source.contains("UTF_8") {
                "UTF_8"
            } else {
                "Charset"
            };
            assert!(
                raw.type_capability_overrides
                    .iter()
                    .any(|row| row.provenance == FactProvenance::ParsedSource
                        && row.type_name == leaf),
                "raw declaration facts have not retained the package in their owner key"
            );
            changed.extend_from(raw);
            let queried = if source == "class Charset {}" {
                "Charset"
            } else {
                OWNER
            };
            assert!(
                external_original_reference_provider::selected(
                    &ty(queried),
                    &TypeEnv::default(),
                    &changed
                )
                .is_none(),
                "{source}"
            );
        }
        // A raw foreign unit also publishes only a leaf. The facts-only
        // selector must refuse it rather than reconstruct a package it lacks.
        let parsed = crate::parser::parse_java_source("package q; class UTF_8 {}");
        let mut ambiguous = facts.clone();
        ambiguous.extend_from(crate::resolve::declaration_facts_from_program(
            &parsed.program,
        ));
        assert!(selected(OWNER, &ambiguous).is_none());

        // Actual original binding and duplicate-owner normalization can retain
        // qualified identities. An independently resolved foreign owner then
        // does not veto the native metadata owner with the same leaf.
        for (native_source, foreign_source, qualified) in [
            (
                "package java.nio.charset; class Charset {}",
                "package q; class Charset {}",
                "q.Charset",
            ),
            (
                "package sun.nio.cs; class UTF_8 {}",
                "package q; class UTF_8 {}",
                "q.UTF_8",
            ),
        ] {
            let mut native = crate::parser::parse_java_source(native_source);
            let mut foreign = crate::parser::parse_java_source(foreign_source);
            let _receipt = crate::original_string_type_binding::bind_raw_units_with_receipt(&mut [
                (&mut native.program, native_source),
                (&mut foreign.program, foreign_source),
            ])
            .unwrap();
            crate::prepare_program_after_parse(&mut native.program, native_source);
            crate::prepare_program_after_parse(&mut foreign.program, foreign_source);
            crate::qualify_duplicate_program_type_names(&mut [
                &mut native.program,
                &mut foreign.program,
            ]);
            assert_eq!(foreign.program.types[0].name, qualified);
            let resolved = crate::resolve::resolve_program(&foreign.program, foreign.diagnostics);
            assert!(
                resolved
                    .facts
                    .type_capability_overrides
                    .iter()
                    .any(|row| row.provenance == FactProvenance::ParsedSource
                        && row.type_name == qualified)
            );
            let mut unrelated = facts.clone();
            unrelated.extend_from(resolved.facts);
            assert!(
                selected(OWNER, &unrelated).is_some(),
                "resolved {qualified}"
            );
        }
    }
}
