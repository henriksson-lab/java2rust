//! Original-unit native ancestry and consumed, non-emitting provider plans.
//! No merged-import inference and no executable adapter without ownership proof.
use crate::{
    facts::FactSet,
    instantiated_native_ancestry::{BoundHierarchy, BoundType, NativeParent},
    java_ir::{JavaType, Member, Program, TypeDecl, TypeKind},
    java_signature::JavaCallableKey,
    storage_strategy::StoragePlacement,
    usage::UsageFacts,
};
use std::hash::{Hash, Hasher};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SourceSpliteratorAncestryFact {
    /// Stable canonical original declaration identity, never a short nested
    /// spelling captured before resolver qualification.
    pub owner: String,
    pub original_owner: String,
    pub original_unit_digest: u64,
    pub declaration_digest: u64,
    /// Instantiated scoped BoundType items retain BinderIds; no string T map.
    pub source_template: BoundType,
    pub native_parents: Vec<NativeParent>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DeclaredNativeOutcome {
    Native,
    NoNativeProof,
    Rejected,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SourceSpliteratorDeclaration {
    pub original_owner: String,
    pub original_unit_digest: u64,
    pub declaration_digest: u64,
    pub outcome: DeclaredNativeOutcome,
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SourceSpliteratorAncestryFacts {
    /// Includes EVERY declaration, including plain/rejected owner updates.
    pub(crate) declarations: std::collections::BTreeMap<String, SourceSpliteratorDeclaration>,
    pub(crate) origins: Vec<SourceSpliteratorAncestryFact>,
    /// Structured tombstones propagate BEFORE merging any positive origins.
    pub(crate) blocked_owners: std::collections::BTreeSet<String>,
    pub(crate) blocked_original_owners: std::collections::BTreeSet<String>,
    pub(crate) rejections: Vec<String>,
}
impl SourceSpliteratorAncestryFacts {
    pub(crate) fn extend_from(&mut self, other: Self) {
        // Tombstones and declaration changes precede ALL positive origins.
        self.blocked_owners.extend(other.blocked_owners);
        self.blocked_original_owners
            .extend(other.blocked_original_owners);
        for (owner, incoming) in &other.declarations {
            if let Some(old) = self.declarations.get(owner) {
                if old != incoming {
                    self.blocked_owners.insert(owner.clone());
                    self.blocked_original_owners
                        .insert(old.original_owner.clone());
                    self.blocked_original_owners
                        .insert(incoming.original_owner.clone());
                    self.rejections
                        .push(format!("conflicting original-unit declaration for {owner}"));
                }
            } else {
                self.declarations.insert(owner.clone(), incoming.clone());
            }
            if incoming.outcome == DeclaredNativeOutcome::Rejected {
                self.blocked_owners.insert(owner.clone());
                self.blocked_original_owners
                    .insert(incoming.original_owner.clone());
            }
        }
        self.origins.retain(|old| {
            !self.blocked_owners.contains(&old.owner)
                && !self.blocked_original_owners.contains(&old.original_owner)
                && self
                    .declarations
                    .get(&old.owner)
                    .is_some_and(|d| d.outcome == DeclaredNativeOutcome::Native)
        });
        for incoming in other.origins {
            if self.blocked_owners.contains(&incoming.owner)
                || self
                    .blocked_original_owners
                    .contains(&incoming.original_owner)
                || !other.declarations.get(&incoming.owner).is_some_and(|d| {
                    d.outcome == DeclaredNativeOutcome::Native
                        && d.original_owner == incoming.original_owner
                        && d.original_unit_digest == incoming.original_unit_digest
                        && d.declaration_digest == incoming.declaration_digest
                })
            {
                continue;
            }
            if !self.origins.contains(&incoming) {
                self.origins.push(incoming);
            }
        }
        self.rejections.extend(other.rejections);
    }
}
fn digest(text: &str) -> u64 {
    let mut state = std::collections::hash_map::DefaultHasher::new();
    text.hash(&mut state);
    state.finish()
}
fn original_owner(ty: &TypeDecl, parent: &str) -> String {
    ty.source_names
        .as_ref()
        .map(|n| n.canonical.clone())
        .unwrap_or_else(|| {
            if parent.is_empty() || ty.name.contains('.') {
                ty.name.clone()
            } else {
                format!("{parent}.{}", ty.name)
            }
        })
}
/// Called only while ALL original Programs still have their separate imports.
/// This copies witnesses, never changes a MethodDecl/JavaCallableKey or AST.
pub(crate) fn collect_original_units(units: &[&Program]) -> SourceSpliteratorAncestryFacts {
    let mut output = SourceSpliteratorAncestryFacts::default();
    let (hierarchy, rejected_owners) = BoundHierarchy::bind_original_units_partial(units);
    for (owner, reason) in rejected_owners {
        output.blocked_original_owners.insert(owner.clone());
        output.rejections.push(format!(
            "{owner} native ancestry binding declined: {reason:?}"
        ));
    }
    fn visit(
        ty: &TypeDecl,
        parent: &str,
        unit_digest: u64,
        hierarchy: &BoundHierarchy,
        output: &mut SourceSpliteratorAncestryFacts,
    ) {
        let key = original_owner(ty, parent);
        let declaration_digest = digest(&format!("{ty:?}"));
        let mut outcome = DeclaredNativeOutcome::NoNativeProof;
        if output.blocked_original_owners.contains(&key) {
            outcome = DeclaredNativeOutcome::Rejected;
            output.blocked_owners.insert(key.clone());
        } else {
            match hierarchy.source_template(&key).and_then(|actual| {
                hierarchy
                    .instantiated_native_parents(actual.clone())
                    .map(|parents| (actual, parents))
            }) {
                Ok((source_template, native_parents)) if !native_parents.is_empty() => {
                    outcome = DeclaredNativeOutcome::Native;
                    output.origins.push(SourceSpliteratorAncestryFact {
                        owner: key.clone(),
                        original_owner: key.clone(),
                        original_unit_digest: unit_digest,
                        declaration_digest,
                        source_template,
                        native_parents,
                    })
                }
                Ok(_) => {}
                Err(reason) => {
                    outcome = DeclaredNativeOutcome::Rejected;
                    output.blocked_owners.insert(key.clone());
                    output.blocked_original_owners.insert(key.clone());
                    output
                        .rejections
                        .push(format!("{} native ancestry declined: {reason:?}", ty.name));
                }
            }
        }
        let declaration = SourceSpliteratorDeclaration {
            original_owner: key.clone(),
            original_unit_digest: unit_digest,
            declaration_digest,
            outcome,
        };
        if let Some(previous) = output.declarations.insert(key.clone(), declaration.clone())
            && previous != declaration
        {
            output.blocked_owners.insert(key.clone());
            output.blocked_original_owners.insert(key.clone());
            output
                .rejections
                .push(format!("conflicting original-unit declaration for {key}"));
        }
        for member in &ty.members {
            if let Member::Type(nested) = member {
                visit(nested, &key, unit_digest, hierarchy, output)
            }
        }
    }
    for unit in units {
        let unit_digest = digest(&format!("{unit:?}"));
        for ty in &unit.types {
            visit(
                ty,
                unit.package.as_deref().unwrap_or(""),
                unit_digest,
                &hierarchy,
                &mut output,
            )
        }
    }
    output.origins.retain(|origin| {
        !output.blocked_owners.contains(&origin.owner)
            && !output
                .blocked_original_owners
                .contains(&origin.original_owner)
    });
    output
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SpliteratorOperation {
    Advance,
    Bulk,
    Split,
    EstimateSize,
    Characteristics,
    ExactSize,
    HasCharacteristics,
    Comparator,
}
impl SpliteratorOperation {
    fn candidate(self, method: &crate::java_ir::MethodDecl) -> bool {
        use SpliteratorOperation::*;
        let (name, arity) = match self {
            Advance => ("tryAdvance", 1),
            Bulk => ("forEachRemaining", 1),
            Split => ("trySplit", 0),
            EstimateSize => ("estimateSize", 0),
            Characteristics => ("characteristics", 0),
            ExactSize => ("getExactSizeIfKnown", 0),
            HasCharacteristics => ("hasCharacteristics", 1),
            Comparator => ("getComparator", 0),
        };
        method.name == name
            && method.params.len() == arity
            && !method.modifiers.contains(&crate::java_ir::Modifier::Static)
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum OperationCandidateSelection {
    Unselected { reason: String },
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SourceSpliteratorOperationCandidate {
    pub operation: SpliteratorOperation,
    pub declaration: JavaCallableKey,
    pub return_type: JavaType,
    pub params: Vec<JavaType>,
    pub mutates_receiver: bool,
    pub selection: OperationCandidateSelection,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum SourceSpliteratorPlanReadiness {
    /// Even a root-class canonical header certificate is not an executable
    /// protocol-operation/constructor/item-restorer certificate.
    PendingProtocolAdapter,
    PendingInheritedCopy,
    MissingInitialStorage,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SourceSpliteratorProtocolPlan {
    /// Current resolved engine owner; separate from original witness key.
    pub owner: String,
    pub ancestry: SourceSpliteratorAncestryFact,
    pub current_storage: StoragePlacement,
    /// A planning obligation only; do not mutate source ABI until certificate
    /// and native-operation conversion participate in the coordinated batch.
    pub proposed_canonical_storage: StoragePlacement,
    pub operations: Vec<SourceSpliteratorOperationCandidate>,
    pub nullable_action_required: bool,
    pub typed_nullable_split_required: bool,
    pub readiness: SourceSpliteratorPlanReadiness,
}
/// Signature/provider inventory CONSUMES original-unit witnesses. Plans remain
/// explicit pending artifacts and cannot be mistaken for an emitted adapter.
/// No parsed source class is admitted from a suffix or merged import table.
pub(crate) fn plan(
    program: &Program,
    facts: &FactSet,
    usage: &UsageFacts,
) -> Vec<SourceSpliteratorProtocolPlan> {
    fn visit<'a>(types: &'a [TypeDecl], out: &mut Vec<&'a TypeDecl>) {
        for ty in types {
            out.push(ty);
            for m in &ty.members {
                if let Member::Type(n) = m {
                    visit(std::slice::from_ref(n), out)
                }
            }
        }
    }
    let mut declarations = Vec::new();
    visit(&program.types, &mut declarations);
    let mut plans = Vec::new();
    let symbols = crate::resolve::source_symbols_from_canonical_program(program);
    for ancestry in &facts.source_spliterator_ancestry.origins {
        let current_owner = symbols.source_type_name(&ancestry.original_owner);
        let Some(ty) = declarations.iter().copied().find(|ty| {
            ty.source_names
                .as_ref()
                .is_some_and(|names| names.canonical == ancestry.original_owner)
                || ty.name == current_owner
        }) else {
            continue;
        };
        if !matches!(ty.kind, TypeKind::Class | TypeKind::Record) {
            continue;
        }
        // These are explicitly UNSELECTED source operation candidates. Native
        // typed conformance, overload and override precedence are not proved by
        // name/arity. No executable adapter can consume this plan yet.
        let mut methods = ty
            .members
            .iter()
            .filter_map(|m| match m {
                Member::Method(method) => Some((ty, method)),
                _ => None,
            })
            .collect::<Vec<_>>();
        for inherited in
            crate::inherited_members::inherited_instance_method_refs_for_type(ty, program)
        {
            methods.push((inherited.declaring_ty(), inherited.method()));
        }
        let mut operations = Vec::new();
        for operation in [
            SpliteratorOperation::Advance,
            SpliteratorOperation::Bulk,
            SpliteratorOperation::Split,
            SpliteratorOperation::EstimateSize,
            SpliteratorOperation::Characteristics,
            SpliteratorOperation::ExactSize,
            SpliteratorOperation::HasCharacteristics,
            SpliteratorOperation::Comparator,
        ] {
            for (declaring, method) in &methods {
                if !operation.candidate(method) {
                    continue;
                }
                operations.push(SourceSpliteratorOperationCandidate {
                    operation,
                    declaration: JavaCallableKey::source_method_for_type(declaring, method),
                    return_type: method.return_type.clone(),
                    params: method.params.iter().map(|p| p.ty.clone()).collect(),
                    selection:OperationCandidateSelection::Unselected { reason:"name/arity candidate only; typed signature and override precedence require adapter certificate".into() },
                    mutates_receiver: usage
                        .source_method_usage(declaring, method)
                        .is_some_and(|u| u.mutates_self()),
                });
            }
        }
        let current = facts.storage_strategies.facts(&ty.name);
        let proposed = current
            .cloned()
            .map(|s| s.with_locally_aliased(true).placement())
            .unwrap_or_default();
        let readiness = if current.is_none() {
            SourceSpliteratorPlanReadiness::MissingInitialStorage
        } else if ty.extends.is_some() {
            SourceSpliteratorPlanReadiness::PendingInheritedCopy
        } else {
            SourceSpliteratorPlanReadiness::PendingProtocolAdapter
        };
        plans.push(SourceSpliteratorProtocolPlan {
            owner: ty.name.clone(),
            ancestry: ancestry.clone(),
            current_storage: facts.storage_placement_for(&ty.name),
            proposed_canonical_storage: proposed,
            operations,
            nullable_action_required: true,
            typed_nullable_split_required: true,
            readiness,
        });
    }
    plans
}

#[cfg(test)]
mod tests {
    use super::*;
    fn published(source: &str) -> SourceSpliteratorAncestryFacts {
        let parsed = crate::parser::parse_java_source(source);
        collect_original_units(&[&parsed.program])
    }
    fn native() -> SourceSpliteratorAncestryFacts {
        published("import java.util.Spliterator; interface Source extends Spliterator<String> {}")
    }
    #[test]
    fn source_spliterator_origin_merge_plain_update_cannot_resurrect_native() {
        let original = native();
        assert_eq!(original.origins.len(), 1);
        let plain = published("interface Source {}");
        assert!(plain.origins.is_empty());
        assert!(plain.declarations.contains_key("Source"));
        for (mut first, second) in [(original.clone(), plain.clone()), (plain, original.clone())] {
            first.extend_from(second);
            assert!(first.origins.is_empty());
            assert!(first.blocked_owners.contains("Source"));
            first.extend_from(original.clone());
            assert!(first.origins.is_empty());
        }
    }
    #[test]
    fn source_spliterator_origin_merge_structured_tombstone_precedes_origins() {
        let original = native();
        let mut rejected = SourceSpliteratorAncestryFacts::default();
        rejected.blocked_owners.insert("Source".into());
        rejected.blocked_original_owners.insert("Source".into());
        for (mut first, second) in [
            (original.clone(), rejected.clone()),
            (rejected, original.clone()),
        ] {
            first.extend_from(second);
            assert!(first.origins.is_empty());
            first.extend_from(original.clone());
            assert!(first.origins.is_empty());
        }
    }

    #[test]
    fn source_spliterator_origin_collection_rejects_conflicts_in_one_context() {
        let native = crate::parser::parse_java_source(
            "import java.util.Spliterator; interface Source extends Spliterator<String> {}",
        )
        .program;
        let plain = crate::parser::parse_java_source("interface Source {}").program;
        for units in [vec![&native, &plain], vec![&plain, &native]] {
            let facts = collect_original_units(&units);
            assert!(facts.origins.is_empty());
            assert!(facts.blocked_owners.contains("Source"));
        }
    }
    #[test]
    fn source_spliterator_planning_consumes_inherited_operation_without_activating_abi() {
        let parsed = crate::parser::parse_java_source(
            "import java.util.Spliterator; import java.util.Comparator; class State { int position; public long estimateSize(){return position;} public int characteristics(){return 0;} public Comparator<String> getComparator(){return null;} } abstract class Source extends State implements Spliterator<String> {}",
        );
        let ancestry = collect_original_units(&[&parsed.program]);
        assert_eq!(ancestry.origins.len(), 1);
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        let semantic = crate::semantic_analysis::analyze_program(
            &resolved.program,
            &resolved.facts,
            &FactSet::default(),
        );
        let mut facts = semantic.facts;
        facts.source_spliterator_ancestry = ancestry;
        facts.storage_strategies = crate::storage_strategy::plan_storage_strategies_from_facts(
            &resolved.program,
            &semantic.usage,
            &facts,
        );
        let before = facts.storage_strategies.clone();
        let plans = plan(&resolved.program, &facts, &semantic.usage);
        assert_eq!(plans.len(), 1);
        assert_eq!(
            plans[0].readiness,
            SourceSpliteratorPlanReadiness::PendingInheritedCopy
        );
        assert!(plans[0].proposed_canonical_storage.shared());
        assert!(plans[0].nullable_action_required && plans[0].typed_nullable_split_required);
        assert!(
            plans[0]
                .operations
                .iter()
                .any(|op| op.operation == SpliteratorOperation::Comparator)
        );
        assert!(
            plans[0]
                .operations
                .iter()
                .all(|op| matches!(op.selection, OperationCandidateSelection::Unselected { .. }))
        );
        assert_eq!(
            facts.storage_strategies, before,
            "planning never authorizes a new canonical owner or emitted protocol ABI"
        );
    }
}

#[cfg(test)]
mod nested_source_owner_tests {
    use super::*;
    #[test]
    fn source_spliterator_original_source_item_retains_its_typed_witness() {
        let source = "package example; import java.util.Spliterator; class Family { interface Provider {} static class State { long position; } abstract static class Objects extends State implements Spliterator<Provider> {} }";
        let mut parsed = crate::parser::parse_java_source(source);
        crate::prepare_program_after_parse(&mut parsed.program, source);
        let ancestry = collect_original_units(&[&parsed.program]);
        assert_eq!(ancestry.origins.len(), 1);
        let parent = ancestry.origins[0]
            .native_parents
            .iter()
            .find(|parent| parent.facet == crate::instantiated_native_ancestry::NativeFacet::Object)
            .unwrap();
        assert_eq!(
            crate::instantiated_native_ancestry::native_parent_java_type(
                parent,
                &Default::default()
            )
            .unwrap(),
            JavaType::Named {
                name: "java.util.Spliterator".into(),
                args: vec![JavaType::Named {
                    name: "example.Family.Provider".into(),
                    args: vec![],
                }]
            }
        );
    }

    #[test]
    fn source_spliterator_prepared_nested_family_survives_resolver_qualification() {
        let source = "package example; import java.util.Spliterator; class Family { static class State { long position; public long estimateSize(){return position;} public int characteristics(){return 0;} } abstract static class Objects extends State implements Spliterator<String> {} abstract static class Ints extends State implements Spliterator.OfInt {} abstract static class Longs extends State implements Spliterator.OfLong {} abstract static class Doubles extends State implements Spliterator.OfDouble {} }";
        let mut parsed = crate::parser::parse_java_source(source);
        crate::prepare_program_after_parse(&mut parsed.program, source);
        let ancestry = collect_original_units(&[&parsed.program]);
        assert_eq!(ancestry.origins.len(), 4, "{ancestry:?}");
        assert!(
            ancestry
                .origins
                .iter()
                .all(|a| a.owner.starts_with("example.Family."))
        );
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        let semantic = crate::semantic_analysis::analyze_program(
            &resolved.program,
            &resolved.facts,
            &FactSet::default(),
        );
        let mut facts = semantic.facts;
        facts.source_spliterator_ancestry = ancestry;
        facts.storage_strategies = crate::storage_strategy::plan_storage_strategies_from_facts(
            &resolved.program,
            &semantic.usage,
            &facts,
        );
        let plans = plan(&resolved.program, &facts, &semantic.usage);
        assert_eq!(
            plans.len(),
            4,
            "all original native witnesses must reach their CURRENT resolved nested declaration: {plans:?}"
        );
        assert!(
            plans
                .iter()
                .all(|p| p.owner.starts_with("Family.") || p.owner.starts_with("example.Family."))
        );
        assert!(
            plans
                .iter()
                .all(|p| p.readiness == SourceSpliteratorPlanReadiness::PendingInheritedCopy)
        );
    }
}
