//! Names of exact emitted SOURCE declarations, replayed against their originals.
//!
//! This is membership evidence only. In particular it establishes no loader,
//! module, initialization state, executable constructor or class-loading ability.
//! A deployment profile must independently justify any origin assigned to these
//! names. Local/anonymous wire names are deliberately outside this receipt.
use crate::{
    facts::FactSet,
    java_ir::{Member, Program, TypeDecl},
    original_java_authority::OriginalDeclarationId,
    original_string_type_binding::PreparedOriginalTypeUnits,
    source_emission::SourceEmissionPlan,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

#[derive(Clone, Debug, Default)]
pub(crate) struct SourceOriginMembership {
    // Aliases are captured only from the same authenticated current owner;
    // final emission must not reconstruct them from binary-name spelling.
    binary_aliases: BTreeMap<String, BTreeSet<String>>,
}

fn declarations(program: &Program) -> Vec<&TypeDecl> {
    fn visit<'a>(owner: &'a TypeDecl, out: &mut Vec<&'a TypeDecl>) {
        out.push(owner);
        for member in &owner.members {
            if let Member::Type(child) = member {
                visit(child, out);
            }
        }
    }
    let mut out = Vec::new();
    for owner in &program.types {
        visit(owner, &mut out);
    }
    out
}

fn original_owner<'a>(program: &'a Program, id: &OriginalDeclarationId) -> Option<&'a TypeDecl> {
    let mut found = declarations(program).into_iter().filter(|owner| {
        owner
            .source_names
            .as_ref()
            .and_then(|names| names.original_declaration.as_ref())
            == Some(id)
            && id.matches_type_declaration(owner)
    });
    let owner = found.next()?;
    found.next().is_none().then_some(owner)
}

impl SourceOriginMembership {
    pub(crate) fn from_current_namespace(
        namespace: &Program,
        prepared: &PreparedOriginalTypeUnits,
        emission: &SourceEmissionPlan,
        facts: &FactSet,
    ) -> Result<Self, String> {
        // Validate the complete prepared namespace once, never a per-file
        // subset or a selected name table assembled by the caller.
        if !prepared.matches_current_declaration_census(namespace) {
            return Err("SOURCE origin membership requires the complete current prepared declaration census".into());
        }
        let effective = crate::effective_facts::EffectiveFacts::new(facts);
        let mut units = Vec::<(Arc<str>, crate::parser::ParsedProgram)>::new();
        let mut canonical_names = BTreeSet::new();
        let mut declared_binary_names = BTreeSet::new();
        let mut selected = Self::default();
        for current in declarations(namespace) {
            let Some(names) = current.source_names.as_ref() else {
                // These require their own original local/anonymous receipts,
                // not a guessed binary spelling derived from a wire name.
                continue;
            };
            if !canonical_names.insert(names.canonical.as_str())
                || !declared_binary_names.insert(names.binary.as_str())
            {
                return Err("duplicate SOURCE origin canonical or binary declaration name".into());
            }
            if !emission.contains_exact_named_declaration(current) {
                // An absent summary declaration grants nothing. A name already
                // published for emission cannot hide an invalid current owner
                // by declining the exact-identity check.
                if emission.rust_owner(&names.canonical).is_some()
                    || emission.rust_owner(&names.binary).is_some()
                {
                    return Err("emitted SOURCE origin owner differs from its published declaration identity".into());
                }
                continue;
            }
            let id = current
                .original_declaration
                .as_ref()
                .ok_or("emitted SOURCE origin owner has no original declaration identity")?;
            let text = id.original_source_arc();
            let position =
                if let Some(position) = units.iter().position(|(source, _)| source == &text) {
                    position
                } else {
                    let parsed = crate::parser::parse_java_source(&text);
                    if parsed.diagnostics.has_errors() {
                        return Err("SOURCE origin original unit cannot be parsed".into());
                    }
                    units.push((text, parsed));
                    units.len() - 1
                };
            let original = original_owner(&units[position].1.program, id)
                .ok_or("SOURCE origin owner is not a unique original named declaration")?;
            if original.source_names.as_ref() != Some(names) || original.kind != current.kind {
                return Err("SOURCE origin names or declaration kind differ from their original declaration".into());
            }
            // A selected foreign backend is not the emitted SOURCE carrier.
            // Exclude only that owner, so an unrelated mapped declaration does
            // not erase valid membership evidence for the rest of the packet.
            // Builtin aliases alone do not veto parsed SOURCE String/Object.
            if [
                current.name.as_str(),
                names.canonical.as_str(),
                names.binary.as_str(),
            ]
            .into_iter()
            .any(|owner| crate::native_jdk_string::replacement_backend_selected(owner, &effective))
            {
                continue;
            }
            selected.binary_aliases.insert(
                names.binary.clone(),
                [
                    current.name.clone(),
                    names.canonical.clone(),
                    names.binary.clone(),
                ]
                .into_iter()
                .collect(),
            );
        }
        Ok(selected)
    }

    pub(crate) fn binary_names(&self) -> impl Iterator<Item = &str> {
        self.binary_aliases.keys().map(String::as_str)
    }

    /// Recheck the accepted owner's exact aliases against final selected
    /// emission facts, which may have changed since namespace publication.
    /// This can revoke evidence, never add names or infer another backend's
    /// loader/module identity. The raw inventory remains immutable.
    pub(crate) fn binary_names_for_facts<'a>(
        &'a self,
        facts: &'a FactSet,
    ) -> impl Iterator<Item = &'a str> + 'a {
        let effective = crate::effective_facts::EffectiveFacts::new(facts);
        self.binary_aliases
            .iter()
            .filter(move |(_, aliases)| {
                !aliases.iter().any(|owner| {
                    crate::native_jdk_string::replacement_backend_selected(owner, &effective)
                })
            })
            .map(|(binary, _)| binary.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::original_string_type_binding::{PreparedNamespaceMerge, PreparedOriginalTypeReplay};

    fn prepared(sources: &[&str]) -> (Program, Vec<Program>, PreparedOriginalTypeReplay) {
        let mut units = sources
            .iter()
            .map(|source| {
                let parsed = crate::parser::parse_java_source(source);
                assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
                parsed.program
            })
            .collect::<Vec<_>>();
        let census = crate::original_string_type_binding::bind_raw_units_with_receipt(
            &mut units
                .iter_mut()
                .zip(sources)
                .map(|(unit, source)| (unit, *source))
                .collect::<Vec<_>>(),
        )
        .expect("actual original declaration binding");
        for (unit, source) in units.iter_mut().zip(sources) {
            crate::prepare_program_after_parse(unit, source);
        }
        {
            let mut programs = units.iter_mut().collect::<Vec<_>>();
            crate::qualify_duplicate_program_type_names(&mut programs);
            let binders = crate::scoped_type_parameters::BinderCatalog::collect_many(&mut programs);
            for program in &mut programs {
                assert!(binders.normalize(program).is_empty());
            }
            crate::resolve::normalize_native_optional_units(&mut programs);
        }
        let mut namespace = Program::default();
        for unit in &units {
            crate::merge_program_context(&mut namespace, unit.clone());
        }
        let receipt = census
            .seal_prepared(
                &namespace,
                &units.iter().collect::<Vec<_>>(),
                PreparedNamespaceMerge::Empty,
            )
            .expect("complete controlled original namespace publication");
        (namespace, units, receipt)
    }

    #[test]
    fn membership_uses_exact_emission_and_original_nested_binary_names_without_constructor_authority()
     {
        let (namespace, units, receipt) = prepared(&[
            "package p; public class Outer { private Outer(int x) {} private static class Inner { private Inner(int x) {} } interface Contract {} }",
            "package q; class SummaryOnly {}",
        ]);
        let mut emission = SourceEmissionPlan::default();
        emission.add_program(&units[0]);
        let membership = SourceOriginMembership::from_current_namespace(
            &namespace,
            &receipt,
            &emission,
            &crate::stdlib::rust_stdlib_signature_facts(),
        )
        .unwrap();
        assert_eq!(
            membership.binary_names().collect::<Vec<_>>(),
            ["p.Outer", "p.Outer$Contract", "p.Outer$Inner"]
        );
        assert!(
            SourceOriginMembership::default()
                .binary_names()
                .next()
                .is_none()
        );
        assert!(
            SourceOriginMembership::from_current_namespace(
                &namespace,
                &receipt,
                &SourceEmissionPlan::default(),
                &FactSet::default(),
            )
            .unwrap()
            .binary_names()
            .next()
            .is_none()
        );
    }

    #[test]
    fn membership_rejects_omitted_duplicate_changed_and_transplanted_namespace_owners() {
        let (namespace, units, receipt) = prepared(&[
            "package p; class A {} class B {}",
            "package q; class Other {}",
        ]);
        let mut emission = SourceEmissionPlan::default();
        emission.add_program(&units[0]);
        for changed in [
            {
                let mut changed = namespace.clone();
                changed.types.pop();
                changed
            },
            {
                let mut changed = namespace.clone();
                changed.types.push(changed.types[0].clone());
                changed
            },
            {
                let mut changed = namespace.clone();
                changed.types[0].source_names.as_mut().unwrap().binary = "p.Invented".into();
                changed
            },
            {
                let mut changed = namespace.clone();
                let span = changed.types[0].span;
                changed.types[0].span = crate::diagnostics::Span::new(span.start() + 1, span.end());
                changed
            },
            {
                let mut changed = namespace.clone();
                changed.types[0].kind = crate::java_ir::TypeKind::Interface;
                changed
            },
        ] {
            assert!(
                SourceOriginMembership::from_current_namespace(
                    &changed,
                    &receipt,
                    &emission,
                    &FactSet::default(),
                )
                .is_err()
            );
        }
        assert!(
            SourceOriginMembership::from_current_namespace(
                &units[0],
                &receipt,
                &emission,
                &FactSet::default(),
            )
            .is_err(),
            "one emitted unit is not the complete prepared namespace"
        );
        let (foreign, _, _) = prepared(&[
            "package p; class A { int different; } class B {}",
            "package q; class Other {}",
        ]);
        assert!(
            SourceOriginMembership::from_current_namespace(
                &foreign,
                &receipt,
                &emission,
                &FactSet::default(),
            )
            .is_err(),
            "same spelling cannot borrow another original owner"
        );
    }

    #[test]
    fn selected_foreign_backends_gain_no_source_membership_and_do_not_veto_other_owners() {
        let (namespace, units, receipt) = prepared(&["package p; class A {} class B {}"]);
        let mut emission = SourceEmissionPlan::default();
        emission.add_program(&units[0]);
        let mut facts = crate::stdlib::rust_stdlib_signature_facts();
        facts
            .external_crate_type_mapping_facts
            .push(crate::facts::ExternalCrateTypeMappingFact {
                type_name: "p.A".into(),
                rust_type_name: "ForeignA".into(),
                reference_identity_method: None,
                provenance: crate::facts::FactProvenance::UserOverride,
            });
        assert_eq!(SourceOriginMembership::from_current_namespace(
            &namespace, &receipt, &emission, &facts,
        ).unwrap().binary_names().collect::<Vec<_>>(), ["p.B"]);
        let (namespace, units, receipt) = prepared(&["class String {} class Object {}"]);
        let mut emission = SourceEmissionPlan::default();
        emission.add_program(&units[0]);
        assert_eq!(
            SourceOriginMembership::from_current_namespace(
                &namespace,
                &receipt,
                &emission,
                &crate::stdlib::rust_stdlib_signature_facts(),
            )
            .unwrap()
            .binary_names()
            .collect::<Vec<_>>(),
            ["Object", "String"]
        );
    }

    #[test]
    fn named_java_package_membership_is_not_an_app_loader_or_native_jdk_origin_receipt() {
        let (namespace, units, receipt) = prepared(&["package java.lang; class String {}"]);
        let mut emission = SourceEmissionPlan::default();
        emission.add_program(&units[0]);
        assert_eq!(
            SourceOriginMembership::from_current_namespace(
                &namespace,
                &receipt,
                &emission,
                &FactSet::default(),
            )
            .unwrap()
            .binary_names()
            .collect::<Vec<_>>(),
            ["java.lang.String"]
        );
        // No API in this receipt assigns a loader/module or native operation.
        // The ordinary-classpath origin consumer must refuse this source row.
    }

    #[test]
    fn final_facts_revoke_only_the_owner_with_an_authenticated_selected_backend_alias() {
        let (namespace, units, receipt) =
            prepared(&["package p; class Outer { static class Inner {} } class Other {}"]);
        let mut emission = SourceEmissionPlan::default();
        emission.add_program(&units[0]);
        let membership = SourceOriginMembership::from_current_namespace(
            &namespace,
            &receipt,
            &emission,
            &FactSet::default(),
        )
        .unwrap();
        let inventory = ["p.Other", "p.Outer", "p.Outer$Inner"];
        assert_eq!(membership.binary_names().collect::<Vec<_>>(), inventory);
        assert_eq!(
            membership
                .binary_names_for_facts(&FactSet::default())
                .collect::<Vec<_>>(),
            inventory
        );
        let aliases = membership.binary_aliases.get("p.Outer$Inner").unwrap();
        assert!(aliases.contains("p.Outer.Inner"));
        assert!(aliases.contains("p.Outer$Inner"));
        // Include the actual current owner spelling as well as canonical and
        // binary names, without assuming the preparation phase's chosen alias.
        for owner in aliases {
            let mut final_facts = FactSet::default();
            final_facts.external_crate_type_mapping_facts.push(
                crate::facts::ExternalCrateTypeMappingFact {
                    type_name: owner.clone(),
                    rust_type_name: "ForeignInner".into(),
                    reference_identity_method: None,
                    provenance: crate::facts::FactProvenance::UserOverride,
                },
            );
            assert_eq!(
                membership
                    .binary_names_for_facts(&final_facts)
                    .collect::<Vec<_>>(),
                ["p.Other", "p.Outer"],
                "selected alias {owner}"
            );
            assert_eq!(
                membership.binary_names().collect::<Vec<_>>(),
                inventory,
                "final selection may not mutate the source provenance inventory"
            );
        }
    }

    #[test]
    fn owning_single_and_batch_entries_preserve_origin_before_local_capture_augmentation() {
        const SOURCE: &str = r#"
package p;
class CaptureOrigin {
    static Object make(final int value) {
        class Local { int read() { return value; } }
        return new Local();
    }
}
"#;
        let (namespace, _, receipt) = prepared(&[SOURCE]);
        let symbols = crate::resolve::source_symbols_from_prepared_original_types(
            &namespace,
            Arc::clone(&receipt),
        )
        .unwrap();
        let facts = crate::effective_external_facts_with_stdlib(&FactSet::default(), None);
        let resolved = crate::resolve::resolve_prepared_program_with_source_symbols_and_facts(
            &namespace,
            crate::diagnostics::DiagnosticBag::new(),
            &symbols,
            &facts,
        );
        let augmented =
            crate::program_with_synthetic_local_capture_types(resolved.program, &resolved.facts);
        let local_wires = augmented
            .types
            .iter()
            .filter(|owner| {
                !namespace
                    .types
                    .iter()
                    .any(|original| original.name == owner.name)
            })
            .map(|owner| owner.name.clone())
            .collect::<Vec<_>>();
        assert!(
            !local_wires.is_empty(),
            "the real capture producer must add a derived analysis type"
        );
        assert!(
            !receipt.matches_current_declaration_census(&augmented),
            "a derived analysis namespace is not the original declaration census"
        );

        let single = crate::translate_source(SOURCE);
        let batch = crate::translate_batch_sources_with_context_sources_and_summary_sources(
            &[crate::BatchSource::new("p/CaptureOrigin.java", SOURCE)],
            &[],
            &[],
            false,
            &FactSet::default(),
        );
        assert_eq!(batch.len(), 1);
        for (rust, diagnostics) in std::iter::once((&single.rust, &single.diagnostics))
            .chain(batch.iter().map(|unit| (&unit.rust, &unit.diagnostics)))
        {
            assert!(
                !diagnostics
                    .iter()
                    .any(|diagnostic| diagnostic.code() == "native_source_origin_membership"),
                "the owning entry must validate before adding local analysis copies: {diagnostics:?}"
            );
            assert!(
                rust.contains(
                    "\"p.CaptureOrigin\" => Some(JavaRuntimeClassOrigin::Jdk19UnnamedApp),"
                ),
                "the original emitted owner retains its source origin arm: {rust}"
            );
            for wire in &local_wires {
                assert!(
                    !rust.contains(&format!(
                        "{wire:?} => Some(JavaRuntimeClassOrigin::Jdk19UnnamedApp),"
                    )),
                    "a derived local wire must not acquire a guessed source origin arm: {wire}"
                );
            }
        }
    }
}
