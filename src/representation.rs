use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use crate::dependency_mode::DependencyMode;
use crate::effective_facts::EffectiveFacts;
use crate::facts::{FactProvenance, FactSet, HierarchyOverride, HierarchyStrategy};
use crate::java_ir::{
    Block, Expr, JavaType, LambdaBody, Member, Modifier, Program, Stmt, SwitchLabel, TypeDecl,
    TypeKind,
};
pub use crate::object_model::{
    ClosedEnumInferencePolicy, ClosedEnumProof, ClosedEnumProofPolicy,
    HierarchyEdgeDiagnosticOutcome, HierarchyEdgeDiagnosticPolicy,
    HierarchyOverrideApplicationPolicy, HierarchyOverrideRepresentationPolicy,
    HierarchyOverrideValidationPolicy, ObjectHierarchyContext, ObjectHierarchyEdge,
    ObjectHierarchyEdgeDiagnosticInput, ObjectHierarchyEdgeKind, ObjectModelInput,
    ObjectRepresentation, ObjectRepresentationPolicy, ObjectRepresentationRequest,
    ObjectSafetyFactPolicy, ObjectSafetyPolicy, RepresentationDiagnostic,
    RepresentationLookupFallback, RepresentationLookupPolicy,
    closed_enum_inference_policy_with_effective_facts,
    closed_enum_proof_policy_with_effective_facts,
    hierarchy_override_application_policy_with_effective_facts,
    hierarchy_override_validation_policy, object_hierarchy_edge_diagnostic_policy,
    object_hierarchy_edge_representation_policy, object_representation_is_user_closed_enum,
    object_representation_lookup_policy, object_representation_policy_with_effective_facts,
    object_safety_fact_policy_with_effective_facts, plan_object_model_from_input,
};
use crate::slot_shape::DispatchShape;

#[cfg(test)]
thread_local! {
    static SIMPLE_NAME_CATALOG_SCANS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[cfg(test)]
pub(crate) fn take_simple_name_catalog_scan_count() -> usize {
    SIMPLE_NAME_CATALOG_SCANS.with(|count| count.replace(0))
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct RepresentationPlan {
    world_plan: crate::execution_world::WorldPlan,
    native_linked_map_births: Vec<Expr>,
    /// Native primitive array classes exposed through erased Object values.
    /// This is a typed-header policy, independent of Object's own carrier.
    canonical_primitive_arrays: crate::native_primitive_array_policy::NativePrimitiveArrayPolicy,
    world_native_representations: HashMap<String,ObjectRepresentation>,
    source_class_views: BTreeMap<String, crate::source_class_views::ClassViewLayout>,
    pub(crate) native_generic_field_comparable: crate::native_generic_field_comparable::Catalog,
    pub(crate) checked_tree_order_binders: Vec<crate::native_checked_tree_map_field::CheckedTreeOrderBinder>,
    /// Exact canonical/binary source aliases name the emitted declaration.
    /// Ambiguous aliases never justify a representation or storage choice.
    source_type_aliases: HashMap<String, Option<String>>,
    /// Scoped original-source aliases published for this resolved plan. This
    /// is separate from compatibility lookup (which can use simple names).
    prepared_source_aliases: HashMap<String, Option<String>>,
    /// Original identity transported only from the same program admitted by
    /// CurrentPreparedSourceAliases. Parser-attached IDs alone cannot mint it.
    prepared_source_identities: HashMap<String, Option<crate::java_ir::SourceTypeNames>>,
    prepared_source_namespace: Option<(Option<String>, Vec<crate::java_ir::ImportDecl>)>,
    prepared_source_decl_census: HashMap<String, Option<CurrentSourceDeclarationIdentity>>,
    /// Proper-parent view demand minted from the exact current source lease.
    covariant_parent_view_roots: BTreeSet<String>,
    construction_headers: crate::construction_header::ConstructionHeaderPlan,
    /// Signature-finalized late publication for receiver-unobservable empty chains.
    late_empty_headers: HashMap<String, crate::flattened_state_base::LateEmptyHeaderReceipt>,
    /// Completed ordinary construction, distinct from early header birth.
    completed_source_headers: HashMap<String, crate::completed_source_publication::CompletedSourcePublicationReceipt>,
    /// Non-generic namespaces for statics of actual parsed source interfaces.
    source_interface_static_owners: HashMap<String, String>,
    /// Admitted canonical source-reference interfaces; bool selects Arc vs Rc.
    shared_source_interfaces: HashMap<String, bool>,
    pub(crate) hierarchy_products:
        Option<std::sync::Arc<crate::hierarchy_products::HierarchyProductPlan>>,
    /// Solved signature qualifiers, projected into this rendering context.
    /// This is a read-only view of the signature plan, not another solver.
    pub(crate) source_generic_allocations:
        crate::source_generic_allocations::SourceGenericAllocationPlan,
    /// Proven stateless abstract declarations whose instance bodies are
    /// materialized on concrete descendants, without any base-value demand.
    declaration_only_abstract_owners: HashSet<String>,
    /// Stateful abstract owners retaining only statically bound construction
    /// support on the raw root; full instance bodies live on descendants.
    construction_only_abstract_owners: HashSet<String>,
    native_source_output_streams: HashMap<String, crate::native_output_stream_call::OutputStreamParent>,
    native_source_filter_input_streams: HashSet<String>,
    abstract_source_types: BTreeSet<String>,
    types: HashMap<String, TypeRepresentation>,
    /// Finite carriers for source-interface existentials such as
    /// `Factory<?>`. Rust trait objects cannot leave a generic argument
    /// unspecified, so a closed set of concrete source implementations is
    /// represented as an enum whose variants retain each implementation's
    /// exact interface arguments.
    existential_interface_carriers: HashMap<String, ExistentialInterfaceCarrier>,
    /// Java permits a generic source type to be used raw. Rust carriers do
    /// not: every generic argument must still be written. Preserve the Java
    /// declaration's erased upper bounds so representation-aware rendering
    /// can spell a raw source carrier without inventing `Any` independently
    /// at each use site.
    raw_generic_arguments: HashMap<String, Vec<JavaType>>,
    /// Object-safe source-class upper-bound traits used to retain a raw or
    /// unbounded wildcard's runtime value without pretending it is `Any`.
    /// Entries align with the generic declaration's type parameters.
    erased_wildcard_bound_carriers: HashMap<String, Vec<Option<String>>>,
    /// Binder roles for open, fixed-input source producer interfaces. Keeping
    /// effect binders distinct prevents inventing value operations on throws E.
    producer_erasure_contracts: HashMap<String, crate::source_callback_erasure::ProducerErasureContract>,
    source_producer_declarations: HashMap<String, crate::source_callback_erasure::SourceProducerDeclaration>,
    /// A source `java.util.Map.Entry` implementation needs a virtual value
    /// carrier; tuple snapshots cannot retain its override or shared state.
    source_map_entry_value_carrier: bool,
    /// Java map interfaces can hold implementations with incompatible native
    /// Rust layouts. A comparator-backed TreeMap makes that distinction
    /// observable, so the whole program must use one semantic map carrier at
    /// Map boundaries instead of independently choosing HashMap/BTreeMap.
    comparator_backed_native_map_carrier: bool,
    /// Concrete native-map fields whose entries escape as Java `Map.Entry`
    /// values. These fields need a shared tracked-map handle so an entry and
    /// subsequent field accesses observe the same map node.
    live_native_map_fields: HashSet<(String, String)>,
    live_static_native_map_fields: HashSet<(String, String)>,
    nullable_live_native_map_field_keys: HashSet<(String, String)>,
    nullable_live_native_map_field_values: HashSet<(String, String)>,
    nullable_live_static_native_map_field_keys: HashSet<(String, String)>,
    nullable_live_static_native_map_field_values: HashSet<(String, String)>,
    hierarchy_edges_by_subtype: HashMap<String, Vec<ObjectHierarchyEdge>>,
    /// Declared class inheritance independent of whether the object-model
    /// planner needed a polymorphic representation for the edge.
    declared_supertype_by_subtype: HashMap<String, String>,
    /// Concrete inheritance edges proven safe by the existing source-member
    /// flattening path. Keep this separate from polymorphic hierarchy
    /// representations: these edges are represented only for the concrete,
    /// statically constructed leaf shape recorded below.
    concretely_lowered_hierarchy_edges: BTreeSet<(String, String)>,
    /// Native SAMs dispatch through their callable facade rather than a Rust
    /// source trait. Remember the modeled boundary for hierarchy diagnostics.
    native_functional_interfaces: BTreeSet<String>,
    diagnostics: Vec<RepresentationDiagnostic>,
    /// Source classes anonymously subclassed somewhere in the translated
    /// program. Unlike a named subtype, an anonymous subtype cannot appear as
    /// a statically named payload in `SourceHierarchyCarrier`; class lowering
    /// must instead plan a virtual carrier for this base.
    anonymous_class_bases: BTreeSet<String>,
    /// How each type's values are *held* — by value, or behind a shared handle.
    ///
    /// Carried here because this plan is the one both signature solving and
    /// lowering already consult, and a storage decision that only lowering can
    /// see would let the two disagree about a type's Rust type. Step 2 of
    /// [0002b](../claude_audits/0002b-shared-representation-design.md) computed
    /// this plan and reported it *after* lowering; nothing reads it yet, and
    /// moving it in front of representation planning is the step that makes it
    /// readable at all.
    storage: crate::storage_strategy::StoragePlan,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ExistentialInterfaceCarrier {
    pub(crate) interface_name: String,
    pub(crate) enum_name: String,
    pub(crate) variants: Vec<ExistentialInterfaceVariant>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ExistentialInterfaceVariant {
    pub(crate) implementor_name: String,
    pub(crate) interface_args: Vec<JavaType>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypeRepresentation {
    java_name: String,
    representation: ObjectRepresentation,
    provenance: RepresentationProvenance,
    direct_subtypes: Vec<String>,
}

impl TypeRepresentation {
    pub fn new(
        java_name: impl Into<String>,
        representation: ObjectRepresentation,
        provenance: RepresentationProvenance,
        direct_subtypes: Vec<String>,
    ) -> Self {
        Self {
            java_name: java_name.into(),
            representation,
            provenance,
            direct_subtypes,
        }
    }

    pub fn java_name(&self) -> &str {
        &self.java_name
    }

    pub fn representation(&self) -> &ObjectRepresentation {
        &self.representation
    }

    pub fn provenance(&self) -> RepresentationProvenance {
        self.provenance
    }

    pub fn direct_subtypes(&self) -> &[String] {
        &self.direct_subtypes
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RepresentationProvenance {
    ParsedSource,
    BuiltinExternalModel,
    CorpusAnalysis,
    UserOverride,
    ConservativeFallback,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepresentationDispatchPolicy {
    representation: ObjectRepresentation,
    dispatch: DispatchShape,
}

impl RepresentationDispatchPolicy {
    pub fn new(representation: ObjectRepresentation, dispatch: DispatchShape) -> Self {
        Self {
            representation,
            dispatch,
        }
    }

    pub fn representation(&self) -> &ObjectRepresentation {
        &self.representation
    }

    pub fn dispatch(&self) -> &DispatchShape {
        &self.dispatch
    }

    pub fn into_dispatch(self) -> DispatchShape {
        self.dispatch
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JavaEnumVariantPath {
    enum_name: String,
    variant_name: String,
}

impl JavaEnumVariantPath {
    pub fn new(enum_name: impl Into<String>, variant_name: impl Into<String>) -> Self {
        Self {
            enum_name: enum_name.into(),
            variant_name: variant_name.into(),
        }
    }

    pub fn enum_name(&self) -> &str {
        &self.enum_name
    }

    pub fn variant_name(&self) -> &str {
        &self.variant_name
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceSummarySuperclassBoundaryPolicy {
    boundary_types: Vec<String>,
    facts: Vec<HierarchyOverride>,
}

impl SourceSummarySuperclassBoundaryPolicy {
    pub fn new(boundary_types: Vec<String>, facts: Vec<HierarchyOverride>) -> Self {
        Self {
            boundary_types,
            facts,
        }
    }

    pub fn boundary_types(&self) -> &[String] {
        &self.boundary_types
    }

    pub fn facts(&self) -> &[HierarchyOverride] {
        &self.facts
    }
}

fn source_alias_has_selected_override(alias: &str, owner: &str, facts: &FactSet) -> bool {
    let selected = |name: &str| {
        facts.external_crate_rust_type_name_for(name).is_some()
            || facts.type_capability_overrides.iter().any(|fact|
                fact.provenance == FactProvenance::UserOverride && fact.type_name == name)
            || facts.hierarchy_overrides.iter().any(|fact|
                fact.provenance == FactProvenance::UserOverride && fact.type_name == name)
    };
    selected(alias) || selected(owner)
}

/// Explicitly selected source backend/capability/member rules remain strict.
/// This nominal identity gate grants no body, storage or callable ABI proof.
pub(crate) fn source_owner_spelling_has_selected_override(name: &str, owner: &str, facts: &FactSet) -> bool {
    source_alias_has_selected_override(name, owner, facts)
        || facts.external_rust_crate_mapping_pack_for_type(name).is_some()
        || facts.facade_abi_facts.iter().any(|fact| fact.provenance == FactProvenance::UserOverride && fact.key.owner_type() == name)
        || facts.external_crate_api_mapping_facts.iter().any(|fact| fact.receiver_type == name)
        || facts.external_api_effect_facts.iter().any(|fact| fact.provenance == FactProvenance::UserOverride && fact.receiver_type.as_deref() == Some(name))
        || facts.external_rust_result_facts.iter().any(|fact| fact.provenance == FactProvenance::UserOverride && fact.receiver_type.as_deref() == Some(name))
        || facts.external_rust_return_type_facts.iter().any(|fact| fact.provenance == FactProvenance::UserOverride && fact.receiver_type.as_deref() == Some(name))
}
#[derive(Debug, Clone, PartialEq, Eq)]
struct CurrentSourceDeclarationIdentity {
    names: Option<crate::java_ir::SourceTypeNames>,
    enclosing_owner: Option<String>,
    kind: TypeKind,
    span: crate::diagnostics::Span,
    type_params: Vec<String>,
    type_param_bounds: Vec<Option<JavaType>>,
}
fn source_declaration_identity_census(program: &Program) -> HashMap<String, Option<CurrentSourceDeclarationIdentity>> {
    fn collect(ty: &TypeDecl, parent: Option<&str>, census: &mut HashMap<String, Option<CurrentSourceDeclarationIdentity>>) {
        if ty.compiler_anonymous_origin.is_some() { return; }
        census.entry(ty.name.clone()).and_modify(|old| *old = None).or_insert_with(|| Some(CurrentSourceDeclarationIdentity {
            names: ty.source_names.clone(), enclosing_owner: parent.map(str::to_owned),
            kind: ty.kind, span: ty.span, type_params: ty.type_params.clone(), type_param_bounds: ty.type_param_bounds.clone(),
        }));
        for member in &ty.members {
            if let Member::Type(nested) = member { collect(nested, Some(&ty.name), census); }
        }
    }
    let mut census = HashMap::new();
    for ty in &program.types { collect(ty, None, &mut census); }
    census
}
/// Caller must obtain aliases from CurrentPreparedSourceAliases::aliases_for
/// on THIS immutable program. No raw compatibility lookup can call this into
/// source authority; ObjectModelInput's crate-private lease setter enforces it.
pub(crate) fn source_owner_aliases_for_prepared_program(
    program: &Program, facts: &FactSet,
    aliases: &std::collections::BTreeMap<String, Option<String>>,
) -> HashMap<String, Option<String>> {
    let census = source_declaration_identity_census(program);
    let mut blocked = HashSet::new();
    for (owner, identity) in &census {
        let Some(identity) = identity.as_ref().and_then(|identity| identity.names.as_ref()).filter(|names| names.original_declaration.is_some()) else { blocked.insert(owner.clone()); continue; };
        for spelling in [owner.as_str(), identity.canonical.as_str(), identity.binary.as_str()] {
            if source_owner_spelling_has_selected_override(spelling, owner, facts) { blocked.insert(owner.clone()); }
        }
    }
    for (alias, owner) in aliases {
        if let Some(owner) = owner {
            if source_owner_spelling_has_selected_override(alias, owner, facts) { blocked.insert(owner.clone()); }
        }
    }
    aliases.iter().map(|(alias, owner)| {
        let owner = owner.as_ref().filter(|owner| !blocked.contains(*owner)
            && census.get(*owner).is_some_and(|identity| identity.as_ref().and_then(|identity| identity.names.as_ref()).is_some_and(|names| names.original_declaration.is_some()))).cloned();
        (alias.clone(), owner)
    }).collect()
}

pub(crate) fn plan_representations_with_prepared_source_aliases(
    program: &Program, facts: &FactSet,
    source: Option<&crate::resolve::CurrentPreparedSourceAliases<'_>>,
) -> RepresentationPlan {
    let aliases = source.and_then(|source| source.aliases_for(program));
    let owned_aliases = aliases.map(|aliases| source_owner_aliases_for_prepared_program(program, facts, aliases));
    let demand_aliases = owned_aliases.as_ref().map(|aliases| aliases.iter()
        .map(|(name, owner)| (name.clone(), owner.clone())).collect::<std::collections::BTreeMap<_, _>>());
    let mut demand = demand_aliases.as_ref().map(|aliases| source_covariant_view_demand(program, facts, aliases)).unwrap_or_default();
    if let Some(aliases) = &demand_aliases {
        demand.construction = crate::construction_header::plan(program, facts, aliases);
        demand.roots.extend(demand.construction.roots.iter().cloned());
        demand.owning_headers.extend(demand.construction.requirements.keys().cloned());
    }
    let mut plan = plan_representations_with_covariant_views(program, facts, &demand, source);
    if aliases.is_some() {
        plan.prepared_source_namespace = Some((program.package.clone(), program.imports.clone()));
        plan.prepared_source_decl_census = source_declaration_identity_census(program);
        plan.prepared_source_aliases = owned_aliases.unwrap_or_default();
        for ty in all_types(program) {
            if ty.compiler_anonymous_origin.is_some() { continue; }
            let identity = ty.source_names.as_ref().filter(|names|
                names.original_declaration.is_some()
                    && plan.prepared_source_aliases.get(&ty.name)
                        .is_some_and(|owner| owner.as_deref() == Some(ty.name.as_str())))
                .cloned();
            plan.prepared_source_identities.entry(ty.name.clone())
                .and_modify(|old| *old = None).or_insert(identity);
        }
    }
    // Only the exact prepared SOURCE namespace can publish the new typed/raw
    // producer role projection. Legacy raw classifiers remain separate.
    plan.source_producer_declarations = all_types(program).into_iter().filter_map(|ty| {
        plan.current_source_owner_in_program(&ty.name, facts, program)?;
        let proof = crate::source_callback_erasure::SourceProducerDeclaration::capture(program, ty)?;
        Some((ty.name.clone(), proof))
    }).collect();
    if let Some(source) = source {
        use crate::original_java_authority::OriginalHierarchySelectedOwner::Source;
        let forwarded = all_types(program).into_iter().filter_map(|child| {
            if child.kind != TypeKind::Interface || child.type_params.len() != 1 {
                return None;
            }
            let mut parents = child.extends.iter().chain(&child.implements);
            let JavaType::Named { name, args } = crate::parser::parse_hierarchy_type(parents.next()?) else {
                return None;
            };
            if parents.next().is_some()
                || !matches!(args.as_slice(), [JavaType::Named { name, args }]
                    if name == &child.type_params[0] && args.is_empty())
            {
                return None;
            }
            let Source { canonical, binary, declaration } =
                source.original_forwarded_interface_parent(program, child.source_names.as_ref()?)?
            else {
                return None;
            };
            plan.current_source_owner_in_program(&child.name, facts, program)?;
            let parent = plan.current_source_declaration_in_program(&name, facts, program)?;
            let names = parent.source_names.as_ref()?;
            if &names.canonical != canonical || &names.binary != binary
                || names.original_declaration.as_ref() != Some(declaration)
            {
                return None;
            }
            let parent = plan.source_producer_declaration(parent, program, facts)?;
            if !parent.has_default_method_backend(facts) { return None; }
            let proof = crate::source_callback_erasure::SourceProducerDeclaration::capture_forwarded(
                program, child, parent,
            )?;
            proof.has_default_method_backend(facts).then(|| (child.name.clone(), proof))
        }).collect::<Vec<_>>();
        plan.source_producer_declarations.extend(forwarded);
    }
    // Uniform SOURCE producer transport includes raw/wildcard and callback
    // implementations. The earlier closed-world existential inventory sees
    // only named implementors and cannot represent lambda/method-reference
    // births. Prune only after prepared namespace/declaration authority exists,
    // so every later representation, inventory and signature query agrees.
    let uniform_producers = plan.source_producer_declarations.keys()
        .filter(|name| plan.source_producer_declaration_for_name(name, facts).is_some())
        .cloned().collect::<HashSet<_>>();
    plan.existential_interface_carriers.retain(|name, _| !uniform_producers.contains(name));
    plan.source_class_views = crate::source_class_views::seed(program, facts, &plan);
    plan
}

pub fn plan_representations(program: &Program, facts: &FactSet) -> RepresentationPlan {
    plan_representations_with_covariant_views(program, facts, &SourceCovariantViewDemand::default(), None)
}

#[derive(Default)]
struct SourceCovariantViewDemand {
    roots: BTreeSet<String>,
    owning_headers: BTreeSet<String>,
    construction: crate::construction_header::ConstructionHeaderPlan,
}

// This demand is constructed only with the exact current prepared namespace.
// It describes a proper Java subtype view, never permission to alias two owners.
fn source_covariant_view_demand(
    program: &Program, facts: &FactSet,
    aliases: &std::collections::BTreeMap<String, Option<String>>,
) -> SourceCovariantViewDemand {
    let types = all_types(program);
    let exact_owner = |name: &str| -> Option<&TypeDecl> {
        let owner = aliases.get(name)?.as_deref()?;
        if source_alias_has_selected_override(name, owner, facts) { return None; }
        let mut matching = types.iter().copied().filter(|ty| ty.name == owner);
        let ty = matching.next()?;
        (matching.next().is_none() && ty.source_names.as_ref().is_some_and(|names|
            names.original_declaration.is_some()
                && !source_alias_has_selected_override(&names.canonical, owner, facts)
                && !source_alias_has_selected_override(&names.binary, owner, facts))).then_some(ty)
    };
    let owner_for_type = |ty: &JavaType| -> Option<&TypeDecl> {
        let ty = match ty { JavaType::Nullable(inner) => inner.as_ref(), _ => ty };
        let JavaType::Named { name, args } = ty else { return None; };
        // Generic source hierarchy carriers need a separately proved invariant
        // substitution map. Do not erase their arguments to obtain a witness.
        if !args.is_empty() { return None; }
        let owner = exact_owner(name)?;
        (owner.type_params.is_empty() && matches!(owner.kind, TypeKind::Class | TypeKind::Record)).then_some(owner)
    };
    let parent = |ty: &TypeDecl| -> Option<&TypeDecl> {
        let edge = ty.extends.as_deref()?;
        owner_for_type(&crate::parser::parse_hierarchy_type(edge))
    };
    let descends = |child: &TypeDecl, root: &TypeDecl| {
        let mut current = child;
        let mut seen = BTreeSet::new();
        while seen.insert(current.name.clone()) {
            let Some(next) = parent(current) else { return false; };
            if next.name == root.name { return true; }
            current = next;
        }
        false
    };
    // Inventory nominal edges separately from the strict subtype proof.
    // Arguments may block a supported view, but must never hide a known
    // runtime variant from the family's all-variants obligation.
    let inventory_descends = |child: &TypeDecl, root: &TypeDecl| {
        let mut current = child;
        let mut seen = BTreeSet::new();
        while seen.insert(current.name.clone()) {
            let Some(edge) = current.extends.as_deref() else { return false; };
            let JavaType::Named { name, .. } = crate::parser::parse_hierarchy_type(edge) else { return false; };
            let Some(next) = exact_owner(&name) else { return false; };
            if next.name == root.name { return true; }
            current = next;
        }
        false
    };
    let mut relations = Vec::new();
    for interface in types.iter().copied().filter(|ty| ty.kind == TypeKind::Interface) {
        if exact_owner(&interface.name).is_none() { continue; }
        let selected = crate::representation_lowering::specialized_interface_instance_contracts(program, interface, &HashMap::new());
        for ancestor in crate::representation_lowering::interface_ancestor_instantiations(program, interface) {
            let substitutions = ancestor.interface.type_params.iter().cloned()
                .zip(ancestor.args.iter().cloned()).collect();
            let inherited = crate::representation_lowering::specialized_interface_instance_contracts(program, ancestor.interface, &substitutions);
            for target in inherited {
                let key = crate::java_signature::JavaCallableSlotKey::source_method_with_substitutions(target.method, &target.owner_substitutions);
                for actual in &selected {
                    let actual_key = crate::java_signature::JavaCallableSlotKey::source_method_with_substitutions(actual.method, &actual.owner_substitutions);
                    if !actual_key.matches_with_type_aliases(&key) || actual.param_types != target.param_types { continue; }
                    relations.push((actual.return_type.clone(), target.return_type.clone()));
                }
            }
        }
    }
    // A covariant concrete implementation also needs this view when there
    // is no child-interface diamond. Use the same actual source candidate
    // inventory as trait forwarding, requiring a unique full formal match.
    for implementor in types.iter().copied().filter(|ty| matches!(ty.kind, TypeKind::Class | TypeKind::Record)) {
        if exact_owner(&implementor.name).is_none() { continue; }
        for interface_name in crate::representation_lowering::implemented_interfaces_for_type(program, implementor) {
            let JavaType::Named { name, args } = crate::parser::parse_hierarchy_type(&interface_name) else { continue; };
            let Some(interface) = exact_owner(&name) else { continue; };
            if interface.kind != TypeKind::Interface || args.len() != interface.type_params.len() { continue; }
            let substitutions = interface.type_params.iter().cloned().zip(args).collect();
            for target in crate::representation_lowering::specialized_interface_instance_contracts(program, interface, &substitutions) {
                let matches = crate::representation_lowering::implementing_method_candidates_in_hierarchy(implementor, target.method, program)
                    .into_iter().filter(|(owner, method)| exact_owner(&owner.name).is_some()
                        && method.type_params.is_empty()
                        && !method.modifiers.contains(&Modifier::Static)
                        && !method.modifiers.contains(&Modifier::Private)
                        && method.params.iter().map(|param| &param.ty).eq(target.param_types.iter())).collect::<Vec<_>>();
                if let [(.., method)] = matches.as_slice() {
                    relations.push((method.return_type.clone(), target.return_type.clone()));
                }
            }
        }
    }
    let mut demand = SourceCovariantViewDemand::default();
    for (actual, target) in relations {
        let (Some(child), Some(root)) = (owner_for_type(&actual), owner_for_type(&target)) else { continue; };
        if !descends(child, root) { continue; }
        let family = types.iter().copied().filter(|ty| ty.name == root.name || inventory_descends(ty, root)).collect::<Vec<_>>();
        // A known generic variant must not silently disappear from this
        // carrier's physical allocation/signature obligation.
        if family.iter().any(|ty| !ty.type_params.is_empty() || exact_owner(&ty.name).is_none()) { continue; }
        demand.roots.insert(root.name.clone());
        demand.owning_headers.extend(family.into_iter().map(|ty| ty.name.clone()));
    }
    demand
}

fn plan_representations_with_covariant_views(
    program: &Program, facts: &FactSet, demand: &SourceCovariantViewDemand,
    source: Option<&crate::resolve::CurrentPreparedSourceAliases<'_>>,
) -> RepresentationPlan {
    let mut plan = RepresentationPlan::default();
    plan.native_generic_field_comparable = facts.native_generic_field_comparable.clone();
    plan.checked_tree_order_binders = facts.native_checked_tree_map_fields.order_binders().to_vec();
    plan.covariant_parent_view_roots = demand.roots.clone();
    plan.construction_headers = demand.construction.clone();
    for ty in all_types(program) {
        if ty.kind == TypeKind::Interface
            && crate::effective_facts::EffectiveFacts::new(facts)
                .has_parsed_source_type_capability_for_name(&ty.name)
        {
            plan.source_interface_static_owners.insert(ty.name.clone(), format!(
                "__JavaInterfaceStatics{}", crate::java_naming::rust_name_for_java_named_type(&ty.name),
            ));
        }
    }
    for ty in all_types(program) {
        if let Some(names) = &ty.source_names {
            for alias in [&names.canonical, &names.binary] {
                plan.source_type_aliases.entry(alias.clone())
                    .and_modify(|existing| {
                        if existing.as_ref() != Some(&ty.name) { *existing = None; }
                    })
                    .or_insert_with(|| Some(ty.name.clone()));
            }
        }
    }
    plan.abstract_source_types = all_types(program)
        .into_iter()
        .filter(|ty| ty.kind == TypeKind::Class && ty.modifiers.contains(&Modifier::Abstract))
        .map(|ty| ty.name.clone())
        .collect();
    collect_declared_supertype_names(program, &mut plan.declared_supertype_by_subtype);
    collect_raw_generic_arguments(program, &mut plan.raw_generic_arguments);
    collect_erased_wildcard_bound_carriers(program, &mut plan.erased_wildcard_bound_carriers);
    plan.producer_erasure_contracts = all_types(program).into_iter().filter_map(|ty| {
        crate::source_callback_erasure::producer_contract(program, ty)
            .map(|contract| (ty.name.clone(), contract))
    }).collect();
    plan.comparator_backed_native_map_carrier = program_uses_comparator_backed_tree_map(program);
    plan.live_native_map_fields = live_native_map_fields(program, false);
    plan.live_static_native_map_fields = live_native_map_fields(program, true);
    let (nullable_keys, nullable_values) =
        nullable_live_native_map_field_slots(program, &plan.live_native_map_fields);
    plan.nullable_live_native_map_field_keys = nullable_keys;
    plan.nullable_live_native_map_field_values = nullable_values;
    let (nullable_static_keys, nullable_static_values) =
        nullable_live_native_map_field_slots(program, &plan.live_static_native_map_fields);
    plan.nullable_live_static_native_map_field_keys = nullable_static_keys;
    plan.nullable_live_static_native_map_field_values = nullable_static_values;
    plan.source_map_entry_value_carrier =
        crate::stdlib::program_uses_source_map_entry_values(program)
            || !plan.live_native_map_fields.is_empty()
            || !plan.live_static_native_map_fields.is_empty()
            || program_has_live_native_map_parameter(program)
            || program_has_mutated_live_native_map_local(program)
            || program_has_escaping_inline_native_map_entry(program);
    let effective_facts = EffectiveFacts::new(facts);
    let usage = crate::usage::analyze_usage_with_facts(program, facts);
    plan.canonical_primitive_arrays = crate::native_primitive_array_policy::NativePrimitiveArrayPolicy::collect(
        program, &usage, facts,
    );
    let mut header_requirements = demand.owning_headers.iter().cloned().map(|name|
        (name, crate::storage_strategy::StoragePlacement::new(true, false, false))).collect::<BTreeMap<_, _>>();
    for (owner, placement) in &demand.construction.requirements {
        header_requirements.entry(owner.clone()).and_modify(|old| *old = old.join(*placement)).or_insert(*placement);
    }
    plan.storage = crate::storage_strategy::plan_storage_with_provider_requirements(program, &usage, facts, &header_requirements, &[]);
    let object_plan = plan_object_model_from_input(ObjectModelInput::new(
        program,
        facts,
        &effective_facts,
        Some(&usage),
    ).with_covariant_parent_views(&demand.roots).with_current_prepared_source_aliases(source));
    let (strategies, hierarchy_edges, diagnostics) = object_plan.into_parts();
    plan.diagnostics.extend(diagnostics);
    for strategy in strategies.into_values() {
        let (
            root,
            strategy_representation,
            _requirements,
            direct_subtypes,
            _source_methods_access_instance_fields,
            _rejected,
            provenance_chain,
            _diagnostics,
        ) = strategy.into_parts();
        let primary_provenance = provenance_chain
            .last()
            .copied()
            .unwrap_or(FactProvenance::ConservativeFallback);
        let provenance = representation_provenance_for_fact(primary_provenance);
        let representation = representation_for_strategy_with_external_final_facade_policy(
            &root,
            strategy_representation,
            primary_provenance,
            &effective_facts,
        );
        if effective_facts
            .native_functional_carrier(&JavaType::Named {
                name: root.clone(),
                args: Vec::new(),
            })
            .is_some()
        {
            plan.native_functional_interfaces.insert(root.clone());
        }
        plan.types.insert(
            root.clone(),
            TypeRepresentation {
                java_name: root,
                representation,
                provenance,
                direct_subtypes,
            },
        );
    }
    for edge in hierarchy_edges {
        record_hierarchy_edge(&mut plan, edge);
    }
    keep_source_platform_facade_subclasses_concrete(program, &mut plan);
    expand_source_hierarchy_carrier_variants(&mut plan);
    collect_anonymous_erased_boundary_representations(program, &effective_facts, &mut plan);
    promote_anonymous_class_bases_to_source_hierarchy_carriers(&mut plan);
    record_statically_constructed_concrete_leaf_hierarchy_edges(program, &mut plan);
    record_simple_super_copyback_hierarchy_edges(program, &mut plan);
    // Number adds no instance state. Its direct source descendants use the
    // generated JavaNumberAccess provider on their existing source owner.
    for ty in all_types(program) {
        if let Some(parent) = ty.extends.as_deref()
            && effective_facts.native_number_reference_carrier(&crate::parser::parse_hierarchy_type(parent))
            && crate::java_number_plan::source_type_extends_native_number(ty, program, facts)
        {
            plan.concretely_lowered_hierarchy_edges.insert((ty.name.clone(), parent.to_string()));
        }
    }
    plan_existential_interface_carriers(program, &mut plan);
    plan.declaration_only_abstract_owners =
        crate::abstract_declaration::declaration_only_abstract_owners(program, &facts.captures);
    plan.construction_only_abstract_owners =
        crate::abstract_declaration::construction_only_abstract_owners(program, &facts.captures);
    plan.shared_source_interfaces = crate::source_interface_refs::plan(program, facts, &plan);
    plan
}

fn program_uses_comparator_backed_tree_map(program: &Program) -> bool {
    let mut found = false;
    crate::semantic_analysis::walk_program_exprs(program, &mut |expr| {
        let Expr::New { ty, args, .. } = expr else {
            return;
        };
        let (JavaType::Named { name, .. } | JavaType::Unknown(name)) = ty else {
            return;
        };
        if name.rsplit('.').next() != Some("TreeMap") || args.len() != 1 {
            return;
        }
        let Expr::FieldAccess(receiver, field, _) = &args[0] else {
            return;
        };
        found = field == "CASE_INSENSITIVE_ORDER"
            && matches!(receiver.as_ref(), Expr::Var(owner, _) if owner.rsplit('.').next() == Some("String"));
    });
    found
}

fn plan_existential_interface_carriers(program: &Program, plan: &mut RepresentationPlan) {
    for interface in all_types(program) {
        if interface.kind != TypeKind::Interface
            || interface.type_params.is_empty()
            || ((interface.modifiers.contains(&Modifier::Public)
                || interface.modifiers.contains(&Modifier::Protected))
                && interface.permits.is_empty())
            || !program_declares_unbounded_wildcard_use(program, &interface.name)
        {
            continue;
        }
        let variants = all_types(program)
            .into_iter()
            .filter(|candidate| {
                candidate.kind == TypeKind::Class
                    && !candidate.modifiers.contains(&Modifier::Abstract)
                    && candidate.type_params.is_empty()
            })
            .filter_map(|candidate| {
                let args = crate::representation_lowering::interface_type_arguments_in_target(
                    program, candidate, interface,
                )?;
                (args.len() == interface.type_params.len()
                    && args.iter().all(|arg| !java_type_contains_open_generic(arg)))
                .then(|| ExistentialInterfaceVariant {
                    implementor_name: candidate.name.clone(),
                    interface_args: args,
                })
            })
            .collect::<Vec<_>>();
        if variants.is_empty() {
            continue;
        }
        plan.existential_interface_carriers.insert(
            interface.name.clone(),
            ExistentialInterfaceCarrier {
                interface_name: interface.name.clone(),
                enum_name: format!(
                    "{}WildcardValue",
                    crate::java_naming::rust_name_for_java_named_type(&interface.name)
                ),
                variants,
            },
        );
    }
}

fn java_type_contains_open_generic(ty: &JavaType) -> bool {
    match ty {
        JavaType::Nullable(inner) => java_type_contains_open_generic(inner),
        JavaType::Unknown(_) | JavaType::Wildcard(_) => true,
        JavaType::Named { args, .. } => args.iter().any(java_type_contains_open_generic),
        JavaType::Array(element) => java_type_contains_open_generic(element),
        JavaType::Intersection(bounds) => bounds.iter().any(java_type_contains_open_generic),
        JavaType::Primitive(_) | JavaType::String | JavaType::Void => false,
    }
}

pub(crate) fn program_declares_unbounded_wildcard_use(
    program: &Program,
    interface_name: &str,
) -> bool {
    fn matches(ty: &JavaType, interface_name: &str) -> bool {
        match ty {
            JavaType::Named { name, args } => {
                (crate::facts::external_type_name_matches(name, interface_name)
                    && !args.is_empty()
                    && args
                        .iter()
                        .all(|arg| matches!(arg, JavaType::Wildcard(None))))
                    || args.iter().any(|arg| matches(arg, interface_name))
            }
            JavaType::Array(element) | JavaType::Nullable(element) => matches(element, interface_name),
            JavaType::Intersection(bounds) => {
                bounds.iter().any(|bound| matches(bound, interface_name))
            }
            JavaType::Wildcard(Some(bound)) => match bound {
                crate::java_ir::WildcardBound::Extends(inner)
                | crate::java_ir::WildcardBound::Super(inner) => matches(inner, interface_name),
            },
            JavaType::Primitive(_)
            | JavaType::String
            | JavaType::Void
            | JavaType::Unknown(_)
            | JavaType::Wildcard(None) => false,
        }
    }
    fn decl_matches(ty: &TypeDecl, interface_name: &str) -> bool {
        ty.type_param_bounds
            .iter()
            .flatten()
            .any(|bound| matches(bound, interface_name))
            || ty.members.iter().any(|member| match member {
                Member::Field(field) => matches(&field.ty, interface_name),
                Member::Method(method) | Member::InstanceInitializer(crate::java_ir::InstanceInitializerDecl { frame: method, .. }) => {
                    matches(&method.return_type, interface_name)
                        || method
                            .params
                            .iter()
                            .any(|param| matches(&param.ty, interface_name))
                        || method
                            .type_param_bounds
                            .iter()
                            .flatten()
                            .any(|bound| matches(bound, interface_name))
                }
                Member::Constructor(constructor) => {
                    constructor
                        .params
                        .iter()
                        .any(|param| matches(&param.ty, interface_name))
                        || constructor
                            .type_param_bounds
                            .iter()
                            .flatten()
                            .any(|bound| matches(bound, interface_name))
                }
                Member::Type(nested) => decl_matches(nested, interface_name),
                Member::Unsupported { .. } => false,
            })
    }
    program
        .types
        .iter()
        .any(|ty| decl_matches(ty, interface_name))
}

fn collect_declared_supertype_names(program: &Program, out: &mut HashMap<String, String>) {
    fn collect(ty: &TypeDecl, out: &mut HashMap<String, String>) {
        if let Some(super_type) = ty.extends.as_deref() {
            let parsed = crate::parser::parse_hierarchy_type(super_type);
            if let JavaType::Named { name, .. } | JavaType::Unknown(name) = parsed {
                out.insert(ty.name.clone(), name);
            }
        }
        for member in &ty.members {
            if let Member::Type(nested) = member {
                collect(nested, out);
            }
        }
    }
    for ty in &program.types {
        collect(ty, out);
    }
}

fn collect_raw_generic_arguments(
    program: &Program,
    raw_generic_arguments: &mut HashMap<String, Vec<JavaType>>,
) {
    fn visit(ty: &TypeDecl, out: &mut HashMap<String, Vec<JavaType>>) {
        // Keep zero-arity declarations too: absence is not evidence that a
        // same-leaf generic peer owns this declaration's raw arguments.
        {
            let erased = ty
                .type_params
                .iter()
                .enumerate()
                .map(|(index, _)| {
                    ty.type_param_bounds
                        .get(index)
                        .and_then(Clone::clone)
                        .unwrap_or_else(|| JavaType::Unknown("Object".to_string()))
                })
                .collect::<Vec<_>>();
            out.insert(ty.name.clone(), erased);
        }
        for member in &ty.members {
            if let Member::Type(nested) = member {
                visit(nested, out);
            }
        }
    }

    for ty in &program.types {
        visit(ty, raw_generic_arguments);
    }
}

fn collect_erased_wildcard_bound_carriers(
    program: &Program,
    out: &mut HashMap<String, Vec<Option<String>>>,
) {
    fn source_class_bound<'a>(program: &'a Program, bound: &'a JavaType) -> Option<&'a TypeDecl> {
        match bound {
            JavaType::Named { name, .. } | JavaType::Unknown(name) => {
                find_type_by_erased_name(program, name)
                    .filter(|ty| matches!(ty.kind, TypeKind::Class))
            }
            JavaType::Intersection(bounds) => bounds
                .iter()
                .find_map(|bound| source_class_bound(program, bound)),
            JavaType::Wildcard(Some(crate::java_ir::WildcardBound::Extends(bound)))
            | JavaType::Wildcard(Some(crate::java_ir::WildcardBound::Super(bound))) => {
                source_class_bound(program, bound)
            }
            _ => None,
        }
    }
    fn visit(program: &Program, ty: &TypeDecl, out: &mut HashMap<String, Vec<Option<String>>>) {
        if !ty.type_params.is_empty() {
            let carriers = ty
                .type_params
                .iter()
                .enumerate()
                .map(|(index, _)| {
                    let bound = ty.type_param_bounds.get(index)?.as_ref()?;
                    source_class_bound(program, bound).map(|bound| {
                        crate::representation_lowering::source_class_bound_trait_name(&bound.name)
                    })
                })
                .collect::<Vec<_>>();
            if carriers.iter().any(Option::is_some) {
                out.insert(ty.name.clone(), carriers);
            }
        }
        for member in &ty.members {
            if let Member::Type(nested) = member {
                visit(program, nested, out);
            }
        }
    }
    for ty in &program.types {
        visit(program, ty, out);
    }
}

/// Record the deliberately small concrete `super.m()` subset whose lowering
/// reconstructs the superclass shell, invokes a field-local mutator, and
/// copies the superclass fields back.  This proof is intentionally narrower
/// than merely seeing `extends` or `super`: arbitrary calls and summary-only
/// ancestors must retain the unsupported diagnostic.
fn record_simple_super_copyback_hierarchy_edges(program: &Program, plan: &mut RepresentationPlan) {
    for subtype in all_types(program) {
        let Some(super_name) = subtype.extends.as_deref() else {
            continue;
        };
        let Some(superclass) = find_type_by_erased_name(program, super_name) else {
            continue;
        };
        if !matches!(
            plan.type_representation(&subtype.name)
                .map(TypeRepresentation::representation),
            Some(ObjectRepresentation::ConcreteStruct)
        ) || !matches!(
            plan.type_representation(&superclass.name)
                .map(TypeRepresentation::representation),
            Some(ObjectRepresentation::ConcreteStruct)
        ) {
            continue;
        }
        let mut super_fields = superclass
            .members
            .iter()
            .filter_map(|member| match member {
                Member::Field(field) if !field.modifiers.contains(&Modifier::Static) => {
                    Some(field.name.clone())
                }
                _ => None,
            })
            .collect::<HashSet<_>>();
        super_fields.extend(
            crate::inherited_members::inherited_instance_field_refs_for_type_in_programs(
                superclass,
                &[program],
            )
            .into_iter()
            .map(|inherited| inherited.field().name.clone()),
        );
        let proven = subtype.members.iter().any(|member| {
            let Member::Method(method) = member else {
                return false;
            };
            let Some(body) = method.body.as_ref() else {
                return false;
            };
            body.statements.iter().any(|stmt| {
                let Stmt::Expr(Expr::Call {
                    receiver: Some(receiver),
                    name,
                    args,
                    ..
                }) = stmt
                else {
                    return false;
                };
                if !matches!(receiver.as_ref(), Expr::Super) {
                    return false;
                }
                superclass.members.iter().any(|member| {
                    let Member::Method(super_method) = member else {
                        return false;
                    };
                    super_method.name == *name
                        && super_method.params.len() == args.len()
                        && super_method.body.as_ref().is_some_and(|body| {
                            !body.statements.is_empty()
                                && body.statements.iter().all(|stmt| {
                                    simple_super_copyback_mutation_stmt(stmt, &super_fields)
                                })
                        })
                })
            })
        });
        if proven {
            plan.concretely_lowered_hierarchy_edges
                .insert((subtype.name.clone(), superclass.name.clone()));
        }
    }
}

fn simple_super_copyback_mutation_stmt(stmt: &Stmt, fields: &HashSet<String>) -> bool {
    match stmt {
        Stmt::Assign { target, value } => {
            simple_super_copyback_field_target(target, fields)
                && simple_super_copyback_value_expr(value, fields)
        }
        Stmt::Expr(Expr::Binary {op:crate::java_ir::BinaryOp::CompoundAssign(_),left,right}) =>
            simple_super_copyback_field_target(left,fields) && simple_super_copyback_value_expr(right,fields),
        Stmt::Expr(Expr::Unary { expr, .. }) => simple_super_copyback_field_target(expr, fields),
        _ => false,
    }
}

fn simple_super_copyback_field_target(expr: &Expr, fields: &HashSet<String>) -> bool {
    match expr {
        Expr::Var(name, _) => fields.contains(name.as_str()),
        Expr::FieldAccess(receiver, name, _) => {
            matches!(receiver.as_ref(), Expr::This) && fields.contains(name.as_str())
        }
        _ => false,
    }
}

fn simple_super_copyback_value_expr(expr: &Expr, fields: &HashSet<String>) -> bool {
    match expr {
        Expr::Literal(_) => true,
        Expr::Var(name, _) => fields.contains(name.as_str()),
        Expr::FieldAccess(receiver, name, _) => {
            matches!(receiver.as_ref(), Expr::This) && fields.contains(name.as_str())
        }
        Expr::Binary { left, right, .. } => {
            simple_super_copyback_value_expr(left, fields)
                && simple_super_copyback_value_expr(right, fields)
        }
        Expr::Unary { expr, .. } => simple_super_copyback_value_expr(expr, fields),
        _ => false,
    }
}

fn record_statically_constructed_concrete_leaf_hierarchy_edges(
    program: &Program,
    plan: &mut RepresentationPlan,
) {
    let mut statically_constructed_types = BTreeSet::new();
    crate::semantic_analysis::walk_program_exprs(program, &mut |expr| {
        if let Expr::New {
            ty: JavaType::Named { name, .. },
            body: None,
            ..
        } = expr
        {
            statically_constructed_types.insert(name.clone());
        }
    });

    for subtype in all_types(program) {
        let Some(super_name) = subtype.extends.as_deref() else {
            continue;
        };
        if subtype.kind != TypeKind::Class
            || !subtype.implements.is_empty()
            || !subtype.static_init_blocks.is_empty()
            || !subtype.members.iter().all(|member| {
                // A constructor-only leaf adds no state or virtual overrides.
                // Its explicit super delegation is handled by the same source
                // constructor flattening used for the implicit empty leaf.
                matches!(member, Member::Constructor(ctor) if ctor.body.as_ref().is_some_and(|body|
                    matches!(body.statements.as_slice(), [Stmt::ConstructorInvocation {
                        kind: crate::java_ir::ConstructorInvocationKind::Super, ..
                    }])
                ))
            })
            || !statically_constructed_types
                .iter()
                .any(|name| crate::facts::external_type_name_matches(name, &subtype.name))
        {
            continue;
        }
        let Some(superclass) = find_type_by_erased_name(program, super_name) else {
            continue;
        };
        if superclass.kind != TypeKind::Class
            || superclass.modifiers.contains(&Modifier::Abstract)
            || !matches!(
                plan.type_representation(&subtype.name)
                    .map(|entry| &entry.representation),
                Some(ObjectRepresentation::ConcreteStruct)
            )
            || !matches!(
                plan.type_representation(super_name)
                    .map(|entry| &entry.representation),
                Some(ObjectRepresentation::ConcreteStruct)
            )
        {
            continue;
        }
        plan.concretely_lowered_hierarchy_edges
            .insert((subtype.name.clone(), super_name.to_string()));
    }
}

fn live_native_map_fields(program: &Program, static_fields: bool) -> HashSet<(String, String)> {
    let mut fields = HashSet::new();
    for ty in &program.types {
        for member in &ty.members {
            let Member::Field(field) = member else {
                continue;
            };
            if field.modifiers.contains(&Modifier::Static) != static_fields
                || !matches!(&field.ty, JavaType::Named { name, .. }
                    if matches!(name.as_str(), "Map" | "java.util.Map" | "SortedMap" | "java.util.SortedMap" | "NavigableMap" | "java.util.NavigableMap" | "HashMap" | "java.util.HashMap" | "LinkedHashMap" | "java.util.LinkedHashMap" | "TreeMap" | "java.util.TreeMap"))
            {
                continue;
            }
            let source_name = field.name.as_str();
            let rust_name = crate::parser::to_snake_case(source_name);
            let used = ty.members.iter().any(|member| match member {
                Member::Method(method) => method.body.as_ref().is_some_and(|body| {
                    body.statements.iter().any(|stmt| {
                        stmt_uses_native_map_entry_next_on_field(stmt, source_name, &rust_name)
                    })
                }),
                Member::Constructor(ctor) => ctor.body.as_ref().is_some_and(|body| {
                    body.statements.iter().any(|stmt| {
                        stmt_uses_native_map_entry_next_on_field(stmt, source_name, &rust_name)
                    })
                }),
                _ => false,
            });
            if used {
                fields.insert((ty.name.clone(), field.name.clone()));
            }
        }
    }
    fields
}

fn program_has_live_native_map_parameter(program: &Program) -> bool {
    program.types.iter().any(type_has_live_native_map_parameter)
}

fn program_has_mutated_live_native_map_local(program: &Program) -> bool {
    program
        .types
        .iter()
        .any(type_has_mutated_live_native_map_local)
}

fn program_has_escaping_inline_native_map_entry(program: &Program) -> bool {
    program
        .types
        .iter()
        .any(type_has_escaping_inline_native_map_entry)
}

fn type_has_escaping_inline_native_map_entry(ty: &TypeDecl) -> bool {
    ty.members.iter().any(|member| match member {
        Member::Field(field) => field
            .initializer
            .as_ref()
            .is_some_and(expr_has_escaping_inline_native_map_entry),
        Member::Method(method) => method
            .body
            .as_ref()
            .is_some_and(block_has_escaping_inline_native_map_entry),
        Member::Constructor(constructor) => constructor
            .body
            .as_ref()
            .is_some_and(block_has_escaping_inline_native_map_entry),
        Member::Type(nested) => type_has_escaping_inline_native_map_entry(nested),
        _ => false,
    })
}

fn block_has_escaping_inline_native_map_entry(block: &Block) -> bool {
    block
        .statements
        .iter()
        .any(stmt_has_escaping_inline_native_map_entry)
}

fn stmt_has_escaping_inline_native_map_entry(stmt: &Stmt) -> bool {
    let in_expr = |expr: &Expr| expr_has_escaping_inline_native_map_entry(expr);
    match stmt {
        Stmt::VarDecl { initializer, .. } | Stmt::Return(initializer) => {
            initializer.as_ref().is_some_and(in_expr)
        }
        Stmt::Expr(expr) | Stmt::Throw(expr) => in_expr(expr),
        Stmt::Assign { target, value } => in_expr(target) || in_expr(value),
        Stmt::If {
            condition,
            then_block,
            else_block,
        } => {
            in_expr(condition)
                || block_has_escaping_inline_native_map_entry(then_block)
                || else_block
                    .as_ref()
                    .is_some_and(block_has_escaping_inline_native_map_entry)
        }
        Stmt::While {
            condition, body, ..
        }
        | Stmt::DoWhile {
            body, condition, ..
        } => in_expr(condition) || block_has_escaping_inline_native_map_entry(body),
        Stmt::For {
            init,
            condition,
            update,
            body,
            ..
        } => {
            init.iter().any(stmt_has_escaping_inline_native_map_entry)
                || condition.as_ref().is_some_and(in_expr)
                || update.iter().any(in_expr)
                || block_has_escaping_inline_native_map_entry(body)
        }
        Stmt::EnhancedFor { iterable, body, .. } => {
            in_expr(iterable) || block_has_escaping_inline_native_map_entry(body)
        }
        Stmt::Switch { selector, cases } => {
            in_expr(selector)
                || cases.iter().any(|case| {
                    case.statements
                        .iter()
                        .any(stmt_has_escaping_inline_native_map_entry)
                })
        }
        Stmt::Try {
            resources,
            body,
            catches,
            finally_block,
        } => {
            resources
                .iter()
                .any(stmt_has_escaping_inline_native_map_entry)
                || block_has_escaping_inline_native_map_entry(body)
                || catches
                    .iter()
                    .any(|catch| block_has_escaping_inline_native_map_entry(&catch.body))
                || finally_block
                    .as_ref()
                    .is_some_and(block_has_escaping_inline_native_map_entry)
        }
        Stmt::Block(block) | Stmt::LabeledBlock { body: block, .. } => {
            block_has_escaping_inline_native_map_entry(block)
        }
        Stmt::ConstructorInvocation { args, .. } => args.iter().any(in_expr),
        _ => false,
    }
}

fn expr_has_escaping_inline_native_map_entry(expr: &Expr) -> bool {
    let nested = |expr: &Expr| expr_has_escaping_inline_native_map_entry(expr);
    match expr {
        Expr::Call { receiver, args, .. } => {
            args.iter()
                .any(|arg| map_entry_next_backing_field(arg).is_some())
                || receiver.as_deref().is_some_and(nested)
                || args.iter().any(nested)
        }
        Expr::New {
            qualifier,
            args,
            body,
            ..
        } => {
            args.iter()
                .any(|arg| map_entry_next_backing_field(arg).is_some())
                || qualifier.as_deref().is_some_and(nested)
                || args.iter().any(nested)
                || body.as_ref().is_some_and(|members| {
                    members.iter().any(|member| match member {
                        Member::Field(field) => field.initializer.as_ref().is_some_and(nested),
                        Member::Method(method) => method
                            .body
                            .as_ref()
                            .is_some_and(block_has_escaping_inline_native_map_entry),
                        Member::Constructor(constructor) => constructor
                            .body
                            .as_ref()
                            .is_some_and(block_has_escaping_inline_native_map_entry),
                        Member::Type(nested) => type_has_escaping_inline_native_map_entry(nested),
                        _ => false,
                    })
                })
        }
        Expr::FieldAccess(inner, _, _)
        | Expr::MethodReference {
            receiver: Some(inner),
            ..
        }
        | Expr::Unary { expr: inner, .. }
        | Expr::Cast { expr: inner, .. }
        | Expr::InstanceOf { expr: inner, .. } => nested(inner),
        Expr::ArrayAccess(left, right) | Expr::Binary { left, right, .. } => {
            nested(left) || nested(right)
        }
        Expr::Ternary {
            origin: _,
            condition,
            then_expr,
            else_expr,
        } => nested(condition) || nested(then_expr) || nested(else_expr),
        Expr::Switch { selector, cases } => {
            nested(selector) || cases.iter().any(|case| nested(&case.value))
        }
        Expr::ArrayCreation {
            dimensions,
            initializer,
            ..
        } => {
            dimensions.iter().any(nested)
                || initializer
                    .as_ref()
                    .is_some_and(|values| values.iter().any(nested))
        }
        Expr::ArrayInitializer(values) => values.iter().any(nested),
        Expr::Lambda { body, .. } => match body {
            LambdaBody::Expr(expr) => nested(expr),
            LambdaBody::Block(block) => block_has_escaping_inline_native_map_entry(block),
        },
        _ => false,
    }
}

fn type_has_mutated_live_native_map_local(ty: &TypeDecl) -> bool {
    ty.members.iter().any(|member| match member {
        Member::Method(method) => method
            .body
            .as_ref()
            .is_some_and(block_has_mutated_live_native_map_local),
        Member::Constructor(constructor) => constructor
            .body
            .as_ref()
            .is_some_and(block_has_mutated_live_native_map_local),
        Member::Type(nested) => type_has_mutated_live_native_map_local(nested),
        _ => false,
    })
}

fn block_has_mutated_live_native_map_local(block: &Block) -> bool {
    for (index, stmt) in block.statements.iter().enumerate() {
        if let Stmt::VarDecl {
            source_name,
            initializer: Some(initializer),
            ..
        } = stmt
            && map_entry_next_backing_field(initializer).is_some()
        {
            let mut aliases = HashSet::from([source_name.clone()]);
            if statements_require_live_map_entry_alias(&block.statements[index + 1..], &mut aliases)
            {
                return true;
            }
        }
        if stmt_has_nested_mutated_live_native_map_local(stmt) {
            return true;
        }
    }
    false
}

fn statements_require_live_map_entry_alias(
    statements: &[Stmt],
    aliases: &mut HashSet<String>,
) -> bool {
    for stmt in statements {
        if aliases.iter().any(|alias| {
            stmt_mutates_map_entry_local(stmt, alias)
                || stmt_passes_map_entry_local_as_argument(stmt, alias)
        }) {
            return true;
        }
        match stmt {
            Stmt::VarDecl {
                source_name: alias,
                initializer: Some(Expr::Var(source, _)),
                ..
            }
            | Stmt::Assign {
                target: Expr::Var(alias, _),
                value: Expr::Var(source, _),
            } if aliases.contains(source) => {
                aliases.insert(alias.clone());
            }
            _ => {}
        }
        if nested_stmt_requires_live_map_entry_alias(stmt, aliases) {
            return true;
        }
    }
    false
}

fn nested_stmt_requires_live_map_entry_alias(stmt: &Stmt, aliases: &HashSet<String>) -> bool {
    let in_block = |block: &Block| {
        statements_require_live_map_entry_alias(&block.statements, &mut aliases.clone())
    };
    match stmt {
        Stmt::If {
            then_block,
            else_block,
            ..
        } => in_block(then_block) || else_block.as_ref().is_some_and(in_block),
        Stmt::While { body, .. }
        | Stmt::DoWhile { body, .. }
        | Stmt::EnhancedFor { body, .. }
        | Stmt::Block(body)
        | Stmt::LabeledBlock { body, .. } => in_block(body),
        Stmt::For { init, body, .. } => {
            let mut loop_aliases = aliases.clone();
            statements_require_live_map_entry_alias(init, &mut loop_aliases)
                || statements_require_live_map_entry_alias(&body.statements, &mut loop_aliases)
        }
        Stmt::Switch { cases, .. } => cases.iter().any(|case| {
            statements_require_live_map_entry_alias(&case.statements, &mut aliases.clone())
        }),
        Stmt::Try {
            resources,
            body,
            catches,
            finally_block,
        } => {
            let mut try_aliases = aliases.clone();
            statements_require_live_map_entry_alias(resources, &mut try_aliases)
                || statements_require_live_map_entry_alias(&body.statements, &mut try_aliases)
                || catches.iter().any(|catch| in_block(&catch.body))
                || finally_block.as_ref().is_some_and(in_block)
        }
        _ => false,
    }
}

fn stmt_has_nested_mutated_live_native_map_local(stmt: &Stmt) -> bool {
    match stmt {
        Stmt::If {
            then_block,
            else_block,
            ..
        } => {
            block_has_mutated_live_native_map_local(then_block)
                || else_block
                    .as_ref()
                    .is_some_and(block_has_mutated_live_native_map_local)
        }
        Stmt::While { body, .. }
        | Stmt::DoWhile { body, .. }
        | Stmt::EnhancedFor { body, .. }
        | Stmt::Block(body)
        | Stmt::LabeledBlock { body, .. } => block_has_mutated_live_native_map_local(body),
        Stmt::For { init, body, .. } => {
            block_has_mutated_live_native_map_local(&Block {
                statements: init.clone(),
            }) || block_has_mutated_live_native_map_local(body)
        }
        Stmt::Switch { cases, .. } => cases.iter().any(|case| {
            block_has_mutated_live_native_map_local(&Block {
                statements: case.statements.clone(),
            })
        }),
        Stmt::Try {
            resources,
            body,
            catches,
            finally_block,
        } => {
            block_has_mutated_live_native_map_local(&Block {
                statements: resources.clone(),
            }) || block_has_mutated_live_native_map_local(body)
                || catches
                    .iter()
                    .any(|catch| block_has_mutated_live_native_map_local(&catch.body))
                || finally_block
                    .as_ref()
                    .is_some_and(block_has_mutated_live_native_map_local)
        }
        _ => false,
    }
}

fn stmt_mutates_map_entry_local(stmt: &Stmt, local: &str) -> bool {
    let in_expr = |expr: &Expr| expr_mutates_map_entry_local(expr, local);
    let in_block = |block: &Block| {
        block
            .statements
            .iter()
            .any(|stmt| stmt_mutates_map_entry_local(stmt, local))
    };
    match stmt {
        Stmt::VarDecl { initializer, .. } | Stmt::Return(initializer) => {
            initializer.as_ref().is_some_and(in_expr)
        }
        Stmt::Expr(expr) | Stmt::Throw(expr) => in_expr(expr),
        Stmt::Assign { target, value } => in_expr(target) || in_expr(value),
        Stmt::If {
            condition,
            then_block,
            else_block,
        } => {
            in_expr(condition) || in_block(then_block) || else_block.as_ref().is_some_and(in_block)
        }
        Stmt::While {
            condition, body, ..
        }
        | Stmt::DoWhile {
            body, condition, ..
        } => in_expr(condition) || in_block(body),
        Stmt::For {
            init,
            condition,
            update,
            body,
            ..
        } => {
            init.iter()
                .any(|stmt| stmt_mutates_map_entry_local(stmt, local))
                || condition.as_ref().is_some_and(in_expr)
                || update.iter().any(in_expr)
                || in_block(body)
        }
        Stmt::EnhancedFor { iterable, body, .. } => in_expr(iterable) || in_block(body),
        Stmt::Switch { selector, cases } => {
            in_expr(selector)
                || cases.iter().any(|case| {
                    case.statements
                        .iter()
                        .any(|stmt| stmt_mutates_map_entry_local(stmt, local))
                })
        }
        Stmt::Try {
            resources,
            body,
            catches,
            finally_block,
        } => {
            resources
                .iter()
                .any(|stmt| stmt_mutates_map_entry_local(stmt, local))
                || in_block(body)
                || catches.iter().any(|catch| in_block(&catch.body))
                || finally_block.as_ref().is_some_and(in_block)
        }
        Stmt::Block(block) | Stmt::LabeledBlock { body: block, .. } => in_block(block),
        Stmt::ConstructorInvocation { args, .. } => args.iter().any(in_expr),
        _ => false,
    }
}

fn expr_mutates_map_entry_local(expr: &Expr, local: &str) -> bool {
    match expr {
        Expr::Call {
            receiver,
            name,
            args,
            ..
        } => {
            (matches!(name.as_str(), "setValue" | "set_value")
                && matches!(receiver.as_deref(), Some(Expr::Var(name, _)) if name == local))
                || receiver
                    .as_deref()
                    .is_some_and(|expr| expr_mutates_map_entry_local(expr, local))
                || args
                    .iter()
                    .any(|expr| expr_mutates_map_entry_local(expr, local))
        }
        Expr::FieldAccess(inner, _, _)
        | Expr::MethodReference {
            receiver: Some(inner),
            ..
        }
        | Expr::Unary { expr: inner, .. }
        | Expr::Cast { expr: inner, .. }
        | Expr::InstanceOf { expr: inner, .. } => expr_mutates_map_entry_local(inner, local),
        Expr::ArrayAccess(left, right) | Expr::Binary { left, right, .. } => {
            expr_mutates_map_entry_local(left, local) || expr_mutates_map_entry_local(right, local)
        }
        Expr::Ternary {
            origin: _,
            condition,
            then_expr,
            else_expr,
        } => {
            expr_mutates_map_entry_local(condition, local)
                || expr_mutates_map_entry_local(then_expr, local)
                || expr_mutates_map_entry_local(else_expr, local)
        }
        _ => false,
    }
}

fn stmt_passes_map_entry_local_as_argument(stmt: &Stmt, local: &str) -> bool {
    let in_expr = |expr: &Expr| expr_passes_map_entry_local_as_argument(expr, local);
    let in_block = |block: &Block| {
        block
            .statements
            .iter()
            .any(|stmt| stmt_passes_map_entry_local_as_argument(stmt, local))
    };
    match stmt {
        Stmt::VarDecl { initializer, .. } | Stmt::Return(initializer) => {
            initializer.as_ref().is_some_and(in_expr)
        }
        Stmt::Expr(expr) | Stmt::Throw(expr) => in_expr(expr),
        Stmt::Assign { target, value } => in_expr(target) || in_expr(value),
        Stmt::If {
            condition,
            then_block,
            else_block,
        } => {
            in_expr(condition) || in_block(then_block) || else_block.as_ref().is_some_and(in_block)
        }
        Stmt::While {
            condition, body, ..
        }
        | Stmt::DoWhile {
            body, condition, ..
        } => in_expr(condition) || in_block(body),
        Stmt::For {
            init,
            condition,
            update,
            body,
            ..
        } => {
            init.iter()
                .any(|stmt| stmt_passes_map_entry_local_as_argument(stmt, local))
                || condition.as_ref().is_some_and(in_expr)
                || update.iter().any(in_expr)
                || in_block(body)
        }
        Stmt::EnhancedFor { iterable, body, .. } => in_expr(iterable) || in_block(body),
        Stmt::Switch { selector, cases } => {
            in_expr(selector)
                || cases.iter().any(|case| {
                    case.statements
                        .iter()
                        .any(|stmt| stmt_passes_map_entry_local_as_argument(stmt, local))
                })
        }
        Stmt::Try {
            resources,
            body,
            catches,
            finally_block,
        } => {
            resources
                .iter()
                .any(|stmt| stmt_passes_map_entry_local_as_argument(stmt, local))
                || in_block(body)
                || catches.iter().any(|catch| in_block(&catch.body))
                || finally_block.as_ref().is_some_and(in_block)
        }
        Stmt::Block(block) | Stmt::LabeledBlock { body: block, .. } => in_block(block),
        Stmt::ConstructorInvocation { args, .. } => args.iter().any(in_expr),
        _ => false,
    }
}

fn expr_passes_map_entry_local_as_argument(expr: &Expr, local: &str) -> bool {
    let nested = |expr: &Expr| expr_passes_map_entry_local_as_argument(expr, local);
    match expr {
        Expr::Call { receiver, args, .. } => {
            args.iter()
                .any(|arg| matches!(arg, Expr::Var(name, _) if name == local))
                || receiver.as_deref().is_some_and(nested)
                || args.iter().any(nested)
        }
        Expr::New {
            qualifier, args, ..
        } => {
            args.iter()
                .any(|arg| matches!(arg, Expr::Var(name, _) if name == local))
                || qualifier.as_deref().is_some_and(nested)
                || args.iter().any(nested)
        }
        Expr::FieldAccess(inner, _, _)
        | Expr::MethodReference {
            receiver: Some(inner),
            ..
        }
        | Expr::Unary { expr: inner, .. }
        | Expr::Cast { expr: inner, .. }
        | Expr::InstanceOf { expr: inner, .. } => nested(inner),
        Expr::ArrayAccess(left, right) | Expr::Binary { left, right, .. } => {
            nested(left) || nested(right)
        }
        Expr::Ternary {
            origin: _,
            condition,
            then_expr,
            else_expr,
        } => nested(condition) || nested(then_expr) || nested(else_expr),
        Expr::Switch { selector, cases } => {
            nested(selector) || cases.iter().any(|case| nested(&case.value))
        }
        Expr::ArrayCreation {
            dimensions,
            initializer,
            ..
        } => {
            dimensions.iter().any(nested)
                || initializer
                    .as_ref()
                    .is_some_and(|values| values.iter().any(nested))
        }
        Expr::ArrayInitializer(values) => values.iter().any(nested),
        Expr::Lambda { body, .. } => match body {
            LambdaBody::Expr(expr) => nested(expr),
            LambdaBody::Block(block) => block
                .statements
                .iter()
                .any(|stmt| stmt_passes_map_entry_local_as_argument(stmt, local)),
        },
        _ => false,
    }
}

fn type_has_live_native_map_parameter(ty: &TypeDecl) -> bool {
    ty.members.iter().any(|member| match member {
        Member::Method(method) => method.body.as_ref().is_some_and(|body| {
            method.params.iter().any(|param| {
                matches!(&param.ty, JavaType::Named { name, .. }
                    if matches!(name.as_str(),
                        "Map" | "java.util.Map"
                            | "SortedMap" | "java.util.SortedMap"
                            | "NavigableMap" | "java.util.NavigableMap"
                            | "HashMap" | "java.util.HashMap"
                            | "LinkedHashMap" | "java.util.LinkedHashMap"
                            | "TreeMap" | "java.util.TreeMap"))
                    && body.statements.iter().any(|stmt| {
                        stmt_uses_native_map_entry_next_on_field(
                            stmt,
                            &param.source_name,
                            &crate::parser::to_snake_case(&param.source_name),
                        )
                    })
            })
        }),
        Member::Type(nested) => type_has_live_native_map_parameter(nested),
        _ => false,
    })
}

fn nullable_live_native_map_field_slots(
    program: &Program,
    live_fields: &HashSet<(String, String)>,
) -> (HashSet<(String, String)>, HashSet<(String, String)>) {
    let mut nullable_keys = HashSet::new();
    let mut nullable_values = HashSet::new();
    for ty in &program.types {
        for member in &ty.members {
            let Member::Field(field) = member else {
                continue;
            };
            let key = (ty.name.clone(), field.name.clone());
            if !live_fields.contains(&key) {
                continue;
            }
            let rust_name = crate::parser::to_snake_case(&field.name);
            let mut slots = (false, false);
            for member in &ty.members {
                match member {
                    Member::Method(method) => {
                        if let Some(body) = &method.body {
                            merge_nullable_map_slots(
                                &mut slots,
                                block_nullable_map_field_put_slots(body, &field.name, &rust_name),
                            );
                        }
                    }
                    Member::Constructor(ctor) => {
                        if let Some(body) = &ctor.body {
                            merge_nullable_map_slots(
                                &mut slots,
                                block_nullable_map_field_put_slots(body, &field.name, &rust_name),
                            );
                        }
                    }
                    _ => {}
                }
            }
            if slots.0 {
                nullable_keys.insert(key.clone());
            }
            if slots.1 {
                nullable_values.insert(key);
            }
        }
    }
    (nullable_keys, nullable_values)
}

fn merge_nullable_map_slots(target: &mut (bool, bool), next: (bool, bool)) {
    target.0 |= next.0;
    target.1 |= next.1;
}

fn block_nullable_map_field_put_slots(
    block: &Block,
    source_name: &str,
    rust_name: &str,
) -> (bool, bool) {
    let mut slots = (false, false);
    for stmt in &block.statements {
        merge_nullable_map_slots(
            &mut slots,
            stmt_nullable_map_field_put_slots(stmt, source_name, rust_name),
        );
    }
    slots
}

fn stmt_nullable_map_field_put_slots(
    stmt: &Stmt,
    source_name: &str,
    rust_name: &str,
) -> (bool, bool) {
    let expr_slots = |expr: &Expr| expr_nullable_map_field_put_slots(expr, source_name, rust_name);
    let block_slots =
        |block: &Block| block_nullable_map_field_put_slots(block, source_name, rust_name);
    let mut slots = (false, false);
    match stmt {
        Stmt::VarDecl { initializer, .. } | Stmt::Return(initializer) => {
            if let Some(expr) = initializer {
                merge_nullable_map_slots(&mut slots, expr_slots(expr));
            }
        }
        Stmt::Expr(expr) | Stmt::Throw(expr) => {
            merge_nullable_map_slots(&mut slots, expr_slots(expr));
        }
        Stmt::Assign { target, value } => {
            merge_nullable_map_slots(&mut slots, expr_slots(target));
            merge_nullable_map_slots(&mut slots, expr_slots(value));
        }
        Stmt::If {
            condition,
            then_block,
            else_block,
        } => {
            merge_nullable_map_slots(&mut slots, expr_slots(condition));
            merge_nullable_map_slots(&mut slots, block_slots(then_block));
            if let Some(block) = else_block {
                merge_nullable_map_slots(&mut slots, block_slots(block));
            }
        }
        Stmt::While {
            condition, body, ..
        }
        | Stmt::DoWhile {
            condition, body, ..
        } => {
            merge_nullable_map_slots(&mut slots, expr_slots(condition));
            merge_nullable_map_slots(&mut slots, block_slots(body));
        }
        Stmt::For {
            init,
            condition,
            update,
            body,
            ..
        } => {
            for stmt in init {
                merge_nullable_map_slots(
                    &mut slots,
                    stmt_nullable_map_field_put_slots(stmt, source_name, rust_name),
                );
            }
            if let Some(condition) = condition {
                merge_nullable_map_slots(&mut slots, expr_slots(condition));
            }
            for expr in update {
                merge_nullable_map_slots(&mut slots, expr_slots(expr));
            }
            merge_nullable_map_slots(&mut slots, block_slots(body));
        }
        Stmt::EnhancedFor { iterable, body, .. } => {
            merge_nullable_map_slots(&mut slots, expr_slots(iterable));
            merge_nullable_map_slots(&mut slots, block_slots(body));
        }
        Stmt::Switch { selector, cases } => {
            merge_nullable_map_slots(&mut slots, expr_slots(selector));
            for case in cases {
                for stmt in &case.statements {
                    merge_nullable_map_slots(
                        &mut slots,
                        stmt_nullable_map_field_put_slots(stmt, source_name, rust_name),
                    );
                }
            }
        }
        Stmt::Try {
            resources,
            body,
            catches,
            finally_block,
        } => {
            for stmt in resources {
                merge_nullable_map_slots(
                    &mut slots,
                    stmt_nullable_map_field_put_slots(stmt, source_name, rust_name),
                );
            }
            merge_nullable_map_slots(&mut slots, block_slots(body));
            for catch in catches {
                merge_nullable_map_slots(&mut slots, block_slots(&catch.body));
            }
            if let Some(block) = finally_block {
                merge_nullable_map_slots(&mut slots, block_slots(block));
            }
        }
        Stmt::Block(block) | Stmt::LabeledBlock { body: block, .. } => {
            merge_nullable_map_slots(&mut slots, block_slots(block));
        }
        Stmt::ConstructorInvocation { args, .. } => {
            for expr in args {
                merge_nullable_map_slots(&mut slots, expr_slots(expr));
            }
        }
        _ => {}
    }
    slots
}

fn expr_nullable_map_field_put_slots(
    expr: &Expr,
    source_name: &str,
    rust_name: &str,
) -> (bool, bool) {
    let nested = |expr: &Expr| expr_nullable_map_field_put_slots(expr, source_name, rust_name);
    let mut slots = (false, false);
    match expr {
        Expr::Call {
            receiver,
            name,
            args,
            ..
        } => {
            if matches!(name.as_str(), "put" | "putIfAbsent" | "put_if_absent")
                && args.len() == 2
                && receiver.as_deref().is_some_and(|receiver| {
                    expr_is_named_instance_field(receiver, source_name, rust_name)
                })
            {
                slots.0 |= matches!(args[0], Expr::Literal(crate::java_ir::Literal::Null));
                slots.1 |= matches!(args[1], Expr::Literal(crate::java_ir::Literal::Null));
            }
            if let Some(receiver) = receiver {
                merge_nullable_map_slots(&mut slots, nested(receiver));
            }
            for arg in args {
                merge_nullable_map_slots(&mut slots, nested(arg));
            }
        }
        Expr::New {
            qualifier, args, ..
        } => {
            if let Some(qualifier) = qualifier {
                merge_nullable_map_slots(&mut slots, nested(qualifier));
            }
            for arg in args {
                merge_nullable_map_slots(&mut slots, nested(arg));
            }
        }
        Expr::FieldAccess(inner, _, _)
        | Expr::MethodReference {
            receiver: Some(inner),
            ..
        }
        | Expr::Unary { expr: inner, .. }
        | Expr::Cast { expr: inner, .. }
        | Expr::InstanceOf { expr: inner, .. } => {
            merge_nullable_map_slots(&mut slots, nested(inner));
        }
        Expr::ArrayAccess(left, right) | Expr::Binary { left, right, .. } => {
            merge_nullable_map_slots(&mut slots, nested(left));
            merge_nullable_map_slots(&mut slots, nested(right));
        }
        Expr::Ternary {
            origin: _,
            condition,
            then_expr,
            else_expr,
        } => {
            merge_nullable_map_slots(&mut slots, nested(condition));
            merge_nullable_map_slots(&mut slots, nested(then_expr));
            merge_nullable_map_slots(&mut slots, nested(else_expr));
        }
        Expr::Switch { selector, cases } => {
            merge_nullable_map_slots(&mut slots, nested(selector));
            for case in cases {
                merge_nullable_map_slots(&mut slots, nested(&case.value));
            }
        }
        Expr::ArrayCreation {
            dimensions,
            initializer,
            ..
        } => {
            for dimension in dimensions {
                merge_nullable_map_slots(&mut slots, nested(dimension));
            }
            if let Some(values) = initializer {
                for value in values {
                    merge_nullable_map_slots(&mut slots, nested(value));
                }
            }
        }
        Expr::ArrayInitializer(values) => {
            for value in values {
                merge_nullable_map_slots(&mut slots, nested(value));
            }
        }
        Expr::Lambda { body, .. } => match body {
            LambdaBody::Expr(expr) => merge_nullable_map_slots(&mut slots, nested(expr)),
            LambdaBody::Block(block) => merge_nullable_map_slots(
                &mut slots,
                block_nullable_map_field_put_slots(block, source_name, rust_name),
            ),
        },
        _ => {}
    }
    slots
}

fn expr_is_named_instance_field(expr: &Expr, source_name: &str, rust_name: &str) -> bool {
    matches!(expr, Expr::Var(name, _) if name == source_name || name == rust_name)
        || matches!(expr, Expr::FieldAccess(receiver, name, _)
            if (name == source_name || name == rust_name)
                && (matches!(receiver.as_ref(), Expr::This)
                    || matches!(receiver.as_ref(), Expr::Var(value, _) if value == "this")))
}

fn map_entry_next_backing_field<'a>(expr: &'a Expr) -> Option<&'a Expr> {
    let Expr::Call {
        receiver: Some(iterator),
        name,
        args,
        ..
    } = expr
    else {
        return None;
    };
    if name != "next" || !args.is_empty() {
        return None;
    }
    let Expr::Call {
        receiver: Some(entry_set),
        name,
        args,
        ..
    } = iterator.as_ref()
    else {
        return None;
    };
    if name != "iterator" || !args.is_empty() {
        return None;
    }
    let Expr::Call {
        receiver: Some(map),
        name,
        args,
        ..
    } = entry_set.as_ref()
    else {
        return None;
    };
    (matches!(name.as_str(), "entrySet" | "entry_set") && args.is_empty()).then_some(map.as_ref())
}

fn expr_uses_native_map_entry_next_on_field(
    expr: &Expr,
    source_name: &str,
    rust_name: &str,
) -> bool {
    if map_entry_next_backing_field(expr)
        .is_some_and(|map| expr_is_named_instance_field(map, source_name, rust_name))
    {
        return true;
    }
    let nested =
        |expr: &Expr| expr_uses_native_map_entry_next_on_field(expr, source_name, rust_name);
    match expr {
        Expr::Call { receiver, args, .. } => {
            receiver.as_deref().is_some_and(nested) || args.iter().any(nested)
        }
        Expr::New {
            qualifier,
            args,
            body,
            ..
        } => {
            qualifier.as_deref().is_some_and(nested)
                || args.iter().any(nested)
                || body.as_ref().is_some_and(|members| {
                    members.iter().any(|member| match member {
                        Member::Field(field) => field.initializer.as_ref().is_some_and(nested),
                        Member::Method(method) => method.body.as_ref().is_some_and(|body| {
                            body.statements.iter().any(|stmt| {
                                stmt_uses_native_map_entry_next_on_field(
                                    stmt,
                                    source_name,
                                    rust_name,
                                )
                            })
                        }),
                        _ => false,
                    })
                })
        }
        Expr::FieldAccess(inner, _, _)
        | Expr::MethodReference {
            receiver: Some(inner),
            ..
        }
        | Expr::Unary { expr: inner, .. }
        | Expr::Cast { expr: inner, .. }
        | Expr::InstanceOf { expr: inner, .. } => nested(inner),
        Expr::ArrayAccess(left, right) | Expr::Binary { left, right, .. } => {
            nested(left) || nested(right)
        }
        Expr::Ternary {
            origin: _,
            condition,
            then_expr,
            else_expr,
        } => nested(condition) || nested(then_expr) || nested(else_expr),
        Expr::Switch { selector, cases } => {
            nested(selector) || cases.iter().any(|case| nested(&case.value))
        }
        Expr::ArrayCreation {
            dimensions,
            initializer,
            ..
        } => {
            dimensions.iter().any(nested)
                || initializer
                    .as_ref()
                    .is_some_and(|values| values.iter().any(nested))
        }
        Expr::ArrayInitializer(values) => values.iter().any(nested),
        Expr::Lambda { body, .. } => match body {
            LambdaBody::Expr(expr) => nested(expr),
            LambdaBody::Block(block) => block
                .statements
                .iter()
                .any(|stmt| stmt_uses_native_map_entry_next_on_field(stmt, source_name, rust_name)),
        },
        _ => false,
    }
}

fn stmt_uses_native_map_entry_next_on_field(
    stmt: &Stmt,
    source_name: &str,
    rust_name: &str,
) -> bool {
    let in_expr =
        |expr: &Expr| expr_uses_native_map_entry_next_on_field(expr, source_name, rust_name);
    let in_block = |block: &Block| {
        block
            .statements
            .iter()
            .any(|stmt| stmt_uses_native_map_entry_next_on_field(stmt, source_name, rust_name))
    };
    match stmt {
        Stmt::VarDecl { initializer, .. } | Stmt::Return(initializer) => {
            initializer.as_ref().is_some_and(in_expr)
        }
        Stmt::Expr(expr) | Stmt::Throw(expr) => in_expr(expr),
        Stmt::Assign { target, value } => in_expr(target) || in_expr(value),
        Stmt::If {
            condition,
            then_block,
            else_block,
        } => {
            in_expr(condition) || in_block(then_block) || else_block.as_ref().is_some_and(in_block)
        }
        Stmt::While {
            condition, body, ..
        }
        | Stmt::DoWhile {
            condition, body, ..
        } => in_expr(condition) || in_block(body),
        Stmt::For {
            init,
            condition,
            update,
            body,
            ..
        } => {
            init.iter()
                .any(|stmt| stmt_uses_native_map_entry_next_on_field(stmt, source_name, rust_name))
                || condition.as_ref().is_some_and(in_expr)
                || update.iter().any(in_expr)
                || in_block(body)
        }
        Stmt::EnhancedFor { iterable, body, .. } => in_expr(iterable) || in_block(body),
        Stmt::Switch { selector, cases } => {
            in_expr(selector)
                || cases.iter().any(|case| {
                    case.statements.iter().any(|stmt| {
                        stmt_uses_native_map_entry_next_on_field(stmt, source_name, rust_name)
                    })
                })
        }
        Stmt::Try {
            resources,
            body,
            catches,
            finally_block,
        } => {
            resources
                .iter()
                .any(|stmt| stmt_uses_native_map_entry_next_on_field(stmt, source_name, rust_name))
                || in_block(body)
                || catches.iter().any(|catch| in_block(&catch.body))
                || finally_block.as_ref().is_some_and(in_block)
        }
        Stmt::Block(block) | Stmt::LabeledBlock { body: block, .. } => in_block(block),
        Stmt::ConstructorInvocation { args, .. } => args.iter().any(in_expr),
        _ => false,
    }
}

fn promote_anonymous_class_bases_to_source_hierarchy_carriers(plan: &mut RepresentationPlan) {
    let bases = plan
        .anonymous_class_bases
        .iter()
        .cloned()
        .collect::<Vec<_>>();
    for base in bases {
        let variants = source_hierarchy_carrier_variants_for_root(plan, &base);
        let Some(entry) = plan.types.get_mut(&base) else {
            continue;
        };
        if !matches!(entry.representation, ObjectRepresentation::ConcreteStruct) {
            continue;
        }
        entry.representation = ObjectRepresentation::SourceHierarchyCarrier {
            carrier_name: format!(
                "{}Value",
                crate::java_naming::rust_name_for_java_named_type(&base)
            ),
            variants,
        };
    }
}

fn keep_source_platform_facade_subclasses_concrete(
    program: &Program,
    plan: &mut RepresentationPlan,
) {
    for ty in &program.types {
        keep_source_platform_facade_subclass_concrete(ty, plan);
    }
}

fn keep_source_platform_facade_subclass_concrete(ty: &TypeDecl, plan: &mut RepresentationPlan) {
    if ty.kind != TypeKind::Interface
        && (crate::stdlib::is_java_platform_facade_type_name(&ty.name)
            || ty
                .extends
                .as_deref()
                .is_some_and(crate::stdlib::is_java_platform_facade_type_name))
    {
        plan.types.insert(
            ty.name.clone(),
            TypeRepresentation {
                java_name: ty.name.clone(),
                representation: ObjectRepresentation::ConcreteStruct,
                provenance: RepresentationProvenance::CorpusAnalysis,
                direct_subtypes: plan
                    .type_representation(&ty.name)
                    .map(|entry| entry.direct_subtypes.clone())
                    .unwrap_or_default(),
            },
        );
    }
    for member in &ty.members {
        if let Member::Type(nested) = member {
            keep_source_platform_facade_subclass_concrete(nested, plan);
        }
    }
}

fn expand_source_hierarchy_carrier_variants(plan: &mut RepresentationPlan) {
    let roots = plan
        .types
        .iter()
        .filter_map(|(name, representation)| {
            matches!(
                representation.representation,
                ObjectRepresentation::SourceHierarchyCarrier { .. }
            )
            .then_some(name.clone())
        })
        .collect::<Vec<_>>();
    for root in roots {
        let variants = source_hierarchy_carrier_variants_for_root(plan, &root);
        if let Some(entry) = plan.types.get_mut(&root)
            && let ObjectRepresentation::SourceHierarchyCarrier {
                variants: existing, ..
            } = &mut entry.representation
        {
            *existing = variants;
        }
    }
}

fn source_hierarchy_carrier_variants_for_root(
    plan: &RepresentationPlan,
    root: &str,
) -> Vec<String> {
    let mut seen = BTreeSet::new();
    let mut names = Vec::new();
    collect_source_hierarchy_carrier_variants(plan, root, &mut seen, &mut names);
    names
        .into_iter()
        .map(|name| crate::java_naming::rust_name_for_java_named_type(&name))
        .collect()
}

fn collect_source_hierarchy_carrier_variants(
    plan: &RepresentationPlan,
    type_name: &str,
    seen: &mut BTreeSet<String>,
    names: &mut Vec<String>,
) {
    if !seen.insert(type_name.to_string()) {
        return;
    }
    if !plan.abstract_source_types.contains(type_name) {
        names.push(type_name.to_string());
    }
    let direct_subtypes = plan
        .type_representation(type_name)
        .map(|entry| entry.direct_subtypes.clone())
        .unwrap_or_default();
    for subtype in direct_subtypes {
        collect_source_hierarchy_carrier_variants(plan, &subtype, seen, names);
    }
}

fn representation_for_strategy_with_external_final_facade_policy(
    type_name: &str,
    representation: ObjectRepresentation,
    provenance: FactProvenance,
    facts: &EffectiveFacts<'_>,
) -> ObjectRepresentation {
    if matches!(type_name, crate::class_initialization::CHECKSUM_OWNER | "Checksum")
        && crate::native_operation_backend::default_owner(type_name, facts.base_facts())
        && crate::native_checksum_plan::backend_selected(facts.base_facts())
    {
        return ObjectRepresentation::ConcreteStruct;
    }
    if facts.native_file_input_stream_reference_carrier(&JavaType::Named {
        name: type_name.to_string(), args: Vec::new(),
    }) || facts.native_input_stream_reference_environment(&JavaType::Named {
        name: type_name.to_string(), args: Vec::new(),
    }) { return ObjectRepresentation::ConcreteStruct; }
    if facts.native_number_reference_carrier(&JavaType::Named {
        name: type_name.to_string(), args: Vec::new(),
    }) || facts.native_boxed_number_primitive(&JavaType::Named {
        name: type_name.to_string(), args: Vec::new(),
    }).is_some() || facts.native_boxed_character(&JavaType::Named {
        name: type_name.to_string(), args: Vec::new(),
    }) {
        return ObjectRepresentation::ConcreteStruct;
    }
    if facts
        .native_functional_carrier(&JavaType::Named {
            name: type_name.to_string(),
            args: Vec::new(),
        })
        .is_some()
    {
        return ObjectRepresentation::ConcreteStruct;
    }
    if matches!(representation, ObjectRepresentation::ErasedObject)
        && provenance == FactProvenance::ExternalLibraryPack
        && external_final_facade_should_keep_concrete_dispatch(
            &JavaType::Named {
                name: type_name.to_string(),
                args: Vec::new(),
            },
            facts,
        )
    {
        ObjectRepresentation::ConcreteStruct
    } else {
        representation
    }
}

fn external_final_facade_should_keep_concrete_dispatch(
    java_ty: &JavaType,
    facts: &EffectiveFacts<'_>,
) -> bool {
    facts.is_final_type(java_ty) && crate::stdlib::java_collection_kind_for_type(java_ty).is_some()
}

impl RepresentationPlan {
    /// Physical projection only. The world must have been selected on raw units.
    pub fn with_world_plan(mut self, world: crate::execution_world::WorldPlan) -> Self {
        if world.is_jvm(){
            for (name,entry) in &mut self.types {
                self.world_native_representations.entry(name.clone()).or_insert_with(||entry.representation.clone());
                entry.representation=ObjectRepresentation::JvmReference;
            }
        }else{
            for (name,representation) in self.world_native_representations.drain(){if let Some(entry)=self.types.get_mut(&name){entry.representation=representation;}}
        }
        self.world_plan=world;self
    }
    pub fn world_plan(&self) -> &crate::execution_world::WorldPlan { &self.world_plan }
    pub fn project_world_slot(&self,shape:&crate::slot_shape::RustSlotShape)->crate::slot_shape::RustSlotShape {self.world_plan.project_slot(shape)}

    pub(crate) fn canonical_native_primitive_array_allocation(
        &self, ty: &JavaType,
    ) -> Option<crate::storage_strategy::StoragePlacement> {
        if self.world_plan.is_jvm() { return None; }
        self.canonical_primitive_arrays.allocation(ty)
    }

    pub(crate) fn require_canonical_native_primitive_array(&mut self, ty: &JavaType) {
        if !self.world_plan.is_jvm() {
            self.canonical_primitive_arrays.select_type(ty);
        }
    }

    pub(crate) fn select_native_source_output_stream(
        &mut self,
        name: String,
        parent: crate::native_output_stream_call::OutputStreamParent,
    ) {
        if !self.world_plan.is_jvm() {
            self.native_source_output_streams.insert(name, parent);
        }
    }

    pub(crate) fn has_native_source_output_stream(&self, name: &str) -> bool {
        !self.world_plan.is_jvm() && self.native_source_output_streams.contains_key(name)
    }

    pub(crate) fn has_native_source_filter_output_stream(&self, name: &str) -> bool {
        !self.world_plan.is_jvm()
            && self.native_source_output_streams.get(name)
                == Some(&crate::native_output_stream_call::OutputStreamParent::FilterOutputStream)
    }

    pub(crate) fn select_native_source_filter_input_stream(&mut self, name: String) {
        if !self.world_plan.is_jvm() {
            self.native_source_filter_input_streams.insert(name);
        }
    }

    pub(crate) fn has_native_source_filter_input_stream(&self, name: &str) -> bool {
        !self.world_plan.is_jvm() && self.native_source_filter_input_streams.contains(name)
    }

    pub(crate) fn owns_native_filter_stream_conversion(&self, from: &str, to: &str) -> bool {
        if self.world_plan.is_jvm() {
            return false;
        }
        let rust_name_matches = |name: &String| crate::java_naming::rust_name_for_java_named_type(name) == from;
        match to {
            "InputStream" | "JavaIoInputStream" =>
                self.native_source_filter_input_streams.iter().any(rust_name_matches),
            "OutputStream" | "JavaIoOutputStream" =>
                self.native_source_output_streams.keys().any(rust_name_matches),
            _ => false,
        }
    }

    pub(crate) fn canonical_native_primitive_array_descriptor(&self, descriptor: &str) -> bool {
        !self.world_plan.is_jvm() && self.canonical_primitive_arrays.contains_descriptor(descriptor)
    }

    /// Captured native plan for diagnostics; world-sensitive consumers use the
    /// two guarded queries above, rather than borrowing this set as authority.
    pub(crate) fn canonical_native_primitive_array_policy(
        &self,
    ) -> &crate::native_primitive_array_policy::NativePrimitiveArrayPolicy {
        &self.canonical_primitive_arrays
    }

    pub(crate) fn install_hierarchy_products(
        &mut self,
        program: &Program,
        signatures: &crate::signature::SignaturePlan,
    ) {
        self.hierarchy_products = Some(std::sync::Arc::new(
            crate::hierarchy_products::HierarchyProductPlan::from_signatures(
                program, self, signatures,
            ),
        ));
    }
    pub(crate) fn hierarchy_product_root(
        &self,
        name: &str,
    ) -> Option<&crate::hierarchy_products::HierarchyProductRoot> {
        self.hierarchy_products.as_ref()?.roots.get(name)
    }

    pub(crate) fn abstract_owner_is_construction_only(&self, owner: &str) -> bool {
        self.construction_only_abstract_owners.contains(owner)
            || self.type_representation(owner).is_some_and(|entry| {
                self.construction_only_abstract_owners
                    .contains(entry.java_name())
            })
    }

    pub(crate) fn admit_authenticated_abstract_templates(
        &mut self,
        program: &Program,
        facts: &FactSet,
        prepared: Option<&crate::original_string_type_binding::PreparedOriginalTypeReplay>,
    ) {
        if !self.world_plan.is_jvm() {
            self.construction_only_abstract_owners.extend(
                crate::abstract_declaration::authenticated_construction_templates(program, &facts.captures, prepared),
            );
        }
    }

    pub(crate) fn abstract_owner_has_no_runtime_instances(&self, owner: &str) -> bool {
        self.abstract_owner_is_declaration_only(owner)
            || self.abstract_owner_is_construction_only(owner)
            || self.abstract_owner_uses_runtime_carrier(owner)
    }

    /// An abstract declaration's layout payload is never a Java reference
    /// endpoint. This does not suppress its bodies or construction support:
    /// concrete descendants and nominal hierarchy views own runtime dispatch.
    pub(crate) fn abstract_source_payload_is_not_reference(
        &self, owner: &TypeDecl, program: &Program,
    ) -> bool {
        if owner.kind != TypeKind::Class
            || !owner.modifiers.contains(&Modifier::Abstract)
            || !self.abstract_source_types.contains(&owner.name)
            || self.types.get(&owner.name).is_none()
        { return false; }
        let current = all_types(program);
        if current.iter().filter(|ty| ty.name == owner.name).count() != 1
            || !current.iter().any(|ty| std::ptr::eq(*ty, owner))
        { return false; }
        let Some(original) = owner.original_declaration.as_ref() else { return false; };
        if !original.matches_type_declaration(owner)
            || owner.source_names.as_ref().and_then(|names| names.original_declaration.as_ref()) != Some(original)
        { return false; }
        // Current modifiers are mutable IR. Replay the private syntax identity
        // before treating this payload as uninhabitable; a same-leaf name or a
        // transplanted modifier is insufficient.
        let raw = crate::parser::parse_java_source(&original.original_source_arc());
        if raw.diagnostics.has_errors() { return false; }
        let mut originals = all_types(&raw.program).into_iter().filter(|ty|
            ty.original_declaration.as_ref() == Some(original));
        let Some(declaration) = originals.next() else { return false; };
        originals.next().is_none()
            && declaration.kind == TypeKind::Class
            && declaration.modifiers.contains(&Modifier::Abstract)
    }

    pub(crate) fn abstract_owner_uses_runtime_carrier(&self, owner: &str) -> bool {
        self.type_representation(owner).is_some_and(|entry| {
            self.abstract_source_types.contains(entry.java_name())
                && matches!(
                    entry.representation(),
                    ObjectRepresentation::SourceHierarchyCarrier { .. }
                )
        })
    }

    pub(crate) fn abstract_owner_is_declaration_only(&self, owner: &str) -> bool {
        self.declaration_only_abstract_owners.contains(owner)
            || self.type_representation(owner).is_some_and(|entry| {
                self.declaration_only_abstract_owners
                    .contains(entry.java_name())
            })
    }
    #[cfg(test)]
    pub(crate) fn insert_test_type_representation(&mut self, entry: TypeRepresentation) {
        self.types.insert(entry.java_name.clone(), entry);
    }

    #[cfg(test)]
    pub(crate) fn insert_test_storage_facts(
        &mut self,
        type_name: impl Into<String>,
        facts: crate::storage_strategy::TypeStorageFacts,
    ) {
        self.storage.insert(type_name.into(), facts);
    }

    pub(crate) fn extend_solved_source_storage(&mut self, storage: crate::storage_strategy::StoragePlan) -> bool {
        let before = self.storage.clone();
        self.storage.extend_from(storage);
        self.storage != before
    }

    pub(crate) fn raw_generic_arguments_for(&self, type_name: &str) -> Option<&[JavaType]> {
        self.raw_generic_arguments
            .get(type_name)
            .or_else(|| {
                let declaration = self.type_representation(type_name)?;
                self.raw_generic_arguments.get(declaration.java_name())
            })
            .map(Vec::as_slice)
    }

    pub(crate) fn erased_wildcard_bound_carrier_for(
        &self,
        type_name: &str,
        index: usize,
    ) -> Option<&str> {
        let carriers = self
            .erased_wildcard_bound_carriers
            .get(type_name)
            .or_else(|| {
                let simple = type_name.rsplit('.').next().unwrap_or(type_name);
                let mut matches = self
                    .erased_wildcard_bound_carriers
                    .iter()
                    .filter(|(name, _)| name.rsplit('.').next() == Some(simple));
                let (_, carriers) = matches.next()?;
                matches.next().is_none().then_some(carriers)
            })?;
        carriers.get(index)?.as_deref()
    }

    pub(crate) fn producer_erasure_contract(
        &self,
        interface: &TypeDecl,
    ) -> Option<&crate::source_callback_erasure::ProducerErasureContract> {
        self.producer_erasure_contracts.get(&interface.name)
    }

    pub(crate) fn source_interface_static_owner(&self, owner: &str) -> Option<&str> {
        let owner = self.type_representation(owner).map(|entry| entry.java_name()).unwrap_or(owner);
        self.source_interface_static_owners.get(owner).map(String::as_str)
    }

    pub(crate) fn producer_erasure_contract_for_name(
        &self,
        name: &str,
    ) -> Option<&crate::source_callback_erasure::ProducerErasureContract> {
        let declaration = self.type_representation(name)?;
        self.producer_erasure_contracts.get(declaration.java_name())
    }

    /// Renderer query on the immutable prepared plan. Consumers with a current
    /// AST must additionally use source_producer_declaration below.
    pub(crate) fn source_producer_declaration_for_name(
        &self, name: &str, facts: &FactSet,
    ) -> Option<&crate::source_callback_erasure::SourceProducerDeclaration> {
        let owner = self.current_parsed_source_owner_with_facts(name, facts)?;
        let proof = self.source_producer_declarations.get(owner)?;
        if self.prepared_source_aliases.iter().any(|(alias, selected)| selected.as_deref() == Some(owner)
            && source_owner_spelling_has_selected_override(alias, owner, facts)) { return None; }
        if let Some(parent) = proof.parent() {
            let parent_proof = self.source_producer_declaration_for_name(&parent.name, facts)?;
            if !parent_proof.matches_current(parent)
                || !parent_proof.has_default_method_backend(facts)
                || !proof.has_default_method_backend(facts)
            {
                return None;
            }
        }
        self.matches_current_source_identity(proof.declaration(), facts).then_some(proof)
    }

    pub(crate) fn source_producer_declaration(
        &self, interface: &TypeDecl, program: &Program, facts: &FactSet,
    ) -> Option<&crate::source_callback_erasure::SourceProducerDeclaration> {
        let owner = self.current_source_owner_in_program(&interface.name, facts, program)?;
        let mut current = all_types(program).into_iter().filter(|ty| ty.name == owner);
        let declaration = current.next()?;
        if current.next().is_some() || declaration != interface { return None; }
        let proof = self.source_producer_declaration_for_name(&interface.name, facts)?;
        if let Some(parent) = proof.parent()
            && self.current_source_declaration_in_program(&parent.name, facts, program) != Some(parent)
        {
            return None;
        }
        proof.matches_current(declaration).then_some(proof)
    }

    /// Immutable physical transport classification, never permission to copy
    /// or construct a callback. Current declaration/signature proof is separate.
    pub(crate) fn has_source_producer_result_transport(&self, ty: &JavaType) -> bool {
        let JavaType::Named { name, args } = ty else { return false; };
        self.prepared_source_aliases.get(name).and_then(Option::as_deref)
            .and_then(|owner| self.source_producer_declarations.get(owner))
            .is_some_and(|proof| args.is_empty()
                || args.len() == proof.declaration().type_params.len())
    }

    pub(crate) fn uses_erased_producer_result(&self, ty: &JavaType) -> bool {
        let JavaType::Named { name, args } = ty else {
            return false;
        };
        if self.has_source_producer_result_transport(ty) { return true; }
        self.producer_erasure_contract_for_name(name)
            .is_some_and(|contract| {
                matches!(
                    args.get(contract.result_parameter),
                    Some(JavaType::Wildcard(None))
                )
            })
    }

    pub fn source_map_entry_uses_value_carrier(&self) -> bool {
        self.source_map_entry_value_carrier
    }

    pub(crate) fn uses_comparator_backed_native_map_carrier(&self) -> bool {
        self.comparator_backed_native_map_carrier
    }

    pub(crate) fn field_needs_live_native_map(&self, owner: &str, field: &str) -> bool {
        field_key_set_contains(&self.live_native_map_fields, owner, field)
    }

    pub(crate) fn static_field_needs_live_native_map(&self, owner: &str, field: &str) -> bool {
        field_key_set_contains(&self.live_static_native_map_fields, owner, field)
    }

    pub(crate) fn live_static_native_map_field_has_nullable_key(
        &self,
        owner: &str,
        field: &str,
    ) -> bool {
        field_key_set_contains(
            &self.nullable_live_static_native_map_field_keys,
            owner,
            field,
        )
    }

    pub(crate) fn live_static_native_map_field_has_nullable_value(
        &self,
        owner: &str,
        field: &str,
    ) -> bool {
        field_key_set_contains(
            &self.nullable_live_static_native_map_field_values,
            owner,
            field,
        )
    }

    pub(crate) fn live_native_map_field_has_nullable_key(&self, owner: &str, field: &str) -> bool {
        field_key_set_contains(&self.nullable_live_native_map_field_keys, owner, field)
    }

    pub(crate) fn live_native_map_field_has_nullable_value(
        &self,
        owner: &str,
        field: &str,
    ) -> bool {
        field_key_set_contains(&self.nullable_live_native_map_field_values, owner, field)
    }

    pub fn type_representations(&self) -> impl Iterator<Item = &TypeRepresentation> {
        self.types.values()
    }

    /// Publish the finalized inventory rather than asking portable cast and
    /// instanceof planners to reconstruct a different hierarchy from edges.
    pub(crate) fn project_source_hierarchy_carriers_into_facts(&self, facts: &mut FactSet) {
        let java_by_variant = self
            .types
            .values()
            .map(|entry| {
                (
                    crate::java_naming::rust_name_for_java_named_type(entry.java_name()),
                    entry.java_name(),
                )
            })
            .collect::<HashMap<_, _>>();
        facts.source_hierarchy_carrier_variants.clear();
        for entry in self.types.values() {
            if self.abstract_owner_is_declaration_only(entry.java_name()) {
                continue;
            }
            let (carrier, variants) = match entry.representation() {
                ObjectRepresentation::SourceHierarchyCarrier {
                    carrier_name,
                    variants,
                } => (carrier_name, variants),
                _ => continue,
            };
            let owners = variants
                .iter()
                .filter_map(|variant| java_by_variant.get(variant).map(|name| (*name).to_owned()))
                .collect();
            facts
                .source_hierarchy_carrier_variants
                .insert(carrier.clone(), owners);
        }
    }

    /// Exact current source identity, never the simple-name compatibility
    /// fallback of type_representation. A conflict or an overridden owner
    /// cannot acquire a parsed-source alias operation.
    pub(crate) fn current_parsed_source_owner(&self, alias: &str) -> Option<&str> {
        let owner = self.prepared_source_aliases.get(alias)?.as_deref()?;
        if self.types.get(alias).is_some_and(|entry|
            entry.provenance() != RepresentationProvenance::ParsedSource)
        { return None; }
        let entry = self.types.get(owner)?;
        (entry.provenance() == RepresentationProvenance::ParsedSource)
            .then_some(entry.java_name())
    }

    pub(crate) fn current_parsed_source_owner_with_facts(&self, alias: &str, facts: &FactSet) -> Option<&str> {
        let owner = self.current_parsed_source_owner(alias)?;
        (!source_alias_has_selected_override(alias, owner, facts)).then_some(owner)
    }

    /// SAME original named source declaration only. Validate against the
    /// complete current support view, not an arbitrary primary-file subset.
    /// Inputs must already denote normalized nominal source owners; this API
    /// does not select a name in a caller's method-local binder scope.
    pub(crate) fn current_source_owner_in_program<'a>(
        &'a self, alias: &str, facts: &FactSet, current: &Program,
    ) -> Option<&'a str> {
        // Reject unknown/native names before scanning the current source census.
        let owner = self.prepared_source_aliases.get(alias)?.as_deref()?;
        let identity = self.prepared_source_identities.get(owner)?.as_ref()?;
        let (package, imports) = self.prepared_source_namespace.as_ref()?;
        if &current.package != package || &current.imports != imports
            || source_declaration_identity_census(current) != self.prepared_source_decl_census { return None; }
        if identity.original_declaration.is_none()
            || [alias, owner, identity.canonical.as_str(), identity.binary.as_str()].into_iter()
                .any(|name| source_owner_spelling_has_selected_override(name, owner, facts))
            || self.prepared_source_aliases.iter().any(|(spelling, selected)| selected.as_deref() == Some(owner)
                && source_owner_spelling_has_selected_override(spelling, owner, facts)) { return None; }
        let mut declarations = all_types(current).into_iter().filter(|ty| ty.name == owner);
        let declaration = declarations.next()?;
        (declarations.next().is_none() && declaration.compiler_anonymous_origin.is_none()
            && declaration.source_names.as_ref() == Some(identity)).then_some(owner)
    }

    /// Retrieve an already selected current SOURCE identity. This is not Java
    /// name/access resolution: aggregate batch packages cannot change the
    /// original unit's selected declaration after the prepared lease succeeds.
    pub(crate) fn current_source_declaration_in_program<'a>(
        &self,alias:&str,facts:&FactSet,current:&'a Program,
    )->Option<&'a TypeDecl>{
        let owner=self.current_source_owner_in_program(alias,facts,current)?;
        let mut declarations=all_types(current).into_iter().filter(|declaration|declaration.name==owner);
        let declaration=declarations.next()?;
        declarations.next().is_none().then_some(declaration)
    }
    pub(crate) fn same_current_source_owner_in_program(
        &self, left: &str, right: &str, facts: &FactSet, current: &Program,
    ) -> bool {
        let Some(left_owner) = self.prepared_source_aliases.get(left).and_then(Option::as_deref) else { return false; };
        if self.prepared_source_aliases.get(right).and_then(Option::as_deref) != Some(left_owner) { return false; }
        // Both spellings select the same saved owner. Its entire current
        // namespace and every related override spelling are checked once.
        self.current_source_owner_in_program(left, facts, current).is_some()
    }

    /// A declaration view may use current source aliases only while its
    /// original identity still matches the program that minted the lease.
    /// This grants no body, conversion or storage permission.
    pub(crate) fn matches_current_source_identity(&self, declaration: &TypeDecl, facts: &FactSet) -> bool {
        let Some(owner) = self.current_parsed_source_owner_with_facts(&declaration.name, facts) else { return false; };
        owner == declaration.name
            && declaration.compiler_anonymous_origin.is_none()
            && declaration.source_names.as_ref().is_some_and(|identity|
                self.prepared_source_identities.get(owner)
                    .is_some_and(|saved| saved.as_ref() == Some(identity)))
    }

    /// A semantic view for existing representation-aware consumers. Only
    /// proven names change; null shells, generic arguments and all physical
    /// slot axes remain intact. Unknown descriptors are never source proof.
    pub(crate) fn current_source_java_type(&self, ty: &JavaType, facts: &FactSet) -> Option<JavaType> {
        match ty {
            JavaType::Named { name, args } => {
                let owner = self.current_parsed_source_owner_with_facts(name, facts).unwrap_or(name);
                let children = args.iter().map(|arg| self.current_source_java_type(arg, facts))
                    .collect::<Vec<_>>();
                if owner == name && children.iter().all(Option::is_none) { return None; }
                Some(JavaType::Named { name: owner.into(), args: args.iter().zip(children)
                    .map(|(original, changed)| changed.unwrap_or_else(|| original.clone())).collect() })
            }
            JavaType::Nullable(inner) => self.current_source_java_type(inner, facts)
                .map(|inner| JavaType::Nullable(Box::new(inner))),
            JavaType::Array(inner) => self.current_source_java_type(inner, facts)
                .map(|inner| JavaType::Array(Box::new(inner))),
            JavaType::Wildcard(Some(crate::java_ir::WildcardBound::Extends(inner))) =>
                self.current_source_java_type(inner, facts).map(|inner| JavaType::Wildcard(Some(
                    crate::java_ir::WildcardBound::Extends(Box::new(inner))))),
            JavaType::Wildcard(Some(crate::java_ir::WildcardBound::Super(inner))) =>
                self.current_source_java_type(inner, facts).map(|inner| JavaType::Wildcard(Some(
                    crate::java_ir::WildcardBound::Super(Box::new(inner))))),
            JavaType::Intersection(parts) => {
                let changed = parts.iter().map(|part| self.current_source_java_type(part, facts)).collect::<Vec<_>>();
                changed.iter().any(Option::is_some).then(|| JavaType::Intersection(
                    parts.iter().zip(changed).map(|(old,new)|new.unwrap_or_else(||old.clone())).collect()))
            }
            _ => None,
        }
    }

    pub(crate) fn current_source_slot_view(&self, shape: &crate::slot_shape::RustSlotShape, facts: &FactSet)
        -> Option<crate::slot_shape::RustSlotShape>
    {
        if self.world_plan.is_jvm(){return None;}
        let java = self.current_source_java_type(&shape.java_ty, facts);
        let nominal = shape.nominal_java_ty.as_ref().and_then(|ty| self.current_source_java_type(ty, facts));
        if java.is_none() && nominal.is_none() { return None; }
        let mut view = shape.clone();
        if let Some(java) = java { view.java_ty = java; }
        if let Some(nominal) = nominal { view.nominal_java_ty = Some(nominal); }
        Some(view)
    }

    pub fn type_representation(&self, type_name: &str) -> Option<&TypeRepresentation> {
        self.types
            .get(type_name)
            .or_else(|| {
                self.source_type_aliases.get(type_name)?.as_ref()
                    .and_then(|name| self.types.get(name))
            })
            .or_else(|| self.unique_type_representation_by_simple_name(type_name))
    }

    /// Whether a Java slot type is represented by a source hierarchy carrier.
    ///
    /// Most shape-producing paths retain the declared Java root name, but a
    /// projected optional receiver can already carry the generated carrier
    /// name (for example `RootValue`).  Both spellings describe the same Rust
    /// receiver ABI and must select virtual carrier access rather than trying
    /// to apply the root payload's Rc/Arc storage policy to the enum itself.
    pub(crate) fn java_type_uses_source_hierarchy_carrier(&self, java_ty: &JavaType) -> bool {
        let (JavaType::Named { name, .. } | JavaType::Unknown(name)) = java_ty else {
            return false;
        };
        if self
            .type_representation(name)
            .is_some_and(|representation| {
                matches!(
                    representation.representation(),
                    ObjectRepresentation::SourceHierarchyCarrier { .. }
                )
            })
        {
            return true;
        }
        let rust_name = crate::java_naming::rust_name_for_java_named_type(name);
        self.types.values().any(|representation| {
            matches!(
                representation.representation(),
                ObjectRepresentation::SourceHierarchyCarrier { carrier_name, .. }
                    if crate::java_naming::rust_name_for_java_named_type(carrier_name) == rust_name
            )
        })
    }

    pub(crate) fn java_type_contains_source_hierarchy_carrier(&self, java_ty: &JavaType) -> bool {
        if self.java_type_uses_source_hierarchy_carrier(java_ty) {
            return true;
        }
        match java_ty {
            JavaType::Array(element) | JavaType::Nullable(element) => self.java_type_contains_source_hierarchy_carrier(element),
            JavaType::Named { args, .. } => args
                .iter()
                .any(|arg| self.java_type_contains_source_hierarchy_carrier(arg)),
            JavaType::Wildcard(Some(bound)) => match bound {
                crate::java_ir::WildcardBound::Extends(ty)
                | crate::java_ir::WildcardBound::Super(ty) => {
                    self.java_type_contains_source_hierarchy_carrier(ty)
                }
            },
            _ => false,
        }
    }

    /// Returns the Rust carrier and variant used to construct a source value
    /// whose declared type is the root of a hierarchy carrier.
    ///
    /// Lowering layers consume this projection instead of reopening the
    /// representation axis and matching `ObjectRepresentation` themselves.
    pub(crate) fn source_hierarchy_carrier_constructor_parts(
        &self,
        type_name: &str,
    ) -> Option<(&str, String)> {
        let representation = self.type_representation(type_name)?;
        let ObjectRepresentation::SourceHierarchyCarrier {
            carrier_name,
            variants,
        } = representation.representation()
        else {
            return None;
        };
        let variant = crate::java_naming::rust_name_for_java_named_type(representation.java_name());
        variants
            .iter()
            .any(|candidate| candidate == &variant)
            .then_some((carrier_name.as_str(), variant))
    }

    pub(crate) fn source_hierarchy_carrier_parts_for_variant(
        &self,
        type_name: &str,
    ) -> Option<(&str, String)> {
        let declared_name = self.type_representation(type_name)
            .map_or(type_name, TypeRepresentation::java_name);
        let variant = crate::java_naming::rust_name_for_java_named_type(declared_name);
        let mut matches = self.types.values().filter_map(|representation| {
            let ObjectRepresentation::SourceHierarchyCarrier {
                carrier_name,
                variants,
            } = representation.representation()
            else {
                return None;
            };
            variants
                .iter()
                .any(|candidate| candidate == &variant)
                .then_some(carrier_name.as_str())
        });
        let first = matches.next()?;
        matches
            .all(|candidate| candidate == first)
            .then_some((first, variant))
    }

    pub(crate) fn construction_needs_nullable_reference_field(
        &self, owner: &TypeDecl, field: &crate::java_ir::FieldDecl,
    ) -> bool {
        !self.world_plan().is_jvm()
            && self.construction_headers.needs_nullable_reference_storage(owner, field)
    }

    /// Finish only pending native initializer recipes after physical slots
    /// have been solved. Provisional layout demand cannot answer receipt queries.
    pub(crate) fn complete_construction_headers(
        &mut self, program: &Program, facts: &FactSet,
        signatures: &crate::signature::SignaturePlan,
    ) {
        self.complete_construction_headers_with_original_types(program, facts, signatures, None);
    }

    pub(crate) fn complete_construction_headers_with_original_types(
        &mut self, program: &Program, facts: &FactSet,
        signatures: &crate::signature::SignaturePlan,
        prepared: Option<&crate::original_string_type_binding::PreparedOriginalTypeReplay>,
    ) {
        let mut headers = std::mem::take(&mut self.construction_headers);
        let refused = headers.complete_native_operations(program, facts, self, signatures, prepared);
        self.construction_headers = headers;
        for owner in refused {
            self.diagnostics.push(RepresentationDiagnostic::new(
                "unsupported_construction_initializer_operation",
                format!("{owner} has provisional construction layout but its exact initializer operation lacks a completed physical ABI/effect receipt"),
            ));
        }
    }

    /// Refresh both late receipt families from one actual postsolve body
    /// context. A changed summary cannot leave another family's old lease live.
    pub(crate) fn publish_late_empty_headers(
        &mut self, program: &Program, summaries: &Program, facts: &FactSet,
        signatures: &crate::signature::SignaturePlan,
    ) {
        self.late_empty_headers = all_types(program).into_iter().filter_map(|owner| {
            let receipt = crate::flattened_state_base::late_empty_header_receipt(
                owner, program, facts, signatures,
            )?;
            let construction = receipt.current_construction(owner, program, facts, signatures)?;
            if !crate::flattened_state_base::replay_owners_have_body_context(
                &construction, program, summaries,
            ) { return None; }
            let current = receipt.owners().all(|name| self.current_source_owner_in_program(name, facts, program).is_some());
            current.then(|| (owner.name.clone(), receipt))
        }).collect();
        self.publish_completed_source_headers(program, summaries, facts, signatures);
    }

    pub(crate) fn late_empty_header_construction(
        &self, owner: &TypeDecl, program: &Program, facts: &FactSet,
        signatures: &crate::signature::SignaturePlan,
    ) -> Option<crate::flattened_state_base::FlattenedStateBaseCertificate> {
        let receipt = self.late_empty_headers.get(&owner.name)?;
        if !receipt.owners().all(|name| self.current_source_owner_in_program(name, facts, program).is_some()) {
            return None;
        }
        receipt.current_construction(owner, program, facts, signatures)
    }

    fn publish_completed_source_headers(
        &mut self, program: &Program, summaries: &Program, facts: &FactSet,
        signatures: &crate::signature::SignaturePlan,
    ) {
        self.completed_source_headers = all_types(program).into_iter().filter_map(|owner| {
            let receipt = crate::completed_source_publication::receipt(owner, program, facts, signatures)?;
            let construction = receipt.current_construction(owner, program, facts, signatures)?;
            if !crate::flattened_state_base::replay_owners_have_body_context(&construction, program, summaries)
                || !receipt.owners().all(|name| self.current_source_owner_in_program(name, facts, program).is_some())
            { return None; }
            Some((owner.name.clone(), receipt))
        }).collect();
    }

    pub(crate) fn completed_source_header_construction(
        &self, owner: &TypeDecl, program: &Program, facts: &FactSet,
        signatures: &crate::signature::SignaturePlan,
    ) -> Option<crate::flattened_state_base::FlattenedStateBaseCertificate> {
        let receipt = self.completed_source_headers.get(&owner.name)?;
        if !receipt.owners().all(|name| self.current_source_owner_in_program(name, facts, program).is_some()) {
            return None;
        }
        receipt.current_construction(owner, program, facts, signatures)
    }

    fn construction_replay_receipt<'a>(&'a self, ty: &TypeDecl, facts: &FactSet, program: &Program) -> Option<&'a crate::construction_header::ConstructionHeaderReceipt> {
        let owner = self.prepared_source_aliases.get(&ty.name).and_then(Option::as_deref)?;
        let receipt = self.construction_headers.receipts.get(owner)?;
        self.current_source_owner_in_program(&ty.name,facts,program)?;
        if !receipt.matches_owner(ty) || !receipt.matches_current(program) || !receipt.native_operations_valid(facts, self)
            || !receipt.owners().all(|owner| self.current_source_owner_in_program(owner,facts,program).is_some()) {return None;}
        Some(receipt)
    }
    /// Derived early birth is distinct from a payload-only selected replay.
    pub(crate) fn construction_header_birth(&self, ty: &TypeDecl, facts: &FactSet, program: &Program) -> bool {
        self.construction_replay_receipt(ty,facts,program).is_some_and(|r|r.canonical)
            && self.dispatch_for(&JavaType::Named{name:ty.name.clone(),args:vec![]}) == crate::slot_shape::DispatchShape::Concrete
            && self.storage_placement_for(&ty.name).shared() && self.storage_placement_for(&ty.name).is_implemented()
    }
    pub(crate) fn construction_replay_requires_header(&self, ty: &TypeDecl, facts: &FactSet, program: &Program) -> bool {
        self.construction_replay_receipt(ty,facts,program).is_some_and(|r|r.canonical)
    }
    pub(crate) fn construction_replay_parents<'a>(&'a self, ty: &TypeDecl, facts: &FactSet, program: &Program) -> Option<&'a [String]> {
        Some(&self.construction_replay_receipt(ty,facts,program)?.parents)
    }

    /// A result view of a DIFFERENT proved original source owner. This is
    /// intentionally separate from same-owner ABI alias specialization.
    pub(crate) fn source_covariant_parent_payload_constructor(
        &self, actual: &crate::slot_shape::RustSlotShape,
        target: &crate::slot_shape::RustSlotShape, facts: &FactSet, program: &Program,
    ) -> Option<String> {
        self.source_parent_payload_constructor(actual, target, facts, program, true)
    }

    /// Copying a live concrete header into an ALREADY selected owning carrier
    /// does not introduce covariant view demand or change either allocation.
    pub(crate) fn source_existing_parent_payload_constructor(
        &self, actual: &crate::slot_shape::RustSlotShape,
        target: &crate::slot_shape::RustSlotShape, facts: &FactSet, program: &Program,
    ) -> Option<String> {
        fn owner_name(ty: &JavaType) -> Option<&str> {
            match ty {
                JavaType::Named { name, args } if args.is_empty() => Some(name.as_str()),
                _ => None,
            }
        }
        // Scalar only: nominal names can remain required while the actual
        // physical Java slot is nullable. Check both independent axes.
        if actual.optional_element_type().is_some() || target.optional_element_type().is_some() {
            return None;
        }
        self.current_source_owner_in_program(owner_name(actual.nominal_java_type())?, facts, program)?;
        self.current_source_owner_in_program(owner_name(target.nominal_java_type())?, facts, program)?;
        self.source_parent_payload_constructor(actual, target, facts, program, false)
    }

    /// The selected consuming parent conversion retains the actual source
    /// allocation. Both lowering and alias diagnostics consume this physical
    /// conversion proof against the complete current source namespace.
    pub(crate) fn source_parent_wrap_reference_placement(
        &self,
        plan: &crate::conversion_plan::SlotExprConversionPlan,
        facts: &FactSet,
        program: &Program,
    ) -> Option<crate::storage_strategy::StoragePlacement> {
        use crate::conversion_plan::{DispatchCoercionPolicy, SlotConversionPlan};
        let SlotConversionPlan::Shape(shape) = plan.conversion() else { return None; };
        let DispatchCoercionPolicy::WrapClosedEnum { enum_name, variant_name } = shape.dispatch()
            else { return None; };
        let expected = format!("{enum_name}::{}",
            crate::representation_lowering::closed_enum_payload_constructor_name(variant_name));
        if self.source_existing_parent_payload_constructor(
            shape.actual(), shape.target(), facts, program,
        )? != expected { return None; }
        let JavaType::Named { name, args } = shape.actual().nominal_java_type() else { return None; };
        if !args.is_empty() { return None; }
        let owner = self.current_source_owner_in_program(name, facts, program)?;
        let placement = self.storage_placement_for(owner);
        (placement.shared() && placement.is_implemented()).then_some(placement)
    }

    fn source_parent_payload_constructor(
        &self, actual: &crate::slot_shape::RustSlotShape,
        target: &crate::slot_shape::RustSlotShape, facts: &FactSet, program: &Program,
        require_covariant_demand: bool,
    ) -> Option<String> {
        use crate::slot_shape::{DispatchShape, OwnershipShape};
        if actual.ownership != OwnershipShape::Owned || target.ownership != OwnershipShape::Owned { return None; }
        let owner = |ty: &JavaType| -> Option<&str> {
            let ty = match ty { JavaType::Nullable(inner) => inner.as_ref(), _ => ty };
            let JavaType::Named { name, args } = ty else { return None; };
            if !args.is_empty() { return None; }
            let owner = self.prepared_source_aliases.get(name)?.as_deref()?;
            let identity = self.prepared_source_identities.get(owner)?.as_ref()?;
            if identity.original_declaration.is_none()
                || source_alias_has_selected_override(name, owner, facts)
                || source_alias_has_selected_override(&identity.canonical, owner, facts)
                || source_alias_has_selected_override(&identity.binary, owner, facts)
            { return None; }
            Some(owner)
        };
        let child = owner(actual.nominal_java_type())?;
        let root = owner(target.nominal_java_type())?;
        if require_covariant_demand && !self.covariant_parent_view_roots.contains(root) { return None; }
        // Original source identity leases aliases, not a cached inheritance
        // graph. Every current owner/edge must still match the prepared plan.
        let current_declaration = |owner: &str| -> Option<&TypeDecl> {
            let mut declarations = all_types(program).into_iter().filter(|ty| ty.name == owner);
            let declaration = declarations.next()?;
            let identity = self.prepared_source_identities.get(owner)?.as_ref()?;
            if declarations.next().is_some() || declaration.compiler_anonymous_origin.is_some()
                || !declaration.type_params.is_empty()
                || !matches!(declaration.kind, TypeKind::Class | TypeKind::Record)
                || declaration.source_names.as_ref() != Some(identity)
                || identity.original_declaration.is_none()
                || source_alias_has_selected_override(owner, owner, facts)
                || source_alias_has_selected_override(&identity.canonical, owner, facts)
                || source_alias_has_selected_override(&identity.binary, owner, facts)
            { return None; }
            Some(declaration)
        };
        for owner in [child, root] { current_declaration(owner)?; }
        if child == root || !self.storage_placement_for(child).shared() { return None; }
        // The nominal subtype alone is not a physical owning-header receipt.
        // Require the selected actual ABI to render the exact existing header;
        // slices, borrowed payloads and other native views cannot enter here.
        let rendered = crate::slot_render::rust_type_for_slot_with_facts_and_representations(actual, facts, self);
        let payload = match &rendered { crate::rust_ir::RustType::Option(inner) => inner.as_ref(), other => other };
        let expected = self.storage_placement_for(child).wrap(crate::java_naming::rust_name_for_java_named_type(child));
        if crate::emit::emit_type(payload) != expected { return None; }
        // An already-tagged child carrier is not a concrete variant payload.
        if matches!(self.representation_for(&JavaType::Named { name: child.into(), args: vec![] }),
            ObjectRepresentation::SourceHierarchyCarrier { .. } | ObjectRepresentation::ClosedEnum { .. }) { return None; }
        let mut current = child;
        let mut seen = BTreeSet::new();
        let mut proven = false;
        while seen.insert(current.to_owned()) {
            let declaration = current_declaration(current)?;
            let current_parent = crate::parser::parse_hierarchy_type(declaration.extends.as_deref()?);
            let JavaType::Named { args, .. } = &current_parent else { return None; };
            if !args.is_empty() { return None; }
            let parent_owner = owner(&current_parent)?;
            let saved_parent = self.declared_supertype_by_subtype.get(current)?;
            let saved_parent_owner = self.prepared_source_aliases.get(saved_parent)?.as_deref()?;
            if parent_owner != saved_parent_owner
                || source_alias_has_selected_override(saved_parent, saved_parent_owner, facts)
            { return None; }
            current = parent_owner;
            if current == root { proven = true; break; }
        }
        if !proven { return None; }
        let (carrier, variant) = self.source_hierarchy_carrier_parts_for_target(root, child)?;
        let projected = crate::shape_projection::project_java_value_shape(Some(self), target.java_ty.clone());
        let dispatch = if matches!(target.dispatch, DispatchShape::Concrete) { &projected.dispatch } else { &target.dispatch };
        if !matches!(dispatch, DispatchShape::ClosedEnum { enum_name } if enum_name == carrier) { return None; }
        Some(format!("{carrier}::{}", crate::representation_lowering::closed_enum_payload_constructor_name(&variant)))
    }

    pub(crate) fn source_hierarchy_carrier_parts_for_target(
        &self,
        target_name: &str,
        variant_name: &str,
    ) -> Option<(&str, String)> {
        let entry = self.type_representation(target_name)?;
        let ObjectRepresentation::SourceHierarchyCarrier {
            carrier_name,
            variants,
        } = entry.representation()
        else {
            return None;
        };
        let variant = crate::java_naming::rust_name_for_java_named_type(variant_name);
        variants
            .iter()
            .any(|name| name == &variant)
            .then_some((carrier_name.as_str(), variant))
    }

    pub fn representation_for(&self, java_ty: &JavaType) -> ObjectRepresentation {
        if self.world_plan.is_jvm() && crate::execution_world::is_java_reference(java_ty) { return ObjectRepresentation::JvmReference; }

        if let Some(carrier) = self.existential_interface_carrier_for(java_ty) {
            return ObjectRepresentation::ClosedEnum {
                enum_name: carrier.enum_name.clone(),
                variants: carrier
                    .variants
                    .iter()
                    .map(|variant| {
                        crate::java_naming::rust_name_for_java_named_type(&variant.implementor_name)
                    })
                    .collect(),
            };
        }
        self.representation_lookup_policy(java_ty)
            .representation()
            .clone()
    }

    pub(crate) fn existential_interface_carrier_for(
        &self,
        java_ty: &JavaType,
    ) -> Option<&ExistentialInterfaceCarrier> {
        let JavaType::Named { name, args } = java_ty else {
            return None;
        };
        (!args.is_empty()
            && args
                .iter()
                .all(|arg| matches!(arg, JavaType::Wildcard(None))))
        .then(|| {
            self.existential_interface_carriers.get(name).or_else(|| {
                let simple = name.rsplit('.').next().unwrap_or(name);
                let mut matches = self
                    .existential_interface_carriers
                    .iter()
                    .filter(|(candidate, _)| candidate.rsplit('.').next() == Some(simple));
                let (_, carrier) = matches.next()?;
                matches.next().is_none().then_some(carrier)
            })
        })?
    }

    pub(crate) fn existential_interface_carrier_for_interface(
        &self,
        interface_name: &str,
    ) -> Option<&ExistentialInterfaceCarrier> {
        self.existential_interface_carriers
            .get(interface_name)
            .or_else(|| {
                let simple = interface_name.rsplit('.').next().unwrap_or(interface_name);
                let mut matches = self
                    .existential_interface_carriers
                    .iter()
                    .filter(|(candidate, _)| candidate.rsplit('.').next() == Some(simple));
                let (_, carrier) = matches.next()?;
                matches.next().is_none().then_some(carrier)
            })
    }

    pub fn storage_placement_for(
        &self,
        type_name: &str,
    ) -> crate::storage_strategy::StoragePlacement {
        if self.world_plan.is_jvm(){return Default::default();}
        let declared_name = self.source_type_aliases.get(type_name)
            .and_then(Option::as_deref).unwrap_or(type_name);
        self.storage.placement(declared_name)
    }

    pub fn representation_lookup_policy(&self, java_ty: &JavaType) -> RepresentationLookupPolicy {
        if self.world_plan.is_jvm() && crate::execution_world::is_java_reference(java_ty) { return RepresentationLookupPolicy::new(java_ty.clone(),RepresentationLookupFallback::PlannedType,ObjectRepresentation::JvmReference); }
        let planned_representation = match java_ty {
            JavaType::Named { name, .. } => self.type_representation(name).map(|entry| {
                // Hierarchy discovery can create an erased placeholder
                // for an unavailable collection superclass. Native JDK
                // containers already have a complete representation;
                // that placeholder must not erase their signatures or
                // nested generic carriers. Explicit/source plans retain
                // their usual authority.
                if matches!(entry.representation, ObjectRepresentation::ErasedObject)
                    && matches!(
                        entry.provenance,
                        RepresentationProvenance::BuiltinExternalModel
                            | RepresentationProvenance::ConservativeFallback
                    )
                    && crate::stdlib::native_collection_receiver_kind_for_type(java_ty).is_some()
                {
                    ObjectRepresentation::ConcreteStruct
                } else {
                    entry.representation.clone()
                }
            }),
            _ => None,
        };
        object_representation_lookup_policy(java_ty, planned_representation)
    }

    pub fn direct_subtypes_of(&self, type_name: &str) -> &[String] {
        self.type_representation(type_name)
            .map(|entry| entry.direct_subtypes.as_slice())
            .unwrap_or(&[])
    }

    pub(crate) fn source_interface_reference_sync(&self, name: &str) -> Option<bool> {
        if self.world_plan.is_jvm(){return None;}
        self.shared_source_interfaces
            .get(name)
            .copied()
            .or_else(|| {
                let mut found = self
                    .shared_source_interfaces
                    .iter()
                    .filter(|(candidate, _)| {
                        crate::facts::external_type_name_matches(candidate, name)
                            || crate::java_naming::rust_name_for_java_named_type(candidate) == name
                    });
                let (_, sync) = found.next()?;
                found.next().is_none().then_some(*sync)
            })
    }

    pub(crate) fn source_class_view_layout(&self, java_ty: &JavaType) -> Option<&crate::source_class_views::ClassViewLayout> {
        if self.world_plan.is_jvm(){return None;}
        let (name,args)=crate::source_class_views::unbounded_owner(java_ty)?;
        // A prepared SOURCE owner keeps its identity when hierarchy
        // planning chooses a conservative physical carrier.
        let owner = self.prepared_source_aliases.get(name)?.as_deref()?;
        let layout = self.source_class_views.get(owner)?;
        (args.len()==layout.type_params.len()).then_some(layout)
    }
    pub(crate) fn source_class_view_layout_with_facts(
        &self, java: &JavaType, facts: &FactSet,
    ) -> Option<&crate::source_class_views::ClassViewLayout> {
        let (alias, _) = crate::source_class_views::unbounded_owner(java)?;
        let layout = self.source_class_view_layout(java)?;
        let owner = layout.owner.as_str();
        let identity = self.prepared_source_identities.get(owner)?.as_ref()?;
        let aliases = [alias, owner, identity.canonical.as_str(), identity.binary.as_str()];
        (!aliases.into_iter().any(|name| source_owner_spelling_has_selected_override(name, owner, facts))
            && !self.prepared_source_aliases.iter().any(|(spelling, selected)| {
                selected.as_deref() == Some(owner)
                    && source_owner_spelling_has_selected_override(spelling, owner, facts)
            })).then_some(layout)
    }

    pub(crate) fn unsupported_source_class_existential(&self,java:&JavaType,facts:&FactSet)->bool {
        let java=match java{JavaType::Nullable(t)=>t.as_ref(),other=>other};
        let JavaType::Named{name,args}=java else{return false};
        if !args.iter().any(|a|matches!(a,JavaType::Wildcard(_))){return false;}
        let Some(owner)=self.current_parsed_source_owner_with_facts(name,facts)else{return false;};
        let Some(Some(decl))=self.prepared_source_decl_census.get(owner)else{return false;};
        decl.kind==TypeKind::Class && !decl.type_params.is_empty() && self.source_class_view_layout(java).is_none()
    }
    pub(crate) fn source_class_view_layouts(&self)->impl Iterator<Item=&crate::source_class_views::ClassViewLayout>{self.source_class_views.values()}
    pub fn dispatch_for(&self, java_ty: &JavaType) -> DispatchShape {
        if self.world_plan.is_jvm() && crate::execution_world::is_java_reference(java_ty) { return DispatchShape::JvmReference; }

        if let Some(layout)=self.source_class_view_layout(java_ty){return DispatchShape::SourceClassView{owner:layout.owner.clone(),view_name:layout.view_name.clone()};}

        let dispatch =
            representation_dispatch_policy(self.representation_for(java_ty)).into_dispatch();
        if let DispatchShape::DynTrait { trait_name } = &dispatch
            && let Some(sync) = self.source_interface_reference_sync(trait_name)
        {
            return DispatchShape::ReferenceDynTrait {
                trait_name: trait_name.clone(),
                sync,
            };
        }
        dispatch
    }

    pub fn anonymous_class_base_requires_virtual_carrier(&self, type_name: &str) -> bool {
        self.anonymous_class_bases.contains(type_name)
            || (!type_name.contains('.')
                && self
                    .anonymous_class_bases
                    .iter()
                    .filter(|candidate| candidate.rsplit('.').next() == Some(type_name))
                    .take(2)
                    .count()
                    == 1)
    }

    pub fn java_enum_variant_path_for_label(
        &self,
        type_name: &str,
        label_name: &str,
    ) -> Option<JavaEnumVariantPath> {
        let representation = self
            .type_representation(type_name)
            .filter(|representation| {
                matches!(
                    representation.representation,
                    ObjectRepresentation::JavaEnum { .. }
                )
            })
            .or_else(|| self.inherited_nested_java_enum_representation(type_name))?;
        let ObjectRepresentation::JavaEnum {
            enum_name,
            variants,
        } = &representation.representation
        else {
            return None;
        };
        let variant = crate::object_model::rust_enum_variant_name_from_parsed_constant(label_name);
        let rust_enum_name = crate::java_naming::rust_name_for_java_named_type(enum_name);
        variants
            .iter()
            .any(|known| known == &variant)
            .then(|| JavaEnumVariantPath::new(rust_enum_name, variant))
    }

    fn inherited_nested_java_enum_representation(
        &self,
        type_name: &str,
    ) -> Option<&TypeRepresentation> {
        let (owner, nested) = type_name.rsplit_once('.')?;
        let mut pending = vec![owner.to_string()];
        let mut seen = HashSet::new();
        while let Some(current) = pending.pop() {
            if !seen.insert(current.clone()) {
                continue;
            }
            let mut supertypes = self
                .hierarchy_edges_for_subtype(&current)
                .into_iter()
                .map(|edge| edge.super_name().to_string())
                .collect::<Vec<_>>();
            if let Some(declared) = self.declared_supertype_for(&current)
                && !supertypes.iter().any(|candidate| candidate == declared)
            {
                supertypes.push(declared.to_string());
            }
            for super_name in supertypes {
                let candidate = format!("{super_name}.{nested}");
                if let Some(representation) =
                    self.type_representation(&candidate)
                        .filter(|representation| {
                            matches!(
                                representation.representation,
                                ObjectRepresentation::JavaEnum { .. }
                            )
                        })
                {
                    return Some(representation);
                }
                pending.push(super_name);
            }
        }
        None
    }

    fn declared_supertype_for(&self, type_name: &str) -> Option<&str> {
        self.declared_supertype_by_subtype
            .get(type_name)
            .or_else(|| {
                let simple = type_name.rsplit('.').next().unwrap_or(type_name);
                let mut matches = self
                    .declared_supertype_by_subtype
                    .iter()
                    .filter(|(candidate, _)| candidate.rsplit('.').next() == Some(simple));
                let (_, super_name) = matches.next()?;
                matches.next().is_none().then_some(super_name)
            })
            .map(String::as_str)
    }

    fn unique_type_representation_by_simple_name(
        &self,
        type_name: &str,
    ) -> Option<&TypeRepresentation> {
        if type_name.contains('.') {
            return None;
        }
        #[cfg(test)]
        SIMPLE_NAME_CATALOG_SCANS.with(|count| count.set(count.get() + 1));
        let mut matches = self
            .types
            .values()
            .filter(|entry| entry.java_name.rsplit('.').next() == Some(type_name));
        let first = matches.next()?;
        matches.next().is_none().then_some(first)
    }

    /// Publish only the extends edge implemented by the settled, unpublished
    /// constructor replay and its canonical shared header. A merged declaration
    /// alone cannot certify an omitted constructor body.
    pub(crate) fn record_certified_flattened_state_base_edges(
        &mut self,
        program: &Program,
        summaries: &Program,
        facts: &FactSet,
    ) {
        let represented = all_types(program).into_iter().filter_map(|ty| {
            let parent = ty.extends.as_ref()?;
            let (_, construction) =
                crate::flattened_state_base::canonical_header_with_flattened_state_base(
                    ty, program, facts, self,
                )?;
            crate::flattened_state_base::replay_owners_have_body_context(
                &construction, program, summaries,
            ).then(|| (ty.name.clone(), parent.clone()))
        }).collect::<Vec<_>>();
        self.concretely_lowered_hierarchy_edges.extend(represented);
    }

    /// Final slot-aware publication; the legacy pre-signature entry above
    /// cannot admit these late certificates.
    pub(crate) fn record_certified_flattened_state_base_edges_with_signatures(
        &mut self, program: &Program, summaries: &Program, facts: &FactSet,
        signatures: &crate::signature::SignaturePlan,
    ) {
        self.publish_late_empty_headers(program, summaries, facts, signatures);
        self.record_certified_flattened_state_base_edges(program, summaries, facts);
        let represented = all_types(program).into_iter().filter_map(|ty| {
            let parent = ty.extends.as_ref()?;
            let (_, construction) =
                crate::flattened_state_base::canonical_header_with_late_empty_state_base(
                    ty, program, facts, self, signatures,
                ).or_else(|| crate::flattened_state_base::canonical_header_with_completed_source(
                    ty, program, facts, self, signatures,
                ))?;
            crate::flattened_state_base::replay_owners_have_body_context(
                &construction, program, summaries,
            ).then(|| (ty.name.clone(), parent.clone()))
        }).collect::<Vec<_>>();
        self.concretely_lowered_hierarchy_edges.extend(represented);
    }

    pub fn diagnostics_for_program(&self, program: &Program) -> Vec<RepresentationDiagnostic> {
        self.diagnostics_for_program_with_anonymous_context(program, program)
    }

    pub(crate) fn record_native_linked_map_births(
        &mut self, program: &Program, facts: &FactSet, signatures: &crate::signature::SignaturePlan,
        prepared: Option<&crate::original_string_type_binding::PreparedOriginalTypeReplay>,
    ) {
        let Some(prepared) = prepared else { return; };
        let Ok(Some(scope)) = prepared.constructor_body_scope(program) else { return; };
        self.native_linked_map_births = all_types(program).into_iter().filter_map(|owner| {
            let plan = crate::native_linked_map_field::select(owner, prepared, &scope, facts)?;
            let slot = signatures.field_shape(&owner.name, &plan.field.name)?;
            (slot.view == crate::slot_shape::ViewShape::CheckedHashMap && !slot.native_allocation.sync())
                .then(|| plan.creation.clone())
        }).collect();
    }

    pub fn diagnostics_for_program_with_anonymous_context(
        &self,
        program: &Program,
        anonymous_context: &Program,
    ) -> Vec<RepresentationDiagnostic> {
        self.diagnostics_for_program_at_emission_stage(program, anonymous_context, true)
    }

    pub(crate) fn diagnostics_for_program_at_emission_stage(
        &self, program: &Program, anonymous_context: &Program, include_hierarchy: bool,
    ) -> Vec<RepresentationDiagnostic> {
        // These diagnostics describe Native layout and trait products. The JVM
        // owns that storage/inheritance; its member and body checks are separate.
        if self.world_plan.is_jvm() { return Vec::new(); }
        self.diagnostics
            .iter()
            .cloned()
            .chain(
                include_hierarchy.then(|| all_types(program)).into_iter().flatten()
                    .flat_map(|ty| self.diagnostics_for_type(ty)),
            )
            .chain(anonymous_class_diagnostics_with_plan(
                program,
                anonymous_context,
                Some(self),
            ))
            .collect()
    }

    pub(crate) fn hierarchy_diagnostics_after_source_emission(
        &self,
        program: &Program,
        checksum_edges: &[(crate::native_checksum_plan::SourceChecksumInterfaceEdge, bool)],
        abstract_template_edges: &[crate::lower::abstract_template_edge::Receipt],
    ) -> Vec<RepresentationDiagnostic> {
        if self.world_plan.is_jvm() { return Vec::new(); }
        all_types(program).into_iter().flat_map(|ty| {
            let mut input = self.hierarchy_edge_diagnostic_input(ty);
            let mut matching = checksum_edges.iter().filter(|(edge, _)| edge.matches(ty));
            if let Some((edge, emitted)) = matching.next() {
                let names = edge.names().map(str::to_owned).collect();
                input = input.with_checked_interface_representation(
                    names, *emitted && matching.next().is_none(),
                );
            }
            let mut matching = abstract_template_edges.iter().filter(|edge| edge.matches(ty));
            if let Some(edge) = matching.next() && matching.next().is_none() {
                input = input.with_checked_extends_representation(edge.parent_names().map(str::to_owned).collect());
            }
            object_hierarchy_edge_diagnostic_policy(input).into_diagnostics()
        }).collect()
    }

    pub fn diagnostics_for_type(&self, ty: &TypeDecl) -> Vec<RepresentationDiagnostic> {
        if self.world_plan.is_jvm() { return Vec::new(); }
        hierarchy_edge_diagnostic_policy(ty, self).into_diagnostics()
    }

    fn hierarchy_edges_for_subtype(&self, type_name: &str) -> Vec<ObjectHierarchyEdge> {
        if let Some(edges) = self.hierarchy_edges_by_subtype.get(type_name) {
            return edges.clone();
        }
        self.hierarchy_edges_by_subtype
            .values()
            .flat_map(|edges| edges.iter())
            .filter(|edge| crate::facts::external_type_name_matches(edge.sub_name(), type_name))
            .cloned()
            .collect()
    }

    fn hierarchy_edge_is_represented(&self, super_name: &str) -> bool {
        hierarchy_type_name_lookup_aliases(super_name)
            .iter()
            .any(|alias| {
                self.hierarchy_type_is_represented(alias)
                    || self
                        .hierarchy_type_has_user_closed_enum_ancestor(alias, &mut BTreeSet::new())
            })
    }

    fn hierarchy_type_is_represented(&self, type_name: &str) -> bool {
        self.native_functional_interfaces.contains(type_name)
            || self.type_representation(type_name).is_some_and(|entry| {
                object_hierarchy_edge_representation_policy(entry.representation.clone())
                    .represented()
            })
    }

    fn hierarchy_type_is_user_closed_enum(&self, type_name: &str) -> bool {
        self.type_representation(type_name).is_some_and(|entry| {
            object_representation_is_user_closed_enum(
                &entry.representation,
                fact_provenance_for_representation(entry.provenance),
            )
        })
    }

    fn hierarchy_type_has_user_closed_enum_ancestor(
        &self,
        type_name: &str,
        visited: &mut BTreeSet<String>,
    ) -> bool {
        if !visited.insert(type_name.to_string()) {
            return false;
        }
        self.hierarchy_edges_for_subtype(type_name)
            .into_iter()
            .any(|edge| {
                self.hierarchy_type_is_user_closed_enum(edge.super_name())
                    || self.hierarchy_type_has_user_closed_enum_ancestor(edge.super_name(), visited)
            })
    }

    fn hierarchy_edge_diagnostic_input(&self, ty: &TypeDecl) -> ObjectHierarchyEdgeDiagnosticInput {
        let edges = self.hierarchy_edges_for_subtype(&ty.name);
        let subtype_owns_source_carrier =
            self.type_representation(&ty.name)
                .is_some_and(|representation| {
                    matches!(
                        representation.representation(),
                        ObjectRepresentation::SourceHierarchyCarrier { .. }
                    )
                });
        let represented_super_names = edges
            .iter()
            .map(|edge| edge.super_name())
            .chain(ty.extends.iter().map(String::as_str))
            .chain(ty.implements.iter().map(String::as_str))
            .filter(|super_name| {
                // A selected source carrier owns the complete concrete shell
                // of its root, including flattened inherited state and direct
                // `super` behavior.  Its own extends edge is therefore part of
                // the represented carrier, even when the ancestor does not
                // independently need a polymorphic carrier.
                subtype_owns_source_carrier
                    || self.hierarchy_edge_is_represented(super_name)
                    || self.concretely_lowered_hierarchy_edges.iter().any(
                        |(subtype, represented_super)| {
                            crate::facts::external_type_name_matches(subtype, &ty.name)
                                && crate::facts::external_type_name_matches(
                                    represented_super,
                                    super_name,
                                )
                        },
                    )
            })
            .map(str::to_string)
            .collect::<BTreeSet<_>>();
        ObjectHierarchyEdgeDiagnosticInput::new(
            ty.name.clone(),
            ty.extends.clone(),
            ty.implements.clone(),
            edges,
            represented_super_names,
        )
    }
}

fn field_key_set_contains(fields: &HashSet<(String, String)>, owner: &str, field: &str) -> bool {
    fields.contains(&(owner.to_string(), field.to_string()))
        || (!owner.contains('.')
            && fields.iter().any(|(candidate, candidate_field)| {
                candidate.rsplit('.').next() == Some(owner) && candidate_field == field
            }))
}

pub fn representation_dispatch_policy(
    representation: ObjectRepresentation,
) -> RepresentationDispatchPolicy {
    let projected_dispatch = match &representation {
        ObjectRepresentation::JvmReference => DispatchShape::JvmReference,
        ObjectRepresentation::ConcreteStruct => DispatchShape::Concrete,
        ObjectRepresentation::DynTrait { trait_name } => DispatchShape::DynTrait {
            trait_name: trait_name.clone(),
        },
        ObjectRepresentation::JavaEnum { .. } => DispatchShape::Concrete,
        ObjectRepresentation::ClosedEnum { enum_name, .. } => DispatchShape::ClosedEnum {
            enum_name: crate::java_naming::rust_name_for_java_named_type(enum_name),
        },
        ObjectRepresentation::SourceHierarchyCarrier { carrier_name, .. } => {
            DispatchShape::ClosedEnum {
                enum_name: crate::java_naming::rust_name_for_java_named_type(carrier_name),
            }
        }
        ObjectRepresentation::ErasedObject => DispatchShape::ErasedObject,
    };
    RepresentationDispatchPolicy::new(representation, projected_dispatch)
}

pub fn hierarchy_edge_diagnostic_policy(
    ty: &TypeDecl,
    plan: &RepresentationPlan,
) -> HierarchyEdgeDiagnosticPolicy {
    object_hierarchy_edge_diagnostic_policy(plan.hierarchy_edge_diagnostic_input(ty))
}

pub fn extend_representation_facts_for_source_summary_superclass_boundaries<'a>(
    emitted_programs: impl IntoIterator<Item = &'a Program>,
    source_type_modes: &HashMap<String, DependencyMode>,
    facts: &mut FactSet,
) -> SourceSummarySuperclassBoundaryPolicy {
    let policy =
        source_summary_superclass_boundary_policy(emitted_programs, source_type_modes, facts);
    facts
        .hierarchy_overrides
        .extend(policy.facts().iter().cloned());
    policy
}

pub fn source_summary_superclass_boundary_policy<'a>(
    emitted_programs: impl IntoIterator<Item = &'a Program>,
    source_type_modes: &HashMap<String, DependencyMode>,
    facts: &FactSet,
) -> SourceSummarySuperclassBoundaryPolicy {
    let mut boundary_types = BTreeSet::new();
    for program in emitted_programs {
        for ty in &program.types {
            collect_source_summary_superclasses_for_type(
                ty,
                source_type_modes,
                &mut boundary_types,
            );
        }
    }
    let facts = boundary_types
        .iter()
        .filter(|type_name| {
            !facts
                .hierarchy_overrides
                .iter()
                .any(|existing| existing.type_name == **type_name)
        })
        .map(|type_name| HierarchyOverride {
            type_name: type_name.clone(),
            strategy: HierarchyStrategy::ErasedObject,
            provenance: FactProvenance::CorpusAnalysis,
        })
        .collect::<Vec<_>>();
    SourceSummarySuperclassBoundaryPolicy::new(boundary_types.into_iter().collect(), facts)
}

fn collect_source_summary_superclasses_for_type(
    ty: &TypeDecl,
    source_type_modes: &HashMap<String, DependencyMode>,
    boundary_types: &mut BTreeSet<String>,
) {
    if let Some(super_name) = ty.extends.as_deref() {
        if let Some(boundary_name) =
            source_type_name_with_mode(super_name, source_type_modes, DependencyMode::SourceSummary)
        {
            boundary_types.insert(boundary_name);
        }
    }
    for member in &ty.members {
        if let Member::Type(nested) = member {
            collect_source_summary_superclasses_for_type(nested, source_type_modes, boundary_types);
        }
    }
}

fn source_type_name_with_mode(
    type_name: &str,
    source_type_modes: &HashMap<String, DependencyMode>,
    mode: DependencyMode,
) -> Option<String> {
    hierarchy_type_name_lookup_aliases(type_name)
        .into_iter()
        .find(|alias| source_type_modes.get(alias) == Some(&mode))
}

fn hierarchy_type_name_lookup_aliases(type_name: &str) -> Vec<String> {
    let raw_name = type_name
        .split_once('<')
        .map(|(raw, _)| raw)
        .unwrap_or(type_name)
        .trim();
    let parsed = crate::parser::parse_hierarchy_type(type_name);
    let mut aliases = Vec::new();
    push_unique_alias(&mut aliases, type_name.trim());
    push_unique_alias(&mut aliases, raw_name);
    if let JavaType::Named { name, .. } = parsed {
        push_unique_alias(&mut aliases, &name);
        push_unique_alias(&mut aliases, &crate::parser::to_snake_case(&name));
    }
    push_unique_alias(
        &mut aliases,
        &crate::parser::to_snake_case(type_name.trim()),
    );
    push_unique_alias(&mut aliases, &crate::parser::to_snake_case(raw_name));
    aliases
}

fn push_unique_alias(aliases: &mut Vec<String>, alias: &str) {
    if alias.is_empty() {
        return;
    }
    if !aliases.iter().any(|existing| existing == alias) {
        aliases.push(alias.to_string());
    }
}

fn anonymous_class_diagnostics_with_plan(
    program: &Program,
    anonymous_context: &Program,
    plan: Option<&RepresentationPlan>,
) -> Vec<RepresentationDiagnostic> {
    let mut diagnostics = Vec::new();
    for ty in all_types(program) {
        collect_anonymous_class_diagnostics_for_type(ty, anonymous_context, plan, &mut diagnostics);
    }
    diagnostics
}

fn collect_anonymous_class_diagnostics_for_type(
    ty: &TypeDecl,
    anonymous_context: &Program,
    plan: Option<&RepresentationPlan>,
    diagnostics: &mut Vec<RepresentationDiagnostic>,
) {
    for member in &ty.members {
        match member {
            Member::Field(field) => {
                if let Some(initializer) = &field.initializer {
                    collect_anonymous_class_diagnostics_for_expr(
                        initializer,
                        anonymous_context,
                        plan,
                        diagnostics,
                    );
                }
            }
            Member::Method(method) | Member::InstanceInitializer(crate::java_ir::InstanceInitializerDecl { frame: method, .. }) => {
                if let Some(body) = &method.body {
                    collect_anonymous_class_diagnostics_for_block(
                        body,
                        anonymous_context,
                        plan,
                        diagnostics,
                    );
                }
            }
            Member::Constructor(ctor) => {
                if let Some(body) = &ctor.body {
                    collect_anonymous_class_diagnostics_for_block(
                        body,
                        anonymous_context,
                        plan,
                        diagnostics,
                    );
                }
            }
            Member::Type(nested) => {
                collect_anonymous_class_diagnostics_for_type(
                    nested,
                    anonymous_context,
                    plan,
                    diagnostics,
                );
            }
            Member::Unsupported { .. } => {}
        }
    }
}

fn collect_anonymous_class_diagnostics_for_block(
    block: &Block,
    anonymous_context: &Program,
    plan: Option<&RepresentationPlan>,
    diagnostics: &mut Vec<RepresentationDiagnostic>,
) {
    for stmt in &block.statements {
        collect_anonymous_class_diagnostics_for_stmt(stmt, anonymous_context, plan, diagnostics);
    }
}

fn collect_anonymous_class_diagnostics_for_stmt(
    stmt: &Stmt,
    anonymous_context: &Program,
    plan: Option<&RepresentationPlan>,
    diagnostics: &mut Vec<RepresentationDiagnostic>,
) {
    match stmt {
        Stmt::VarDecl { initializer, .. } => {
            if let Some(initializer) = initializer {
                collect_anonymous_class_diagnostics_for_expr(
                    initializer,
                    anonymous_context,
                    plan,
                    diagnostics,
                );
            }
        }
        Stmt::Assign { target, value } => {
            collect_anonymous_class_diagnostics_for_expr(
                target,
                anonymous_context,
                plan,
                diagnostics,
            );
            collect_anonymous_class_diagnostics_for_expr(
                value,
                anonymous_context,
                plan,
                diagnostics,
            );
        }
        Stmt::Expr(expr) | Stmt::Throw(expr) => {
            collect_anonymous_class_diagnostics_for_expr(
                expr,
                anonymous_context,
                plan,
                diagnostics,
            );
        }
        Stmt::Return(expr) => {
            if let Some(expr) = expr {
                collect_anonymous_class_diagnostics_for_expr(
                    expr,
                    anonymous_context,
                    plan,
                    diagnostics,
                );
            }
        }
        Stmt::If {
            condition,
            then_block,
            else_block,
        } => {
            collect_anonymous_class_diagnostics_for_expr(
                condition,
                anonymous_context,
                plan,
                diagnostics,
            );
            collect_anonymous_class_diagnostics_for_block(
                then_block,
                anonymous_context,
                plan,
                diagnostics,
            );
            if let Some(else_block) = else_block {
                collect_anonymous_class_diagnostics_for_block(
                    else_block,
                    anonymous_context,
                    plan,
                    diagnostics,
                );
            }
        }
        Stmt::While {
            condition, body, ..
        }
        | Stmt::DoWhile {
            condition, body, ..
        } => {
            collect_anonymous_class_diagnostics_for_expr(
                condition,
                anonymous_context,
                plan,
                diagnostics,
            );
            collect_anonymous_class_diagnostics_for_block(
                body,
                anonymous_context,
                plan,
                diagnostics,
            );
        }
        Stmt::For {
            init,
            condition,
            update,
            body,
            ..
        } => {
            for stmt in init {
                collect_anonymous_class_diagnostics_for_stmt(
                    stmt,
                    anonymous_context,
                    plan,
                    diagnostics,
                );
            }
            if let Some(condition) = condition {
                collect_anonymous_class_diagnostics_for_expr(
                    condition,
                    anonymous_context,
                    plan,
                    diagnostics,
                );
            }
            for expr in update {
                collect_anonymous_class_diagnostics_for_expr(
                    expr,
                    anonymous_context,
                    plan,
                    diagnostics,
                );
            }
            collect_anonymous_class_diagnostics_for_block(
                body,
                anonymous_context,
                plan,
                diagnostics,
            );
        }
        Stmt::EnhancedFor { iterable, body, .. } => {
            collect_anonymous_class_diagnostics_for_expr(
                iterable,
                anonymous_context,
                plan,
                diagnostics,
            );
            collect_anonymous_class_diagnostics_for_block(
                body,
                anonymous_context,
                plan,
                diagnostics,
            );
        }
        Stmt::Switch { selector, cases } => {
            collect_anonymous_class_diagnostics_for_expr(
                selector,
                anonymous_context,
                plan,
                diagnostics,
            );
            for case in cases {
                for label in &case.labels {
                    if let crate::java_ir::SwitchLabel::Expr(expr) = label {
                        collect_anonymous_class_diagnostics_for_expr(
                            expr,
                            anonymous_context,
                            plan,
                            diagnostics,
                        );
                    }
                }
                for stmt in &case.statements {
                    collect_anonymous_class_diagnostics_for_stmt(
                        stmt,
                        anonymous_context,
                        plan,
                        diagnostics,
                    );
                }
            }
        }
        Stmt::Try {
            resources,
            body,
            catches,
            finally_block,
        } => {
            for resource in resources {
                collect_anonymous_class_diagnostics_for_stmt(
                    resource,
                    anonymous_context,
                    plan,
                    diagnostics,
                );
            }
            collect_anonymous_class_diagnostics_for_block(
                body,
                anonymous_context,
                plan,
                diagnostics,
            );
            for catch in catches {
                collect_anonymous_class_diagnostics_for_block(
                    &catch.body,
                    anonymous_context,
                    plan,
                    diagnostics,
                );
            }
            if let Some(finally_block) = finally_block {
                collect_anonymous_class_diagnostics_for_block(
                    finally_block,
                    anonymous_context,
                    plan,
                    diagnostics,
                );
            }
        }
        Stmt::LocalType(ty) => {
            collect_anonymous_class_diagnostics_for_type(ty, anonymous_context, plan, diagnostics)
        }
        Stmt::ConstructorInvocation { args, .. } => {
            for arg in args {
                collect_anonymous_class_diagnostics_for_expr(
                    arg,
                    anonymous_context,
                    plan,
                    diagnostics,
                );
            }
        }
        Stmt::Block(block) | Stmt::LabeledBlock { body: block, .. } => {
            collect_anonymous_class_diagnostics_for_block(
                block,
                anonymous_context,
                plan,
                diagnostics,
            )
        }
        Stmt::Break(_) | Stmt::Continue(_) | Stmt::Unsupported(_) => {}
    }
}

fn collect_anonymous_class_diagnostics_for_expr(
    expr: &Expr,
    anonymous_context: &Program,
    plan: Option<&RepresentationPlan>,
    diagnostics: &mut Vec<RepresentationDiagnostic>,
) {
    match expr {
        Expr::FieldAccess(receiver, _, _)
        | Expr::MethodReference {
            receiver: Some(receiver),
            ..
        } => {
            collect_anonymous_class_diagnostics_for_expr(
                receiver,
                anonymous_context,
                plan,
                diagnostics,
            );
        }
        Expr::ArrayAccess(array, index) => {
            collect_anonymous_class_diagnostics_for_expr(
                array,
                anonymous_context,
                plan,
                diagnostics,
            );
            collect_anonymous_class_diagnostics_for_expr(
                index,
                anonymous_context,
                plan,
                diagnostics,
            );
        }
        Expr::ArrayCreation {
            dimensions,
            initializer,
            ..
        } => {
            for expr in dimensions {
                collect_anonymous_class_diagnostics_for_expr(
                    expr,
                    anonymous_context,
                    plan,
                    diagnostics,
                );
            }
            if let Some(initializer) = initializer {
                for expr in initializer {
                    collect_anonymous_class_diagnostics_for_expr(
                        expr,
                        anonymous_context,
                        plan,
                        diagnostics,
                    );
                }
            }
        }
        Expr::ArrayInitializer(dimensions) => {
            for expr in dimensions {
                collect_anonymous_class_diagnostics_for_expr(
                    expr,
                    anonymous_context,
                    plan,
                    diagnostics,
                );
            }
        }
        Expr::Binary { left, right, .. } => {
            collect_anonymous_class_diagnostics_for_expr(
                left,
                anonymous_context,
                plan,
                diagnostics,
            );
            collect_anonymous_class_diagnostics_for_expr(
                right,
                anonymous_context,
                plan,
                diagnostics,
            );
        }
        Expr::Unary { expr, .. } | Expr::Cast { expr, .. } => {
            collect_anonymous_class_diagnostics_for_expr(
                expr,
                anonymous_context,
                plan,
                diagnostics,
            );
        }
        Expr::Ternary {
            origin: _,
            condition,
            then_expr,
            else_expr,
        } => {
            collect_anonymous_class_diagnostics_for_expr(
                condition,
                anonymous_context,
                plan,
                diagnostics,
            );
            collect_anonymous_class_diagnostics_for_expr(
                then_expr,
                anonymous_context,
                plan,
                diagnostics,
            );
            collect_anonymous_class_diagnostics_for_expr(
                else_expr,
                anonymous_context,
                plan,
                diagnostics,
            );
        }
        Expr::Switch { selector, cases } => {
            collect_anonymous_class_diagnostics_for_expr(
                selector,
                anonymous_context,
                plan,
                diagnostics,
            );
            for case in cases {
                for label in &case.labels {
                    if let SwitchLabel::Expr(expr) = label {
                        collect_anonymous_class_diagnostics_for_expr(
                            expr,
                            anonymous_context,
                            plan,
                            diagnostics,
                        );
                    }
                }
                collect_anonymous_class_diagnostics_for_expr(
                    &case.value,
                    anonymous_context,
                    plan,
                    diagnostics,
                );
            }
        }
        Expr::Call { receiver, args, .. } => {
            if let Some(receiver) = receiver {
                collect_anonymous_class_diagnostics_for_expr(
                    receiver,
                    anonymous_context,
                    plan,
                    diagnostics,
                );
            }
            for arg in args {
                collect_anonymous_class_diagnostics_for_expr(
                    arg,
                    anonymous_context,
                    plan,
                    diagnostics,
                );
            }
        }
        Expr::New { ty, args, body, .. } => {
            if plan.is_some_and(|plan| plan.native_linked_map_births.iter().any(|birth| {
                crate::original_java_authority::exact_expr_image(birth, expr)
            })) || anonymous_priority_queue_comparator_constructor_is_supported(ty, args)
                || anonymous_functional_interface_is_supported(
                    ty,
                    args,
                    body.as_deref(),
                    anonymous_context,
                )
                || anonymous_fieldless_interface_object_is_supported(
                    ty,
                    args,
                    body.as_deref(),
                    anonymous_context,
                )
                || anonymous_source_class_super_object_is_supported(
                    ty,
                    body.as_deref(),
                    anonymous_context,
                    plan,
                )
            {
                return;
            }
            for arg in args {
                collect_anonymous_class_diagnostics_for_expr(
                    arg,
                    anonymous_context,
                    plan,
                    diagnostics,
                );
            }
            if body.is_some() && !anonymous_class_target_is_erased_boundary(ty, plan) {
                diagnostics.push(RepresentationDiagnostic::new(
                    "unsupported_anonymous_class",
                    format!(
                        "anonymous Java class for {:?} requires object representation lowering",
                        ty
                    ),
                ));
            }
        }
        Expr::InstanceOf { expr, .. } => {
            collect_anonymous_class_diagnostics_for_expr(
                expr,
                anonymous_context,
                plan,
                diagnostics,
            );
        }
        Expr::Lambda { body, .. } => match body {
            LambdaBody::Expr(expr) => collect_anonymous_class_diagnostics_for_expr(
                expr,
                anonymous_context,
                plan,
                diagnostics,
            ),
            LambdaBody::Block(block) => {
                collect_anonymous_class_diagnostics_for_block(
                    block,
                    anonymous_context,
                    plan,
                    diagnostics,
                );
            }
        },
        Expr::Literal(_)
        | Expr::Var(_, _)
        | Expr::This
        | Expr::Super
        | Expr::MethodReference { .. }
        | Expr::ClassLiteral(_, _)
        | Expr::Raw(_)
        | Expr::Unsupported { .. } => {}
    }
}

fn anonymous_source_class_super_object_is_supported(
    ty: &JavaType,
    body: Option<&[Member]>,
    anonymous_context: &Program,
    plan: Option<&RepresentationPlan>,
) -> bool {
    let JavaType::Named { name, .. } = ty else {
        return false;
    };
    let Some(plan) = plan else {
        return false;
    };
    if !plan.anonymous_class_base_requires_virtual_carrier(name) {
        return false;
    }
    let Some(base) = find_type_by_erased_name(anonymous_context, name) else {
        return false;
    };
    if base.kind != TypeKind::Class {
        return false;
    }
    let Some(body) = body else {
        return false;
    };
    if body.iter().any(|member| match member {
        Member::Method(_) => false,
        Member::Field(field) => {
            field.modifiers.contains(&Modifier::Static)
                || !field.has_initializer_or_primitive_default()
                || !matches!(
                    field.ty,
                    JavaType::Primitive(_) | JavaType::String | JavaType::Named { .. }
                )
        }
        _ => true,
    }) {
        return false;
    }
    let field_names = body
        .iter()
        .filter_map(|member| match member {
            Member::Field(field) => Some(crate::parser::to_snake_case(&field.name)),
            _ => None,
        })
        .collect::<Vec<_>>();
    let mutable_field_names = body
        .iter()
        .filter_map(|member| match member {
            Member::Field(field)
                if matches!(
                    field.ty,
                    JavaType::Primitive(_) | JavaType::String | JavaType::Named { .. }
                ) =>
            {
                Some(crate::parser::to_snake_case(&field.name))
            }
            _ => None,
        })
        .collect::<Vec<_>>();
    let methods = body
        .iter()
        .filter_map(|member| match member {
            Member::Method(method) => Some(method),
            _ => None,
        })
        .collect::<Vec<_>>();
    methods.into_iter().all(|method| {
        let is_base_override = base.members.iter().any(|member| {
            matches!(member, Member::Method(candidate)
                    if !candidate.modifiers.contains(&Modifier::Static)
                        && candidate.name == method.name
                        && crate::java_signature::erased_param_types(&candidate.params)
                            == crate::java_signature::erased_param_types(&method.params))
        })
            || crate::inherited_members::inherited_instance_method_refs_for_type(
                base,
                anonymous_context,
            )
            .iter()
            .any(|inherited| {
                inherited.method().name == method.name
                    && crate::java_signature::erased_param_types(&inherited.method().params)
                        == crate::java_signature::erased_param_types(&method.params)
            });
        if is_base_override {
            anonymous_source_class_super_method_body_is_supported(
                method,
                &field_names,
                &mutable_field_names,
            )
        } else {
            anonymous_source_class_helper_method_is_supported(method, &field_names)
        }
    })
}

fn anonymous_source_class_helper_method_is_supported(
    method: &crate::java_ir::MethodDecl,
    field_names: &[String],
) -> bool {
    if method.modifiers.contains(&Modifier::Static) || !method.type_params.is_empty() {
        return false;
    }
    matches!(method.body.as_ref().map(|body| body.statements.as_slice()),
        Some([Stmt::Return(Some(expr))])
            if anonymous_source_class_super_return_is_supported(expr, field_names)
                && !matches!(expr, Expr::Call { receiver: Some(receiver), .. } if matches!(receiver.as_ref(), Expr::Super)))
}

fn anonymous_source_class_super_method_body_is_supported(
    method: &crate::java_ir::MethodDecl,
    field_names: &[String],
    mutable_field_names: &[String],
) -> bool {
    if method.modifiers.contains(&Modifier::Static) || !method.type_params.is_empty() {
        return false;
    }
    let Some(Block { statements }) = &method.body else {
        return false;
    };
    if anonymous_source_class_local_statement_body_is_supported(
        statements,
        field_names,
        false,
        &HashSet::new(),
        &HashSet::new(),
        &method
            .params
            .iter()
            .map(|param| (param.name.clone(), param.ty.clone()))
            .collect(),
        &mut HashSet::new(),
    ) {
        return true;
    }
    if anonymous_source_class_direct_reference_member_write_body_is_supported(
        statements,
        field_names,
    ) {
        return true;
    }
    // The class-adapter lowerer preserves a sequential run of initialized
    // locals as Rust locals, after rebinding any anonymous field/capture read
    // in each initializer.  Do this before the historical one/two-local
    // shapes below so adding an intermediate local does not silently lose the
    // anonymous representation.
    if let Some((Stmt::Return(Some(returned)), locals)) = statements.split_last()
        && !locals.is_empty()
        && locals.iter().all(|statement| {
            matches!(statement, Stmt::VarDecl { initializer: Some(initializer), .. }
                if anonymous_source_class_super_return_is_supported(initializer, field_names))
        })
        && anonymous_source_class_super_return_is_supported(returned, field_names)
    {
        return true;
    }
    match statements.as_slice() {
        [
            Stmt::VarDecl {
                initializer: Some(first),
                ..
            },
            Stmt::VarDecl {
                initializer: Some(second),
                ..
            },
            Stmt::Return(Some(Expr::Var(_, _) | Expr::Binary { .. })),
        ] => {
            anonymous_source_class_mutable_assignment_value_is_supported(first, field_names)
                && anonymous_source_class_mutable_assignment_value_is_supported(second, field_names)
        }
        [
            Stmt::Expr(Expr::Call {
                receiver: Some(receiver),
                ..
            }),
            Stmt::Return(Some(Expr::Call {
                receiver: Some(return_receiver),
                ..
            })),
        ] => matches!(
            (receiver.as_ref(), return_receiver.as_ref()),
            (Expr::Var(capture, _), Expr::Var(return_capture, _)) if capture == return_capture
        ),
        [
            Stmt::Assign {
                target: Expr::FieldAccess(receiver, assigned, _),
                value,
            },
            Stmt::Return(Some(Expr::FieldAccess(return_receiver, returned, _))),
        ] if matches!(receiver.as_ref(), Expr::Var(capture, _)
            if matches!(return_receiver.as_ref(), Expr::Var(return_capture, _) if return_capture == capture)
                && assigned == returned) =>
        {
            anonymous_source_class_mutable_assignment_value_is_supported(value, field_names)
        }
        [Stmt::Return(Some(expr))] => {
            anonymous_source_class_super_return_is_supported(expr, field_names)
        }
        [
            Stmt::Assign {
                target: Expr::FieldAccess(receiver, assigned, _),
                value,
            },
            Stmt::Return(Some(returned)),
        ] => {
            let assigned = crate::parser::to_snake_case(assigned);
            matches!(receiver.as_ref(), Expr::This)
                && mutable_field_names.iter().any(|field| field == &assigned)
                && anonymous_source_class_mutable_assignment_value_is_supported(value, field_names)
                && match returned {
                    Expr::Var(name, _) => crate::parser::to_snake_case(name) == assigned,
                    Expr::FieldAccess(receiver, name, _) => {
                        matches!(receiver.as_ref(), Expr::This)
                            && crate::parser::to_snake_case(name) == assigned
                    }
                    _ => false,
                }
        }
        [
            Stmt::VarDecl {
                name,
                initializer: Some(initializer),
                ..
            },
            Stmt::Assign {
                target: Expr::FieldAccess(receiver, assigned, _),
                value: Expr::Var(value_name, _),
            },
            Stmt::Return(Some(returned)),
        ] => {
            let assigned = crate::parser::to_snake_case(assigned);
            matches!(receiver.as_ref(), Expr::This)
                && mutable_field_names.iter().any(|field| field == &assigned)
                && anonymous_source_class_mutable_assignment_value_is_supported(
                    initializer,
                    field_names,
                )
                && crate::parser::to_snake_case(value_name) == crate::parser::to_snake_case(name)
                && match returned {
                    Expr::Var(name, _) => crate::parser::to_snake_case(name) == assigned,
                    Expr::FieldAccess(receiver, name, _) => {
                        matches!(receiver.as_ref(), Expr::This)
                            && crate::parser::to_snake_case(name) == assigned
                    }
                    _ => false,
                }
        }
        [
            Stmt::If {
                condition,
                then_block,
                else_block: Some(else_block),
            },
            Stmt::Return(Some(returned)),
        ] => {
            let [
                Stmt::Assign {
                    target: Expr::FieldAccess(then_receiver, then_assigned, _),
                    value: then_value,
                },
            ] = then_block.statements.as_slice()
            else {
                return false;
            };
            let [
                Stmt::Assign {
                    target: Expr::FieldAccess(else_receiver, else_assigned, _),
                    value: else_value,
                },
            ] = else_block.statements.as_slice()
            else {
                return false;
            };
            let assigned = crate::parser::to_snake_case(then_assigned);
            matches!(then_receiver.as_ref(), Expr::This)
                && matches!(else_receiver.as_ref(), Expr::This)
                && assigned == crate::parser::to_snake_case(else_assigned)
                && anonymous_source_class_guard_condition_is_supported(condition)
                && mutable_field_names.iter().any(|field| field == &assigned)
                && anonymous_source_class_mutable_assignment_value_is_supported(
                    then_value,
                    field_names,
                )
                && anonymous_source_class_mutable_assignment_value_is_supported(
                    else_value,
                    field_names,
                )
                && match returned {
                    Expr::Var(name, _) => crate::parser::to_snake_case(name) == assigned,
                    Expr::FieldAccess(receiver, name, _) => {
                        matches!(receiver.as_ref(), Expr::This)
                            && crate::parser::to_snake_case(name) == assigned
                    }
                    _ => false,
                }
        }
        [
            Stmt::If {
                condition,
                then_block,
                else_block: None,
            },
            Stmt::Return(Some(returned)),
        ] => {
            let [
                Stmt::Assign {
                    target: Expr::FieldAccess(receiver, assigned, _),
                    value,
                },
            ] = then_block.statements.as_slice()
            else {
                return false;
            };
            let assigned = crate::parser::to_snake_case(assigned);
            matches!(receiver.as_ref(), Expr::This)
                && anonymous_source_class_guard_condition_is_supported(condition)
                && mutable_field_names.iter().any(|field| field == &assigned)
                && anonymous_source_class_mutable_assignment_value_is_supported(value, field_names)
                && match returned {
                    Expr::Var(name, _) => crate::parser::to_snake_case(name) == assigned,
                    Expr::FieldAccess(receiver, name, _) => {
                        matches!(receiver.as_ref(), Expr::This)
                            && crate::parser::to_snake_case(name) == assigned
                    }
                    _ => false,
                }
        }
        [
            Stmt::VarDecl {
                initializer: Some(initializer),
                ..
            },
            Stmt::Return(Some(returned)),
        ] => {
            (matches!(initializer, Expr::Call { receiver: Some(receiver), .. } if matches!(receiver.as_ref(), Expr::Super))
                && matches!(returned, Expr::Var(_, _) | Expr::Binary { .. }))
                || (anonymous_source_class_mutable_assignment_value_is_supported(
                    initializer,
                    field_names,
                ) && matches!(returned, Expr::Var(_, _) | Expr::Binary { .. }))
        }
        _ => false,
    }
}

fn anonymous_source_class_direct_reference_member_write_body_is_supported(
    statements: &[Stmt],
    field_names: &[String],
) -> bool {
    let Some((returned, before_return)) = statements.split_last() else {
        return false;
    };
    let Stmt::Return(Some(Expr::FieldAccess(return_receiver, _, _))) = returned else {
        return false;
    };
    let Some((assignment, locals)) = before_return.split_last() else {
        return false;
    };
    let Stmt::Assign {
        target: Expr::FieldAccess(receiver, _, _),
        ..
    } = assignment
    else {
        return false;
    };
    locals.iter().all(|statement| {
        matches!(statement, Stmt::VarDecl {
            ty: JavaType::Primitive(_) | JavaType::String,
            initializer: Some(initializer),
            ..
        } if anonymous_source_class_super_return_is_supported(initializer, field_names))
    }) && matches!(receiver.as_ref(), Expr::FieldAccess(this, field, _)
        if matches!(this.as_ref(), Expr::This)
            && field_names.iter().any(|candidate| candidate == &crate::parser::to_snake_case(field)))
        && matches!(return_receiver.as_ref(), Expr::FieldAccess(return_this, return_adapter_field, _)
            if matches!(return_this.as_ref(), Expr::This)
                && field_names.iter().any(|candidate| candidate == &crate::parser::to_snake_case(return_adapter_field)))
}

/// Keep the class-carrier eligibility check aligned with the adapter-local
/// statement renderer.  This deliberately excludes field writes: those need
/// the separate `Cell`/`RefCell` lowering tier, while ordinary locals and
/// nested conditionals are safe once every receiver-aware expression can be
/// rebound through the adapter.
fn anonymous_source_class_local_statement_body_is_supported(
    statements: &[Stmt],
    field_names: &[String],
    may_continue: bool,
    active_break_labels: &HashSet<String>,
    active_continue_labels: &HashSet<String>,
    params: &HashMap<String, JavaType>,
    aliases: &mut HashSet<String>,
) -> bool {
    statements.iter().all(|statement| {
        let admitted = match statement {
        Stmt::VarDecl {
            ty: JavaType::Primitive(_) | JavaType::String | JavaType::Named { .. },
            initializer: Some(initializer),
            ..
        } => anonymous_source_class_super_return_is_supported(initializer, field_names),
        Stmt::Expr(Expr::Unary {
            op: crate::java_ir::UnaryOp::PreInc
                | crate::java_ir::UnaryOp::PostInc
                | crate::java_ir::UnaryOp::PreDec
                | crate::java_ir::UnaryOp::PostDec,
            expr,
        }) if matches!(expr.as_ref(), Expr::Var(_, _)) => true,
        Stmt::Expr(Expr::Binary {
            op: crate::java_ir::BinaryOp::Assign | crate::java_ir::BinaryOp::CompoundAssign(_),
            left,
            right,
        }) if matches!(left.as_ref(), Expr::Var(_, _)) => {
            anonymous_source_class_super_return_is_supported(right, field_names)
        }
        Stmt::Assign {
            target: Expr::Var(_, _),
            value,
        }
        | Stmt::Expr(value)
        | Stmt::Return(Some(value)) => {
            anonymous_source_class_return_with_primitive_formals_is_supported(
                value, field_names, Some(params),
            )
        }
        Stmt::Assign {
            target: Expr::FieldAccess(receiver, _, _),
            value,
        } if matches!(receiver.as_ref(), Expr::Var(name, _) if aliases.contains(name)) => {
            anonymous_source_class_alias_write_value_is_supported(value, aliases, params)
        }
        Stmt::Assign {
            target: Expr::FieldAccess(receiver, _, _),
            value,
        } if matches!(receiver.as_ref(), Expr::FieldAccess(this, field, _)
            if matches!(this.as_ref(), Expr::This)
                && field_names.iter().any(|candidate| candidate == &crate::parser::to_snake_case(field))) => {
            anonymous_source_class_super_return_is_supported(value, field_names)
        }
        Stmt::Assign {
            target: Expr::FieldAccess(receiver, field, _),
            value,
        } => {
            matches!(receiver.as_ref(), Expr::This)
                && field_names
                    .iter()
                    .any(|candidate| candidate == &crate::parser::to_snake_case(field))
                && anonymous_source_class_super_return_is_supported(value, field_names)
        }
        Stmt::Return(None) => true,
        Stmt::Throw(Expr::New { body: None, args, .. }) => {
            args.iter().all(|arg| matches!(arg, Expr::Literal(_)))
        }
        Stmt::Break(None) => true,
        Stmt::Continue(None) => may_continue,
        Stmt::Break(Some(label)) => active_break_labels.contains(label),
        Stmt::Continue(Some(label)) => active_continue_labels.contains(label),
        Stmt::If {
            condition,
            then_block,
            else_block,
        } => {
            anonymous_source_class_local_condition_is_supported(condition, field_names, params)
                && anonymous_source_class_local_statement_body_is_supported(
                    &then_block.statements,
                    field_names,
                    may_continue,
                    active_break_labels,
                    active_continue_labels,
                    params,
                    &mut aliases.clone(),
                )
                && else_block.as_ref().is_none_or(|else_block| {
                    anonymous_source_class_local_statement_body_is_supported(
                        &else_block.statements,
                        field_names,
                        may_continue,
                        active_break_labels,
                        active_continue_labels,
                        params,
                        &mut aliases.clone(),
                    )
                })
        }
        Stmt::Block(body) => anonymous_source_class_local_statement_body_is_supported(
            &body.statements,
            field_names,
            may_continue,
            active_break_labels,
            active_continue_labels,
            params,
            &mut aliases.clone(),
        ),
        Stmt::LabeledBlock { label, body } => {
            let mut block_break_labels = active_break_labels.clone();
            block_break_labels.insert(label.clone());
            anonymous_source_class_local_statement_body_is_supported(
                &body.statements,
                field_names,
                may_continue,
                &block_break_labels,
                active_continue_labels,
                params,
                &mut aliases.clone(),
            )
        }
        Stmt::While {
            condition,
            body,
            label,
        } => {
            let mut loop_break_labels = active_break_labels.clone();
            let mut loop_continue_labels = active_continue_labels.clone();
            if let Some(label) = label {
                loop_break_labels.insert(label.clone());
                loop_continue_labels.insert(label.clone());
            }
            anonymous_source_class_super_return_is_supported(condition, field_names)
                && anonymous_source_class_local_statement_body_is_supported(
                    &body.statements,
                    field_names,
                    true,
                    &loop_break_labels,
                    &loop_continue_labels,
                    params,
                    &mut aliases.clone(),
                )
        }
        Stmt::DoWhile {
            condition,
            body,
            label,
        } => {
            let mut loop_break_labels = active_break_labels.clone();
            let mut loop_continue_labels = active_continue_labels.clone();
            if let Some(label) = label {
                loop_break_labels.insert(label.clone());
                loop_continue_labels.insert(label.clone());
            }
            anonymous_source_class_super_return_is_supported(condition, field_names)
                && anonymous_source_class_local_statement_body_is_supported(
                    &body.statements,
                    field_names,
                    true,
                    &loop_break_labels,
                    &loop_continue_labels,
                    params,
                    &mut aliases.clone(),
                )
        }
        Stmt::For {
            init,
            condition,
            update,
            body,
            label,
        } => {
            let mut loop_break_labels = active_break_labels.clone();
            let mut loop_continue_labels = active_continue_labels.clone();
            let mut loop_aliases = aliases.clone();
            if let Some(label) = label {
                loop_break_labels.insert(label.clone());
                loop_continue_labels.insert(label.clone());
            }
            anonymous_source_class_local_statement_body_is_supported(
                init,
                field_names,
                false,
                active_break_labels,
                active_continue_labels,
                params,
                &mut loop_aliases,
            )
                && condition.as_ref().is_none_or(|condition| {
                    anonymous_source_class_super_return_is_supported(condition, field_names)
                })
                && update.iter().all(|update| {
                    matches!(update,
                        Expr::Unary { op: crate::java_ir::UnaryOp::PreInc
                            | crate::java_ir::UnaryOp::PostInc
                            | crate::java_ir::UnaryOp::PreDec
                            | crate::java_ir::UnaryOp::PostDec,
                            expr } if matches!(expr.as_ref(), Expr::Var(_, _)))
                        || matches!(update,
                            Expr::Binary { op: crate::java_ir::BinaryOp::Assign | crate::java_ir::BinaryOp::CompoundAssign(_), left, right }
                            if matches!(left.as_ref(), Expr::Var(_, _))
                                && anonymous_source_class_super_return_is_supported(right, field_names))
                })
                && anonymous_source_class_local_statement_body_is_supported(
                    &body.statements,
                    field_names,
                    true,
                    &loop_break_labels,
                    &loop_continue_labels,
                    params,
                    &mut loop_aliases,
                )
        }
        Stmt::EnhancedFor {
            var_type,
            iterable: Expr::Var(name, _),
            body,
            label,
            ..
        } => {
            let Some(JavaType::Array(element)) = params.get(name) else {
                return false;
            };
            if element.as_ref() != var_type || !matches!(var_type, JavaType::Primitive(_)) {
                return false;
            }
            let mut loop_break_labels = active_break_labels.clone();
            let mut loop_continue_labels = active_continue_labels.clone();
            if let Some(label) = label {
                loop_break_labels.insert(label.clone());
                loop_continue_labels.insert(label.clone());
            }
            anonymous_source_class_local_statement_body_is_supported(
                &body.statements,
                field_names,
                true,
                &loop_break_labels,
                &loop_continue_labels,
                params,
                &mut aliases.clone(),
            )
        }
        Stmt::Try {
            resources,
            body,
            catches,
            finally_block,
        } => {
            resources.is_empty()
                && !catches.is_empty()
                && finally_block.is_none()
                && anonymous_source_class_local_statement_body_is_supported(
                    &body.statements,
                    field_names,
                    may_continue,
                    active_break_labels,
                    active_continue_labels,
                    params,
                    &mut aliases.clone(),
                )
                && catches.iter().all(|catch| {
                    anonymous_source_class_local_statement_body_is_supported(
                        &catch.body.statements,
                        field_names,
                        may_continue,
                        active_break_labels,
                        active_continue_labels,
                        params,
                        &mut aliases.clone(),
                    )
                })
        }
        _ => false,
    };
        if admitted {
            match statement {
                Stmt::VarDecl {
                    name,
                    source_name,
                    ty: JavaType::Named { .. },
                    initializer: Some(Expr::FieldAccess(receiver, field, _)),
                    ..
                } if matches!(receiver.as_ref(), Expr::This)
                    && field_names
                        .iter()
                        .any(|candidate| candidate == &crate::parser::to_snake_case(field)) =>
                {
                    aliases.insert(name.clone());
                    aliases.insert(source_name.clone());
                }
                Stmt::VarDecl {
                    name, source_name, ..
                } => {
                    aliases.remove(name);
                    aliases.remove(source_name);
                }
                Stmt::Assign {
                    target: Expr::Var(name, _),
                    ..
                } => {
                    aliases.remove(name);
                }
                Stmt::Expr(Expr::Binary {
                    op: crate::java_ir::BinaryOp::Assign | crate::java_ir::BinaryOp::CompoundAssign(_),
                    left,
                    ..
                }) if let Expr::Var(name, _) = left.as_ref() => {
                    aliases.remove(name);
                }
                Stmt::Try { .. } => {
                    // A path inside the try or one catch may reassign a
                    // reference local. Forget field-alias provenance at the
                    // join rather than accepting a later member write based
                    // on a path-sensitive fact this bounded checker does not
                    // retain.
                    aliases.clear();
                }
                _ => {}
            }
        }
        admitted
    })
}

fn anonymous_source_class_alias_write_value_is_supported(
    expr: &Expr,
    aliases: &HashSet<String>,
    params: &HashMap<String, JavaType>,
) -> bool {
    match expr {
        Expr::Literal(_) => true,
        Expr::Var(name, _) => aliases.contains(name) || params.contains_key(name),
        Expr::FieldAccess(receiver, _, _) => {
            matches!(receiver.as_ref(), Expr::Var(name, _) if aliases.contains(name))
        }
        Expr::Binary { left, right, .. } => {
            anonymous_source_class_alias_write_value_is_supported(left, aliases, params)
                && anonymous_source_class_alias_write_value_is_supported(right, aliases, params)
        }
        Expr::Unary { expr, .. } | Expr::Cast { expr, .. } => {
            anonymous_source_class_alias_write_value_is_supported(expr, aliases, params)
        }
        _ => false,
    }
}

fn anonymous_source_class_primitive_array_access_is_supported(
    expr: &Expr,
    params: &HashMap<String, JavaType>,
) -> bool {
    let Expr::ArrayAccess(array, index) = expr else {
        return false;
    };
    let Expr::Var(name, _) = array.as_ref() else {
        return false;
    };
    matches!(params.get(name), Some(JavaType::Array(element)) if matches!(element.as_ref(), JavaType::Primitive(_)))
        && matches!(
            index.as_ref(),
            Expr::Literal(crate::java_ir::Literal::Int(_))
        )
}

fn anonymous_source_class_local_condition_is_supported(
    condition: &Expr,
    field_names: &[String],
    params: &HashMap<String, JavaType>,
) -> bool {
    if anonymous_source_class_super_return_is_supported(condition, field_names) {
        return true;
    }
    let Expr::Binary { op, left, right } = condition else {
        return false;
    };
    if !matches!(
        op,
        crate::java_ir::BinaryOp::Eq
            | crate::java_ir::BinaryOp::Ne
            | crate::java_ir::BinaryOp::Lt
            | crate::java_ir::BinaryOp::Le
            | crate::java_ir::BinaryOp::Gt
            | crate::java_ir::BinaryOp::Ge
    ) {
        return false;
    }
    [left, right].into_iter().all(|operand| {
        anonymous_source_class_return_with_primitive_formals_is_supported(
            operand, field_names, Some(params),
        )
    })
}

fn anonymous_source_class_guard_condition_is_supported(expr: &Expr) -> bool {
    matches!(expr, Expr::Var(_, _) | Expr::Literal(_))
}

/// The first mutable class-carrier tier rewrites only primitive arithmetic and
/// direct adapter-field reads. Keep eligibility aligned with that renderer:
/// admitting a `super` or arbitrary receiver call here would suppress the
/// diagnostic even though no composed-base rewrite exists for assignment RHSs.
fn anonymous_source_class_mutable_assignment_value_is_supported(
    expr: &Expr,
    field_names: &[String],
) -> bool {
    match expr {
        Expr::Literal(_) | Expr::Var(_, _) => true,
        Expr::FieldAccess(receiver, field, _) => {
            matches!(receiver.as_ref(), Expr::This)
                && field_names
                    .iter()
                    .any(|candidate| candidate == &crate::parser::to_snake_case(field))
        }
        Expr::Binary { op, left, right } => {
            matches!(
                op,
                crate::java_ir::BinaryOp::Add
                    | crate::java_ir::BinaryOp::Sub
                    | crate::java_ir::BinaryOp::Mul
                    | crate::java_ir::BinaryOp::Div
                    | crate::java_ir::BinaryOp::Rem
            ) && anonymous_source_class_mutable_assignment_value_is_supported(left, field_names)
                && anonymous_source_class_mutable_assignment_value_is_supported(right, field_names)
        }
        _ => false,
    }
}

fn anonymous_source_class_super_return_is_supported(expr: &Expr, field_names: &[String]) -> bool {
    anonymous_source_class_return_with_primitive_formals_is_supported(expr, field_names, None)
}

fn anonymous_source_class_return_with_primitive_formals_is_supported(
    expr: &Expr,
    field_names: &[String],
    params: Option<&HashMap<String, JavaType>>,
) -> bool {
    if let Expr::ArrayAccess(..) = expr {
        return params.is_some_and(|params| {
            anonymous_source_class_primitive_array_access_is_supported(expr, params)
        });
    }
    if let Expr::Binary {
        op:
            crate::java_ir::BinaryOp::Add
            | crate::java_ir::BinaryOp::Sub
            | crate::java_ir::BinaryOp::Mul
            | crate::java_ir::BinaryOp::Div
            | crate::java_ir::BinaryOp::Rem,
        left,
        right,
    } = expr
    {
        return anonymous_source_class_return_with_primitive_formals_is_supported(
            left, field_names, params,
        ) && anonymous_source_class_return_with_primitive_formals_is_supported(
            right, field_names, params,
        );
    }
    if let Expr::Unary {
        op:
            crate::java_ir::UnaryOp::Not
            | crate::java_ir::UnaryOp::BitNot
            | crate::java_ir::UnaryOp::Neg
            | crate::java_ir::UnaryOp::Pos,
        expr,
    } = expr
    {
        return anonymous_source_class_return_with_primitive_formals_is_supported(
            expr, field_names, params,
        );
    }
    if matches!(expr, Expr::Var(_, _)) {
        // A lexical outer value is materialized as an adapter field by class
        // anonymous lowering; method parameters use the same direct path.
        return true;
    }
    if matches!(expr, Expr::New { body: None, .. }) {
        // The adapter assignment lowerer routes the construction into the
        // destination field's storage slot, where shared-handle construction
        // is decided.  It is therefore safe to admit a plain named `new`.
        return true;
    }
    if matches!(expr, Expr::FieldAccess(receiver, _, _) if matches!(receiver.as_ref(), Expr::Var(_, _))) {
        return true;
    }
    if matches!(expr, Expr::Call { receiver: Some(receiver), .. } if matches!(receiver.as_ref(), Expr::Var(_, _)))
    {
        return true;
    }
    if matches!(expr, Expr::Call { receiver: Some(receiver), .. } if matches!(receiver.as_ref(), Expr::Super))
    {
        return true;
    }
    if matches!(expr, Expr::Call { receiver: Some(receiver), .. } if matches!(receiver.as_ref(), Expr::This))
    {
        return true;
    }
    if matches!(expr, Expr::Call { receiver: Some(receiver), .. }
        if matches!(receiver.as_ref(), Expr::FieldAccess(this, field, _)
            if matches!(this.as_ref(), Expr::This)
                && field_names.iter().any(|candidate| candidate == &crate::parser::to_snake_case(field))))
    {
        // The adapter field itself is rendered through its storage slot and
        // the receiver lowering path supplies any shared-handle borrow.
        return true;
    }
    if matches!(expr, Expr::FieldAccess(receiver, field, _)
        if matches!(receiver.as_ref(), Expr::This)
            && field_names.iter().any(|candidate| candidate == &crate::parser::to_snake_case(field)))
    {
        return true;
    }
    if matches!(expr, Expr::FieldAccess(receiver, _, _)
        if matches!(receiver.as_ref(), Expr::FieldAccess(this, field, _)
            if matches!(this.as_ref(), Expr::This)
                && field_names.iter().any(|candidate| candidate == &crate::parser::to_snake_case(field))))
    {
        return true;
    }
    anonymous_source_class_mutable_assignment_value_is_supported(expr, field_names)
        || matches!(expr, Expr::Binary { op: crate::java_ir::BinaryOp::Eq
            | crate::java_ir::BinaryOp::Ne
            | crate::java_ir::BinaryOp::Lt
            | crate::java_ir::BinaryOp::Le
            | crate::java_ir::BinaryOp::Gt
            | crate::java_ir::BinaryOp::Ge
            | crate::java_ir::BinaryOp::And
            | crate::java_ir::BinaryOp::Or
            | crate::java_ir::BinaryOp::BitAnd
            | crate::java_ir::BinaryOp::BitOr
            | crate::java_ir::BinaryOp::BitXor
            | crate::java_ir::BinaryOp::Shl
            | crate::java_ir::BinaryOp::Shr
            | crate::java_ir::BinaryOp::UShr, left, right }
            if anonymous_source_class_super_return_is_supported(left, field_names)
                && anonymous_source_class_super_return_is_supported(right, field_names))
}

/// A non-functional source interface still needs an object, not a closure. The
/// first general tier has no anonymous instance fields, but implements every
/// abstract interface method with an ordinary body that does not require an
/// anonymous `this` or `super` receiver.
fn anonymous_fieldless_interface_object_is_supported(
    ty: &JavaType,
    args: &[Expr],
    body: Option<&[Member]>,
    anonymous_context: &Program,
) -> bool {
    if !args.is_empty() {
        return false;
    }
    let JavaType::Named { name, .. } = ty else {
        return false;
    };
    let Some(interface) = find_type_by_erased_name(anonymous_context, name) else {
        return false;
    };
    if interface.kind != TypeKind::Interface {
        return false;
    }
    // Use the same canonical, specialized contracts as adapter lowering.  A
    // raw lineage walk leaves `T` unsubstituted in contracts such as
    // `Relay<String> extends Source<String>` and retains duplicate inherited
    // declarations.  That made an otherwise supported adapter look as though
    // it had omitted `echo(Object)` or supplied an extra helper method.
    let expected = crate::representation_lowering::specialized_interface_abstract_contracts(
        anonymous_context,
        interface,
    );
    if expected.is_empty() {
        return false;
    }
    let Some(body) = body else {
        return false;
    };
    let fields = body
        .iter()
        .filter_map(|member| match member {
            Member::Field(field) if !field.modifiers.contains(&Modifier::Static) => Some(field),
            _ => None,
        })
        .collect::<Vec<_>>();
    if fields
        .iter()
        .any(|field| !field.has_initializer_or_primitive_default())
        || (expected.len() == 1
            && interface
                .members
                .iter()
                .filter(|member| matches!(member, Member::Method(method) if method.body.is_none()))
                .count()
                == 1
            && fields.is_empty()
            && body
                .iter()
                .filter(|member| matches!(member, Member::Method(_)))
                .count()
                == 1)
    {
        return false;
    }
    let implementations = body
        .iter()
        .filter_map(|member| match member {
            Member::Method(method) => Some(method),
            _ => None,
        })
        .collect::<Vec<_>>();
    expected.iter().all(|expected_contract| {
            implementations.iter().any(|implementation| {
                implementation.name == expected_contract.method.name
                    && implementation.params.len() == expected_contract.param_types.len()
                    && implementation.params.iter().zip(&expected_contract.param_types).all(
                        |(implementation_param, expected_ty)| {
                            crate::java_signature::erased_type_name(
                                &implementation_param.ty,
                                implementation_param.is_varargs,
                            ) == crate::java_signature::erased_type_name(
                                expected_ty,
                                implementation_param.is_varargs,
                            )
                        },
                    )
                    && implementation.type_params.is_empty()
                    && !implementation.modifiers.contains(&Modifier::Static)
                    && !fields.iter().any(|field| {
                        implementation
                            .params
                            .iter()
                            .any(|param| param.name == field.name)
                    })
                    && implementation.body.as_ref().is_some_and(|body| {
                        if fields.is_empty() {
                            stateful_anonymous_read_only_block_is_supported(body)
                        } else {
                            stateful_anonymous_read_only_block_is_supported(body)
                                || stateful_anonymous_counter_mutator_body(
                                    body,
                                    &expected_contract.return_type,
                                    &fields,
                                )
                                || stateful_anonymous_sequential_mutator_body(
                                    body,
                                    &expected_contract.return_type,
                                    &fields,
                                )
                                .is_some()
                                || stateful_anonymous_receiver_statement_body_is_supported(
                                    body,
                                    &expected_contract.return_type,
                                    &fields,
                                    &implementation.params,
                                )
                                || stateful_anonymous_guarded_counter_mutator_body(
                                    body,
                                    &expected_contract.return_type,
                                    &fields,
                                )
                                || stateful_anonymous_reference_member_write_body(
                                    body,
                                    &expected_contract.return_type,
                                    &fields,
                                )
                        }
                    })
            })
        })
        && implementations
            .iter()
            .filter(|method| {
                !expected.iter().any(|expected_contract| {
                    method.name == expected_contract.method.name
                        && method.params.len() == expected_contract.param_types.len()
                        && method.params.iter().zip(&expected_contract.param_types).all(
                            |(implementation_param, expected_ty)| {
                                crate::java_signature::erased_type_name(
                                    &implementation_param.ty,
                                    implementation_param.is_varargs,
                                ) == crate::java_signature::erased_type_name(
                                    expected_ty,
                                    implementation_param.is_varargs,
                                )
                            },
                        )
                })
            })
            .all(|helper| {
                helper
                    .params
                    .iter()
                    .all(|param| matches!(param.ty, JavaType::Primitive(_)))
                    && helper.type_params.is_empty()
                    && !helper.modifiers.contains(&Modifier::Static)
                    && matches!(helper.return_type, JavaType::Primitive(_))
                && helper.body.as_ref().is_some_and(|body| {
                    matches!(body.statements.as_slice(), [Stmt::Return(Some(expr))]
                        if !stateful_anonymous_return_expr_has_super(expr))
                        || matches!(body.statements.as_slice(), [
                            Stmt::Assign { target: Expr::FieldAccess(receiver, assigned, _), .. },
                            Stmt::Return(Some(returned)),
                        ] if matches!(receiver.as_ref(), Expr::This)
                            && fields.iter().any(|field| field.name == crate::parser::to_snake_case_unescaped(assigned)
                                && matches!(field.ty, JavaType::Primitive(_))
                                && stateful_anonymous_counter_return_reads_field(returned, &field.name)))
                })
            })
}

/// A direct write through a named anonymous-object reference field is safe to
/// route through ordinary lowering: the field's slot shape supplies the
/// shared-handle receiver projection (`borrow_mut` when required).  Keep the
/// capability deliberately exact until the adapter has a general statement IR.
fn stateful_anonymous_reference_member_write_body(
    body: &Block,
    return_type: &JavaType,
    fields: &[&crate::java_ir::FieldDecl],
) -> bool {
    matches!(
        body.statements.as_slice(),
        [Stmt::Assign {
            target: Expr::FieldAccess(receiver, _, _),
            ..
        }]
            if matches!(return_type, JavaType::Void)
                && matches!(receiver.as_ref(), Expr::FieldAccess(owner, field, _)
                    if matches!(owner.as_ref(), Expr::This)
                        && fields.iter().any(|candidate| {
                            candidate.name == crate::parser::to_snake_case_unescaped(field)
                                && matches!(candidate.ty, JavaType::Named { .. })
                        }))
    )
}

/// A guarded primitive update is still ordinary anonymous-instance state: the
/// condition is read through the adapter and the assignment updates its `Cell`
/// only when that condition holds. Keep this deliberately narrower than a
/// general mutable control-flow grammar: each present branch must update the
/// same field. A following return is accepted only when it returns that field.
fn stateful_anonymous_guarded_counter_mutator_body(
    body: &Block,
    return_type: &JavaType,
    fields: &[&crate::java_ir::FieldDecl],
) -> bool {
    let (condition, then_block, else_block, returned) = match body.statements.as_slice() {
        [
            Stmt::If {
                condition,
                then_block,
                else_block,
            },
        ] => (condition, then_block, else_block, None),
        [
            Stmt::If {
                condition,
                then_block,
                else_block,
            },
            Stmt::Return(Some(returned)),
        ] => (condition, then_block, else_block, Some(returned)),
        _ => return false,
    };
    let [
        Stmt::Assign {
            target: Expr::FieldAccess(receiver, assigned, _),
            ..
        },
    ] = then_block.statements.as_slice()
    else {
        return false;
    };
    let else_assigned = else_block.as_ref().map(|else_block| {
        let [
            Stmt::Assign {
                target: Expr::FieldAccess(receiver, assigned, _),
                ..
            },
        ] = else_block.statements.as_slice()
        else {
            return None;
        };
        matches!(receiver.as_ref(), Expr::This)
            .then(|| crate::parser::to_snake_case_unescaped(assigned))
    });
    !stateful_anonymous_return_expr_has_super(condition)
        && matches!(receiver.as_ref(), Expr::This)
        && else_assigned.as_ref().is_none_or(|assigned_else| {
            assigned_else.as_deref()
                == Some(crate::parser::to_snake_case_unescaped(assigned).as_str())
        })
        && fields.iter().any(|field| {
            field.name == crate::parser::to_snake_case_unescaped(assigned)
                && (matches!(field.ty, JavaType::Primitive(_) | JavaType::String)
                    || matches!(&field.ty, JavaType::Named { name, .. }
                        if name.rsplit('.').next() == Some("String")))
                && match returned {
                    None => *return_type == JavaType::Void,
                    Some(returned) => {
                        anonymous_mutable_field_return_type_matches(return_type, &field.ty)
                            && stateful_anonymous_counter_return_reads_field(returned, &field.name)
                    }
                }
        })
}

/// A narrow mutable anonymous-object method: update one `int` instance field,
/// optionally returning that same field. The latter is the Java idiom behind
/// `int add(int n) { this.total += n; return total; }`.
fn stateful_anonymous_counter_mutator_body(
    body: &Block,
    return_type: &JavaType,
    fields: &[&crate::java_ir::FieldDecl],
) -> bool {
    let (assigned, returned) = match body.statements.as_slice() {
        [
            Stmt::Assign {
                target: Expr::FieldAccess(receiver, assigned, _),
                ..
            },
        ] if matches!(receiver.as_ref(), Expr::This) => (assigned, None),
        [
            Stmt::Assign {
                target: Expr::FieldAccess(receiver, assigned, _),
                ..
            },
            Stmt::Return(Some(returned)),
        ] if matches!(receiver.as_ref(), Expr::This) => (assigned, Some(returned)),
        [
            prefix @ ..,
            Stmt::Assign {
                target: Expr::FieldAccess(receiver, assigned, _),
                ..
            },
            Stmt::Return(Some(returned)),
        ] if !prefix.is_empty()
            && stateful_anonymous_local_prefix_is_supported(prefix)
            && matches!(receiver.as_ref(), Expr::This) =>
        {
            (assigned, Some(returned))
        }
        _ => return false,
    };
    fields.iter().any(|field| {
        field.name == crate::parser::to_snake_case_unescaped(assigned)
            && (matches!(field.ty, JavaType::Primitive(_) | JavaType::String)
                || matches!(&field.ty, JavaType::Named { name, .. }
                    if name.rsplit('.').next() == Some("String")))
            && match returned {
                None => *return_type == JavaType::Void,
                Some(returned) => {
                    anonymous_mutable_field_return_type_matches(return_type, &field.ty)
                        && !stateful_anonymous_return_expr_has_super(returned)
                }
            }
    })
}

/// Ordered receiver-field writes separated by ordinary local statements. The
/// existing counter shortcut owns the direct single-write forms; this path
/// admits post-write locals and multiple top-level writes while still refusing
/// nested writes until the general receiver-aware statement pass handles them.
pub(crate) fn stateful_anonymous_sequential_mutator_body(
    body: &Block,
    return_type: &JavaType,
    fields: &[&crate::java_ir::FieldDecl],
) -> Option<Vec<(usize, String)>> {
    let statements = &body.statements;
    let (last, _) = statements.split_last()?;
    let normal_end = if matches!(return_type, JavaType::Void) {
        if matches!(last, Stmt::Return(None)) {
            statements.len() - 1
        } else {
            statements.len()
        }
    } else if matches!(last, Stmt::Return(Some(expr)) if !stateful_anonymous_return_expr_has_super(expr))
    {
        statements.len() - 1
    } else {
        return None;
    };
    let mut writes = Vec::new();
    let mut segment_start = 0;
    for (index, stmt) in statements[..normal_end].iter().enumerate() {
        let Stmt::Assign {
            target: Expr::FieldAccess(receiver, assigned, _),
            value,
        } = stmt
        else {
            continue;
        };
        if !matches!(receiver.as_ref(), Expr::This)
            || stateful_anonymous_return_expr_has_super(value)
            || !stateful_anonymous_local_prefix_is_supported(&statements[segment_start..index])
        {
            return None;
        }
        let field_name = crate::parser::to_snake_case_unescaped(assigned);
        if !fields.iter().any(|field| {
            field.name == field_name
                && (matches!(field.ty, JavaType::Primitive(_) | JavaType::String)
                    || matches!(&field.ty, JavaType::Named { name, .. }
                        if name.rsplit('.').next() == Some("String")))
        }) {
            return None;
        }
        writes.push((index, field_name));
        segment_start = index + 1;
    }
    if writes.is_empty()
        || (writes.len() == 1 && normal_end == segment_start)
        || !stateful_anonymous_read_only_block_is_supported(&Block {
            statements: statements[segment_start..normal_end].to_vec(),
        })
    {
        return None;
    }
    Some(writes)
}

/// Receiver-aware statement lowering for mutable interface adapters. This is
/// intentionally a capability check over the same recursive grammar consumed
/// by the adapter renderer, rather than another exact counter-body pattern.
/// It admits branch and loop field writes, including labels on supported
/// loops, but not arbitrary expression statements.
pub(crate) fn stateful_anonymous_receiver_statement_body_is_supported(
    body: &Block,
    return_type: &JavaType,
    fields: &[&crate::java_ir::FieldDecl],
    method_params: &[crate::java_ir::Param],
) -> bool {
    fn supported(
        block: &Block,
        fields: &[&crate::java_ir::FieldDecl],
        params: &HashMap<String, JavaType>,
        in_loop: bool,
        active_break_labels: &HashSet<String>,
        active_continue_labels: &HashSet<String>,
        inherited_aliases: &HashSet<String>,
        writes: &mut usize,
    ) -> bool {
        let mut aliases = inherited_aliases.clone();
        block.statements.iter().all(|stmt| {
            let admitted = match stmt {
                statement if anonymous_primitive_cell_compound(statement, fields).is_some() => {
                    *writes += 1;
                    true
                }
                // Java definite assignment can initialize a primitive local
                // in subsequent branches. The ordinary statement renderer
                // preserves that declaration; it is not a defaulted field.
                Stmt::VarDecl {
                    ty: JavaType::Primitive(_),
                    initializer: None,
                    ..
                } => true,
                Stmt::VarDecl {
                    ty: JavaType::Primitive(_) | JavaType::String,
                    initializer: Some(expr),
                    ..
                }
                | Stmt::Assign {
                    target: Expr::Var(_, _),
                    value: expr,
                }
                | Stmt::Return(Some(expr)) => !stateful_anonymous_return_expr_has_super(expr),
                Stmt::Throw(Expr::New {
                    args, body: None, ..
                }) => args
                    .iter()
                    .all(|arg| !stateful_anonymous_return_expr_has_super(arg)),
                Stmt::Throw(expr) => !stateful_anonymous_return_expr_has_super(expr),
                Stmt::VarDecl {
                    ty: ty @ JavaType::Named { .. },
                    initializer: Some(Expr::FieldAccess(receiver, name, _)),
                    ..
                } if matches!(receiver.as_ref(), Expr::This)
                    && fields.iter().any(|field| {
                        field.name == crate::parser::to_snake_case_unescaped(name)
                            && field.ty == *ty
                    }) =>
                {
                    true
                }
                Stmt::Expr(Expr::Binary {
                    op: crate::java_ir::BinaryOp::Assign | crate::java_ir::BinaryOp::CompoundAssign(_),
                    left,
                    right,
                }) if matches!(left.as_ref(), Expr::Var(_, _)) => {
                    !stateful_anonymous_return_expr_has_super(right)
                }
                Stmt::Expr(expr @ Expr::Call { .. }) => {
                    !stateful_anonymous_return_expr_has_super(expr)
                }
                Stmt::Expr(Expr::Unary {
                    op:
                        crate::java_ir::UnaryOp::PreInc
                        | crate::java_ir::UnaryOp::PostInc
                        | crate::java_ir::UnaryOp::PreDec
                        | crate::java_ir::UnaryOp::PostDec,
                    expr,
                }) if matches!(expr.as_ref(), Expr::FieldAccess(receiver, field, _)
                if matches!(receiver.as_ref(), Expr::This)
                    && stateful_anonymous_incrementable_cell_field(field, fields)) =>
                {
                    *writes += 1;
                    true
                }
                Stmt::Expr(Expr::Unary {
                    op:
                        crate::java_ir::UnaryOp::PreInc
                        | crate::java_ir::UnaryOp::PostInc
                        | crate::java_ir::UnaryOp::PreDec
                        | crate::java_ir::UnaryOp::PostDec,
                    expr,
                }) if matches!(expr.as_ref(), Expr::Var(_, _)) => true,
                Stmt::Return(None) => true,
                Stmt::Assign {
                    target: Expr::FieldAccess(receiver, _, _),
                    value,
                } if matches!(receiver.as_ref(), Expr::Var(name, _) if aliases.contains(name))
                    && !stateful_anonymous_return_expr_has_super(value) =>
                {
                    *writes += 1;
                    true
                }
                Stmt::Assign {
                    target: Expr::FieldAccess(receiver, assigned, _),
                    value,
                } if matches!(receiver.as_ref(), Expr::This)
                    && !stateful_anonymous_return_expr_has_super(value)
                    && fields.iter().any(|field| {
                        field.name == crate::parser::to_snake_case_unescaped(assigned)
                            && matches!(
                                field.ty,
                                JavaType::Primitive(_) | JavaType::String | JavaType::Named { .. }
                            )
                    }) =>
                {
                    *writes += 1;
                    true
                }
                Stmt::If {
                    condition,
                    then_block,
                    else_block,
                } => {
                    !stateful_anonymous_return_expr_has_super(condition)
                        && supported(
                            then_block,
                            fields,
                            params,
                            in_loop,
                            active_break_labels,
                            active_continue_labels,
                            &aliases,
                            writes,
                        )
                        && else_block.as_ref().is_none_or(|else_block| {
                            supported(
                                else_block,
                                fields,
                                params,
                                in_loop,
                                active_break_labels,
                                active_continue_labels,
                                &aliases,
                                writes,
                            )
                        })
                }
                Stmt::Block(body) => supported(
                    body,
                    fields,
                    params,
                    in_loop,
                    active_break_labels,
                    active_continue_labels,
                    &aliases,
                    writes,
                ),
                Stmt::LabeledBlock { label, body } => {
                    let mut block_break_labels = active_break_labels.clone();
                    block_break_labels.insert(label.clone());
                    supported(
                        body,
                        fields,
                        params,
                        in_loop,
                        &block_break_labels,
                        active_continue_labels,
                        &aliases,
                        writes,
                    )
                }
                Stmt::While {
                    condition,
                    body,
                    label,
                } => {
                    let mut loop_break_labels = active_break_labels.clone();
                    let mut loop_continue_labels = active_continue_labels.clone();
                    if let Some(label) = label {
                        loop_break_labels.insert(label.clone());
                        loop_continue_labels.insert(label.clone());
                    }
                    !stateful_anonymous_return_expr_has_super(condition)
                        && supported(
                            body,
                            fields,
                            params,
                            true,
                            &loop_break_labels,
                            &loop_continue_labels,
                            &aliases,
                            writes,
                        )
                }
                Stmt::DoWhile {
                    body,
                    condition,
                    label,
                } => {
                    let mut loop_break_labels = active_break_labels.clone();
                    let mut loop_continue_labels = active_continue_labels.clone();
                    if let Some(label) = label {
                        loop_break_labels.insert(label.clone());
                        loop_continue_labels.insert(label.clone());
                    }
                    !stateful_anonymous_return_expr_has_super(condition)
                        && supported(
                            body,
                            fields,
                            params,
                            true,
                            &loop_break_labels,
                            &loop_continue_labels,
                            &aliases,
                            writes,
                        )
                }
                Stmt::For {
                    init,
                    condition,
                    update,
                    body,
                    label,
                } => {
                    let mut loop_break_labels = active_break_labels.clone();
                    let mut loop_continue_labels = active_continue_labels.clone();
                    if let Some(label) = label {
                        loop_break_labels.insert(label.clone());
                        loop_continue_labels.insert(label.clone());
                    }
                    let init_block = Block {
                        statements: init.clone(),
                    };
                    supported(
                        &init_block,
                        fields,
                        params,
                        false,
                        active_break_labels,
                        active_continue_labels,
                        &aliases,
                        writes,
                    ) && condition.as_ref().is_none_or(|condition| {
                        !stateful_anonymous_return_expr_has_super(condition)
                    }) && update.iter().all(|expr| match expr {
                        Expr::Unary {
                            op:
                                crate::java_ir::UnaryOp::PreInc
                                | crate::java_ir::UnaryOp::PostInc
                                | crate::java_ir::UnaryOp::PreDec
                                | crate::java_ir::UnaryOp::PostDec,
                            expr,
                        } => matches!(expr.as_ref(), Expr::Var(_, _)),
                        Expr::Binary {
                            op: crate::java_ir::BinaryOp::Assign | crate::java_ir::BinaryOp::CompoundAssign(_),
                            left,
                            right,
                        } => {
                            matches!(left.as_ref(), Expr::Var(_, _))
                                && !stateful_anonymous_return_expr_has_super(right)
                        }
                        _ => false,
                    }) && supported(
                        body,
                        fields,
                        params,
                        true,
                        &loop_break_labels,
                        &loop_continue_labels,
                        &aliases,
                        writes,
                    )
                }
                Stmt::EnhancedFor {
                    var_type,
                    var_name,
                    source_var_name,
                    iterable: Expr::Var(iterable, _),
                    body,
                    label,
                    ..
                } if matches!(var_type, JavaType::Primitive(_))
                    && matches!(params.get(iterable), Some(JavaType::Array(element))
                        if element.as_ref() == var_type) =>
                {
                    let mut loop_break_labels = active_break_labels.clone();
                    let mut loop_continue_labels = active_continue_labels.clone();
                    if let Some(label) = label {
                        loop_break_labels.insert(label.clone());
                        loop_continue_labels.insert(label.clone());
                    }
                    let mut loop_aliases = aliases.clone();
                    loop_aliases.remove(var_name);
                    loop_aliases.remove(source_var_name);
                    supported(
                        body,
                        fields,
                        params,
                        true,
                        &loop_break_labels,
                        &loop_continue_labels,
                        &loop_aliases,
                        writes,
                    )
                }
                Stmt::Break(None) | Stmt::Continue(None) => in_loop,
                Stmt::Break(Some(label)) => active_break_labels.contains(label),
                Stmt::Continue(Some(label)) => active_continue_labels.contains(label),
                _ => false,
            };
            if admitted {
                match stmt {
                    Stmt::VarDecl {
                        ty: JavaType::Named { .. },
                        name,
                        source_name,
                        initializer: Some(Expr::FieldAccess(receiver, _, _)),
                        ..
                    } if matches!(receiver.as_ref(), Expr::This) => {
                        aliases.insert(name.clone());
                        aliases.insert(source_name.clone());
                    }
                    Stmt::VarDecl {
                        name, source_name, ..
                    } => {
                        aliases.remove(name);
                        aliases.remove(source_name);
                    }
                    Stmt::Assign {
                        target: Expr::Var(name, _),
                        ..
                    } => {
                        aliases.remove(name);
                    }
                    Stmt::Expr(Expr::Binary {
                        op: crate::java_ir::BinaryOp::Assign | crate::java_ir::BinaryOp::CompoundAssign(_),
                        left,
                        ..
                    }) if let Expr::Var(name, _) = left.as_ref() => {
                        aliases.remove(name);
                    }
                    _ => {}
                }
            }
            admitted
        })
    }

    if matches!(return_type, JavaType::Void) {
        if matches!(body.statements.last(), Some(Stmt::Return(Some(_)))) {
            return false;
        }
    } else if !matches!(body.statements.last(), Some(Stmt::Return(Some(_)))) {
        return false;
    }
    let mut writes = 0;
    let params = method_params
        .iter()
        .flat_map(|param| {
            [
                (param.name.clone(), param.ty.clone()),
                (param.source_name.clone(), param.ty.clone()),
            ]
        })
        .collect::<HashMap<_, _>>();
    supported(
        body,
        fields,
        &params,
        false,
        &HashSet::new(),
        &HashSet::new(),
        &HashSet::new(),
        &mut writes,
    ) && writes > 0
}

/// Allocation-domain receipt for the already selected native anonymous SAM.
/// This chooses primitive-field storage, never reference/capture Send permission.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct NativeAnonymousPrimitiveStatePlan {
    pub sync: bool,
    pub carrier: String,
}

pub(crate) fn native_anonymous_primitive_state_plan(
    java_ty: &JavaType,
    destination: Option<&crate::slot_shape::RustSlotShape>,
    facts: &FactSet,
) -> Option<NativeAnonymousPrimitiveStatePlan> {
    use crate::slot_shape::{OwnershipShape, RustSlotShape, ViewShape};
    fn named(ty: &JavaType) -> Option<(&str, &[JavaType])> {
        let ty = match ty { JavaType::Nullable(inner) => inner.as_ref(), _ => ty };
        match ty { JavaType::Named { name, args } => Some((name, args)), _ => None }
    }
    fn native_owner(name: &str) -> Option<(String, String)> {
        let key = crate::stdlib::canonical_external_receiver_type_key(name);
        let binary = if key.contains('.') {
            crate::stdlib::native_functional_runtime_parent_names(&key)?;
            key
        } else {
            crate::stdlib::functional_interface_shape(&key)?;
            let binary = match key.as_str() {
                "Comparable" | "Runnable" | "Iterable" => format!("java.lang.{key}"),
                "Comparator" => "java.util.Comparator".into(),
                _ => format!("java.util.function.{key}"),
            };
            crate::stdlib::native_functional_runtime_parent_names(&binary)?;
            binary
        };
        let simple = binary.rsplit('.').next()?.to_string();
        Some((simple, binary))
    }
    let (owner, args) = named(java_ty)?;
    let owner_key = native_owner(owner)?;
    let effective = EffectiveFacts::new(facts);
    effective.native_functional_carrier(java_ty)?;
    let fallback = RustSlotShape::for_storage(java_ty.clone());
    let target = destination.unwrap_or(&fallback);
    let (target_owner, target_args) = named(&target.java_ty)?;
    if native_owner(target_owner)? != owner_key
        || args != target_args
        || target.view != ViewShape::Native || target.dispatch != DispatchShape::Concrete
        || !target.nested_native_allocations.is_empty()
        || !target.nested_collection_views.is_empty()
        || target.erased_reference_storage != Default::default()
    { return None; }
    effective.native_functional_carrier(&target.java_ty)?;
    if let Some(nominal) = &target.nominal_java_ty {
        let (nominal_owner, nominal_args) = named(nominal)?;
        if native_owner(nominal_owner)? != owner_key
            || nominal_args != args
        { return None; }
        effective.native_functional_carrier(nominal)?;
    }
    // A custom backend cannot inherit the standard native state's layout.
    for alias in [&owner_key.0, &owner_key.1] {
        effective.native_functional_carrier(&JavaType::Named { name: alias.clone(), args: args.to_vec() })?;
    }
    if facts.external_crate_type_mapping_facts.iter().any(|mapping|
        mapping.provenance == FactProvenance::UserOverride
            && native_owner(&mapping.type_name).is_some_and(|key| key == owner_key))
    { return None; }
    let carrier = crate::slot_render::functional_slot_carrier_name(target, &effective)?;
    let mut owned = target.clone();
    owned.ownership = OwnershipShape::Owned;
    let mut canonical = RustSlotShape::for_storage(target.java_ty.clone());
    canonical.native_allocation = target.native_allocation;
    if crate::slot_render::rust_type_for_slot_with_facts(&owned, facts)
        != crate::slot_render::rust_type_for_slot_with_facts(&canonical, facts) {
        return None;
    }
    Some(NativeAnonymousPrimitiveStatePlan { sync: target.native_allocation.sync(), carrier })
}

/// A source compound operator on an actual primitive Cell field. The
/// descriptor is shared by admission and rendering; it grants no header,
/// generic, reference-field or arbitrary receiver capability.
pub(crate) struct AnonymousPrimitiveCellCompound<'a> {
    pub field: &'a crate::java_ir::FieldDecl,
    pub operation: crate::java_ir::CompoundAssignmentOp,
    pub rhs: &'a Expr,
}

pub(crate) fn anonymous_primitive_cell_compound<'a>(
    statement: &'a Stmt,
    fields: &[&'a crate::java_ir::FieldDecl],
) -> Option<AnonymousPrimitiveCellCompound<'a>> {
    let Stmt::Expr(Expr::Binary {
        op: crate::java_ir::BinaryOp::CompoundAssign(operation), left, right,
    }) = statement else { return None; };
    let Expr::FieldAccess(receiver, name, _) = left.as_ref() else { return None; };
    if !matches!(receiver.as_ref(), Expr::This) { return None; }
    let name = crate::parser::to_snake_case_unescaped(name);
    let field = fields.iter().copied().find(|field| field.name == name)?;
    if field.modifiers.contains(&Modifier::Static) || field.modifiers.contains(&Modifier::Final)
        || !matches!(field.ty, JavaType::Primitive(
            crate::java_ir::PrimitiveType::Byte | crate::java_ir::PrimitiveType::Short
            | crate::java_ir::PrimitiveType::Char | crate::java_ir::PrimitiveType::Int
            | crate::java_ir::PrimitiveType::Long | crate::java_ir::PrimitiveType::Float
            | crate::java_ir::PrimitiveType::Double))
        || stateful_anonymous_return_expr_has_super(right)
    { return None; }
    // Nested writes need their own expression-value Cell protocol. A call can
    // reenter/mutate this object, but no payload loan is held across the call.
    let mut nested_write = false;
    crate::semantic_analysis::walk_expr_outside_lambdas(right, &mut |expr| {
        nested_write |= matches!(expr,
            Expr::Binary { op: crate::java_ir::BinaryOp::Assign
                | crate::java_ir::BinaryOp::CompoundAssign(_), .. }
            | Expr::Unary { op: crate::java_ir::UnaryOp::PreInc
                | crate::java_ir::UnaryOp::PostInc | crate::java_ir::UnaryOp::PreDec
                | crate::java_ir::UnaryOp::PostDec, .. });
    });
    if nested_write { return None; }
    Some(AnonymousPrimitiveCellCompound { field, operation: *operation, rhs: right })
}

pub(crate) fn stateful_anonymous_incrementable_cell_field(
    name: &str,
    fields: &[&crate::java_ir::FieldDecl],
) -> bool {
    let name = crate::parser::to_snake_case_unescaped(name);
    fields.iter().any(|field| {
        field.name == name
            && matches!(
                field.ty,
                JavaType::Primitive(
                    crate::java_ir::PrimitiveType::Byte
                        | crate::java_ir::PrimitiveType::Short
                        | crate::java_ir::PrimitiveType::Int
                        | crate::java_ir::PrimitiveType::Long
                )
            )
    })
}

/// Local statements allowed before the single receiver-field write in the
/// bounded mutable anonymous-object tier.
fn stateful_anonymous_local_prefix_is_supported(prefix: &[Stmt]) -> bool {
    prefix.iter().all(|stmt| match stmt {
        Stmt::VarDecl {
            ty: JavaType::Primitive(_) | JavaType::String,
            initializer: Some(initializer),
            ..
        } => !stateful_anonymous_return_expr_has_super(initializer),
        Stmt::Assign {
            target: Expr::Var(_, _),
            value,
        } => !stateful_anonymous_return_expr_has_super(value),
        Stmt::If {
            condition,
            then_block,
            else_block,
        } => {
            !stateful_anonymous_return_expr_has_super(condition)
                && stateful_anonymous_local_prefix_is_supported(&then_block.statements)
                && else_block.as_ref().is_none_or(|block| {
                    stateful_anonymous_local_prefix_is_supported(&block.statements)
                })
        }
        _ => false,
    })
}

fn anonymous_mutable_field_return_type_matches(
    return_type: &JavaType,
    field_type: &JavaType,
) -> bool {
    return_type == field_type
        || matches!(return_type, JavaType::String)
            && matches!(field_type, JavaType::Named { name, .. }
                if name.rsplit('.').next() == Some("String"))
        || matches!(field_type, JavaType::String)
            && matches!(return_type, JavaType::Named { name, .. }
                if name.rsplit('.').next() == Some("String"))
}

fn stateful_anonymous_read_only_block_is_supported(body: &Block) -> bool {
    fn supported(body: &Block, locals: &mut BTreeSet<String>, in_loop: bool) -> bool {
        for stmt in &body.statements {
            match stmt {
                Stmt::VarDecl {
                    name,
                    source_name,
                    initializer: Some(expr),
                    ..
                } if !stateful_anonymous_return_expr_has_super(expr) => {
                    locals.insert(name.clone());
                    locals.insert(source_name.clone());
                }
                Stmt::Return(Some(expr)) if !stateful_anonymous_return_expr_has_super(expr) => {}
                Stmt::Throw(Expr::New {
                    args, body: None, ..
                }) if args
                    .iter()
                    .all(|arg| !stateful_anonymous_return_expr_has_super(arg)) => {}
                Stmt::Throw(expr) if !stateful_anonymous_return_expr_has_super(expr) => {}
                Stmt::Expr(expr @ Expr::Call { .. })
                    if !stateful_anonymous_return_expr_has_super(expr) => {}
                Stmt::Assign {
                    target: Expr::Var(name, _),
                    value,
                } if locals.contains(name) && !stateful_anonymous_return_expr_has_super(value) => {}
                Stmt::If {
                    condition,
                    then_block,
                    else_block,
                } if !stateful_anonymous_return_expr_has_super(condition)
                    && supported(then_block, &mut locals.clone(), in_loop)
                    && else_block
                        .as_ref()
                        .is_none_or(|block| supported(block, &mut locals.clone(), in_loop)) => {}
                Stmt::While {
                    condition,
                    body,
                    label: None,
                }
                | Stmt::DoWhile {
                    condition,
                    body,
                    label: None,
                } if !stateful_anonymous_return_expr_has_super(condition)
                    && supported(body, &mut locals.clone(), true) => {}
                Stmt::For {
                    init,
                    condition,
                    update,
                    body,
                    label: None,
                } => {
                    let mut loop_locals = locals.clone();
                    let init_block = Block {
                        statements: init.clone(),
                    };
                    if !supported(&init_block, &mut loop_locals, false)
                        || condition.as_ref().is_some_and(stateful_anonymous_return_expr_has_super)
                        || !update.iter().all(|expr| match expr {
                            Expr::Unary { op: crate::java_ir::UnaryOp::PreInc
                                | crate::java_ir::UnaryOp::PostInc
                                | crate::java_ir::UnaryOp::PreDec
                                | crate::java_ir::UnaryOp::PostDec, expr }
                                if matches!(expr.as_ref(), Expr::Var(name, _) if loop_locals.contains(name)) => true,
                            Expr::Binary { op: crate::java_ir::BinaryOp::Assign, left, right }
                                if matches!(left.as_ref(), Expr::Var(name, _) if loop_locals.contains(name))
                                    && !stateful_anonymous_return_expr_has_super(right) => true,
                            _ => false,
                        })
                        || !supported(body, &mut loop_locals, true)
                    {
                        return false;
                    }
                }
                Stmt::Break(None) | Stmt::Continue(None) if in_loop => {}
                Stmt::Try {
                    resources,
                    body,
                    catches,
                    finally_block,
                } if resources.is_empty()
                    && !catches.is_empty()
                    && finally_block.is_none()
                    && supported(body, &mut locals.clone(), in_loop)
                    && catches
                        .iter()
                        .all(|catch| supported(&catch.body, &mut locals.clone(), in_loop)) => {}
                _ => return false,
            }
        }
        true
    }
    supported(body, &mut BTreeSet::new(), false)
}

fn anonymous_functional_interface_is_supported(
    ty: &JavaType,
    args: &[Expr],
    body: Option<&[Member]>,
    anonymous_context: &Program,
) -> bool {
    if !args.is_empty() {
        return false;
    }
    let JavaType::Named { name, .. } = ty else {
        return false;
    };
    let Some(interface) = find_type_by_erased_name(anonymous_context, name) else {
        return false;
    };
    if interface.kind != TypeKind::Interface || interface.extends.is_some() {
        return false;
    }
    let mut methods = interface.members.iter().filter_map(|member| match member {
        Member::Method(method) if method.body.is_none() => Some(method),
        _ => None,
    });
    let Some(interface_method) = methods.next() else {
        return false;
    };
    if methods.next().is_some()
        || !interface_method.type_params.is_empty()
        || !interface_method.throws.is_empty()
        || interface_method.modifiers.contains(&Modifier::Static)
    {
        return false;
    }
    let Some(body) = body else {
        return false;
    };
    let methods = body
        .iter()
        .filter_map(|member| match member {
            Member::Method(method) => Some(method),
            _ => None,
        })
        .collect::<Vec<_>>();
    let [implementation] = methods.as_slice() else {
        return false;
    };
    let stateful_field_slice = body
        .iter()
        .filter_map(|member| match member {
            Member::Field(field) if !field.modifiers.contains(&Modifier::Static) => Some(field),
            _ => None,
        })
        .collect::<Vec<_>>();
    let stateful = !stateful_field_slice.is_empty()
        && body.len() == stateful_field_slice.len() + 1
        && stateful_field_slice
            .iter()
            .all(|field| field.initializer.is_some())
        && implementation.body.as_ref().is_some_and(|body| {
            matches!(body.statements.as_slice(), [Stmt::Return(Some(expr))]
                if !stateful_anonymous_return_expr_has_super(expr))
                || stateful_anonymous_counter_body(body, &stateful_field_slice)
        });
    if !stateful && body.len() != 1 {
        return false;
    }
    implementation.name == interface_method.name
        && implementation.params.len() == interface_method.params.len()
        && implementation.type_params.is_empty()
        && !implementation.modifiers.contains(&Modifier::Static)
        && !stateful_field_slice.iter().any(|field| {
            implementation
                .params
                .iter()
                .any(|param| param.name == field.name)
        })
        && implementation
            .body
            .as_ref()
            .is_some_and(|body| stateful || !crate::java_ir::block_mentions_this_or_super(body))
}

fn stateful_anonymous_counter_body(body: &Block, fields: &[&crate::java_ir::FieldDecl]) -> bool {
    matches!(body.statements.as_slice(), [
        Stmt::Assign { target: Expr::FieldAccess(receiver, assigned, _), .. },
        Stmt::Return(Some(returned_expr)),
    ] if matches!(receiver.as_ref(), Expr::This)
        && fields.iter().any(|field| field.name == crate::parser::to_snake_case_unescaped(assigned)
            && matches!(field.ty, JavaType::Primitive(crate::java_ir::PrimitiveType::Int))
            && stateful_anonymous_counter_return_reads_field(returned_expr, &field.name)))
}

fn stateful_anonymous_counter_return_reads_field(expr: &Expr, field: &str) -> bool {
    matches!(expr, Expr::Var(name, _) if name == field)
        || matches!(expr, Expr::FieldAccess(receiver, name, _)
            if matches!(receiver.as_ref(), Expr::This) && name == field)
}

/// The stateful anonymous adapter does not yet have a superclass. Treat nested
/// anonymous construction and lambdas conservatively as unsupported here; that
/// keeps diagnostics aligned with the lowering boundary.
fn stateful_anonymous_return_expr_has_super(expr: &Expr) -> bool {
    match expr {
        Expr::Super | Expr::Lambda { .. } => true,
        Expr::New {
            qualifier,
            args,
            body,
            ..
        } => {
            body.is_some()
                || qualifier
                    .as_ref()
                    .is_some_and(|qualifier| stateful_anonymous_return_expr_has_super(qualifier))
                || args.iter().any(stateful_anonymous_return_expr_has_super)
        }
        Expr::This
        | Expr::Literal(_)
        | Expr::Var(_, _)
        | Expr::MethodReference { receiver: None, .. }
        | Expr::ClassLiteral(_, _)
        | Expr::Raw(_)
        | Expr::Unsupported { .. } => false,
        Expr::FieldAccess(receiver, _, _)
        | Expr::MethodReference {
            receiver: Some(receiver),
            ..
        }
        | Expr::Unary { expr: receiver, .. }
        | Expr::Cast { expr: receiver, .. }
        | Expr::InstanceOf { expr: receiver, .. } => {
            stateful_anonymous_return_expr_has_super(receiver)
        }
        Expr::ArrayAccess(array, index) => {
            stateful_anonymous_return_expr_has_super(array)
                || stateful_anonymous_return_expr_has_super(index)
        }
        Expr::ArrayCreation {
            dimensions,
            initializer,
            ..
        } => {
            dimensions
                .iter()
                .any(stateful_anonymous_return_expr_has_super)
                || initializer
                    .as_ref()
                    .is_some_and(|items| items.iter().any(stateful_anonymous_return_expr_has_super))
        }
        Expr::ArrayInitializer(items) => items.iter().any(stateful_anonymous_return_expr_has_super),
        Expr::Binary { left, right, .. } => {
            stateful_anonymous_return_expr_has_super(left)
                || stateful_anonymous_return_expr_has_super(right)
        }
        Expr::Ternary {
            origin: _,
            condition,
            then_expr,
            else_expr,
        } => {
            stateful_anonymous_return_expr_has_super(condition)
                || stateful_anonymous_return_expr_has_super(then_expr)
                || stateful_anonymous_return_expr_has_super(else_expr)
        }
        Expr::Switch { selector, cases } => {
            stateful_anonymous_return_expr_has_super(selector)
                || cases.iter().any(|case| {
                    case.labels.iter().any(|label| {
                        matches!(label, SwitchLabel::Expr(expr)
                        if stateful_anonymous_return_expr_has_super(expr))
                    }) || stateful_anonymous_return_expr_has_super(&case.value)
                })
        }
        Expr::Call { receiver, args, .. } => {
            receiver
                .as_ref()
                .is_some_and(|receiver| stateful_anonymous_return_expr_has_super(receiver))
                || args.iter().any(stateful_anonymous_return_expr_has_super)
        }
    }
}

fn anonymous_priority_queue_comparator_constructor_is_supported(
    ty: &JavaType,
    args: &[Expr],
) -> bool {
    if !crate::stdlib::java_type_is_priority_queue(ty) {
        return false;
    }
    let [
        Expr::New {
            ty: comparator_ty,
            args: comparator_args,
            body: Some(body),
            ..
        },
    ] = args
    else {
        return false;
    };
    comparator_args.is_empty()
        && anonymous_comparator_type(comparator_ty)
        && anonymous_comparator_body_has_single_returning_compare(body)
}

fn anonymous_comparator_type(ty: &JavaType) -> bool {
    match ty {
        JavaType::Named { name, .. } | JavaType::Unknown(name) => {
            crate::stdlib::canonical_external_receiver_type_key(name)
                .rsplit('.')
                .next()
                .is_some_and(|simple| simple == "Comparator")
        }
        _ => false,
    }
}

fn anonymous_comparator_body_has_single_returning_compare(body: &[Member]) -> bool {
    let [Member::Method(method)] = body else {
        return false;
    };
    method.name == "compare"
        && method.params.len() == 2
        && matches!(
            method.body.as_ref().map(|body| body.statements.as_slice()),
            Some([Stmt::Return(Some(_))])
        )
}

fn find_type_by_erased_name<'a>(program: &'a Program, type_name: &str) -> Option<&'a TypeDecl> {
    let types = all_types(program);
    let exact = types
        .iter()
        .copied()
        .filter(|ty| ty.name == type_name)
        .collect::<Vec<_>>();
    if !exact.is_empty() {
        return unique_type_decl_match(exact.as_slice());
    }
    if type_name.contains('.') || type_name.contains('$') {
        return None;
    }
    let mut matches = types.into_iter().filter(|ty| {
        ty.name
            .rsplit(['.', '$'])
            .next()
            .is_some_and(|simple| simple == type_name)
    });
    let first = matches.next()?;
    matches.next().is_none().then_some(first)
}

fn unique_type_decl_match<'a>(matches: &[&'a TypeDecl]) -> Option<&'a TypeDecl> {
    match matches {
        [ty] => Some(*ty),
        _ => None,
    }
}

fn anonymous_class_target_is_erased_boundary(
    ty: &JavaType,
    plan: Option<&RepresentationPlan>,
) -> bool {
    let Some(plan) = plan else {
        return false;
    };
    let policy = plan.representation_lookup_policy(ty);
    matches!(
        (policy.fallback(), policy.representation()),
        (
            RepresentationLookupFallback::PlannedType,
            &ObjectRepresentation::ErasedObject
        )
    )
}

fn collect_anonymous_erased_boundary_representations(
    program: &Program,
    facts: &EffectiveFacts<'_>,
    plan: &mut RepresentationPlan,
) {
    let mut type_names = BTreeSet::new();
    for ty in all_types(program) {
        collect_anonymous_erased_boundary_type_names_for_type(ty, facts, &mut type_names);
    }
    for type_name in type_names {
        let java_ty = JavaType::Named {
            name: type_name.clone(),
            args: Vec::new(),
        };
        if matches!(
            facts.object_representation_override_strategy_for(&java_ty),
            Some(crate::facts::HierarchyStrategy::ErasedObject)
        ) {
            plan.types
                .entry(type_name.clone())
                .or_insert(TypeRepresentation {
                    java_name: type_name.clone(),
                    representation: ObjectRepresentation::ErasedObject,
                    provenance: RepresentationProvenance::BuiltinExternalModel,
                    direct_subtypes: Vec::new(),
                });
        }
        if find_type_by_erased_name(program, &type_name)
            .is_some_and(|ty| ty.kind == TypeKind::Class)
        {
            plan.anonymous_class_bases.insert(type_name);
        }
    }
}

fn collect_anonymous_erased_boundary_type_names_for_type(
    ty: &TypeDecl,
    facts: &EffectiveFacts<'_>,
    type_names: &mut BTreeSet<String>,
) {
    for member in &ty.members {
        match member {
            Member::Field(field) => {
                if let Some(initializer) = &field.initializer {
                    collect_anonymous_erased_boundary_type_names_for_expr(
                        initializer,
                        facts,
                        type_names,
                    );
                }
            }
            Member::Method(method) | Member::InstanceInitializer(crate::java_ir::InstanceInitializerDecl { frame: method, .. }) => {
                if let Some(body) = &method.body {
                    collect_anonymous_erased_boundary_type_names_for_block(body, facts, type_names);
                }
            }
            Member::Constructor(ctor) => {
                if let Some(body) = &ctor.body {
                    collect_anonymous_erased_boundary_type_names_for_block(body, facts, type_names);
                }
            }
            Member::Type(nested) => {
                collect_anonymous_erased_boundary_type_names_for_type(nested, facts, type_names);
            }
            Member::Unsupported { .. } => {}
        }
    }
}

fn collect_anonymous_erased_boundary_type_names_for_block(
    block: &Block,
    facts: &EffectiveFacts<'_>,
    type_names: &mut BTreeSet<String>,
) {
    for stmt in &block.statements {
        collect_anonymous_erased_boundary_type_names_for_stmt(stmt, facts, type_names);
    }
}

fn collect_anonymous_erased_boundary_type_names_for_stmt(
    stmt: &Stmt,
    facts: &EffectiveFacts<'_>,
    type_names: &mut BTreeSet<String>,
) {
    match stmt {
        Stmt::VarDecl { initializer, .. } => {
            if let Some(initializer) = initializer {
                collect_anonymous_erased_boundary_type_names_for_expr(
                    initializer,
                    facts,
                    type_names,
                );
            }
        }
        Stmt::Assign { target, value } => {
            collect_anonymous_erased_boundary_type_names_for_expr(target, facts, type_names);
            collect_anonymous_erased_boundary_type_names_for_expr(value, facts, type_names);
        }
        Stmt::Expr(expr) | Stmt::Throw(expr) => {
            collect_anonymous_erased_boundary_type_names_for_expr(expr, facts, type_names);
        }
        Stmt::Return(expr) => {
            if let Some(expr) = expr {
                collect_anonymous_erased_boundary_type_names_for_expr(expr, facts, type_names);
            }
        }
        Stmt::If {
            condition,
            then_block,
            else_block,
        } => {
            collect_anonymous_erased_boundary_type_names_for_expr(condition, facts, type_names);
            collect_anonymous_erased_boundary_type_names_for_block(then_block, facts, type_names);
            if let Some(else_block) = else_block {
                collect_anonymous_erased_boundary_type_names_for_block(
                    else_block, facts, type_names,
                );
            }
        }
        Stmt::While {
            condition, body, ..
        }
        | Stmt::DoWhile {
            condition, body, ..
        } => {
            collect_anonymous_erased_boundary_type_names_for_expr(condition, facts, type_names);
            collect_anonymous_erased_boundary_type_names_for_block(body, facts, type_names);
        }
        Stmt::For {
            init,
            condition,
            update,
            body,
            ..
        } => {
            for stmt in init {
                collect_anonymous_erased_boundary_type_names_for_stmt(stmt, facts, type_names);
            }
            if let Some(condition) = condition {
                collect_anonymous_erased_boundary_type_names_for_expr(condition, facts, type_names);
            }
            for expr in update {
                collect_anonymous_erased_boundary_type_names_for_expr(expr, facts, type_names);
            }
            collect_anonymous_erased_boundary_type_names_for_block(body, facts, type_names);
        }
        Stmt::EnhancedFor { iterable, body, .. } => {
            collect_anonymous_erased_boundary_type_names_for_expr(iterable, facts, type_names);
            collect_anonymous_erased_boundary_type_names_for_block(body, facts, type_names);
        }
        Stmt::Switch { selector, cases } => {
            collect_anonymous_erased_boundary_type_names_for_expr(selector, facts, type_names);
            for case in cases {
                for label in &case.labels {
                    if let crate::java_ir::SwitchLabel::Expr(expr) = label {
                        collect_anonymous_erased_boundary_type_names_for_expr(
                            expr, facts, type_names,
                        );
                    }
                }
                for stmt in &case.statements {
                    collect_anonymous_erased_boundary_type_names_for_stmt(stmt, facts, type_names);
                }
            }
        }
        Stmt::Try {
            resources,
            body,
            catches,
            finally_block,
        } => {
            for resource in resources {
                collect_anonymous_erased_boundary_type_names_for_stmt(resource, facts, type_names);
            }
            collect_anonymous_erased_boundary_type_names_for_block(body, facts, type_names);
            for catch in catches {
                collect_anonymous_erased_boundary_type_names_for_block(
                    &catch.body,
                    facts,
                    type_names,
                );
            }
            if let Some(finally_block) = finally_block {
                collect_anonymous_erased_boundary_type_names_for_block(
                    finally_block,
                    facts,
                    type_names,
                );
            }
        }
        Stmt::LocalType(ty) => {
            collect_anonymous_erased_boundary_type_names_for_type(ty, facts, type_names);
        }
        Stmt::ConstructorInvocation { args, .. } => {
            for arg in args {
                collect_anonymous_erased_boundary_type_names_for_expr(arg, facts, type_names);
            }
        }
        Stmt::Block(block) | Stmt::LabeledBlock { body: block, .. } => {
            collect_anonymous_erased_boundary_type_names_for_block(block, facts, type_names);
        }
        Stmt::Break(_) | Stmt::Continue(_) | Stmt::Unsupported(_) => {}
    }
}

fn collect_anonymous_erased_boundary_type_names_for_expr(
    expr: &Expr,
    facts: &EffectiveFacts<'_>,
    type_names: &mut BTreeSet<String>,
) {
    match expr {
        Expr::New { ty, args, body, .. } => {
            for arg in args {
                collect_anonymous_erased_boundary_type_names_for_expr(arg, facts, type_names);
            }
            if body.is_some() {
                if let JavaType::Named { name, .. } = ty {
                    type_names.insert(name.clone());
                }
            }
        }
        Expr::FieldAccess(receiver, _, _)
        | Expr::MethodReference {
            receiver: Some(receiver),
            ..
        } => {
            collect_anonymous_erased_boundary_type_names_for_expr(receiver, facts, type_names);
        }
        Expr::ArrayAccess(array, index) => {
            collect_anonymous_erased_boundary_type_names_for_expr(array, facts, type_names);
            collect_anonymous_erased_boundary_type_names_for_expr(index, facts, type_names);
        }
        Expr::ArrayCreation {
            dimensions,
            initializer,
            ..
        } => {
            for expr in dimensions {
                collect_anonymous_erased_boundary_type_names_for_expr(expr, facts, type_names);
            }
            if let Some(initializer) = initializer {
                for expr in initializer {
                    collect_anonymous_erased_boundary_type_names_for_expr(expr, facts, type_names);
                }
            }
        }
        Expr::ArrayInitializer(dimensions) => {
            for expr in dimensions {
                collect_anonymous_erased_boundary_type_names_for_expr(expr, facts, type_names);
            }
        }
        Expr::Binary { left, right, .. } => {
            collect_anonymous_erased_boundary_type_names_for_expr(left, facts, type_names);
            collect_anonymous_erased_boundary_type_names_for_expr(right, facts, type_names);
        }
        Expr::Unary { expr, .. } | Expr::Cast { expr, .. } => {
            collect_anonymous_erased_boundary_type_names_for_expr(expr, facts, type_names);
        }
        Expr::Ternary {
            origin: _,
            condition,
            then_expr,
            else_expr,
        } => {
            collect_anonymous_erased_boundary_type_names_for_expr(condition, facts, type_names);
            collect_anonymous_erased_boundary_type_names_for_expr(then_expr, facts, type_names);
            collect_anonymous_erased_boundary_type_names_for_expr(else_expr, facts, type_names);
        }
        Expr::Switch { selector, cases } => {
            collect_anonymous_erased_boundary_type_names_for_expr(selector, facts, type_names);
            for case in cases {
                for label in &case.labels {
                    if let SwitchLabel::Expr(expr) = label {
                        collect_anonymous_erased_boundary_type_names_for_expr(
                            expr, facts, type_names,
                        );
                    }
                }
                collect_anonymous_erased_boundary_type_names_for_expr(
                    &case.value,
                    facts,
                    type_names,
                );
            }
        }
        Expr::Call { receiver, args, .. } => {
            if let Some(receiver) = receiver {
                collect_anonymous_erased_boundary_type_names_for_expr(receiver, facts, type_names);
            }
            for arg in args {
                collect_anonymous_erased_boundary_type_names_for_expr(arg, facts, type_names);
            }
        }
        Expr::InstanceOf { expr, .. } => {
            collect_anonymous_erased_boundary_type_names_for_expr(expr, facts, type_names);
        }
        Expr::Lambda { body, .. } => match body {
            LambdaBody::Expr(expr) => {
                collect_anonymous_erased_boundary_type_names_for_expr(expr, facts, type_names);
            }
            LambdaBody::Block(block) => {
                collect_anonymous_erased_boundary_type_names_for_block(block, facts, type_names);
            }
        },
        Expr::Literal(_)
        | Expr::Var(_, _)
        | Expr::This
        | Expr::Super
        | Expr::MethodReference { .. }
        | Expr::ClassLiteral(_, _)
        | Expr::Raw(_)
        | Expr::Unsupported { .. } => {}
    }
}

fn representation_provenance_for_fact(provenance: FactProvenance) -> RepresentationProvenance {
    match provenance {
        FactProvenance::ParsedSource => RepresentationProvenance::ParsedSource,
        FactProvenance::BuiltinExternalModel | FactProvenance::ExternalLibraryPack => {
            RepresentationProvenance::BuiltinExternalModel
        }
        FactProvenance::CorpusAnalysis => RepresentationProvenance::CorpusAnalysis,
        FactProvenance::UserOverride => RepresentationProvenance::UserOverride,
        FactProvenance::ConservativeFallback => RepresentationProvenance::ConservativeFallback,
    }
}

fn fact_provenance_for_representation(provenance: RepresentationProvenance) -> FactProvenance {
    match provenance {
        RepresentationProvenance::ParsedSource => FactProvenance::ParsedSource,
        RepresentationProvenance::BuiltinExternalModel => FactProvenance::BuiltinExternalModel,
        RepresentationProvenance::CorpusAnalysis => FactProvenance::CorpusAnalysis,
        RepresentationProvenance::UserOverride => FactProvenance::UserOverride,
        RepresentationProvenance::ConservativeFallback => FactProvenance::ConservativeFallback,
    }
}

pub fn object_hierarchy_context(plan: &RepresentationPlan) -> ObjectHierarchyContext {
    let mut context = ObjectHierarchyContext::default();
    for (type_name, entry) in &plan.types {
        context.insert_known_type(type_name.clone());
        context.insert_direct_subtypes(type_name.clone(), entry.direct_subtypes.clone());
    }
    context
}

fn record_hierarchy_edge(plan: &mut RepresentationPlan, edge: ObjectHierarchyEdge) {
    add_direct_subtype(plan, edge.super_name(), edge.sub_name());
    let edges = plan
        .hierarchy_edges_by_subtype
        .entry(edge.sub_name().to_string())
        .or_default();
    if !edges.contains(&edge) {
        edges.push(edge);
    }
}

fn add_direct_subtype(plan: &mut RepresentationPlan, super_name: &str, subtype_name: &str) {
    let entry = plan
        .types
        .entry(super_name.to_string())
        .or_insert_with(|| TypeRepresentation {
            java_name: super_name.to_string(),
            representation: ObjectRepresentation::ErasedObject,
            provenance: RepresentationProvenance::ConservativeFallback,
            direct_subtypes: Vec::new(),
        });
    if !entry
        .direct_subtypes
        .iter()
        .any(|existing| existing == subtype_name)
    {
        entry.direct_subtypes.push(subtype_name.to_string());
        refresh_closed_enum_representation_variants(entry);
    }
}

fn refresh_closed_enum_representation_variants(entry: &mut TypeRepresentation) {
    if let ObjectRepresentation::ClosedEnum { variants, .. } = &mut entry.representation {
        *variants =
            crate::object_model::closed_enum_variant_names_for_subtypes(&entry.direct_subtypes);
    }
}

fn all_types(program: &Program) -> Vec<&TypeDecl> {
    let mut types = Vec::new();
    for ty in &program.types {
        collect_types(ty, &mut types);
    }
    types
}

fn collect_types<'a>(ty: &'a TypeDecl, out: &mut Vec<&'a TypeDecl>) {
    out.push(ty);
    for member in &ty.members {
        if let crate::java_ir::Member::Type(nested) = member {
            collect_types(nested, out);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diagnostics::Span;
    use crate::java_ir::{MethodDecl, PrimitiveType, TypeKind};

    #[test]
    fn raw_generic_arguments_preserve_non_generic_peer_identity() {
        let mut parsed = crate::parser::parse_java_source("class Generic<T> {} class Plain {}");
        parsed.program.types[0].name = "a.Item".to_string();
        parsed.program.types[1].name = "b.Item".to_string();
        let plan = plan_representations(&parsed.program, &FactSet::default());
        assert_eq!(plan.raw_generic_arguments_for("a.Item").unwrap().len(), 1);
        assert_eq!(
            plan.raw_generic_arguments_for("b.Item"),
            Some([].as_slice())
        );
        assert!(plan.raw_generic_arguments_for("Item").is_none());
        assert!(plan.raw_generic_arguments_for("missing.Item").is_none());
    }

    #[test]
    fn inherited_nested_enum_path_ignores_child_facade_shadow() {
        let parsed = crate::parser::parse_java_source(
            r#"
class Base {
    static enum Mode { FAST, SAFE }
}
class Child extends Base {}
"#,
        );
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        let mut plan = plan_representations(&resolved.program, &FactSet::default());
        plan.types.insert(
            "Child.Mode".to_string(),
            TypeRepresentation {
                java_name: "Child.Mode".to_string(),
                representation: ObjectRepresentation::ErasedObject,
                provenance: RepresentationProvenance::ConservativeFallback,
                direct_subtypes: Vec::new(),
            },
        );

        let path = plan
            .java_enum_variant_path_for_label("Child.Mode", "FAST")
            .expect("inherited enum variant");
        assert_eq!(path.enum_name(), "Base_Mode");
        assert_eq!(path.variant_name(), "FAST");
    }

    #[test]
    fn map_field_entry_escape_requires_live_native_map_storage() {
        let parsed = crate::parser::parse_java_source(
            r#"
import java.util.LinkedHashMap;
import java.util.Map;
class FieldEntries {
    LinkedHashMap<String, Integer> values = new LinkedHashMap<>();
    Integer mutate() {
        values.put(null, null);
        Map.Entry<String, Integer> entry = values.entrySet().iterator().next();
        return entry.setValue(7);
    }
}
"#,
        );
        let plan = plan_representations(&parsed.program, &FactSet::default());

        assert!(plan.field_needs_live_native_map("FieldEntries", "values"));
        assert!(plan.live_native_map_field_has_nullable_key("FieldEntries", "values"));
        assert!(plan.live_native_map_field_has_nullable_value("FieldEntries", "values"));
        assert!(plan.source_map_entry_uses_value_carrier());
    }

    #[test]
    fn static_map_field_entry_escape_requires_synchronized_live_storage() {
        let parsed = crate::parser::parse_java_source(
            r#"
import java.util.LinkedHashMap;
import java.util.Map;
class StaticFieldEntries {
    static LinkedHashMap<String, Integer> values = new LinkedHashMap<>();
    static Integer mutate() {
        values.put(null, null);
        Map.Entry<String, Integer> entry = values.entrySet().iterator().next();
        return entry.setValue(7);
    }
}
"#,
        );
        let plan = plan_representations(&parsed.program, &FactSet::default());

        assert!(plan.static_field_needs_live_native_map("StaticFieldEntries", "values"));
        assert!(plan.live_static_native_map_field_has_nullable_key("StaticFieldEntries", "values"));
        assert!(
            plan.live_static_native_map_field_has_nullable_value("StaticFieldEntries", "values")
        );
        assert!(plan.source_map_entry_uses_value_carrier());
    }

    #[test]
    fn interface_map_parameter_entry_escape_requires_live_value_carrier() {
        let parsed = crate::parser::parse_java_source(
            r#"
import java.util.Map;
class InterfaceMapEntries {
    static Integer mutate(Map<String, Integer> values) {
        Map.Entry<String, Integer> entry = values.entrySet().iterator().next();
        return entry.setValue(7);
    }
}
"#,
        );
        let plan = plan_representations(&parsed.program, &FactSet::default());

        assert!(plan.source_map_entry_uses_value_carrier());
    }

    #[test]
    fn mutated_interface_map_local_entry_requires_live_value_carrier() {
        let parsed = crate::parser::parse_java_source(
            r#"
import java.util.HashMap;
import java.util.Map;
class InterfaceMapLocalEntries {
    static Integer mutate() {
        Map<String, Integer> values = new HashMap<>();
        values.put("a", 1);
        Map.Entry<String, Integer> entry = values.entrySet().iterator().next();
        return entry.setValue(7);
    }
}
"#,
        );
        let plan = plan_representations(&parsed.program, &FactSet::default());

        assert!(plan.source_map_entry_uses_value_carrier());
    }

    #[test]
    fn inline_native_map_entry_argument_requires_live_value_carrier() {
        let parsed = crate::parser::parse_java_source(
            r#"
import java.util.HashMap;
import java.util.Map;
class InlineMapEntryArgument {
    static Integer mutate(Map.Entry<String, Integer> entry) {
        return entry.setValue(7);
    }
    static Integer call() {
        HashMap<String, Integer> values = new HashMap<>();
        values.put("a", 1);
        return mutate(values.entrySet().iterator().next());
    }
}
"#,
        );
        let plan = plan_representations(&parsed.program, &FactSet::default());

        assert!(plan.source_map_entry_uses_value_carrier());
    }

    #[test]
    fn read_only_native_map_entry_local_keeps_snapshot_representation() {
        let parsed = crate::parser::parse_java_source(
            r#"
import java.util.HashMap;
import java.util.Map;
class ReadOnlyMapLocalEntries {
    static Integer read() {
        Map<String, Integer> values = new HashMap<>();
        values.put("a", 1);
        Map.Entry<String, Integer> entry = values.entrySet().iterator().next();
        return entry.getValue();
    }
}
"#,
        );
        let plan = plan_representations(&parsed.program, &FactSet::default());

        assert!(!plan.source_map_entry_uses_value_carrier());
    }

    #[test]
    fn ordinary_map_field_does_not_require_live_entry_storage() {
        let parsed = crate::parser::parse_java_source(
            r#"
import java.util.LinkedHashMap;
class PlainFieldMap {
    LinkedHashMap<String, Integer> values = new LinkedHashMap<>();
    Integer read() { return values.get("a"); }
}
"#,
        );
        let plan = plan_representations(&parsed.program, &FactSet::default());

        assert!(!plan.field_needs_live_native_map("PlainFieldMap", "values"));
    }

    #[test]
    fn receiver_statement_reference_alias_loses_field_provenance_on_reassignment() {
        let node_type = JavaType::Named {
            name: "Node".to_string(),
            args: Vec::new(),
        };
        let field = crate::java_ir::FieldDecl {
            original_type_use: None,
            name: "node".to_string(),
            ty: node_type.clone(),
            modifiers: Vec::new(),
            initializer: None,
            span: Span::default(),
        };
        let alias = Stmt::VarDecl {
                original_span: Default::default(),
            ty: node_type,
            name: "alias".to_string(),
            source_name: "alias".to_string(),
            initializer: Some(Expr::FieldAccess(Box::new(Expr::This), "node".to_string(), Default::default())),
            binding: None,
            is_final: false,
        };
        let write = Stmt::Assign {
            target: Expr::FieldAccess(
                Box::new(Expr::Var("alias".to_string(), Default::default())),
                "value".to_string(), Default::default(),
            ),
            value: Expr::Literal(crate::java_ir::Literal::Int(1)),
        };
        let returned = Stmt::Return(Some(Expr::Literal(crate::java_ir::Literal::Int(1))));
        let return_type = JavaType::Primitive(PrimitiveType::Int);
        let fields = [&field];

        assert!(stateful_anonymous_receiver_statement_body_is_supported(
            &Block {
                statements: vec![alias.clone(), write.clone(), returned.clone()],
            },
            &return_type,
            &fields,
            &[],
        ));
        assert!(!stateful_anonymous_receiver_statement_body_is_supported(
            &Block {
                statements: vec![
                    alias,
                    Stmt::Assign {
                        target: Expr::Var("alias".to_string(), Default::default()),
                        value: Expr::Var("other".to_string(), Default::default()),
                    },
                    write,
                    returned,
                ],
            },
            &return_type,
            &fields,
            &[],
        ));
    }

    #[test]
    fn class_statement_reference_alias_loses_field_provenance_on_reassignment() {
        let alias = Stmt::VarDecl {
                original_span: Default::default(),
            ty: JavaType::Named {
                name: "Node".to_string(),
                args: Vec::new(),
            },
            name: "alias".to_string(),
            source_name: "alias".to_string(),
            initializer: Some(Expr::FieldAccess(Box::new(Expr::This), "node".to_string(), Default::default())),
            binding: None,
            is_final: false,
        };
        let write = Stmt::Assign {
            target: Expr::FieldAccess(
                Box::new(Expr::Var("alias".to_string(), Default::default())),
                "value".to_string(), Default::default(),
            ),
            value: Expr::Literal(crate::java_ir::Literal::Int(1)),
        };
        let supports = |statements: Vec<Stmt>| {
            anonymous_source_class_local_statement_body_is_supported(
                &statements,
                &["node".to_string()],
                false,
                &HashSet::new(),
                &HashSet::new(),
                &HashMap::new(),
                &mut HashSet::new(),
            )
        };
        assert!(supports(vec![alias.clone(), write.clone()]));
        assert!(!supports(vec![
            alias,
            Stmt::Assign {
                target: Expr::Var("alias".to_string(), Default::default()),
                value: Expr::Var("other".to_string(), Default::default()),
            },
            write,
        ]));
    }

    #[test]
    fn source_type_named_like_platform_facade_stays_concrete() {
        let parsed = crate::parser::parse_java_source("class Path {}");
        let plan = plan_representations(&parsed.program, &FactSet::default());

        assert!(matches!(
            plan.type_representation("Path")
                .map(|entry| entry.representation()),
            Some(ObjectRepresentation::ConcreteStruct)
        ));
    }

    #[test]
    fn anonymous_source_class_base_requires_virtual_carrier() {
        let parsed = crate::parser::parse_java_source(
            "class Base {} class Use { Base make() { return new Base() {}; } }",
        );
        let plan = plan_representations(&parsed.program, &FactSet::default());

        assert!(plan.anonymous_class_base_requires_virtual_carrier("Base"));
        assert!(matches!(
            plan.type_representation("Base")
                .map(|entry| entry.representation()),
            Some(ObjectRepresentation::SourceHierarchyCarrier { .. })
        ));
    }

    #[test]
    fn anonymous_comparison_admits_literal_index_of_primitive_array_parameter() {
        let comparison = |index| Expr::Binary {
            op: crate::java_ir::BinaryOp::Gt,
            left: Box::new(Expr::ArrayAccess(
                Box::new(Expr::Var("values".into(), Default::default())),
                Box::new(index),
            )),
            right: Box::new(Expr::Literal(crate::java_ir::Literal::Int(0))),
        };
        let params = HashMap::from([(
            "values".into(),
            JavaType::Array(Box::new(JavaType::Primitive(
                crate::java_ir::PrimitiveType::Double,
            ))),
        )]);
        let literal = comparison(Expr::Literal(crate::java_ir::Literal::Int(0)));
        assert!(anonymous_source_class_local_condition_is_supported(
            &literal, &[], &params
        ));
        assert!(!anonymous_source_class_local_condition_is_supported(
            &literal,
            &[],
            &HashMap::new(),
        ));
        assert!(!anonymous_source_class_local_condition_is_supported(
            &comparison(Expr::Var("index".into(), Default::default())),
            &[],
            &params,
        ));
    }

    #[test]
    fn anonymous_arithmetic_admits_only_checked_primitive_formal_reads() {
        use crate::java_ir::{BinaryOp, Literal, PrimitiveType, UnaryOp};
        let statement = |index| Stmt::Return(Some(Expr::Unary {
            op: UnaryOp::Neg,
            expr: Box::new(Expr::Binary {
                op: BinaryOp::Add,
                left: Box::new(Expr::ArrayAccess(
                    Box::new(Expr::Var("values".into(), Default::default())),
                    Box::new(index),
                )),
                right: Box::new(Expr::Literal(Literal::Int(1))),
            }),
        }));
        let admits = |statement, params: &HashMap<String, JavaType>| {
            anonymous_source_class_local_statement_body_is_supported(
                &[statement], &[], false, &HashSet::new(), &HashSet::new(), params,
                &mut HashSet::new(),
            )
        };
        let primitive = HashMap::from([(
            "values".into(), JavaType::Array(Box::new(JavaType::Primitive(PrimitiveType::Double))),
        )]);
        let reference = HashMap::from([(
            "values".into(), JavaType::Array(Box::new(JavaType::String)),
        )]);
        let index = || Expr::Literal(Literal::Int(0));
        assert!(admits(statement(index()), &primitive));
        assert!(!admits(statement(index()), &reference));
        assert!(!admits(statement(Expr::Var("index".into(), Default::default())), &primitive));
    }

    #[test]
    fn concrete_signature_shape_renders_source_carrier_representation() {
        let mut plan = RepresentationPlan::default();
        plan.types.insert(
            "Base".to_string(),
            TypeRepresentation::new(
                "Base",
                ObjectRepresentation::SourceHierarchyCarrier {
                    carrier_name: "BaseValue".to_string(),
                    variants: vec!["Base".to_string()],
                },
                RepresentationProvenance::ParsedSource,
                Vec::new(),
            ),
        );
        let shape = crate::slot_shape::RustSlotShape::conservative(JavaType::Named {
            name: "Base".to_string(),
            args: Vec::new(),
        });

        assert_eq!(
            crate::emit::emit_type(
                &crate::slot_render::rust_type_for_slot_with_facts_and_representations(
                    &shape,
                    &FactSet::default(),
                    &plan,
                )
            ),
            "BaseValue"
        );
    }

    #[test]
    fn hierarchy_carrier_construction_uses_its_variant_payload_storage_placement() {
        let mut plan = RepresentationPlan::default();
        plan.types.insert(
            "Base".to_string(),
            TypeRepresentation::new(
                "Base",
                ObjectRepresentation::SourceHierarchyCarrier {
                    carrier_name: "BaseValue".to_string(),
                    variants: vec!["Base".to_string()],
                },
                RepresentationProvenance::ParsedSource,
                Vec::new(),
            ),
        );
        plan.storage.insert(
            "Base".to_string(),
            crate::storage_strategy::TypeStorageFacts::default()
                .with_escape(crate::storage_strategy::Escape::Stored)
                .with_mutated(true),
        );

        let constructed = crate::call_lowering::wrap_source_hierarchy_carrier_value(
            crate::rust_ir::RustExpr::Call {
                function: Box::new(crate::rust_ir::RustExpr::path(["Base", "new"])),
                args: Vec::new(),
            },
            "Base",
            &plan,
        );

        assert_eq!(
            crate::emit::emit_expr(&constructed),
            "BaseValue::Base(std::rc::Rc::new(std::cell::RefCell::new(Base::new())))"
        );
    }

    #[test]
    fn hierarchy_carrier_construction_preserves_result_propagation() {
        let mut plan = RepresentationPlan::default();
        plan.types.insert(
            "Child".to_string(),
            TypeRepresentation::new(
                "Child",
                ObjectRepresentation::SourceHierarchyCarrier {
                    carrier_name: "BaseValue".to_string(),
                    variants: vec!["Child".to_string()],
                },
                RepresentationProvenance::ParsedSource,
                Vec::new(),
            ),
        );
        let constructor = crate::coercion::propagate_result_projection(
            crate::coercion::function_call_projection(
                crate::rust_ir::RustExpr::path(["Child", "new"]),
                Vec::new(),
            ),
        );

        let wrapped =
            crate::call_lowering::wrap_source_hierarchy_carrier_value(constructor, "Child", &plan);

        assert_eq!(
            crate::emit::emit_expr(&wrapped),
            "BaseValue::Child(Child::new()?)"
        );
        assert!(crate::coercion::expr_is_result_propagated(&wrapped));
    }

    fn interface_type(name: &str, method: &str) -> TypeDecl {
        TypeDecl {
            source_names: None,
            original_declaration: None,
            compiler_anonymous_origin: None,
            kind: TypeKind::Interface,
            name: name.to_string(),
            type_params: Vec::new(),
            type_param_bounds: Vec::new(),
            modifiers: Vec::new(),
            extends: None,
            implements: Vec::new(),
            permits: Vec::new(),
            members: vec![Member::Method(MethodDecl {
            original_type_context: None,
                name: method.to_string(),
                rust_name: None,
                type_params: Vec::new(),
                type_param_bounds: Vec::new(),
                return_type: JavaType::Void,
                throws: Vec::new(),
                params: Vec::new(),
                modifiers: Vec::new(),
                body: None,
                span: Span::default(),
            })],
            static_init_blocks: Vec::new(),
            span: Span::default(),
        }
    }

    fn class_type(name: &str, members: Vec<Member>) -> TypeDecl {
        TypeDecl {
            source_names: None,
            original_declaration: None,
            compiler_anonymous_origin: None,
            kind: TypeKind::Class,
            name: name.to_string(),
            type_params: Vec::new(),
            type_param_bounds: Vec::new(),
            modifiers: Vec::new(),
            extends: None,
            implements: Vec::new(),
            permits: Vec::new(),
            members,
            static_init_blocks: Vec::new(),
            span: Span::default(),
        }
    }

    fn plan_with_dyn_trait(type_name: &str) -> RepresentationPlan {
        let mut plan = RepresentationPlan::default();
        plan.types.insert(
            type_name.to_string(),
            TypeRepresentation::new(
                type_name,
                ObjectRepresentation::DynTrait {
                    trait_name: type_name.to_string(),
                },
                RepresentationProvenance::ParsedSource,
                Vec::new(),
            ),
        );
        plan
    }

    #[test]
    fn erased_name_type_lookup_refuses_ambiguous_simple_package_peer() {
        let program = Program { initializer_type_context: None,
            package: None,
            imports: Vec::new(),
            types: vec![
                interface_type("a.Task", "run"),
                interface_type("b.Task", "close"),
                interface_type("c.Unique", "run"),
            ],
        };

        assert_eq!(
            find_type_by_erased_name(&program, "a.Task").map(|ty| ty.name.as_str()),
            Some("a.Task")
        );
        assert_eq!(
            find_type_by_erased_name(&program, "Unique").map(|ty| ty.name.as_str()),
            Some("c.Unique")
        );
        assert_eq!(find_type_by_erased_name(&program, "Task"), None);
        assert_eq!(find_type_by_erased_name(&program, "missing.Task"), None);
    }

    #[test]
    fn erased_name_type_lookup_refuses_duplicate_exact_owner() {
        let program = Program { initializer_type_context: None,
            package: None,
            imports: Vec::new(),
            types: vec![
                interface_type("a.Task", "run"),
                interface_type("a.Task", "close"),
                interface_type("c.Unique", "run"),
            ],
        };

        assert_eq!(
            find_type_by_erased_name(&program, "a.Task").map(|ty| ty.name.as_str()),
            None,
            "duplicate exact erased-name owners must fail closed"
        );
        assert_eq!(
            find_type_by_erased_name(&program, "Unique").map(|ty| ty.name.as_str()),
            Some("c.Unique")
        );
    }

    #[test]
    fn anonymous_zero_arg_interface_support_refuses_ambiguous_simple_owner() {
        let anonymous = Expr::New { origin: Default::default(),
            infer_type_arguments: false,
            ty: JavaType::Named {
                name: "Task".to_string(),
                args: Vec::new(),
            },
            qualifier: None,
            args: Vec::new(),
            body: Some(vec![Member::Method(MethodDecl {
            original_type_context: None,
                name: "run".to_string(),
                rust_name: None,
                type_params: Vec::new(),
                type_param_bounds: Vec::new(),
                return_type: JavaType::Void,
                throws: Vec::new(),
                params: Vec::new(),
                modifiers: Vec::new(),
                body: Some(Block {
                    statements: Vec::new(),
                }),
                span: Span::default(),
            })]),
            resolved: None,
        };
        let program = Program { initializer_type_context: None,
            package: None,
            imports: Vec::new(),
            types: vec![
                interface_type("a.Task", "run"),
                interface_type("b.Task", "close"),
                class_type(
                    "UseTask",
                    vec![Member::Method(MethodDecl {
            original_type_context: None,
                        name: "make".to_string(),
                        rust_name: None,
                        type_params: Vec::new(),
                        type_param_bounds: Vec::new(),
                        return_type: JavaType::Void,
                        throws: Vec::new(),
                        params: Vec::new(),
                        modifiers: Vec::new(),
                        body: Some(Block {
                            statements: vec![Stmt::Expr(anonymous)],
                        }),
                        span: Span::default(),
                    })],
                ),
            ],
        };
        let plan = plan_with_dyn_trait("Task");
        let diagnostics = anonymous_class_diagnostics_with_plan(&program, &program, Some(&plan));

        assert!(
            diagnostics
                .iter()
                .any(|diagnostic| diagnostic.code() == "unsupported_anonymous_class"),
            "ambiguous simple Task must not borrow the first package peer"
        );
    }

    #[test]
    fn anonymous_zero_arg_interface_body_using_this_still_reports_unsupported() {
        let anonymous = Expr::New { origin: Default::default(),
            infer_type_arguments: false,
            ty: JavaType::Named {
                name: "Task".to_string(),
                args: Vec::new(),
            },
            qualifier: None,
            args: Vec::new(),
            body: Some(vec![Member::Method(MethodDecl {
            original_type_context: None,
                name: "run".to_string(),
                rust_name: None,
                type_params: Vec::new(),
                type_param_bounds: Vec::new(),
                return_type: JavaType::Void,
                throws: Vec::new(),
                params: Vec::new(),
                modifiers: Vec::new(),
                body: Some(Block {
                    statements: vec![Stmt::Expr(Expr::Call { origin: Default::default(),
                        type_args: Vec::new(),
                        receiver: Some(Box::new(Expr::This)),
                        name: "touch".to_string(),
                        args: Vec::new(),
                        resolved: None,
                    })],
                }),
                span: Span::default(),
            })]),
            resolved: None,
        };
        let program = Program { initializer_type_context: None,
            package: None,
            imports: Vec::new(),
            types: vec![
                interface_type("Task", "run"),
                class_type(
                    "UseTask",
                    vec![Member::Method(MethodDecl {
            original_type_context: None,
                        name: "make".to_string(),
                        rust_name: None,
                        type_params: Vec::new(),
                        type_param_bounds: Vec::new(),
                        return_type: JavaType::Void,
                        throws: Vec::new(),
                        params: Vec::new(),
                        modifiers: Vec::new(),
                        body: Some(Block {
                            statements: vec![Stmt::Expr(anonymous)],
                        }),
                        span: Span::default(),
                    })],
                ),
            ],
        };
        let plan = plan_with_dyn_trait("Task");
        let diagnostics = anonymous_class_diagnostics_with_plan(&program, &program, Some(&plan));

        assert!(
            diagnostics
                .iter()
                .any(|diagnostic| diagnostic.code() == "unsupported_anonymous_class"),
            "anonymous bodies that use this are rejected by lowering and must stay diagnostic-visible"
        );
    }
}


#[cfg(test)]
mod certified_flattened_state_base_edge_tests {
    use super::*;

    #[test]
    fn flattened_state_base_edge_requires_settled_header_and_real_body_context() {
        let parsed = crate::parser::parse_java_source(r#"
interface View { long estimateSize(); }
class Base { long position; final long end;
    Base(long start,long end){position=start;this.end=end;} }
class Leaf extends Base implements View {
    final Runnable generator;
    Leaf(long start,long end,Runnable generator){super(start,end);this.generator=generator;}
    public long estimateSize(){position++;return end-position;}
}
class Bridge { static Object erase(View value){return value;}
    static Object make(Runnable generator){return erase(new Leaf(0,3,generator));} }
"#);
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        let program = resolved.program;
        let semantic = crate::semantic_analysis::analyze_program(
            &program, &resolved.facts, &FactSet::default(),
        );
        let mut facts = semantic.facts;
        facts.storage_strategies = crate::storage_strategy::plan_storage_strategies_from_facts(
            &program, &semantic.usage, &resolved.facts,
        );
        let mut plan = plan_representations(&program, &facts);
        plan.project_source_hierarchy_carriers_into_facts(&mut facts);
        let signatures = crate::signature::solve_signatures_and_provider_storage(
            &program, &mut plan, &semantic.usage, &mut facts, &program, None,
        ).into_parts().0;
        plan.source_generic_allocations = signatures.source_generic_allocations.clone();
        plan.install_hierarchy_products(&program, &signatures);
        let leaf = all_types(&program).into_iter().find(|ty| ty.name == "Leaf").unwrap();
        let edge = (leaf.name.clone(), leaf.extends.clone().unwrap());
        // Distinguish this certificate from other independently admitted edges.
        plan.concretely_lowered_hierarchy_edges.remove(&edge);
        let mut missing_storage = plan.clone();
        missing_storage.record_certified_flattened_state_base_edges(
            &program, &Program::default(), &FactSet::default(),
        );
        assert!(!missing_storage.concretely_lowered_hierarchy_edges.contains(&edge));
        let mut summary = plan.clone();
        summary.record_certified_flattened_state_base_edges(&program, &program, &facts);
        assert!(!summary.concretely_lowered_hierarchy_edges.contains(&edge));
        plan.record_certified_flattened_state_base_edges(&program, &Program::default(), &facts);
        assert!(plan.concretely_lowered_hierarchy_edges.contains(&edge));
        assert!(!plan.diagnostics_for_type(leaf).iter()
            .any(|diagnostic| diagnostic.code() == "unsupported_inheritance"));
    }
}

#[cfg(test)]
#[path = "representation_covariant_view_tests.rs"]
mod covariant_parent_view_contracts;

#[cfg(test)]
#[path = "representation_owned_hierarchy_tests.rs"]
mod owned_hierarchy_contracts;

#[cfg(test)]
#[path = "source_producer_declaration_tests.rs"]
mod source_producer_declaration_contracts;

#[cfg(test)]
#[path="representation_source_producer_uniform_tests.rs"]
mod source_producer_uniform_contracts;

#[path = "representation_source_object_erasure.rs"]
mod source_object_erasure;
