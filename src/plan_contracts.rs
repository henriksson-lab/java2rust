//! Scoped native allocation contracts. Generic qualifier relations are not value
//! flow: instantiating a binder does not mean moving one runtime object to every
//! use. This checker keeps those relations separate from initializer boundaries.
use crate::{
    conversion_plan::{Slot, SlotConversionPlan, slot_conversion_plan_with_facts},
    facts::FactSet,
    signature::{SignatureDependencyNode, SignaturePlan},
    slot_shape::RustSlotShape,
    source_generic_allocations::{GenericAllocationEdge, native_argument_allocation_target},
    storage_strategy::StoragePlacement,
};
use std::{collections::HashSet, sync::Arc};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct NativeSlotKey {
    pub node: SignatureDependencyNode,
    pub path: Vec<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct NativeRequirement {
    pub slot: NativeSlotKey,
    pub placement: StoragePlacement,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SourceProtocolProviderPlacement {
    pub slot: NativeSlotKey,
    pub type_name: String,
    pub physical: StoragePlacement,
}

/// A selected SOURCE SAM view retains an existing SOURCE owner. Its trait
/// carrier and every concrete allocation are separate physical obligations.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct SourceSamHeaderDomain {
    pub slot: NativeSlotKey,
    /// Identity-only declaration snapshots: members are deliberately absent.
    pub owner_identity: crate::java_ir::TypeDecl,
    pub wire_owner: String,
    pub interface: bool,
    pub providers: Vec<String>,
    pub provider_selections: Vec<crate::source_native_sam_view::Selected>,
    pub provider_identities: Vec<crate::java_ir::TypeDecl>,
    pub carrier_sync: bool,
}

/// A selected Object query temporarily owns the original SOURCE receiver
/// header used by its equals operation. This is a unary SOURCE allocation
/// obligation, not a native shell, stored value or escaping-call alias edge.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SourceObjectQueryHeaderRequirement {
    pub slot: Option<NativeSlotKey>,
    pub type_name: String,
    pub physical: StoragePlacement,
}

/// All selected concrete implementations of a demanded producer result must
/// retain their actual returned SOURCE owner. This is a universal dispatch
/// obligation, not an alias/capture edge between arbitrary local instances.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct SourceProducerResultDomain {
    pub result_header: NativeSlotKey,
    pub result: NativeSlotKey,
    pub callback_owner: crate::java_ir::TypeDecl,
    pub provider: crate::java_ir::TypeDecl,
    pub result_java_type: crate::java_ir::JavaType,
    pub selection: crate::source_callback_erasure::SelectedProducerResult,
    pub placement: StoragePlacement,
    pub callback_header: Option<crate::representation_lowering::CanonicalSourceHeaderImpl>,
    pub provider_header: Option<crate::representation_lowering::CanonicalSourceHeaderImpl>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct NativeContractInventory {
    pub source_producer_result_headers: Vec<(SignatureDependencyNode, crate::source_callback_erasure::SourceProducerResultHeader)>,
    pub source_producer_result_domains: Vec<SourceProducerResultDomain>,
    /// Sealed original TYPE ancestry, kept separate from final owning header
    /// and native transfer permissions. A demand never proves Send by itself.
    pub source_throwable_owners: Vec<crate::source_throwable_authority::SourceThrowableAncestryProof>,
    pub generic_edges: Arc<Vec<GenericAllocationEdge>>,
    pub initializer_edges: Vec<(SignatureDependencyNode, SignatureDependencyNode)>,
    pub requirements: Vec<NativeRequirement>,
    pub ambiguous_inherited_fields: Vec<NativeSlotKey>,
    pub symbolic_occurrences: Vec<NativeSlotKey>,
    /// Source protocol providers retain their canonical source allocation;
    /// these are domain obligations, never native array/container shells.
    pub source_protocol_providers: Vec<SourceProtocolProviderPlacement>,
    pub source_sam_header_domains: Vec<SourceSamHeaderDomain>,
    /// Consumed original-unit native witnesses with explicit pending ownership
    /// and operation contracts. They do not authorize an executable adapter.
    pub source_spliterator_plans: Vec<crate::java_spliterator_plan::SourceSpliteratorProtocolPlan>,
    /// Current original-provider lineage for public native view storage.
    /// This does not grant executable Access or managed WRITE permission.
    pub source_spliterator_view_origins: Vec<crate::signature::SourceSpliteratorViewOrigin>,
    /// Actual provider-to-view retention edges; these couple only domains.
    pub retained_source_providers: Vec<(NativeSlotKey, NativeSlotKey)>,
    /// Selected native Map stores retain source headers. Their owning erased
    /// header domain is derived physically, independently of native shells.
    pub map_source_header_retentions: Vec<(NativeSlotKey, NativeSlotKey)>,
    /// Selected native List stores retain originals at their actual child endpoint.
    pub list_source_header_retentions: Vec<(NativeSlotKey, NativeSlotKey)>,
    /// Declared Object[] births retain source headers in the actual child domain.
    pub array_source_header_retentions: Vec<(NativeSlotKey, NativeSlotKey)>,
    /// Fixed Object storage belongs to the selected Properties ROOT, not
    /// fabricated key/value generic child positions.
    pub properties_source_header_retentions: Vec<(NativeSlotKey, NativeSlotKey)>,
    /// Actual retained defaults original and distinct newly allocated owner.
    pub properties_defaults: Vec<(NativeSlotKey, NativeSlotKey)>,
    pub properties_object_results: Vec<(NativeSlotKey, NativeSlotKey)>,
    pub source_object_query_headers: Vec<SourceObjectQueryHeaderRequirement>,
    pub source_storage_instances: Vec<(String, crate::java_ir::JavaType)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FinalizationKind {
    DerivedArtifact,
    DeclarationProjection,
    AdmittedDispatchProjection,
    SolvedAllocationObligation,
}

pub(crate) const FINALIZATION_PASSES: &[(&str, FinalizationKind)] = &[
    ("hierarchy_products", FinalizationKind::DerivedArtifact),
    ("inherited_fields", FinalizationKind::DeclarationProjection),
    (
        "source_interface_references",
        FinalizationKind::AdmittedDispatchProjection,
    ),
    (
        "source_generic_allocations",
        FinalizationKind::SolvedAllocationObligation,
    ),
];

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct ContractCoverage {
    pub checked: usize,
    pub unsupported: usize,
    pub ambiguous: usize,
    pub symbolic: usize,
    /// Native functional facades carry their own environment; root qualifier
    /// bits do not imply an additional Rc<RefCell<...>> allocation around it.
    pub implicit_functional: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ContractDiagnostic {
    pub code: &'static str,
    pub source: NativeSlotKey,
    pub target: Option<NativeSlotKey>,
    pub rule: &'static str,
    pub message: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct NativeContractReport {
    pub coverage: ContractCoverage,
    pub diagnostics: Vec<ContractDiagnostic>,
    /// Edges name the premises of each derived qualifier. They are retained
    /// separately from costs and can be followed back to the originating slot.
    pub reasons: Vec<NativeContractReason>,
    pub checked_nodes: HashSet<SignatureDependencyNode>,
    pub invalid_nodes: HashSet<SignatureDependencyNode>,
    pub initializer_boundaries: Vec<NativeBoundaryRecipe>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct NativeContractReason {
    pub premise: NativeRequirement,
    pub conclusion: NativeRequirement,
    pub rule: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct NativeBoundaryRecipe {
    pub source: NativeSlotKey,
    pub target: NativeSlotKey,
    actual: RustSlotShape,
    expected: RustSlotShape,
    conversion: SlotConversionPlan,
}

/// One admitted producer-to-storage recipe. Construction of the producer
/// already obeys its return ABI; this boundary never adds another allocation.
pub(crate) struct FrozenNativeBoundary<'a> {
    recipe: &'a NativeBoundaryRecipe,
}
impl<'a> FrozenNativeBoundary<'a> {
    pub(crate) fn for_initializer(
        plan: &'a SignaturePlan,
        source: &NativeSlotKey,
        target: &NativeSlotKey,
    ) -> Result<Option<Self>, &'static str> {
        let Some(report) = plan.native_contract_report() else {
            return Ok(None);
        };
        let Some(recipe) = report
            .initializer_boundaries
            .iter()
            .find(|recipe| recipe.source == *source && recipe.target == *target)
        else {
            return Ok(None);
        };
        let (SlotResolution::Resolved(actual), SlotResolution::Resolved(expected)) = (
            plan.native_contract_shape(&source.node),
            plan.native_contract_shape(&target.node),
        ) else {
            return Err("frozen initializer endpoint identity disappeared");
        };
        if report.invalid_nodes.contains(&source.node)
            || report.invalid_nodes.contains(&target.node)
            || actual != &recipe.actual
            || expected != &recipe.expected
        {
            return Err("frozen initializer endpoint changed after validation");
        }
        Ok(Some(Self { recipe }))
    }
    pub(crate) fn target_shape(&self) -> &RustSlotShape {
        &self.recipe.expected
    }
    pub(crate) fn render_target_type(
        &self,
        facts: &FactSet,
        representations: &crate::representation::RepresentationPlan,
    ) -> crate::rust_ir::RustType {
        crate::slot_render::rust_type_for_slot_with_facts_and_representations(
            &self.recipe.expected,
            facts,
            representations,
        )
    }
    pub(crate) fn construct_stored_value(
        &self,
        producer: crate::rust_ir::RustExpr,
    ) -> crate::rust_ir::RustExpr {
        // Use the exact checked recipe; no construction wrapper is inferred.
        crate::coercion::apply_slot_conversion_plan(producer, &self.recipe.conversion)
    }
}

fn primitive_array_boundary(
    actual: &RustSlotShape,
    expected: &RustSlotShape,
    facts: &FactSet,
) -> bool {
    let actual_base = actual
        .optional_element_type()
        .unwrap_or_else(|| actual.java_ty.clone());
    let target_base = expected
        .optional_element_type()
        .unwrap_or_else(|| expected.java_ty.clone());
    actual_base == target_base
        && matches!(&actual_base, crate::java_ir::JavaType::Array(child) if matches!(child.as_ref(), crate::java_ir::JavaType::Primitive(_)))
        && actual.ownership == crate::slot_shape::OwnershipShape::Owned
        && expected.ownership == crate::slot_shape::OwnershipShape::Owned
        && crate::slot_render::native_allocation_has_outer_carrier(
            &actual_base,
            &crate::effective_facts::EffectiveFacts::new(facts),
        )
}

pub(crate) enum SlotResolution<'a> {
    Resolved(&'a RustSlotShape),
    Missing,
    Ambiguous,
}

/// A borrowed view. Its scope is the declared inventory, not every expression,
/// Java alias, borrow lifetime, callback or operation in the generated program.
#[derive(Debug)]
pub(crate) struct ResolvedNativeContracts<'a> {
    signatures: &'a SignaturePlan,
    facts: &'a FactSet,
    representations: Option<&'a crate::representation::RepresentationPlan>,
}

#[derive(Debug)]
pub(crate) struct ValidatedNativeContracts<'a> {
    view: ResolvedNativeContracts<'a>,
    report: NativeContractReport,
}

/// Actual stored-header domain for a selected List SOURCE store. This is
/// allocation evidence only; canonical erased-copy authority is independent.
pub(crate) fn native_list_source_header_domain(
    root: &RustSlotShape, path: &[usize], facts: &FactSet,
    representations: &crate::representation::RepresentationPlan,
) -> Option<StoragePlacement> {
    let (last, prefix) = path.split_last()?;
    if *last != 0 { return None; }
    let mut parent = root.clone();
    for index in prefix {
        parent = crate::shape_projection::native_collection_stored_child_shape(&parent, *index, facts, representations)?;
    }
    let crate::java_ir::JavaType::Named { name, .. } = crate::types::without_nullable(&parent.java_ty) else { return None; };
    let short = match name.as_str() {
        "List" | "java.util.List" => "List", "ArrayList" | "java.util.ArrayList" => "ArrayList",
        "LinkedList" | "java.util.LinkedList" => "LinkedList", _ => return None,
    };
    let effective = crate::effective_facts::EffectiveFacts::new(facts);
    if effective.parsed_source_controls_native_carrier(&parent.java_ty)
        || [name.as_str(), &format!("java.util.{short}")].into_iter().any(|owner|
            !effective.allows_platform_hierarchy_fallback(owner)
                || crate::native_jdk_string::replacement_backend_selected(owner, &effective)) { return None; }
    let child = crate::shape_projection::native_collection_stored_child_shape(&parent, 0, facts, representations)?;
    if !effective.native_erased_object_carrier(&child.java_ty) { return None; }
    Some(StoragePlacement::new(true, false, child.native_allocation.sync()))
}

fn placement_at(shape: &RustSlotShape, path: &[usize]) -> StoragePlacement {
    if path.is_empty() {
        return shape.native_allocation;
    }
    shape
        .nested_native_allocations
        .iter()
        .filter(|(key, _)| key == path)
        .fold(StoragePlacement::default(), |placement, (_, next)| {
            placement.join(*next)
        })
}
fn satisfies(selected: StoragePlacement, required: StoragePlacement) -> bool {
    selected.join(required) == selected
}

fn source_producer_result_header_matches(view:&ResolvedNativeContracts<'_>,slot:&NativeSlotKey,
    shape:&RustSlotShape, required:StoragePlacement,
) -> bool {
    if required.interior_mutable() || required.sync() {return false;}
    let Some(reps)=view.representations else{return false;};
    view.signatures.native_contract_inventory().source_producer_result_headers.iter().any(|(node,receipt)|
        node==&slot.node && receipt.matches(&shape.java_ty,&slot.path,view.facts,reps)
            && shape.nominal_java_ty.as_ref().is_none_or(|nominal|receipt.matches(nominal,&slot.path,view.facts,reps)))
}

fn source_producer_result_domain_matches(view:&ResolvedNativeContracts<'_>,domain:&SourceProducerResultDomain) -> bool {
    let Some(reps)=view.representations else{return false;};
    let SlotResolution::Resolved(header)=view.signatures.native_contract_shape(&domain.result_header.node) else{return false;};
    let SlotResolution::Resolved(result)=view.signatures.native_contract_shape(&domain.result.node) else{return false;};
    if !domain.result.path.is_empty()
        || domain.result.node!=(SignatureDependencyNode::MethodReturn{method:domain.selection.key()})
        || !domain.selection.current(view.facts,reps)
        || &domain.result_java_type!=domain.selection.return_type()
        || !source_producer_result_header_matches(view,&domain.result_header,header,domain.placement)
        || result.ownership!=crate::slot_shape::OwnershipShape::Owned
        || crate::types::without_nullable(&result.java_ty)!=crate::types::without_nullable(&domain.result_java_type)
    {return false;}
    for (decl,selected) in [(&domain.callback_owner,&domain.callback_header),(&domain.provider,&domain.provider_header)] {
        let Some(selected)=selected else{return false;};
        let physical=crate::storage_strategy::effective_storage_placement(view.facts.storage_placement_for(&decl.name),reps.storage_placement_for(&decl.name));
        if !reps.matches_current_source_identity(decl,view.facts)
            || selected.java_owner!=decl.name || selected.placement!=physical
            || !satisfies(StoragePlacement::new(physical.shared(),false,physical.sync()),domain.placement)
        {return false;}
    }
    let Some(provider)=domain.provider_header.as_ref() else{return false;};
    let actual=crate::slot_render::rust_type_for_slot_with_facts_and_representations(result,view.facts,reps);
    let expected=if result.optional_element_type().is_some(){format!("Option<{}>",provider.physical_header)}else{provider.physical_header.clone()};
    crate::emit::emit_type(&actual)==expected
}

impl<'a> ResolvedNativeContracts<'a> {
    pub(crate) fn new(signatures: &'a SignaturePlan, facts: &'a FactSet) -> Self {
        Self { signatures, facts, representations: None }
    }
    pub(crate) fn with_representations(mut self, representations: &'a crate::representation::RepresentationPlan) -> Self {
        self.representations = Some(representations);
        self
    }
    pub(crate) fn shape(&self, slot: &NativeSlotKey) -> SlotResolution<'a> {
        self.signatures.native_contract_shape(&slot.node)
    }
    pub(crate) fn check(&self) -> NativeContractReport {
        let inventory = self.signatures.native_contract_inventory();
        let mut report = NativeContractReport::default();
        for slot in &inventory.ambiguous_inherited_fields {
            report.coverage.ambiguous += 1;
            diagnostic(
                &mut report,
                slot,
                None,
                "inherited_field_projection",
                "native_contract_ambiguous_inherited_field",
                "declaring-field evidence is tied; no unique substitution contract",
            );
        }
        for(defaults,result)in &inventory.properties_defaults{
            let domains=self.representations.and_then(|representations|{
                let SlotResolution::Resolved(defaults_shape)=self.signatures.native_contract_shape(&defaults.node)else{return None;};
                let SlotResolution::Resolved(result_shape)=self.signatures.native_contract_shape(&result.node)else{return None;};
                Some((crate::native_properties_storage::object_storage_domain(defaults_shape,self.facts,representations)?,
                    crate::native_properties_storage::object_storage_domain(result_shape,self.facts,representations)?))
            });
            if !defaults.path.is_empty()||!result.path.is_empty()||domains.is_none_or(|(input,output)|output.sync()&&!input.sync()){
                diagnostic(&mut report,defaults,Some(result),"properties_defaults","native_contract_properties_defaults_domain",
                    "synchronized Properties must retain the actual synchronized defaults original before allocation");
            }
        }
        for(parent,result)in &inventory.properties_object_results{
            let valid=self.representations.is_some_and(|representations|{
                let SlotResolution::Resolved(parent_shape)=self.signatures.native_contract_shape(&parent.node)else{return false;};
                let SlotResolution::Resolved(result_shape)=self.signatures.native_contract_shape(&result.node)else{return false;};
                parent.path.is_empty()&&result.path.is_empty()
                    &&crate::native_properties_storage::object_storage_domain(parent_shape,self.facts,representations)
                        .is_some_and(|domain|!result_shape.native_allocation.sync()||domain.sync())
            });
            if !valid{diagnostic(&mut report,parent,Some(result),"properties_result","native_contract_properties_result_domain",
                "synchronized stored Object result requires the actual Properties owner domain before allocation");}
        }
        for domain in &inventory.source_producer_result_domains {
            if !source_producer_result_domain_matches(self,domain) {
                diagnostic(&mut report,&domain.result,Some(&domain.result_header),"source_producer_result_domain",
                    "native_contract_source_producer_result_domain",
                    "selected source producer result requires its solved original callback and returned-owner headers");
            }
        }
        for required in &inventory.requirements {
            let Some(shape) = resolve(
                self,
                &required.slot,
                None,
                "selected_requirement",
                &mut report,
            ) else {
                continue;
            };
            if matches!(shape.view,crate::slot_shape::ViewShape::ArrayRootQuery(_)) {
                report.coverage.unsupported+=1;report.invalid_nodes.insert(required.slot.node.clone());
                diagnostic(&mut report,&required.slot,None,"array_root_query","native_contract_query_payload_requirement","a source root-query ABI has no element or payload allocation; explicit allocation requirements remain unsupported");
                continue;
            }
            if matches!(
                required.slot.node,
                SignatureDependencyNode::GenericParameter { .. }
            ) || inventory.symbolic_occurrences.iter().any(|symbolic| {
                symbolic.node == required.slot.node
                    && required.slot.path.starts_with(&symbolic.path)
            }) {
                if !satisfies(placement_at(shape, &required.slot.path), required.placement) {
                    diagnostic(
                        &mut report,
                        &required.slot,
                        None,
                        "selected_binder_requirement",
                        "native_contract_missing_requirement",
                        "solved binder lacks accumulated allocation evidence",
                    );
                } else {
                    report.coverage.symbolic += 1;
                    report.checked_nodes.insert(required.slot.node.clone());
                }
            } else if let Some(_provider) = inventory.source_protocol_providers.iter()
                .find(|provider| provider.slot == required.slot)
            {
                let required_domain = StoragePlacement::new(required.placement.shared(), false, required.placement.sync());
                let all_producers_satisfy = inventory.source_protocol_providers.iter()
                    .filter(|provider| provider.slot == required.slot)
                    .all(|provider| {
                        let physical = provider.physical;
                        satisfies(StoragePlacement::new(physical.shared(), false, physical.sync()), required_domain)
                    });
                // A source provider has a canonical source header, not a
                // native shell. A retained view's independently solved shape
                // can supply its domain premise across a callback result.
                let retained_evidence = inventory.retained_source_providers.iter()
                    .filter(|(source, _)| *source == required.slot)
                    .any(|(_, target)| match self.signatures.native_contract_shape(&target.node) {
                        SlotResolution::Resolved(view) => satisfies(placement_at(view, &target.path), required_domain),
                        _ => false,
                    });
                let map_header_evidence = self.representations.is_some_and(|representations|
                    inventory.map_source_header_retentions.iter()
                        .filter(|(source,_)| *source == required.slot)
                        .any(|(_,target)| match self.signatures.native_contract_shape(&target.node) {
                            SlotResolution::Resolved(map) => crate::shape_projection::native_map_erased_value_header_domain(
                                map, &target.path, self.facts, representations,
                            ).is_some_and(|domain| satisfies(domain, required_domain)),
                            _ => false,
                        })
                );
                let list_header_evidence = self.representations.is_some_and(|representations|
                    inventory.list_source_header_retentions.iter()
                        .filter(|(source,_)| *source == required.slot)
                        .any(|(_,target)| match self.signatures.native_contract_shape(&target.node) {
                            SlotResolution::Resolved(list) => native_list_source_header_domain(
                                list, &target.path, self.facts, representations,
                            ).is_some_and(|domain| satisfies(domain, required_domain)),
                            _ => false,
                        })
                );
                let array_header_evidence = self.representations.is_some_and(|representations|
                    inventory.array_source_header_retentions.iter()
                        .filter(|(source,target)| *source == required.slot
                            && !inventory.symbolic_occurrences.iter().any(|symbolic|
                                symbolic.node == target.node && target.path.starts_with(&symbolic.path)))
                        .any(|(_,target)| match self.signatures.native_contract_shape(&target.node) {
                            SlotResolution::Resolved(array) => crate::shape_projection::native_array_erased_element_header_domain(
                                array, &target.path, self.facts, representations,
                            ).is_some_and(|domain| satisfies(domain, required_domain)),
                            _ => false,
                        })
                );
                let properties_header_evidence=self.representations.is_some_and(|representations|
                    inventory.properties_source_header_retentions.iter().filter(|(source,_)|*source==required.slot)
                        .any(|(_,target)|target.path.is_empty()&&match self.signatures.native_contract_shape(&target.node){
                            SlotResolution::Resolved(properties)=>crate::native_properties_storage::object_storage_domain(properties,self.facts,representations)
                                .is_some_and(|domain|satisfies(domain,required_domain)),_=>false}));
                let query_header_evidence = required.slot.path.is_empty()
                    && shape.ownership == crate::slot_shape::OwnershipShape::Owned
                    && inventory.source_object_query_headers.iter().any(|query|
                        query.slot.as_ref() == Some(&required.slot)
                            && inventory.source_protocol_providers.iter().any(|provider|
                                provider.slot == required.slot && provider.type_name == query.type_name)
                            && satisfies(StoragePlacement::new(query.physical.shared(), false, query.physical.sync()), required_domain));
                let producer_result_evidence=inventory.source_producer_result_domains.iter().any(|domain|
                    domain.result==required.slot && source_producer_result_domain_matches(self,domain)
                        && satisfies(domain.placement,required_domain));
                let source_sam_header = inventory.source_sam_header_domains.iter().find(|header| header.slot == required.slot);
                let source_sam_header_evidence = source_sam_header.is_some_and(|header| {
                    use crate::slot_shape::DispatchShape;
                    let owner_matches = self.representations.is_some_and(|representations|
                        representations.matches_current_source_identity(&header.owner_identity, self.facts)
                        && match crate::types::without_nullable(shape.nominal_java_type()) {
                            crate::java_ir::JavaType::Named { name, args } if args.is_empty() =>
                                representations.current_parsed_source_owner_with_facts(name, self.facts) == Some(header.wire_owner.as_str()),
                            _ => false,
                        });
                    let complete = !header.providers.is_empty()
                        && header.provider_selections.len() == header.providers.len()
                        && header.provider_identities.len() == header.providers.len()
                        && header.providers.iter().all(|name|
                            header.provider_selections.iter().any(|selection| selection.wire_owner() == name && selection.matches_backend(self.facts))
                            && header.provider_identities.iter().any(|identity| identity.name == *name
                                && self.representations.is_some_and(|representations| representations.matches_current_source_identity(identity,self.facts)))
                            && inventory.source_protocol_providers.iter().any(|provider| provider.slot == required.slot && provider.type_name == *name));
                    let trait_name = crate::java_naming::rust_name_for_java_named_type(&header.wire_owner);
                    let carrier = if header.interface {
                        match &shape.dispatch {
                            DispatchShape::BoxedDynTrait { trait_name: actual } =>
                                crate::java_naming::rust_name_for_java_named_type(actual) == trait_name
                                    && (!required_domain.sync() || (header.carrier_sync
                                        && self.facts.storage_strategies.source_callback_requires_sync(&header.wire_owner))),
                            DispatchShape::ReferenceDynTrait { trait_name: actual, sync } =>
                                crate::java_naming::rust_name_for_java_named_type(actual) == trait_name
                                    && (!required_domain.sync() || *sync)
                                    && self.representations.is_some_and(|representations|
                                        representations.source_interface_reference_sync(&header.wire_owner) == Some(*sync)),
                            _ => false,
                        }
                    } else { matches!(shape.dispatch, DispatchShape::Concrete) };
                    required.slot.path.is_empty() && owner_matches && complete && carrier
                });
                // A selected SOURCE SAM cannot borrow generic native-shell
                // bits or an unrelated retained-view policy as carrier proof.
                if source_sam_header.is_some() && !source_sam_header_evidence {
                    diagnostic(&mut report, &required.slot, None, "source_sam_header",
                        "native_contract_source_sam_carrier", "selected SOURCE SAM requires its actual owning SOURCE trait/header capability and every concrete provider");
                } else if !source_sam_header_evidence && !satisfies(placement_at(shape, &required.slot.path), required.placement) && !retained_evidence && !map_header_evidence && !list_header_evidence && !array_header_evidence && !properties_header_evidence && !query_header_evidence && !producer_result_evidence {
                    diagnostic(&mut report, &required.slot, None, "source_protocol_provider",
                        "native_contract_missing_requirement", "source provider slot lacks accumulated domain evidence");
                } else if !all_producers_satisfy {
                    diagnostic(&mut report, &required.slot, None, "source_protocol_provider",
                        "native_contract_source_provider_domain",
                        "source provider's canonical allocation does not satisfy the retained protocol domain; source placement must be solved before emission");
                } else {
                    report.coverage.checked += 1;
                    report.checked_nodes.insert(required.slot.node.clone());
                }
            } else if source_producer_result_header_matches(self,&required.slot,shape,required.placement) {
                report.coverage.checked+=1;
                report.checked_nodes.insert(required.slot.node.clone());
            } else if crate::native_class_header::crosses_phantom_marker(
                &shape.java_ty,&required.slot.path,self.facts,
            ) {
                diagnostic(&mut report,&required.slot,None,"selected_requirement",
                    "native_contract_class_phantom_path",
                    "Class marker arguments are represented types, not native payload storage");
            } else if RustSlotShape::native_child_type_at_path(&shape.java_ty, &required.slot.path)
                .is_none()
            {
                report.coverage.unsupported += 1;
                diagnostic(
                    &mut report,
                    &required.slot,
                    None,
                    "selected_requirement",
                    "native_contract_invalid_path",
                    "structural native allocation path does not exist",
                );
            } else if !crate::shape_projection::native_contract_path_java_type(
                &shape.java_ty, &required.slot.path,
                &crate::effective_facts::EffectiveFacts::new(self.facts),
            ).is_some_and(|child| {
                    let child = crate::types::optional_element_type(&child).unwrap_or(child);
                    let effective = crate::effective_facts::EffectiveFacts::new(self.facts);
                    // These two local operation headers retain Rc-backed
                    // state. Domain evidence cannot grant thread safety,
                    // even if another outer-carrier rule also recognizes it.
                    if required.placement.sync()
                        && (effective.native_file_input_stream_reference_carrier(&child)
                            || effective.native_input_stream_reference_environment(&child))
                    { return false; }
                    crate::slot_render::native_allocation_has_outer_carrier(&child, &effective)
                        // Class owns an immutable Arc-backed original header.
                        // Incoming Object-domain shared/interior/sync bits
                        // retain that environment, not a mutable Class payload
                        // or an extra allocation shell. Phantom T is excluded.
                        || self.representations.is_some_and(|representations|
                            crate::native_class_header::at_path(shape, &required.slot.path,
                                self.facts, representations).is_some())
                        // Retained source Spliterator views own a canonical
                        // operation header internally. Require their selected
                        // original callable proof, not an OfInt leaf spelling.
                        || (!required.placement.interior_mutable()
                            && self.signatures.native_spliterator_view_has_selected_source_origin(&required.slot,self.facts))
                        || (!required.placement.interior_mutable()
                            && self.signatures.native_spliterator_view_has_current_ingress(
                                &required.slot, self.facts, self.representations))
                        // The lossless String carrier is an immutable Arc
                        // reference. Provider retention may copy this header,
                        // but cannot impose a mutable payload allocation.
                        || (crate::native_jdk_string::owner(&child, &effective).is_some()
                            && crate::native_jdk_string::allocation_owner_at_path(
                                &shape.java_ty, &required.slot.path, &effective,
                            ).is_some()
                            && shape.nominal_java_ty.as_ref().is_none_or(|nominal|
                                crate::native_jdk_string::allocation_owner_at_path(
                                    nominal, &required.slot.path, &effective,
                                ).is_some())
                            && self.facts.java_string_identity_representation
                            && !required.placement.interior_mutable())
                        || effective.native_functional_carrier(&child).is_some()
                        || effective.native_appendable_reference_carrier(&child)
                        // Native reference facades retain their canonical
                        // header internally. A domain qualifier here never
                        // adds an outer container allocation around them.
                        || effective.native_shared_reference_carrier(&child)
                        // Properties owns its mutable state behind its fixed
                        // native header. Only the proven root can retain that
                        // header; no invented Map child or extra Rc is admitted.
                        || (required.slot.path.is_empty()
                            && !required.placement.interior_mutable()
                            && self.representations.is_some_and(|representations|
                                crate::native_properties_storage::object_storage_domain(
                                    shape, self.facts, representations,
                                ).is_some()))
                        // Native cursors already own canonical local cursor
                        // state; their reference copy has no outer Rc shell.
                        // This is not evidence for a synchronized cursor.
                        || (effective.native_cursor_element_type(&child).is_some()
                            && !required.placement.sync())
                })
            {
                diagnostic(
                    &mut report,
                    &required.slot,
                    None,
                    "selected_requirement",
                    "native_contract_non_native_position",
                    &format!("allocation evidence addresses a concrete nonnative leaf, not a supported native outer allocation or intrinsic reference environment; root={:?}, path={:?}, placement={:?}", shape.java_ty, required.slot.path, required.placement),
                );
            } else if !satisfies(placement_at(shape, &required.slot.path), required.placement) {
                diagnostic(
                    &mut report,
                    &required.slot,
                    None,
                    "selected_requirement",
                    "native_contract_missing_requirement",
                    "selected placement does not satisfy accumulated allocation evidence",
                );
            } else {
                let child =
                    RustSlotShape::native_child_type_at_path(&shape.java_ty, &required.slot.path)
                        .unwrap();
                let child = crate::types::optional_element_type(&child).unwrap_or(child);
                if crate::effective_facts::EffectiveFacts::new(self.facts)
                    .native_functional_carrier(&child)
                    .is_some()
                {
                    report.coverage.implicit_functional += 1;
                } else {
                    report.coverage.checked += 1;
                }
                report.checked_nodes.insert(required.slot.node.clone());
            }
        }
        for edge in inventory.generic_edges.iter() {
            self.check_generic(edge, &mut report);
        }
        // Storage propagation edges are encoded (destination, producer).
        // Value conversion is directional and must run producer -> destination.
        for (target, source) in &inventory.initializer_edges {
            let source = NativeSlotKey {
                node: source.clone(),
                path: vec![],
            };
            let target = NativeSlotKey {
                node: target.clone(),
                path: vec![],
            };
            let Some(actual) = resolve(self, &source, Some(&target), "initializer", &mut report)
            else {
                continue;
            };
            let Some(expected) = resolve(self, &target, Some(&source), "initializer", &mut report)
            else {
                continue;
            };
            // Evaluate both endpoints together: concrete-native vs symbolic
            // generic canonicalization depends on the counterpart.
            let conversion = slot_conversion_plan_with_facts(
                actual,
                &Slot::Assignment(expected.clone()),
                self.facts,
            );
            let errors = conversion.unsupported_diagnostics();
            if errors.is_empty() {
                report.coverage.checked += 1;
                if matches!(source.node, SignatureDependencyNode::MethodReturn { .. })
                    && matches!(target.node, SignatureDependencyNode::Field { .. })
                    && primitive_array_boundary(actual, expected, self.facts)
                {
                    report.initializer_boundaries.push(NativeBoundaryRecipe {
                        source: source.clone(),
                        target: target.clone(),
                        actual: actual.clone(),
                        expected: expected.clone(),
                        conversion,
                    });
                }
            } else {
                report.coverage.unsupported += 1;
                if primitive_array_boundary(actual, expected, self.facts) {
                    report.invalid_nodes.insert(source.node.clone());
                    report.invalid_nodes.insert(target.node.clone());
                }
                diagnostic(
                    &mut report,
                    &source,
                    Some(&target),
                    "initializer",
                    "native_contract_unsupported_conversion",
                    &format!("{errors:?}"),
                );
            }
        }
        report
    }
    fn check_generic(&self, edge: &GenericAllocationEdge, report: &mut NativeContractReport) {
        let source = NativeSlotKey {
            node: edge.source.clone(),
            path: edge.source_path.clone(),
        };
        let target = NativeSlotKey {
            node: edge.target.clone(),
            path: edge.target_path.clone(),
        };
        let Some(actual) = resolve(self, &source, Some(&target), "generic_allocation", report)
        else {
            return;
        };
        let Some(expected) = resolve(self, &target, Some(&source), "generic_allocation", report)
        else {
            return;
        };
        for (path, required) in std::iter::once((&[][..], actual.native_allocation)).chain(
            actual
                .nested_native_allocations
                .iter()
                .map(|(path, p)| (path.as_slice(), *p)),
        ) {
            let Some(suffix) = path.strip_prefix(edge.source_path.as_slice()) else {
                continue;
            };
            if required == StoragePlacement::default() {
                continue;
            }
            if edge
                .source_argument
                .as_ref()
                .is_some_and(|ty| !native_argument_allocation_target(ty, suffix))
                || edge
                    .target_argument
                    .as_ref()
                    .is_some_and(|ty| !native_argument_allocation_target(ty, suffix))
            {
                continue;
            }
            let mut target_path = edge.target_path.clone();
            target_path.extend_from_slice(suffix);
            let premise = NativeRequirement {
                slot: NativeSlotKey {
                    node: source.node.clone(),
                    path: path.to_vec(),
                },
                placement: required,
            };
            let conclusion = NativeRequirement {
                slot: NativeSlotKey {
                    node: target.node.clone(),
                    path: target_path.clone(),
                },
                placement: required,
            };
            report.reasons.push(NativeContractReason {
                premise,
                conclusion,
                rule: "generic_allocation",
            });
            if !satisfies(placement_at(expected, &target_path), required) {
                diagnostic(
                    report,
                    &source,
                    Some(&target),
                    "generic_allocation",
                    "native_contract_generic_obligation",
                    "instantiated target lacks its source qualifier requirement",
                );
            } else {
                // An explicit argument is the instantiation context. Do not
                // invent a conversion between two unrelated binder uses.
                let concrete = edge
                    .target_argument
                    .as_ref()
                    .or(edge.source_argument.as_ref());
                if let Some(concrete) = concrete {
                    let Some(instantiated) =
                        RustSlotShape::native_child_type_at_path(concrete, suffix)
                    else {
                        report.coverage.unsupported += 1;
                        diagnostic(
                            report,
                            &source,
                            Some(&target),
                            "generic_allocation",
                            "native_contract_invalid_instantiation",
                            "generic substitution does not address a native child",
                        );
                        continue;
                    };
                    let mut actual_child = RustSlotShape::for_storage(instantiated.clone());
                    actual_child.native_allocation = required;
                    let mut expected_child = RustSlotShape::for_storage(instantiated);
                    expected_child.native_allocation = placement_at(expected, &target_path);
                    let conversion = slot_conversion_plan_with_facts(
                        &actual_child,
                        &Slot::Assignment(expected_child),
                        self.facts,
                    );
                    if !conversion.unsupported_diagnostics().is_empty() {
                        report.coverage.unsupported += 1;
                        diagnostic(
                            report,
                            &source,
                            Some(&target),
                            "generic_allocation",
                            "native_contract_instantiated_conversion",
                            "instantiated native endpoints require an unsupported identity-preserving allocation conversion",
                        );
                    } else {
                        report.coverage.checked += 1;
                    }
                } else {
                    report.coverage.symbolic += 1;
                }
            }
        }
    }
    pub(crate) fn validate(self) -> Result<ValidatedNativeContracts<'a>, NativeContractReport> {
        let report = self.check();
        if !report.diagnostics.is_empty()
            || report.coverage.unsupported != 0
            || report.coverage.ambiguous != 0
        {
            return Err(report);
        }
        Ok(ValidatedNativeContracts { view: self, report })
    }
}

impl<'a> ValidatedNativeContracts<'a> {
    pub(crate) fn report(&self) -> &NativeContractReport {
        &self.report
    }
    pub(crate) fn placement(&self, slot: &NativeSlotKey) -> Option<StoragePlacement> {
        let SlotResolution::Resolved(shape) = self.view.shape(slot) else {
            return None;
        };
        RustSlotShape::native_child_type_at_path(&shape.java_ty, &slot.path)?;
        Some(placement_at(shape, &slot.path))
    }
    /// Consumers use the same resolved endpoint pair checked at the freeze
    /// boundary; this API never guesses an owned clone or independently joins
    /// a competing storage plan.
    pub(crate) fn conversion(
        &self,
        source: &NativeSlotKey,
        target: &NativeSlotKey,
    ) -> Option<SlotConversionPlan> {
        if !source.path.is_empty() || !target.path.is_empty() {
            return None;
        }
        let (SlotResolution::Resolved(actual), SlotResolution::Resolved(expected)) =
            (self.view.shape(source), self.view.shape(target))
        else {
            return None;
        };
        let plan = slot_conversion_plan_with_facts(
            actual,
            &Slot::Assignment(expected.clone()),
            self.view.facts,
        );
        plan.unsupported_diagnostics().is_empty().then_some(plan)
    }
}
fn resolve<'a>(
    view: &ResolvedNativeContracts<'a>,
    slot: &NativeSlotKey,
    other: Option<&NativeSlotKey>,
    rule: &'static str,
    report: &mut NativeContractReport,
) -> Option<&'a RustSlotShape> {
    match view.shape(slot) {
        SlotResolution::Resolved(shape) => Some(shape),
        SlotResolution::Missing => {
            report.coverage.unsupported += 1;
            diagnostic(
                report,
                slot,
                other,
                rule,
                "native_contract_missing_slot",
                "no resolved declaration slot for this identity",
            );
            None
        }
        SlotResolution::Ambiguous => {
            report.coverage.ambiguous += 1;
            diagnostic(
                report,
                slot,
                other,
                rule,
                "native_contract_ambiguous_slot",
                "more than one declaration matches this identity",
            );
            None
        }
    }
}
fn diagnostic(
    report: &mut NativeContractReport,
    source: &NativeSlotKey,
    target: Option<&NativeSlotKey>,
    rule: &'static str,
    code: &'static str,
    message: &str,
) {
    if matches!(
        code,
        "native_contract_invalid_path"
            | "native_contract_class_phantom_path"
            | "native_contract_non_native_position"
            | "native_contract_missing_requirement"
            | "native_contract_generic_obligation"
            | "native_contract_properties_defaults_domain"
            | "native_contract_properties_result_domain"
            | "native_contract_source_producer_result_domain"
    ) {
        report.invalid_nodes.insert(source.node.clone());
        if let Some(target) = target {
            report.invalid_nodes.insert(target.node.clone());
        }
    }
    report.diagnostics.push(ContractDiagnostic {
        code,
        source: source.clone(),
        target: target.cloned(),
        rule,
        message: message.into(),
    });
}

/// Proof token for one covered selection, tied to an immutable signature plan.
/// It establishes accumulated native placement obligations only, never loans.
pub(crate) struct FrozenNativeSlot<'a> {
    shape: &'a RustSlotShape,
}
impl<'a> FrozenNativeSlot<'a> {
    pub(crate) fn from_checked(
        plan: &'a SignaturePlan,
        node: &SignatureDependencyNode,
    ) -> Option<Self> {
        let report = plan.native_contract_report()?;
        // A failed proof cannot create a token. Top-level lowering reports
        // these hard failures and returns a compile_error artifact before
        // rendering; querying this borrowed view itself must never panic.
        if report.invalid_nodes.contains(node) {
            return None;
        }
        if !report.checked_nodes.contains(node) {
            return None;
        }
        let SlotResolution::Resolved(shape) = plan.native_contract_shape(node) else {
            return None;
        };
        Some(Self { shape })
    }
    pub(crate) fn shape(&self) -> &'a RustSlotShape {
        self.shape
    }
}

#[cfg(test)]
mod class_phantom_invalid_node_contract {
    use super::*;
    #[test]
    fn phantom_path_failure_invalidates_both_participating_nodes() {
        let node = |name: &str| SignatureDependencyNode::Field {
            field: crate::signature::FieldKey::rust_identity("Probe", name),
        };
        let source = NativeSlotKey {
            node: node("source"),
            path: vec![0],
        };
        let target = NativeSlotKey {
            node: node("target"),
            path: vec![],
        };
        let mut report = NativeContractReport::default();
        diagnostic(
            &mut report,
            &source,
            Some(&target),
            "selected_requirement",
            "native_contract_class_phantom_path",
            "Class marker is not stored payload",
        );
        assert!(report.invalid_nodes.contains(&source.node));
        assert!(report.invalid_nodes.contains(&target.node));
    }
}
