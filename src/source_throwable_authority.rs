//! Original TYPE ancestry is separate from SOURCE storage or bridge permission.
//! This module publishes no demand, conversion, factory or erased-owner facet.
use crate::{
    facts::FactSet,
    java_ir::{JavaType, Member, Modifier, Program, SourceTypeNames, TypeDecl, TypeKind},
    original_java_authority::{OriginalDeclarationId, OriginalHierarchySelectedOwner},
    original_string_type_binding::PreparedOriginalTypeReplay,
    source_emission::SourceEmissionPlan,
};

#[derive(Clone, Debug, PartialEq, Eq)]
struct Header {
    names: SourceTypeNames,
    wire: String,
    kind: TypeKind,
    parameters: Vec<String>,
    bounds: Vec<Option<JavaType>>,
    modifiers: Vec<Modifier>,
    extends: Option<String>,
    implements: Vec<String>,
    permits: Vec<String>,
}
impl Header {
    fn of(ty: &TypeDecl) -> Option<Self> {
        let names = ty.source_names.as_ref()?;
        if !names
            .original_declaration
            .as_ref()?
            .matches_type_declaration(ty)
        {
            return None;
        }
        Some(Self {
            names: names.clone(),
            wire: ty.name.clone(),
            kind: ty.kind,
            parameters: ty.type_params.clone(),
            bounds: ty.type_param_bounds.clone(),
            modifiers: ty.modifiers.clone(),
            extends: ty.extends.clone(),
            implements: ty.implements.clone(),
            permits: ty.permits.clone(),
        })
    }
}

/// A replayed original superclass chain only. It does not certify Send, an
/// original owning header, executable body, factory, cast or error conversion.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SourceThrowableAncestryProof {
    chain: Vec<Header>,
    terminal: String,
}
impl SourceThrowableAncestryProof {
    pub(crate) fn owner(&self) -> &str {
        &self.chain[0].wire
    }
    pub(crate) fn owners(&self) -> impl Iterator<Item = &str> {
        self.chain.iter().map(|header| header.wire.as_str())
    }
    pub(crate) fn native_binary_name(&self) -> &str {
        &self.terminal
    }
    pub(crate) fn current(
        &self,
        current: &Program,
        prepared: Option<&PreparedOriginalTypeReplay>,
        emission: Option<&SourceEmissionPlan>,
        facts: &FactSet,
    ) -> bool {
        plan(current, prepared, emission, facts)
            .iter()
            .any(|proof| proof == self)
    }
}
fn declarations<'a>(types: &'a [TypeDecl], out: &mut Vec<&'a TypeDecl>) {
    for ty in types {
        out.push(ty);
        for member in &ty.members {
            if let Member::Type(child) = member {
                declarations(std::slice::from_ref(child), out);
            }
        }
    }
}
fn original(ty: &TypeDecl) -> Option<&OriginalDeclarationId> {
    ty.source_names.as_ref()?.original_declaration.as_ref()
}
fn unique<'a>(types: &[&'a TypeDecl], id: &OriginalDeclarationId) -> Option<&'a TypeDecl> {
    let mut found = types.iter().copied().filter(|ty| original(ty) == Some(id));
    let first = found.next()?;
    found.next().is_none().then_some(first)
}

pub(crate) fn plan(
    current: &Program,
    prepared: Option<&PreparedOriginalTypeReplay>,
    emission: Option<&SourceEmissionPlan>,
    facts: &FactSet,
) -> Vec<SourceThrowableAncestryProof> {
    let (Some(prepared), Some(emission)) = (prepared, emission) else {
        return vec![];
    };
    if !prepared.matches_current_declaration_census(current) {
        return vec![];
    }
    let Ok(symbols) = crate::resolve::source_symbols_from_prepared_original_types(
        prepared.namespace(),
        std::sync::Arc::clone(prepared),
    ) else {
        return vec![];
    };
    let replay = crate::resolve::resolve_prepared_program_with_source_symbols_and_facts(
        prepared.namespace(),
        crate::diagnostics::DiagnosticBag::new(),
        &symbols,
        facts,
    );
    if replay.diagnostics.has_errors() {
        return vec![];
    }
    let mut actual = vec![];
    declarations(&current.types, &mut actual);
    let mut expected = vec![];
    declarations(&replay.program.types, &mut expected);
    let mut out = Vec::new();
    for candidate in &actual {
        if candidate.kind != TypeKind::Class {
            continue;
        }
        let Some(mut id) = original(candidate).cloned() else {
            continue;
        };
        let mut seen = Vec::new();
        let mut chain = Vec::new();
        let terminal = loop {
            if seen.contains(&id) {
                break None;
            }
            seen.push(id.clone());
            let (Some(ty), Some(saved)) = (unique(&actual, &id), unique(&expected, &id)) else {
                break None;
            };
            let (Some(header), Some(expected_header)) = (Header::of(ty), Header::of(saved)) else {
                break None;
            };
            if header != expected_header
                || ty.kind != TypeKind::Class
                || !ty.type_params.is_empty()
                || !emission.contains_declaration(ty)
            {
                break None;
            }
            let count = usize::from(ty.extends.is_some()) + ty.implements.len();
            let selected = prepared.original_selected_superclass_owner(&header.names, count);
            chain.push(header);
            match selected {
                Some(OriginalHierarchySelectedOwner::Source {
                    canonical,
                    binary,
                    declaration,
                }) => {
                    let Some(parent) = unique(&actual, declaration) else {
                        break None;
                    };
                    if parent.source_names.as_ref().is_none_or(|names| {
                        names.canonical != *canonical || names.binary != *binary
                    }) {
                        break None;
                    }
                    id = declaration.clone();
                }
                Some(OriginalHierarchySelectedOwner::Class {
                    canonical,
                    binary,
                    module,
                }) => {
                    let effective = crate::effective_facts::EffectiveFacts::new(facts);
                    let ty = JavaType::Named {
                        name: canonical.clone(),
                        args: vec![],
                    };
                    if module != "java.base"
                        || canonical != binary
                        || crate::stdlib::jdk_exception_binary_name(canonical)
                            != Some(binary.as_str())
                        || !crate::stdlib::is_known_throwable_carrier_type(canonical)
                        || !effective.native_throwable_reference_carrier(&ty)
                    {
                        break None;
                    }
                    break Some(binary.clone());
                }
                None => break None,
            }
        };
        if let Some(terminal) = terminal {
            out.push(SourceThrowableAncestryProof { chain, terminal });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::original_java_authority::{
        OriginalEncoding, OriginalTypeUnitRole, OwnedOriginalAnalysisRequest,
        VerifiedOriginalEnvironment,
    };
    use crate::original_string_type_binding::{OriginalTypeContextBinding, PreparedNamespaceMerge};

    fn prepared(
        source: &str,
        attributed: bool,
    ) -> (
        Program,
        PreparedOriginalTypeReplay,
        FactSet,
        SourceEmissionPlan,
    ) {
        let mut parsed = crate::parser::parse_java_source(source);
        assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
        let root = std::env::temp_dir().join(format!(
            "source-throwable-authority-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&root).unwrap();
        let file = root.join("P.java");
        std::fs::write(&file, source).unwrap();
        let environment = attributed.then(|| {
            std::sync::Arc::new(
                VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest {
                    jdk_home: "/usr/lib/jvm/java-19-openjdk-amd64".into(),
                    source_files: vec![file.clone()],
                    encoding: OriginalEncoding::Utf8,
                    workspace: root.join("analysis"),
                })
                .unwrap(),
            )
        });
        let context = environment.as_ref().map(|environment| {
            environment
                .type_selection_context(&[(file.clone(), OriginalTypeUnitRole::Primary, &parsed)])
                .unwrap()
        });
        let identities = [(Some(file.as_path()), OriginalTypeUnitRole::Primary)];
        let binding = context.as_ref().map(|context| OriginalTypeContextBinding {
            context,
            units: &identities,
        });
        let receipt = crate::original_string_type_binding::bind_raw_units_with_receipt_and_original_type_context(
            &mut [(&mut parsed.program, source)], binding).unwrap();
        assert!(crate::prepare_program_after_parse(&mut parsed.program, source).is_empty());
        crate::qualify_duplicate_program_type_names(&mut [&mut parsed.program]);
        crate::resolve::normalize_native_optional_units(&mut [&mut parsed.program]);
        let saved = receipt
            .seal_prepared(
                &parsed.program,
                &[&parsed.program],
                PreparedNamespaceMerge::PrimaryInput,
            )
            .unwrap();
        let symbols = crate::resolve::source_symbols_from_prepared_original_types(
            saved.namespace(),
            saved.clone(),
        )
        .unwrap();
        let facts = crate::effective_external_facts_with_stdlib(&FactSet::default(), None);
        let resolved = crate::resolve::resolve_prepared_program_with_source_symbols_and_facts(
            saved.namespace(),
            crate::diagnostics::DiagnosticBag::new(),
            &symbols,
            &facts,
        );
        assert!(
            !resolved.diagnostics.has_errors(),
            "{:?}",
            resolved.diagnostics
        );
        let mut emission = SourceEmissionPlan::default();
        emission.add_program(&resolved.program);
        std::fs::remove_dir_all(root).unwrap();
        (resolved.program, saved, resolved.facts, emission)
    }
    #[test]
    fn exact_original_native_superclass_and_transitive_source_chain_are_replayed() {
        let (program, saved, facts, emission) = prepared(
            "class Base extends Exception{} class Child extends Base{} class Plain{}",
            true,
        );
        let proofs = plan(&program, Some(&saved), Some(&emission), &facts);
        let base = proofs
            .iter()
            .find(|proof| proof.owner() == "Base")
            .expect("real original JDK superclass");
        let child = proofs
            .iter()
            .find(|proof| proof.owner() == "Child")
            .expect("real transitive SOURCE superclass");
        assert_eq!(base.native_binary_name(), "java.lang.Exception");
        assert_eq!(child.owners().collect::<Vec<_>>(), vec!["Child", "Base"]);
        assert!(child.current(&program, Some(&saved), Some(&emission), &facts));
        assert!(!proofs.iter().any(|proof| proof.owner() == "Plain"));
        assert!(plan(&program, None, Some(&emission), &facts).is_empty());
        assert!(plan(&program, Some(&saved), None, &facts).is_empty());
    }
    #[test]
    fn source_shadow_foreign_leaf_and_object_are_not_native_terminals() {
        let (program, saved, facts, emission) = prepared(
            "class Exception{} class ForeignException extends Exception{} class Actual extends java.lang.Exception{} class ObjectChild extends java.lang.Object{}",
            true,
        );
        let proofs = plan(&program, Some(&saved), Some(&emission), &facts);
        assert_eq!(
            proofs.iter().map(|proof| proof.owner()).collect::<Vec<_>>(),
            vec!["Actual"]
        );
        let (program, saved, facts, emission) = prepared(
            "package foreign; class Exception{} class Child extends Exception{}",
            true,
        );
        assert!(plan(&program, Some(&saved), Some(&emission), &facts).is_empty());
    }
    #[test]
    fn parser_ids_and_mutable_facts_cannot_replace_original_type_authority() {
        let (program, saved, mut facts, emission) =
            prepared("class Local extends Exception{}", false);
        facts
            .type_capability_overrides
            .push(crate::facts::TypeCapabilityOverride {
                type_name: "Local".into(),
                copy: None,
                clone: Some(true),
                string_like: None,
                sequence_like: None,
                implements: vec![],
                extends: Some(crate::parser::parse_hierarchy_type("java.lang.Exception")),
                final_type: None,
                object_safe_trait: None,
                provenance: crate::facts::FactProvenance::UserOverride,
            });
        assert!(plan(&program, Some(&saved), Some(&emission), &facts).is_empty());
    }
    #[test]
    fn current_header_emission_census_and_backend_tampering_decline() {
        let (program, saved, facts, emission) = prepared(
            "class Base extends Exception{} class Child extends Base{}",
            true,
        );
        assert_eq!(
            plan(&program, Some(&saved), Some(&emission), &facts).len(),
            2
        );
        let mut changed = program.clone();
        changed.types[0].extends = Some("RuntimeException".into());
        assert!(
            plan(&changed, Some(&saved), Some(&emission), &facts).is_empty(),
            "old parser ID is not unchanged HEADER proof"
        );
        let mut duplicate = program.clone();
        duplicate.types.push(duplicate.types[0].clone());
        assert!(plan(&duplicate, Some(&saved), Some(&emission), &facts).is_empty());
        let mut omitted = program.clone();
        omitted.types.pop();
        assert!(plan(&omitted, Some(&saved), Some(&emission), &facts).is_empty());
        let mut only_child = program.clone();
        only_child.types.retain(|ty| ty.name == "Child");
        let mut missing = SourceEmissionPlan::default();
        missing.add_program(&only_child);
        assert!(
            plan(&program, Some(&saved), Some(&missing), &facts).is_empty(),
            "support-only SOURCE parent cannot supply a retained owner"
        );
        let mut replacement = facts.clone();
        replacement.external_crate_type_mapping_facts.push(
            crate::facts::ExternalCrateTypeMappingFact {
                type_name: "java.lang.Exception".into(),
                rust_type_name: "JavaException".into(),
                reference_identity_method: None,
                provenance: crate::facts::FactProvenance::UserOverride,
            },
        );
        assert!(plan(&program, Some(&saved), Some(&emission), &replacement).is_empty());
    }
}
