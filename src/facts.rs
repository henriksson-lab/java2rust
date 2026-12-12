use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use crate::fact_saturation::{
    FiniteFactDomain, WorklistSaturationPolicy, WorklistStats, saturate_worklist,
};
use crate::java_ir::JavaType;
use crate::slot_shape::TypeCapabilities;

/// Explicit native deployment configuration, not Java binding or member
/// authority. Selecting a launch profile does not prove an executable class
/// registry, provider implementation, or arbitrary System-property absence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NativeProcessLaunchProfile {
    LinuxGnu64Utf8Classpath,
}

/// Requests executable entries from the actual emitted native source packet.
/// It supplies no definitions, constructor thunks, or proof of class absence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NativeExecutableClassProfile {
    CompiledSourceClasspath,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FactSet {
    /// Packet-wide native process bootstrap selection. None preserves the
    /// existing embedding contract and never infers startup work from Date or
    /// URL names. A selected profile must reach every emitted source unit.
    pub native_process_launch_profile: Option<NativeProcessLaunchProfile>,
    pub native_executable_class_profile: Option<NativeExecutableClassProfile>,
    /// Optional actual owned-Java binding universe. Public JSON cannot mint it.
    pub original_raw_collection_context: Option<crate::original_java_authority::VerifiedRawCollectionContext>,
    pub original_object_equals_context: Option<crate::original_java_authority::VerifiedObjectEqualsContext>,
    pub original_object_hash_context: Option<crate::original_java_authority::VerifiedObjectHashContext>,
    pub original_anonymous_class_context: Option<crate::original_java_authority::VerifiedAnonymousClassContext>,
    /// Selects the generated `JavaString` carrier for a translation unit.
    ///
    /// This is deliberately a whole-unit representation choice: a Java String
    /// may cross fields, methods, collections, and erased-object boundaries,
    /// so changing only the comparison expression would leave a mixed Rust
    /// carrier and silently lose reference identity.
    pub java_string_identity_representation: bool,
    /// How values of each source type are *held* — by value, or behind a shared
    /// handle.
    ///
    /// It lives here rather than on `RepresentationPlan` for one reason: the
    /// Rust type of a source class is decided in **49 places** that take
    /// `(shape, facts)` and only 11 that also take the representation plan, and
    /// `item_assembly.rs` — struct fields, parameters, return types — is in the
    /// first group. A storage decision only lowering could see would let the
    /// two disagree about a type's Rust spelling, which does not compile.
    ///
    /// Step 3 of
    /// [0002b](../claude_audits/0002b-shared-representation-design.md).
    pub storage_strategies: crate::storage_strategy::StoragePlan,
    /// Final carrier name -> concrete Java payload owners, projected by the
    /// representation planner for consumers that deliberately take only facts.
    pub source_hierarchy_carrier_variants: std::collections::BTreeMap<String, Vec<String>>,
    pub notes: Vec<String>,
    pub captures: CaptureFacts,
    pub hierarchy_overrides: Vec<HierarchyOverride>,
    pub closed_hierarchy_facts: Vec<ClosedHierarchyFact>,
    pub sealed_permits_facts: Vec<SealedPermitsFact>,
    pub object_safety_facts: Vec<ObjectSafetyFact>,
    pub source_interface_upcast_facts: Vec<SourceInterfaceUpcastFact>,
    /// Positive-only, final-context source interface erasure catalog.
    pub source_interface_projection_plans: Vec<crate::source_interface_projection::SourceInterfaceProjectionPlan>,
    pub source_interface_projection_context: Option<crate::source_interface_projection::PublishedSourceInterfaceContext>,
    /// Original-unit native ancestry; derived provider plans must never rebind
    /// these names through the later merged import table.
    pub source_spliterator_ancestry: crate::java_spliterator_plan::SourceSpliteratorAncestryFacts,
    /// Opaque owned SOURCE base layouts; no constructor or upcast permission.
    pub native_charset_base_layouts: crate::native_charset_base_layout::LayoutCatalog,
    pub native_hash_map_parent_layouts: crate::native_hash_map_parent_layout::Catalog,
    pub(crate) native_array_list_parent_layouts: crate::native_array_list_parent_layout::Catalog,
    pub(crate) native_gzip_bases: crate::native_gzip_base::Catalog,
    pub(crate) native_checked_tree_map_fields: crate::native_checked_tree_map_field::Catalog,
    pub(crate) native_generic_field_object: crate::native_generic_field_object::Catalog,
    pub(crate) native_generic_field_comparable: crate::native_generic_field_comparable::Catalog,
    pub generic_parameter_variance_facts: Vec<GenericParameterVarianceFact>,
    pub type_capability_overrides: Vec<TypeCapabilityOverride>,
    pub owned_recovery_capability_facts: Vec<OwnedRecoveryCapabilityFact>,
    pub field_nullability_facts: Vec<FieldNullabilityFact>,
    pub trivial_accessor_facts: Vec<TrivialAccessorFact>,
    pub external_api_effect_facts: Vec<ExternalApiEffectFact>,
    pub external_api_argument_effect_facts: Vec<ExternalApiArgumentEffectFact>,
    pub external_ffi_handover_facts: Vec<ExternalFfiHandoverFact>,
    pub external_constructor_argument_effect_facts: Vec<ExternalConstructorArgumentEffectFact>,
    pub external_conversion_adapter_facts: Vec<ExternalConversionAdapterFact>,
    pub external_crate_api_mapping_facts: Vec<ExternalCrateApiMappingFact>,
    pub external_crate_type_mapping_facts: Vec<ExternalCrateTypeMappingFact>,
    /// Complete positive ABI of an immutable original provider reference.
    pub external_original_reference_provider_facts: Vec<ExternalOriginalReferenceProviderFact>,
    pub external_crate_constructor_mapping_facts: Vec<ExternalCrateConstructorMappingFact>,
    pub facade_abi_facts: Vec<FacadeAbiFact>,
    /// Allocation qualifiers supplied by a selected native return ABI. Keep
    /// them separate from Java nullability and from a Rust payload's spelling.
    pub native_return_allocations: HashMap<CallableKey, NativeReturnAllocationContract>,
    pub native_argument_allocations: HashMap<CallableKey, NativeArgumentAllocationContract>,
    /// A result retains arguments as distinct objects: placement flows without
    /// transferring Java nullability, identity or generic child values.
    pub native_retained_inputs: HashMap<CallableKey, NativeRetainedInputContract>,
    pub external_rust_result_facts: Vec<ExternalRustResultFact>,
    pub external_rust_return_type_facts: Vec<ExternalRustReturnTypeFact>,
    pub external_constructor_rust_result_facts: Vec<ExternalConstructorRustResultFact>,
    pub external_constructor_facts: Vec<ExternalConstructorFact>,
    pub external_field_facts: Vec<ExternalFieldFact>,
    pub external_field_value_facts: Vec<ExternalFieldValueFact>,
    pub source_equals_override_facts: Vec<SourceEqualsOverrideFact>,
    pub method_effect_facts: Vec<MethodEffectFact>,
    pub recursion_facts: Vec<RecursionFact>,
    pub constructor_recursion_facts: Vec<ConstructorRecursionFact>,
    pub control_flow_facts: Vec<ControlFlowFact>,
    pub unresolved_target_facts: Vec<UnresolvedTargetFact>,
    pub dispatch_requirement_facts: Vec<DispatchRequirementFact>,
    pub exception_facts: Vec<ExceptionFact>,
    pub catch_facts: Vec<CatchFact>,
    pub external_library_packs: Vec<ExternalLibraryPackFact>,
    pub unsupported_external_api_facts: Vec<UnsupportedExternalApiFact>,
    pub unsupported_external_constructor_facts: Vec<UnsupportedExternalConstructorFact>,
    pub unsupported_external_field_facts: Vec<UnsupportedExternalFieldFact>,
    pub disable_builtin_external_packs: bool,
}

impl Default for FactSet {
    fn default() -> Self {
        Self {
            native_process_launch_profile: None,
            native_executable_class_profile: None,
            original_raw_collection_context: None,
            original_object_equals_context: None,
            original_object_hash_context: None,
            original_anonymous_class_context: None,
            java_string_identity_representation: false,
            storage_strategies: crate::storage_strategy::StoragePlan::default(),
            source_hierarchy_carrier_variants: Default::default(),
            notes: Vec::new(),
            captures: CaptureFacts::default(),
            hierarchy_overrides: Vec::new(),
            closed_hierarchy_facts: Vec::new(),
            sealed_permits_facts: Vec::new(),
            object_safety_facts: Vec::new(),
            source_interface_upcast_facts: Vec::new(),
            source_interface_projection_plans: Vec::new(),
            source_interface_projection_context: None,
            source_spliterator_ancestry: Default::default(),
            native_charset_base_layouts: Default::default(),
            native_hash_map_parent_layouts: Default::default(),
            native_array_list_parent_layouts: Default::default(),
            native_gzip_bases: Default::default(),
            native_checked_tree_map_fields: Default::default(),
            native_generic_field_object: Default::default(),
            native_generic_field_comparable: Default::default(),
            generic_parameter_variance_facts: Vec::new(),
            type_capability_overrides: Vec::new(),
            owned_recovery_capability_facts: Vec::new(),
            field_nullability_facts: Vec::new(),
            trivial_accessor_facts: Vec::new(),
            external_api_effect_facts: Vec::new(),
            external_api_argument_effect_facts: Vec::new(),
            external_ffi_handover_facts: Vec::new(),
            external_constructor_argument_effect_facts: Vec::new(),
            external_conversion_adapter_facts: Vec::new(),
            external_crate_api_mapping_facts: Vec::new(),
            external_crate_type_mapping_facts: Vec::new(),
            external_original_reference_provider_facts: Vec::new(),
            external_crate_constructor_mapping_facts: Vec::new(),
            facade_abi_facts: Vec::new(),
            native_return_allocations: HashMap::new(),
            native_argument_allocations: HashMap::new(),
            native_retained_inputs: HashMap::new(),
            external_rust_result_facts: Vec::new(),
            external_rust_return_type_facts: Vec::new(),
            external_constructor_rust_result_facts: Vec::new(),
            external_constructor_facts: Vec::new(),
            external_field_facts: Vec::new(),
            external_field_value_facts: Vec::new(),
            source_equals_override_facts: Vec::new(),
            method_effect_facts: Vec::new(),
            recursion_facts: Vec::new(),
            constructor_recursion_facts: Vec::new(),
            control_flow_facts: Vec::new(),
            unresolved_target_facts: Vec::new(),
            dispatch_requirement_facts: Vec::new(),
            exception_facts: Vec::new(),
            catch_facts: Vec::new(),
            external_library_packs: Vec::new(),
            unsupported_external_api_facts: Vec::new(),
            unsupported_external_constructor_facts: Vec::new(),
            unsupported_external_field_facts: Vec::new(),
            disable_builtin_external_packs: false,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ExternalFactLookupIndex<'a> {
    facts: &'a FactSet,
    external_api_by_method_alias: RefCell<Option<HashMap<String, Vec<usize>>>>,
    external_api_candidates_by_query: RefCell<HashMap<String, Rc<[usize]>>>,
    external_field_by_name_alias: RefCell<Option<HashMap<String, Vec<usize>>>>,
    external_field_value_by_name_alias: RefCell<Option<HashMap<String, Vec<usize>>>>,
    receiver_hierarchy: RefCell<HashMap<String, HierarchyReachabilityResult>>,
    pub(crate) receiver_queries: RefCell<Option<crate::call_plan::ExternalReceiverQueryMemo>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ExternalApiParameterMatch {
    matches: bool,
    saw_parameter_facts: bool,
    specificity: usize,
}

#[derive(Debug, Clone)]
pub struct HierarchyFactLookupIndex<'a> {
    facts: &'a FactSet,
    reachable_by_sub_name: RefCell<HashMap<String, HierarchyReachabilityResult>>,
}

#[cfg(test)]
thread_local! {
    static EXTERNAL_PACK_MEMBER_MATCH_COUNT: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    static HIERARCHY_LOOKUP_INDEX_BUILD_COUNT: std::cell::Cell<usize> = const {
        std::cell::Cell::new(0)
    };
}

#[cfg(test)]
pub(crate) fn reset_hierarchy_lookup_index_build_count() {
    HIERARCHY_LOOKUP_INDEX_BUILD_COUNT.with(|count| count.set(0));
}

#[cfg(test)]
pub(crate) fn hierarchy_lookup_index_build_count() -> usize {
    HIERARCHY_LOOKUP_INDEX_BUILD_COUNT.with(std::cell::Cell::get)
}

impl<'a> ExternalFactLookupIndex<'a> {
    pub fn new(facts: &'a FactSet) -> Self {
        Self {
            facts,
            external_api_by_method_alias: RefCell::new(None),
            external_api_candidates_by_query: RefCell::new(HashMap::new()),
            external_field_by_name_alias: RefCell::new(None),
            external_field_value_by_name_alias: RefCell::new(None),
            receiver_hierarchy: RefCell::new(HashMap::new()),
            receiver_queries: RefCell::new(None),
        }
    }

    pub(crate) fn reachable_receiver_hierarchy(&self, receiver: &JavaType) -> Vec<HierarchyEdgeFact> {
        indexed_hierarchy_reachability(self.facts, &self.receiver_hierarchy, receiver).into_parts().0
    }

    fn ensure_external_api_alias_index(&self) {
        if self.external_api_by_method_alias.borrow().is_some() {
            return;
        }
        let mut by_alias = HashMap::<String, Vec<usize>>::new();
        for (index, fact) in self.facts.external_api_effect_facts.iter().enumerate() {
            for alias in external_method_name_aliases(&fact.method_name).iter() {
                by_alias.entry(alias.clone()).or_default().push(index);
            }
        }
        *self.external_api_by_method_alias.borrow_mut() = Some(by_alias);
    }

    fn ensure_external_field_alias_index(&self) {
        if self.external_field_by_name_alias.borrow().is_some() {
            return;
        }
        let mut by_alias = HashMap::<String, Vec<usize>>::new();
        for (index, fact) in self.facts.external_field_facts.iter().enumerate() {
            for alias in external_field_name_aliases(&fact.field.field_name) {
                by_alias.entry(alias).or_default().push(index);
            }
        }
        *self.external_field_by_name_alias.borrow_mut() = Some(by_alias);
    }

    fn ensure_external_field_value_alias_index(&self) {
        if self.external_field_value_by_name_alias.borrow().is_some() {
            return;
        }
        let mut by_alias = HashMap::<String, Vec<usize>>::new();
        for (index, fact) in self.facts.external_field_value_facts.iter().enumerate() {
            for alias in external_field_name_aliases(&fact.field.field_name) {
                by_alias.entry(alias).or_default().push(index);
            }
        }
        *self.external_field_value_by_name_alias.borrow_mut() = Some(by_alias);
    }

    pub fn facts(&self) -> &'a FactSet {
        self.facts
    }

    /// Visits only external API facts whose Java/Rust method aliases can
    /// match `method_name`. Callers still own receiver and arity policy; this
    /// is the shared candidate index, not a second resolution implementation.
    pub(crate) fn visit_external_api_effect_candidates(
        &self,
        method_name: &str,
        mut visit: impl FnMut(&'a ExternalApiEffectFact),
    ) {
        for index in self.external_api_candidate_indices(method_name).iter() {
            visit(&self.facts.external_api_effect_facts[*index]);
        }
    }

    pub fn external_api_effect_for_receiver(
        &self,
        receiver_type: Option<&str>,
        method_name: &str,
    ) -> Option<&'a ExternalApiEffectFact> {
        self.external_api_effect_for_receiver_with_arity(receiver_type, method_name, None)
    }

    pub fn external_api_effect_for_receiver_with_arity(
        &self,
        receiver_type: Option<&str>,
        method_name: &str,
        arg_count: Option<usize>,
    ) -> Option<&'a ExternalApiEffectFact> {
        self.find_external_api_effect(
            receiver_type,
            method_name,
            arg_count,
            Some(FactProvenance::UserOverride),
        )
        .or_else(|| {
            self.find_external_api_effect(
                None,
                method_name,
                arg_count,
                Some(FactProvenance::UserOverride),
            )
        })
        .or_else(|| self.find_external_api_effect(receiver_type, method_name, arg_count, None))
        .or_else(|| self.find_external_api_effect(None, method_name, arg_count, None))
        .filter(|fact| {
            receiver_type.is_none_or(|owner| {
                self.facts
                    .model_fact_applies_to_owner(owner, fact.provenance)
            })
        })
    }

    pub(crate) fn external_api_effect_for_mapped_receiver_with_arity(
        &self,
        method_name: &str,
        arg_count: usize,
        receiver_matches: impl Fn(&str) -> bool,
    ) -> Option<&'a ExternalApiEffectFact> {
        // Candidate indices are stored newest-first for normal override lookup.
        // This compatibility lookup historically scanned the fact set forwards,
        // so reverse them here to preserve its first-match precedence exactly.
        self.external_api_candidate_indices(method_name)
            .iter()
            .rev()
            .map(|index| &self.facts.external_api_effect_facts[*index])
            .find(|fact| {
                fact.method_name == method_name
                    && fact.arg_count.is_none_or(|arity| arity == arg_count)
                    && fact.receiver_type.as_deref().is_some_and(&receiver_matches)
            })
    }

    pub fn external_api_effect_for_call(
        &self,
        receiver_type: Option<&str>,
        method_name: &str,
        arg_types: &[JavaType],
    ) -> Option<&'a ExternalApiEffectFact> {
        self.find_external_api_effect_for_call(
            receiver_type,
            method_name,
            arg_types,
            Some(FactProvenance::UserOverride),
        )
        .or_else(|| {
            self.find_external_api_effect_for_call(
                None,
                method_name,
                arg_types,
                Some(FactProvenance::UserOverride),
            )
        })
        .or_else(|| {
            self.find_external_api_effect_for_call(receiver_type, method_name, arg_types, None)
        })
        .or_else(|| self.find_external_api_effect_for_call(None, method_name, arg_types, None))
    }

    /// Join a logical effect to the already selected native Rust descriptor.
    /// Ordinary fact matching stays exact. Only a real strict primitive Java
    /// invocation adaptation can expose its declared result to resolver clients.
    pub(crate) fn external_api_effect_for_selected_primitive_invocation(
        &self, receiver: &str, method: &str, actual: &[JavaType],
    ) -> Option<&'a ExternalApiEffectFact> {
        if let Some(exact) = self.external_api_effect_for_call(Some(receiver), method, actual) {
            return Some(exact); // An explicitly unknown override is terminal too.
        }
        if actual.is_empty() || !actual.iter().all(|ty| matches!(ty,JavaType::Primitive(_))) { return None; }
        let abi = self.facts.facade_abi_for_external_call(receiver, method, actual.len(), actual)?;
        let declared = abi.key.params().iter().map(|pattern| match pattern {
            TypePattern::Exact(key) => match crate::parser::parse_hierarchy_type(key.as_str()) {
                ty @ JavaType::Primitive(_) => Some(ty), _ => None,
            },
            _ => None,
        }).collect::<Option<Vec<_>>>()?;
        if declared.len()!=actual.len() || declared==actual { return None; }
        if !actual.iter().zip(&declared).all(|(a,b)| match (a,b) {
            (JavaType::Primitive(a),JavaType::Primitive(b)) => a==b || crate::types::primitive_widens_to(*a,*b),
            _ => false,
        }) { return None; }
        // Do not make an arbitrary provider choice when equally named models
        // disagree on the actual recipe. The physical selector is unchanged.
        if self.facts.facade_abi_facts.iter().any(|other|
            other.key==abi.key && other.provenance==abi.provenance && other!=abi) { return None; }
        let effect = self.external_api_effect_for_call(Some(abi.key.owner_type()), method, &declared)?;
        if effect.receiver_type.as_deref()!=Some(abi.key.owner_type())
            || !external_method_name_matches(&effect.method_name,abi.key.member_name())
            || effect.provenance!=abi.provenance
            || effect.parameter_patterns.as_deref()!=Some(abi.key.params())
            || !self.facts.model_fact_applies_to_owner(receiver,effect.provenance) { return None; }
        Some(effect)
    }

    pub fn external_field_for(
        &self,
        type_name: &str,
        field_name: &str,
    ) -> Option<&'a ExternalFieldFact> {
        self.find_exact_external_field_for(type_name, field_name)
            .or_else(|| self.find_external_field_for(type_name, field_name, true))
            .or_else(|| self.find_external_field_for(type_name, field_name, false))
    }

    pub fn external_field_value_for(
        &self,
        type_name: &str,
        field_name: &str,
    ) -> Option<&'a ExternalFieldValueFact> {
        self.find_exact_external_field_value_for(type_name, field_name)
            .or_else(|| self.find_external_field_value_for(type_name, field_name, true))
            .or_else(|| self.find_external_field_value_for(type_name, field_name, false))
    }

    pub fn external_library_pack_for_type(
        &self,
        type_name: &str,
    ) -> Option<&'a ExternalLibraryPackFact> {
        self.facts
            .external_library_packs
            .iter()
            .rev()
            .find(|pack| external_pack_directly_owns_type(pack, type_name))
            .or_else(|| {
                self.facts
                    .external_library_packs
                    .iter()
                    .rev()
                    .find(|pack| external_pack_owns_type(pack, type_name))
            })
            .or_else(|| self.external_pack_with_member_for_type(type_name))
    }

    pub fn external_rust_crate_mapping_pack_for_type(
        &self,
        type_name: &str,
    ) -> Option<&'a ExternalLibraryPackFact> {
        self.facts
            .external_library_packs
            .iter()
            .rev()
            .find(|pack| {
                pack.mode == ExternalLibraryMode::RustCrateMapping
                    && external_pack_directly_owns_type(pack, type_name)
            })
            .or_else(|| {
                self.facts.external_library_packs.iter().rev().find(|pack| {
                    pack.mode == ExternalLibraryMode::RustCrateMapping
                        && external_pack_owns_type(pack, type_name)
                })
            })
            .or_else(|| {
                self.external_pack_with_member_for_type(type_name)
                    .filter(|pack| pack.mode == ExternalLibraryMode::RustCrateMapping)
            })
    }

    fn find_external_api_effect(
        &self,
        receiver_type: Option<&str>,
        method_name: &str,
        arg_count: Option<usize>,
        provenance: Option<FactProvenance>,
    ) -> Option<&'a ExternalApiEffectFact> {
        if let Some(receiver_type) = receiver_type
            && let Some(effect) = self.find_exact_receiver_external_api_effect(
                receiver_type,
                method_name,
                arg_count,
                provenance,
            )
        {
            return Some(effect);
        }
        if provenance.is_none() {
            let receiver_ambiguous = self.external_api_effect_simple_owner_alias_is_ambiguous(
                receiver_type,
                method_name,
                |fact| fact.arg_count == arg_count && fact.return_type.is_some(),
                None,
            );
            if let Some(effect) = arg_count.and_then(|arg_count| {
                self.find_external_api_effect_candidate(method_name, |fact| {
                    external_method_name_matches(&fact.method_name, method_name)
                        && external_api_effect_receiver_matches_for_fact(
                            fact,
                            receiver_type,
                            receiver_ambiguous,
                            self.external_pack_directly_owns_receiver(receiver_type),
                        )
                        && fact.arg_count == Some(arg_count)
                        && fact.return_type.is_some()
                })
            }) {
                return Some(effect);
            }
            let receiver_ambiguous = self.external_api_effect_simple_owner_alias_is_ambiguous(
                receiver_type,
                method_name,
                |fact| {
                    (arg_count.is_none() || fact.arg_count.is_none()) && fact.return_type.is_some()
                },
                None,
            );
            if let Some(effect) = self.find_external_api_effect_candidate(method_name, |fact| {
                external_method_name_matches(&fact.method_name, method_name)
                    && external_api_effect_receiver_matches_for_fact(
                        fact,
                        receiver_type,
                        receiver_ambiguous,
                        self.external_pack_directly_owns_receiver(receiver_type),
                    )
                    && (arg_count.is_none() || fact.arg_count.is_none())
                    && fact.return_type.is_some()
            }) {
                return Some(effect);
            }
        }
        arg_count
            .and_then(|arg_count| {
                let receiver_ambiguous = self.external_api_effect_simple_owner_alias_is_ambiguous(
                    receiver_type,
                    method_name,
                    |fact| fact.arg_count == Some(arg_count),
                    provenance,
                );
                self.find_external_api_effect_candidate(method_name, |fact| {
                    external_method_name_matches(&fact.method_name, method_name)
                        && external_api_effect_receiver_matches_for_fact(
                            fact,
                            receiver_type,
                            receiver_ambiguous,
                            self.external_pack_directly_owns_receiver(receiver_type),
                        )
                        && fact.arg_count == Some(arg_count)
                        && provenance.is_none_or(|provenance| fact.provenance == provenance)
                })
            })
            .or_else(|| {
                let receiver_ambiguous = self.external_api_effect_simple_owner_alias_is_ambiguous(
                    receiver_type,
                    method_name,
                    |fact| arg_count.is_none() || fact.arg_count.is_none(),
                    provenance,
                );
                self.find_external_api_effect_candidate(method_name, |fact| {
                    external_method_name_matches(&fact.method_name, method_name)
                        && external_api_effect_receiver_matches_for_fact(
                            fact,
                            receiver_type,
                            receiver_ambiguous,
                            self.external_pack_directly_owns_receiver(receiver_type),
                        )
                        && (arg_count.is_none() || fact.arg_count.is_none())
                        && provenance.is_none_or(|provenance| fact.provenance == provenance)
                })
            })
    }

    fn find_external_api_effect_for_call(
        &self,
        receiver_type: Option<&str>,
        method_name: &str,
        arg_types: &[JavaType],
        provenance: Option<FactProvenance>,
    ) -> Option<&'a ExternalApiEffectFact> {
        let arg_count = arg_types.len();
        let mut saw_parameter_facts = false;
        let mut best = None::<(&'a ExternalApiEffectFact, (bool, usize, bool))>;
        let receiver_ambiguous = self.external_api_effect_simple_owner_alias_is_ambiguous(
            receiver_type,
            method_name,
            |fact| fact.arg_count == Some(arg_count),
            provenance,
        );
        for index in self
            .external_api_candidate_indices(method_name)
            .iter()
            .copied()
        {
            let fact = &self.facts.external_api_effect_facts[index];
            if !external_method_name_matches(&fact.method_name, method_name)
                || !external_api_effect_receiver_matches_for_fact(
                    fact,
                    receiver_type,
                    receiver_ambiguous,
                    self.external_pack_directly_owns_receiver(receiver_type),
                )
                || fact.arg_count != Some(arg_count)
                || provenance.is_some_and(|provenance| fact.provenance != provenance)
            {
                continue;
            }
            let match_result = self.external_api_effect_parameter_match(
                fact,
                receiver_type,
                method_name,
                arg_types,
            );
            saw_parameter_facts |= match_result.saw_parameter_facts;
            if match_result.matches {
                let rank = (
                    fact.provenance == FactProvenance::UserOverride,
                    match_result.specificity,
                    fact.return_type.is_some(),
                );
                if best.is_none_or(|(_, best_rank)| rank > best_rank) {
                    best = Some((fact, rank));
                }
            }
        }
        best.map(|(fact, _)| fact).or_else(|| {
            (!saw_parameter_facts)
                .then(|| {
                    self.find_external_api_effect(
                        receiver_type,
                        method_name,
                        Some(arg_count),
                        provenance,
                    )
                })
                .flatten()
        })
    }

    fn external_api_effect_parameter_match(
        &self,
        fact: &ExternalApiEffectFact,
        receiver_type: Option<&str>,
        method_name: &str,
        arg_types: &[JavaType],
    ) -> ExternalApiParameterMatch {
        if let Some(parameter_patterns) = &fact.parameter_patterns {
            return ExternalApiParameterMatch {
                matches: callable_key_params_match_java_types(parameter_patterns, arg_types),
                saw_parameter_facts: true,
                specificity: callable_key_param_specificity(parameter_patterns),
            };
        }
        let mut saw_parameter_facts = false;
        let mut specificity = 0usize;
        for arg_index in 0..arg_types.len() {
            let Some(argument_fact) = self.find_external_api_argument_effect_for_call(
                fact.receiver_type.as_deref().or(receiver_type),
                method_name,
                Some(arg_types.len()),
                arg_index,
            ) else {
                continue;
            };
            let Some(parameter_type) = &argument_fact.parameter_type else {
                continue;
            };
            saw_parameter_facts = true;
            let pattern = external_type_pattern_for_java_type(parameter_type);
            specificity += callable_key_param_specificity(std::slice::from_ref(&pattern));
            if !type_pattern_matches_java_type(&pattern, &arg_types[arg_index]) {
                return ExternalApiParameterMatch {
                    matches: false,
                    saw_parameter_facts,
                    specificity,
                };
            }
        }
        ExternalApiParameterMatch {
            matches: true,
            saw_parameter_facts,
            specificity,
        }
    }

    fn find_external_api_argument_effect_for_call(
        &self,
        receiver_type: Option<&str>,
        method_name: &str,
        arg_count: Option<usize>,
        parameter_index: usize,
    ) -> Option<&'a ExternalApiArgumentEffectFact> {
        let arity_matches = |fact: &ExternalApiArgumentEffectFact| {
            arg_count.is_none() || fact.arg_count == arg_count || fact.arg_count.is_none()
        };
        find_external_api_argument_effect_for_receiver(
            &self.facts.external_api_argument_effect_facts,
            receiver_type,
            method_name,
            arity_matches,
            parameter_index,
            Some(FactProvenance::UserOverride),
        )
        .or_else(|| {
            find_external_api_argument_effect_for_receiver(
                &self.facts.external_api_argument_effect_facts,
                receiver_type,
                method_name,
                arity_matches,
                parameter_index,
                None,
            )
        })
        .filter(|fact| {
            receiver_type.is_none_or(|owner| {
                self.facts
                    .model_fact_applies_to_owner(owner, fact.provenance)
            })
        })
    }

    fn find_exact_receiver_external_api_effect(
        &self,
        receiver_type: &str,
        method_name: &str,
        arg_count: Option<usize>,
        provenance: Option<FactProvenance>,
    ) -> Option<&'a ExternalApiEffectFact> {
        arg_count
            .and_then(|arg_count| {
                self.find_external_api_effect_candidate(method_name, |fact| {
                    external_method_name_matches(&fact.method_name, method_name)
                        && fact.receiver_type.as_deref() == Some(receiver_type)
                        && fact.arg_count == Some(arg_count)
                        && provenance.is_none_or(|provenance| fact.provenance == provenance)
                })
            })
            .or_else(|| {
                self.find_external_api_effect_candidate(method_name, |fact| {
                    external_method_name_matches(&fact.method_name, method_name)
                        && fact.receiver_type.as_deref() == Some(receiver_type)
                        && (arg_count.is_none() || fact.arg_count.is_none())
                        && provenance.is_none_or(|provenance| fact.provenance == provenance)
                })
            })
    }

    fn find_external_api_effect_candidate(
        &self,
        method_name: &str,
        predicate: impl Fn(&ExternalApiEffectFact) -> bool,
    ) -> Option<&'a ExternalApiEffectFact> {
        for index in self
            .external_api_candidate_indices(method_name)
            .iter()
            .copied()
        {
            let fact = &self.facts.external_api_effect_facts[index];
            if predicate(fact) {
                return Some(fact);
            }
        }
        None
    }

    fn external_pack_directly_owns_receiver(&self, receiver_type: Option<&str>) -> bool {
        receiver_type.is_some_and(|receiver_type| {
            self.facts
                .external_library_packs
                .iter()
                .any(|pack| external_pack_directly_owns_type(pack, receiver_type))
        })
    }

    fn external_api_effect_simple_owner_alias_is_ambiguous(
        &self,
        receiver_type: Option<&str>,
        method_name: &str,
        signature_matches: impl Fn(&ExternalApiEffectFact) -> bool,
        provenance: Option<FactProvenance>,
    ) -> bool {
        let Some(receiver_type) = receiver_type else {
            return false;
        };
        package_simple_owner_alias_is_ambiguous(
            self.external_api_candidate_indices(method_name)
                .iter()
                .filter_map(|index| {
                    let fact = &self.facts.external_api_effect_facts[*index];
                    (external_method_name_matches(&fact.method_name, method_name)
                        && signature_matches(fact)
                        && provenance.is_none_or(|provenance| fact.provenance == provenance))
                    .then_some(fact.receiver_type.as_deref())
                    .flatten()
                }),
            receiver_type,
        )
    }

    fn external_api_candidate_indices(&self, method_name: &str) -> Rc<[usize]> {
        if let Some(cached) = self
            .external_api_candidates_by_query
            .borrow()
            .get(method_name)
            .cloned()
        {
            return cached;
        }
        let mut seen = HashSet::new();
        let mut indices = Vec::new();
        self.ensure_external_api_alias_index();
        let by_alias = self.external_api_by_method_alias.borrow();
        let by_alias = by_alias
            .as_ref()
            .expect("external API alias index initialized");
        for alias in external_method_name_aliases(method_name).iter() {
            if let Some(alias_indices) = by_alias.get(alias) {
                for index in alias_indices {
                    if seen.insert(*index) {
                        indices.push(*index);
                    }
                }
            }
        }
        indices.sort_by(|left, right| right.cmp(left));
        let indices = Rc::<[usize]>::from(indices);
        self.external_api_candidates_by_query
            .borrow_mut()
            .insert(method_name.to_string(), indices.clone());
        indices
    }

    fn find_external_field_for(
        &self,
        type_name: &str,
        field_name: &str,
        direct_match_only: bool,
    ) -> Option<&'a ExternalFieldFact> {
        if !direct_match_only
            && self.external_field_simple_owner_alias_is_ambiguous(type_name, field_name)
        {
            return None;
        }
        for index in self.external_field_candidate_indices(field_name) {
            let fact = &self.facts.external_field_facts[index];
            let type_matches = if direct_match_only {
                external_type_name_directly_matches(&fact.field.type_name, type_name)
            } else {
                external_type_name_matches(&fact.field.type_name, type_name)
            };
            if type_matches && external_field_name_matches(&fact.field.field_name, field_name) {
                return Some(fact);
            }
        }
        None
    }

    fn external_field_simple_owner_alias_is_ambiguous(
        &self,
        type_name: &str,
        field_name: &str,
    ) -> bool {
        let mut package_owners = HashSet::new();
        for index in self.external_field_candidate_indices(field_name) {
            let fact = &self.facts.external_field_facts[index];
            if !external_field_name_matches(&fact.field.field_name, field_name) {
                continue;
            }
            let Some(simple_owner) = package_qualified_simple_alias(&fact.field.type_name) else {
                continue;
            };
            if external_type_name_directly_matches(simple_owner, type_name) {
                package_owners.insert(fact.field.type_name.as_str());
                if package_owners.len() > 1 {
                    return true;
                }
            }
        }
        false
    }

    fn find_exact_external_field_for(
        &self,
        type_name: &str,
        field_name: &str,
    ) -> Option<&'a ExternalFieldFact> {
        for index in self.external_field_candidate_indices(field_name) {
            let fact = &self.facts.external_field_facts[index];
            if fact.field.type_name == type_name
                && external_field_name_matches(&fact.field.field_name, field_name)
            {
                return Some(fact);
            }
        }
        None
    }

    fn find_external_field_value_for(
        &self,
        type_name: &str,
        field_name: &str,
        direct_match_only: bool,
    ) -> Option<&'a ExternalFieldValueFact> {
        if !direct_match_only
            && self.external_field_value_simple_owner_alias_is_ambiguous(type_name, field_name)
        {
            return None;
        }
        for index in self.external_field_value_candidate_indices(field_name) {
            let fact = &self.facts.external_field_value_facts[index];
            let type_matches = if direct_match_only {
                external_type_name_directly_matches(&fact.field.type_name, type_name)
            } else {
                external_type_name_matches(&fact.field.type_name, type_name)
            };
            if type_matches && external_field_name_matches(&fact.field.field_name, field_name) {
                return Some(fact);
            }
        }
        None
    }

    fn external_field_value_simple_owner_alias_is_ambiguous(
        &self,
        type_name: &str,
        field_name: &str,
    ) -> bool {
        let mut package_owners = HashSet::new();
        for index in self.external_field_value_candidate_indices(field_name) {
            let fact = &self.facts.external_field_value_facts[index];
            if !external_field_name_matches(&fact.field.field_name, field_name) {
                continue;
            }
            let Some(simple_owner) = package_qualified_simple_alias(&fact.field.type_name) else {
                continue;
            };
            if external_type_name_directly_matches(simple_owner, type_name) {
                package_owners.insert(fact.field.type_name.as_str());
                if package_owners.len() > 1 {
                    return true;
                }
            }
        }
        false
    }

    fn find_exact_external_field_value_for(
        &self,
        type_name: &str,
        field_name: &str,
    ) -> Option<&'a ExternalFieldValueFact> {
        for index in self.external_field_value_candidate_indices(field_name) {
            let fact = &self.facts.external_field_value_facts[index];
            if fact.field.type_name == type_name
                && external_field_name_matches(&fact.field.field_name, field_name)
            {
                return Some(fact);
            }
        }
        None
    }

    fn external_field_candidate_indices(&self, field_name: &str) -> Vec<usize> {
        let mut seen = HashSet::new();
        let mut indices = Vec::new();
        self.ensure_external_field_alias_index();
        let by_alias = self.external_field_by_name_alias.borrow();
        let by_alias = by_alias
            .as_ref()
            .expect("external field alias index initialized");
        for alias in external_field_name_aliases(field_name) {
            if let Some(alias_indices) = by_alias.get(&alias) {
                for index in alias_indices {
                    if seen.insert(*index) {
                        indices.push(*index);
                    }
                }
            }
        }
        indices.sort_by(|left, right| right.cmp(left));
        indices
    }

    fn external_field_value_candidate_indices(&self, field_name: &str) -> Vec<usize> {
        let mut seen = HashSet::new();
        let mut indices = Vec::new();
        self.ensure_external_field_value_alias_index();
        let by_alias = self.external_field_value_by_name_alias.borrow();
        let by_alias = by_alias
            .as_ref()
            .expect("external field-value alias index initialized");
        for alias in external_field_name_aliases(field_name) {
            if let Some(alias_indices) = by_alias.get(&alias) {
                for index in alias_indices {
                    if seen.insert(*index) {
                        indices.push(*index);
                    }
                }
            }
        }
        indices.sort_by(|left, right| right.cmp(left));
        indices
    }

    fn external_pack_with_member_for_type(
        &self,
        type_name: &str,
    ) -> Option<&'a ExternalLibraryPackFact> {
        // Match each member owner once, rather than repeating alias lookup for
        // every pack. This is query-local: public FactSet mutation needs no
        // invalidation policy, and ordinary API lookups build no pack index.
        if self.facts.external_library_packs.is_empty() {
            return None;
        }
        let member_owners = self.matching_external_pack_member_owners(type_name);
        if member_owners.is_empty() {
            return None;
        }
        let indices = self
            .facts
            .external_library_packs
            .iter()
            .enumerate()
            .filter_map(|(index, pack)| {
                member_owners.iter().any(|owner| external_pack_owns_type(pack, owner))
                    .then_some(index)
            })
            .collect::<Vec<_>>();
        if !type_name.contains('.') {
            let selected = &self.facts.external_library_packs[*indices.last()?];
            // Analyses merge their input facts into the effective set. Repeated
            // evidence for the same pack is not a competing imported owner.
            // Distinct mappings must still require a qualified lookup.
            if indices
                .iter()
                .any(|index| &self.facts.external_library_packs[*index] != selected)
            {
                return None;
            }
        }
        indices
            .into_iter()
            .next_back()
            .map(|index| &self.facts.external_library_packs[index])
    }

    fn matching_external_pack_member_owners(&self, type_name: &str) -> Vec<&'a str> {
        let member_type_matches = |member_type: &str| {
            #[cfg(test)]
            EXTERNAL_PACK_MEMBER_MATCH_COUNT.with(|count| count.set(count.get() + 1));
            if type_name.contains('.') {
                external_type_name_directly_matches(member_type, type_name)
            } else {
                external_type_name_matches(member_type, type_name)
            }
        };
        let owners = self.facts.external_api_effect_facts.iter()
            .filter_map(|fact| fact.receiver_type.as_deref())
            .chain(self.facts.external_constructor_facts.iter().map(|fact| fact.type_name.as_str()))
            .chain(self.facts.external_field_facts.iter().map(|fact| fact.field.type_name.as_str()))
            .chain(self.facts.external_crate_api_mapping_facts.iter().map(|fact| fact.receiver_type.as_str()))
            .chain(self.facts.external_crate_type_mapping_facts.iter().map(|fact| fact.type_name.as_str()))
            .chain(self.facts.external_crate_constructor_mapping_facts.iter().map(|fact| fact.type_name.as_str()));
        let mut seen = HashSet::new();
        owners.filter(|owner| member_type_matches(owner) && seen.insert(*owner)).collect()
    }

    // Independent old nested scan retained only as a differential test oracle.
    #[cfg(test)]
    fn external_pack_has_member_for_type(
        &self,
        pack: &ExternalLibraryPackFact,
        type_name: &str,
    ) -> bool {
        // Simple imported names may legitimately resolve through a member's
        // simple alias.  Once the query is package-qualified, however, the
        // package is semantic: `other.Item` must not be claimed because a pack
        // happens to contain `a.Item`.
        let member_type_matches = |member_type: &str| {
            if type_name.contains('.') {
                external_type_name_directly_matches(member_type, type_name)
            } else {
                external_type_name_matches(member_type, type_name)
            }
        };
        self.facts.external_api_effect_facts.iter().any(|fact| {
            fact.receiver_type.as_deref().is_some_and(|receiver_type| {
                member_type_matches(receiver_type) && external_pack_owns_type(pack, receiver_type)
            })
        }) || self.facts.external_constructor_facts.iter().any(|fact| {
            member_type_matches(&fact.type_name) && external_pack_owns_type(pack, &fact.type_name)
        }) || self.facts.external_field_facts.iter().any(|fact| {
            member_type_matches(&fact.field.type_name)
                && external_pack_owns_type(pack, &fact.field.type_name)
        }) || self
            .facts
            .external_crate_api_mapping_facts
            .iter()
            .any(|fact| {
                member_type_matches(&fact.receiver_type)
                    && external_pack_owns_type(pack, &fact.receiver_type)
            })
            || self
                .facts
                .external_crate_type_mapping_facts
                .iter()
                .any(|fact| {
                    member_type_matches(&fact.type_name)
                        && external_pack_owns_type(pack, &fact.type_name)
                })
            || self
                .facts
                .external_crate_constructor_mapping_facts
                .iter()
                .any(|fact| {
                    member_type_matches(&fact.type_name)
                        && external_pack_owns_type(pack, &fact.type_name)
                })
    }
}

impl<'a> HierarchyFactLookupIndex<'a> {
    pub fn new(facts: &'a FactSet) -> Self {
        #[cfg(test)]
        HIERARCHY_LOOKUP_INDEX_BUILD_COUNT.with(|count| count.set(count.get() + 1));
        Self {
            facts,
            // Exception and subtype analysis normally queries only a small
            // fraction of the modeled type universe. Saturating every JDK and
            // source hierarchy eagerly makes index construction quadratic in
            // the corpus size. Keep the exact legacy worklist semantics, but
            // run them on demand and memoize each queried subtype.
            reachable_by_sub_name: RefCell::new(HashMap::new()),
        }
    }

    pub fn reachable_hierarchy_edges_for_type_with_stats(
        &self,
        java_ty: &JavaType,
    ) -> HierarchyReachabilityResult {
        indexed_hierarchy_reachability(self.facts, &self.reachable_by_sub_name, java_ty)
    }

    pub fn reachable_hierarchy_edges_for_type(&self, java_ty: &JavaType) -> Vec<HierarchyEdgeFact> {
        self.reachable_hierarchy_edges_for_type_with_stats(java_ty)
            .into_parts()
            .0
    }

    pub fn hierarchy_subtype_policy(
        &self,
        subtype: &JavaType,
        supertype: &JavaType,
    ) -> HierarchySubtypePolicy {
        let result = self.reachable_hierarchy_edges_for_type_with_stats(subtype);
        let reaches = match (java_type_name(subtype), java_type_name(supertype)) {
            (Some(sub_name), Some(super_name)) if sub_name == super_name => true,
            (Some(sub_name), Some(super_name)) => hierarchy_edges_reach_with_platform(
                self.facts,
                sub_name,
                super_name,
                result.edges(),
            ),
            _ => false,
        };
        HierarchySubtypePolicy::new(reaches)
    }
}

fn indexed_hierarchy_reachability(
    facts: &FactSet,
    reachable_by_sub_name: &RefCell<HashMap<String, HierarchyReachabilityResult>>,
    java_ty: &JavaType,
) -> HierarchyReachabilityResult {
    let Some(sub_name) = java_type_name(java_ty) else {
        return HierarchyReachabilityResult {
            edges: Vec::new(),
            stats: WorklistStats::default(),
            diagnostics: Vec::new(),
        };
    };
    if let Some(reachable) = reachable_by_sub_name.borrow().get(sub_name).cloned() {
        return reachable;
    }
    let reachable = facts.reachable_hierarchy_edges_for_type_with_stats(java_ty);
    reachable_by_sub_name.borrow_mut().insert(sub_name.to_string(), reachable.clone());
    reachable
}

/// Extend recorded source edges through the shared JDK subtype authority. A
/// source definition or explicit user hierarchy overrides platform fallback.
/// Both indexed and direct queries use this exact boundary policy.
fn hierarchy_edges_reach_with_platform(
    facts: &FactSet,
    subtype: &str,
    supertype: &str,
    edges: &[HierarchyEdgeFact],
) -> bool {
    if edges.iter().any(|edge| edge.super_name == supertype) {
        return true;
    }
    // Most queries are entirely source-defined. Reject them before consulting
    // provenance indexes, and reuse the existing indexed override lookup for
    // the remaining platform boundary rather than rescanning all overrides.
    let mut candidates = std::iter::once(subtype)
        .chain(edges.iter().map(|edge| edge.super_name.as_str()))
        .filter(|name| crate::stdlib::is_known_java_platform_subtype(name, supertype));
    let Some(first) = candidates.next() else {
        return false;
    };
    let effective = crate::effective_facts::EffectiveFacts::new(facts);
    if !effective.allows_platform_hierarchy_fallback(supertype) {
        return false;
    }
    std::iter::once(first)
        .chain(candidates)
        .any(|name| effective.allows_platform_hierarchy_fallback(name))
}

fn external_method_name_aliases(method_name: &str) -> Rc<[String]> {
    thread_local! {
        static CACHE: std::cell::RefCell<HashMap<String, Rc<[String]>>> =
            std::cell::RefCell::new(HashMap::new());
    }
    if let Some(cached) = CACHE.with(|cache| cache.borrow().get(method_name).cloned()) {
        return cached;
    }
    let aliases = Rc::<[String]>::from(external_method_name_aliases_uncached(method_name));
    CACHE.with(|cache| {
        cache
            .borrow_mut()
            .insert(method_name.to_string(), aliases.clone())
    });
    aliases
}

fn external_method_name_aliases_uncached(method_name: &str) -> Vec<String> {
    let mut aliases = crate::java_naming::java_method_name_aliases(method_name);
    aliases.sort();
    aliases.dedup();
    aliases
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HierarchyReachabilityResult {
    edges: Vec<HierarchyEdgeFact>,
    stats: WorklistStats,
    diagnostics: Vec<HierarchyReachabilityDiagnostic>,
}

impl HierarchyReachabilityResult {
    pub fn edges(&self) -> &[HierarchyEdgeFact] {
        &self.edges
    }

    pub fn stats(&self) -> WorklistStats {
        self.stats
    }

    pub fn diagnostics(&self) -> &[HierarchyReachabilityDiagnostic] {
        &self.diagnostics
    }

    pub fn into_parts(
        self,
    ) -> (
        Vec<HierarchyEdgeFact>,
        WorklistStats,
        Vec<HierarchyReachabilityDiagnostic>,
    ) {
        (self.edges, self.stats, self.diagnostics)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HierarchySubtypePolicy {
    reaches: bool,
}

impl HierarchySubtypePolicy {
    pub fn new(reaches: bool) -> Self {
        Self { reaches }
    }

    pub fn reaches(&self) -> bool {
        self.reaches
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HierarchyReachabilityDiagnostic {
    code: &'static str,
    message: String,
}

impl HierarchyReachabilityDiagnostic {
    pub(crate) fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }

    pub fn code(&self) -> &'static str {
        self.code
    }

    pub fn message(&self) -> &str {
        &self.message
    }

    pub fn into_parts(self) -> (&'static str, String) {
        (self.code, self.message)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct TypeKey {
    type_name: String,
}

impl TypeKey {
    pub fn named(type_name: impl Into<String>) -> Self {
        Self {
            type_name: type_name.into(),
        }
    }

    pub fn as_str(&self) -> &str {
        &self.type_name
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct MemberName(String);

impl MemberName {
    pub fn named(member_name: impl Into<String>) -> Self {
        Self(member_name.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CallableKind {
    Method,
    Constructor,
    StaticField,
    InstanceField,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Staticness {
    Static,
    Instance,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum TypePattern {
    Exact(TypeKey),
    Erased(TypeKey),
    TypeParam(String),
    Any,
}

impl TypePattern {
    pub fn exact(type_name: impl Into<String>) -> Self {
        Self::Exact(TypeKey::named(type_name))
    }

    pub fn erased(type_name: impl Into<String>) -> Self {
        Self::Erased(TypeKey::named(type_name))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CallableKey {
    owner: TypeKey,
    member: MemberName,
    kind: CallableKind,
    staticness: Staticness,
    arity: usize,
    params: Vec<TypePattern>,
    generic_arity: Option<usize>,
}

impl CallableKey {
    pub fn owner_type(&self) -> &str {
        self.owner.as_str()
    }

    pub fn member_name(&self) -> &str {
        self.member.as_str()
    }

    pub fn kind(&self) -> CallableKind {
        self.kind
    }

    pub fn staticness(&self) -> Staticness {
        self.staticness
    }

    pub fn arity(&self) -> usize {
        self.arity
    }

    pub fn params(&self) -> &[TypePattern] {
        &self.params
    }

    pub fn generic_arity(&self) -> Option<usize> {
        self.generic_arity
    }

    pub(crate) fn with_owner_type(mut self, owner: impl Into<String>) -> Self {
        self.owner = TypeKey::named(owner);
        self
    }

    pub fn method(
        owner: impl Into<String>,
        method: impl Into<String>,
        staticness: Staticness,
        arity: usize,
    ) -> Self {
        Self {
            owner: TypeKey::named(owner),
            member: MemberName::named(method),
            kind: CallableKind::Method,
            staticness,
            arity,
            params: vec![TypePattern::Any; arity],
            generic_arity: None,
        }
    }

    pub fn resolved_method(
        call: &crate::java_ir::ResolvedCall,
        staticness: Staticness,
        arity: usize,
    ) -> Self {
        Self::method(
            call.declaring_type.clone(),
            call.rust_name.clone(),
            staticness,
            arity,
        )
    }

    pub fn method_with_params(
        owner: impl Into<String>,
        method: impl Into<String>,
        staticness: Staticness,
        params: Vec<TypePattern>,
    ) -> Self {
        let arity = params.len();
        Self {
            owner: TypeKey::named(owner),
            member: MemberName::named(method),
            kind: CallableKind::Method,
            staticness,
            arity,
            params,
            generic_arity: None,
        }
    }

    pub fn constructor(owner: impl Into<String>, params: Vec<TypePattern>) -> Self {
        let arity = params.len();
        Self {
            owner: TypeKey::named(owner),
            member: MemberName::named("<init>"),
            kind: CallableKind::Constructor,
            staticness: Staticness::Static,
            arity,
            params,
            generic_arity: None,
        }
    }

    pub fn resolved_constructor(
        constructor: &crate::java_ir::ResolvedConstructor,
        params: Vec<TypePattern>,
    ) -> Self {
        Self::constructor(constructor.declaring_type.clone(), params)
    }

    pub fn field(
        owner: impl Into<String>,
        field: impl Into<String>,
        kind: CallableKind,
        staticness: Staticness,
    ) -> Self {
        Self {
            owner: TypeKey::named(owner),
            member: MemberName::named(field),
            kind,
            staticness,
            arity: 0,
            params: Vec::new(),
            generic_arity: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct FieldKey {
    type_name: String,
    field_name: String,
}

impl FieldKey {
    pub fn named(type_name: impl Into<String>, field_name: impl Into<String>) -> Self {
        Self {
            type_name: type_name.into(),
            field_name: field_name.into(),
        }
    }

    pub fn source_field(ty: &crate::java_ir::TypeDecl, field: &crate::java_ir::FieldDecl) -> Self {
        Self::named(ty.name.clone(), field.name.clone())
    }

    pub fn type_name(&self) -> &str {
        &self.type_name
    }

    pub fn field_name(&self) -> &str {
        &self.field_name
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct MethodKey {
    type_name: String,
    method_name: String,
}

impl MethodKey {
    pub fn named(type_name: impl Into<String>, method_name: impl Into<String>) -> Self {
        Self {
            type_name: type_name.into(),
            method_name: method_name.into(),
        }
    }

    pub fn source_method(
        ty: &crate::java_ir::TypeDecl,
        method: &crate::java_ir::MethodDecl,
    ) -> Self {
        Self::named(ty.name.clone(), method.name.clone())
    }

    pub(crate) fn with_method_name(&self, method_name: impl Into<String>) -> Self {
        Self::named(self.type_name.clone(), method_name)
    }

    pub fn type_name(&self) -> &str {
        &self.type_name
    }

    pub fn method_name(&self) -> &str {
        &self.method_name
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ConstructorKey {
    type_name: String,
    rust_name: String,
}

impl ConstructorKey {
    pub fn named(type_name: impl Into<String>, rust_name: impl Into<String>) -> Self {
        Self {
            type_name: type_name.into(),
            rust_name: rust_name.into(),
        }
    }

    pub fn type_name(&self) -> &str {
        &self.type_name
    }

    pub fn rust_name(&self) -> &str {
        &self.rust_name
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NullabilityState {
    DefinitelyNonNull,
    MaybeNull,
    DefinitelyNull,
    Unknown,
}

pub(crate) fn external_parameter_nullability_policy(state: NullabilityState) -> NullabilityState {
    // External parameter slots are required unless a fact provides positive
    // nullable evidence. Future injected facts should enter before this policy.
    match state {
        NullabilityState::Unknown => NullabilityState::DefinitelyNonNull,
        explicit => explicit,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldNullabilityProvenance {
    ConstructorAssignments,
    FieldInitializer,
    MethodAssignment,
    ExternalOverride,
    ExternalLibraryPack,
    ConservativeFallback,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldNullabilityFact {
    pub field: FieldKey,
    pub state: NullabilityState,
    pub provenance: FieldNullabilityProvenance,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrivialAccessorKind {
    Getter {
        field: FieldKey,
    },
    Setter {
        field: FieldKey,
        param_name: String,
        fluent: bool,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccessorInlinePolicy {
    PreserveApi,
    InlineCandidate,
    AnalyzeOnly,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrivialAccessorFact {
    pub method: MethodKey,
    pub kind: TrivialAccessorKind,
    pub inline_policy: AccessorInlinePolicy,
    pub provenance: FactProvenance,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReceiverMutabilityFact {
    ReadOnly,
    MutatesReceiver,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExternalApiRole {
    Getter,
    BooleanGetter,
    Setter,
    Mutator,
    FluentMutator,
    SideEffect,
    IndexedGetter,
    IndexedSetter,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExternalApiEffectFact {
    pub method_name: String,
    pub receiver_type: Option<String>,
    pub arg_count: Option<usize>,
    pub parameter_patterns: Option<Vec<TypePattern>>,
    pub role: ExternalApiRole,
    pub receiver_mutability: ReceiverMutabilityFact,
    pub return_type: Option<JavaType>,
    pub return_nullability: NullabilityState,
    pub thrown: Vec<JavaType>,
    pub provenance: FactProvenance,
}

impl ExternalApiEffectFact {
    pub fn callable_key(&self) -> Option<CallableKey> {
        let arg_count = self.arg_count?;
        let params = self
            .parameter_patterns
            .clone()
            .unwrap_or_else(|| vec![TypePattern::Any; arg_count]);
        if params.len() != arg_count {
            return None;
        }
        Some(CallableKey::method_with_params(
            self.receiver_type.clone()?,
            self.method_name.clone(),
            Staticness::Unknown,
            params,
        ))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExternalArgumentAliasPolicy {
    Unknown,
    NoAlias,
    Borrowed,
    Escapes,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExternalApiArgumentEffectFact {
    /// Optional runtime function returning the message for a null required ABI
    /// argument. Kept on the selected contract so overrides replace it too.
    pub null_message_function: Option<String>,
    pub method_name: String,
    pub receiver_type: Option<String>,
    pub arg_count: Option<usize>,
    pub parameter_index: usize,
    pub parameter_type: Option<JavaType>,
    pub parameter_nullability: NullabilityState,
    pub argument_mutability: ReceiverMutabilityFact,
    pub alias_policy: ExternalArgumentAliasPolicy,
    pub provenance: FactProvenance,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExternalFfiHandoverFact {
    pub method_name: String,
    pub receiver_type: Option<String>,
    pub slot: ExternalFfiHandoverSlot,
    pub parameter_type: Option<JavaType>,
    pub provenance: FactProvenance,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExternalFfiHandoverSlot {
    Receiver,
    Argument { parameter_index: usize },
}

impl ExternalApiArgumentEffectFact {
    pub fn callable_key(&self) -> Option<CallableKey> {
        Some(CallableKey::method(
            self.receiver_type.clone()?,
            self.method_name.clone(),
            Staticness::Unknown,
            self.arg_count.unwrap_or(self.parameter_index + 1),
        ))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExternalConstructorArgumentEffectFact {
    pub type_name: String,
    pub arg_count: usize,
    pub parameter_index: usize,
    pub parameter_type: Option<JavaType>,
    pub parameter_nullability: NullabilityState,
    pub argument_mutability: ReceiverMutabilityFact,
    pub alias_policy: ExternalArgumentAliasPolicy,
    pub provenance: FactProvenance,
}

impl ExternalConstructorArgumentEffectFact {
    pub fn callable_key(&self) -> CallableKey {
        CallableKey::constructor(
            self.type_name.clone(),
            vec![TypePattern::Any; self.arg_count],
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ExternalConversionAdapterKind {
    Into,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExternalConversionAdapterFact {
    pub from_type: String,
    pub to_type: String,
    pub kind: ExternalConversionAdapterKind,
    pub provenance: FactProvenance,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExternalCrateApiMappingFact {
    pub receiver_type: String,
    pub method_name: String,
    pub arg_count: Option<usize>,
    pub rust_name: String,
    pub provenance: FactProvenance,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExternalCrateTypeMappingFact {
    pub type_name: String,
    pub rust_type_name: String,
    /// Inherent method comparing clone-stable Java allocation identities.
    pub reference_identity_method: Option<String>,
    pub provenance: FactProvenance,
}

/// The declared Java Object-operation return channel. Method spelling supplies
/// no evidence of fallibility; omitted legacy manifest fields mean Value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExternalOriginalOperationAbi {
    Value,
    JavaResult,
}

/// Explicit provider exports; Clone and identity comparison alone never mint
/// this capability. Consumers must replay the exact selected mapping and ABI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExternalOriginalReferenceProviderFact {
    pub pack_name: String,
    pub type_name: String,
    pub rust_target: String,
    pub rust_type_name: String,
    pub string_abi: ExternalStringAbi,
    pub original: String,
    pub identity: String,
    pub equals: String,
    pub hash: String,
    pub equals_abi: ExternalOriginalOperationAbi,
    pub hash_abi: ExternalOriginalOperationAbi,
    pub text: String,
    pub class: String,
    /// Returns the complete transitive Java ancestry of the ACTUAL provider
    /// owner (not only direct parents). This grants no finality or methods.
    pub parents: String,
    /// A separate positive synchronized original-owner operation. Its emitted
    /// caller must still check the actual physical Send + Sync bounds.
    pub sync_original: Option<String>,
    /// Positive invocation facet, separate from runtime Number ancestry.
    /// None means no operation permission, never proof of non-membership.
    pub number: Option<ExternalOriginalNumberOperations>,
    pub provenance: FactProvenance,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExternalOriginalNumberOperations {
    pub int: String,
    pub long: String,
    pub float: String,
    pub double: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExternalCrateConstructorMappingFact {
    pub pack_name: Option<String>,
    pub type_name: String,
    pub arg_count: usize,
    pub rust_type_name: Option<String>,
    pub rust_name: String,
    pub provenance: FactProvenance,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReceiverAbi {
    FreeFunction,
    AssociatedFunction,
    BorrowedSelf,
    MutBorrowedSelf,
    OwnedSelf,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FacadeSlot {
    Owned,
    Borrowed,
    /// Borrow the complete current physical argument, including nullability.
    /// Argument-only ABI; never projects array/string content.
    BorrowedCarrier,
    MutBorrowed,
    Index,
    Optional(Box<FacadeSlot>),
    Slice(Box<FacadeSlot>),
    DynTrait(String),
    CrateHandle(String),
}

impl FacadeSlot {
    pub fn contains_shared_borrow(&self) -> bool {
        match self {
            FacadeSlot::Borrowed | FacadeSlot::BorrowedCarrier => true,
            FacadeSlot::Optional(inner) | FacadeSlot::Slice(inner) => {
                inner.contains_shared_borrow()
            }
            FacadeSlot::Owned
            | FacadeSlot::Index
            | FacadeSlot::MutBorrowed
            | FacadeSlot::DynTrait(_)
            | FacadeSlot::CrateHandle(_) => false,
        }
    }

    pub fn contains_mut_borrow(&self) -> bool {
        match self {
            FacadeSlot::MutBorrowed => true,
            FacadeSlot::Optional(inner) | FacadeSlot::Slice(inner) => inner.contains_mut_borrow(),
            FacadeSlot::Owned
            | FacadeSlot::Index
            | FacadeSlot::Borrowed
            | FacadeSlot::BorrowedCarrier
            | FacadeSlot::DynTrait(_)
            | FacadeSlot::CrateHandle(_) => false,
        }
    }
}

pub fn facade_slot_for_rust_type(ty: &str) -> FacadeSlot {
    let ty = ty.trim();
    if ty == "usize" {
        return FacadeSlot::Index;
    }
    if let Some(inner) = crate::types::raw_rust_option_inner(ty) {
        return FacadeSlot::Optional(Box::new(facade_slot_for_rust_type(inner)));
    }
    if let Some(inner) = ty.strip_prefix("&mut ") {
        if let Some(slice) = inner.strip_prefix('[').and_then(|ty| ty.strip_suffix(']')) {
            return FacadeSlot::Slice(Box::new(facade_slot_for_rust_type(&format!(
                "&mut {slice}"
            ))));
        }
        return FacadeSlot::MutBorrowed;
    }
    if let Some(inner) = ty.strip_prefix('&') {
        let inner = inner.trim();
        if let Some(slice) = inner.strip_prefix('[').and_then(|ty| ty.strip_suffix(']')) {
            return FacadeSlot::Slice(Box::new(facade_slot_for_rust_type(slice)));
        }
        return FacadeSlot::Borrowed;
    }
    if let Some(trait_name) = crate::types::raw_rust_box_dyn_trait(ty) {
        return FacadeSlot::DynTrait(trait_name.to_string());
    }
    if rust_type_is_crate_handle(ty) {
        return FacadeSlot::CrateHandle(ty.to_string());
    }
    FacadeSlot::Owned
}

fn rust_type_is_crate_handle(ty: &str) -> bool {
    ty.contains("::")
        && !ty.starts_with("std::")
        && !ty.starts_with("core::")
        && !ty.starts_with("alloc::")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResultAbi {
    Plain,
    ResultWrapped,
    OptionWrapped,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BorrowSource {
    Receiver,
    Argument(usize),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BorrowedReturnRecovery {
    Clone,
    ToPathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FacadeAbiFact {
    pub key: CallableKey,
    pub rust_path: String,
    pub receiver: ReceiverAbi,
    pub args: Vec<FacadeSlot>,
    pub return_slot: FacadeSlot,
    pub result: ResultAbi,
    pub borrow_source: Option<BorrowSource>,
    pub borrowed_return_recovery: Option<BorrowedReturnRecovery>,
    pub provenance: FactProvenance,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NativeReturnAllocationContract {
    /// A provider override with another Rust ABI must select its own layout.
    pub rust_path: String,
    pub allocations: Vec<(Vec<usize>, crate::storage_strategy::StoragePlacement)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NativeArgumentAllocationContract {
    /// The selected provider owns physical parameter layout, independently
    /// of Java nullability and of a different provider's result contract.
    pub rust_path: String,
    pub arguments: Vec<(usize, Vec<usize>, crate::storage_strategy::StoragePlacement)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NativeRetainedInputContract {
    pub rust_path: String,
    /// Argument index, argument path, result path.
    pub inputs: Vec<(usize, Vec<usize>, Vec<usize>)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExternalRustResultFact {
    pub receiver_type: Option<String>,
    pub method_name: String,
    pub arg_count: Option<usize>,
    pub returns_result: bool,
    pub provenance: FactProvenance,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExternalRustReturnTypeFact {
    pub receiver_type: Option<String>,
    pub method_name: String,
    pub arg_count: Option<usize>,
    pub rust_type_name: String,
    pub return_slot: FacadeSlot,
    pub borrowed_return_recovery: Option<BorrowedReturnRecovery>,
    pub provenance: FactProvenance,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExternalConstructorRustResultFact {
    pub type_name: String,
    pub arg_count: usize,
    pub returns_result: bool,
    pub provenance: FactProvenance,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ExternalLibraryMode {
    ExternalFactModel,
    RustCrateMapping,
    FfiBoundary,
    ConservativeBoundary,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ExternalApiCoverage {
    Declared,
    Conservative,
    Semantic,
    Mapped,
    Unsupported,
}

/// Physical Rust ABI for Java String values crossing a mapped pack boundary.
/// UTF-16 uses owned Vec<u16> values; Java null remains the ordinary Option.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ExternalStringAbi {
    #[default]
    Utf8,
    Utf16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExternalLibraryPackFact {
    pub pack_name: String,
    pub package_prefix: String,
    pub mode: ExternalLibraryMode,
    pub coverage: ExternalApiCoverage,
    pub rust_target: Option<String>,
    pub string_abi: ExternalStringAbi,
    pub provenance: FactProvenance,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnsupportedExternalApiFact {
    pub pack_name: String,
    pub receiver_type: String,
    pub method_name: String,
    pub reason: String,
    pub provenance: FactProvenance,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnsupportedExternalConstructorFact {
    pub pack_name: String,
    pub type_name: String,
    pub arg_count: usize,
    pub reason: String,
    pub provenance: FactProvenance,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnsupportedExternalFieldFact {
    pub pack_name: String,
    pub field: FieldKey,
    pub reason: String,
    pub provenance: FactProvenance,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExternalConstructorFact {
    pub type_name: String,
    pub arg_types: Vec<JavaType>,
    pub provenance: FactProvenance,
}

impl ExternalConstructorFact {
    pub fn callable_key(&self) -> CallableKey {
        CallableKey::constructor(
            self.type_name.clone(),
            self.arg_types
                .iter()
                .map(external_type_pattern_for_java_type)
                .collect(),
        )
    }
}

fn external_type_pattern_for_java_type(ty: &JavaType) -> TypePattern {
    match ty {
        JavaType::Nullable(inner) => external_type_pattern_for_java_type(inner),
        JavaType::Named { name, .. } => TypePattern::erased(name.clone()),
        JavaType::Primitive(primitive) => {
            TypePattern::exact(format!("{primitive:?}").to_ascii_lowercase())
        }
        JavaType::String => TypePattern::exact("String"),
        JavaType::Array(element) => TypePattern::erased(format!(
            "{}[]",
            external_type_pattern_key_for_java_type(element)
        )),
        JavaType::Intersection(bounds) => bounds
            .first()
            .map(external_type_pattern_for_java_type)
            .unwrap_or(TypePattern::Any),
        JavaType::Unknown(_) | JavaType::Wildcard(_) | JavaType::Void => TypePattern::Any,
    }
}

fn external_type_pattern_key_for_java_type(ty: &JavaType) -> String {
    match ty {
        JavaType::Nullable(inner) => external_type_pattern_key_for_java_type(inner),
        JavaType::Named { name, .. } | JavaType::Unknown(name) => name.clone(),
        JavaType::Primitive(primitive) => format!("{primitive:?}").to_ascii_lowercase(),
        JavaType::String => "String".to_string(),
        JavaType::Array(element) => {
            format!("{}[]", external_type_pattern_key_for_java_type(element))
        }
        JavaType::Intersection(bounds) => bounds
            .first()
            .map(external_type_pattern_key_for_java_type)
            .unwrap_or_else(|| "Object".to_string()),
        JavaType::Wildcard(_) => "Object".to_string(),
        JavaType::Void => "void".to_string(),
    }
}

pub fn type_pattern_for_external_java_type(ty: &JavaType) -> TypePattern {
    external_type_pattern_for_java_type(ty)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ExternalFieldKind {
    Unknown,
    InstanceField,
    StaticFinal,
    EnumVariant,
    NestedType,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExternalFieldFact {
    pub field: FieldKey,
    pub field_type: Option<JavaType>,
    pub field_kind: ExternalFieldKind,
    pub provenance: FactProvenance,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExternalFieldValueFact {
    pub field: FieldKey,
    pub rust_value: String,
    pub provenance: FactProvenance,
}

impl ExternalFieldFact {
    pub fn callable_key(&self) -> CallableKey {
        let (kind, staticness) = match self.field_kind {
            ExternalFieldKind::EnumVariant
            | ExternalFieldKind::NestedType
            | ExternalFieldKind::StaticFinal => (CallableKind::StaticField, Staticness::Static),
            ExternalFieldKind::InstanceField => (CallableKind::InstanceField, Staticness::Instance),
            ExternalFieldKind::Unknown => (CallableKind::InstanceField, Staticness::Unknown),
        };
        CallableKey::field(
            self.field.type_name.clone(),
            self.field.field_name.clone(),
            kind,
            staticness,
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MethodEffectFact {
    pub method: MethodKey,
    pub receiver_mutability: ReceiverMutabilityFact,
    pub return_nullability: NullabilityState,
    pub thrown: Vec<JavaType>,
    pub provenance: FactProvenance,
}

fn join_method_receiver_mutability<'a>(
    effects: impl IntoIterator<Item = &'a MethodEffectFact>,
) -> Option<ReceiverMutabilityFact> {
    let mut inferred = None;
    let mut user_override = None;
    for effect in effects {
        if effect.provenance == FactProvenance::UserOverride {
            user_override = Some(effect.receiver_mutability);
            continue;
        }
        inferred = Some(match (inferred, effect.receiver_mutability) {
            (Some(ReceiverMutabilityFact::MutatesReceiver), _)
            | (_, ReceiverMutabilityFact::MutatesReceiver) => {
                ReceiverMutabilityFact::MutatesReceiver
            }
            (Some(ReceiverMutabilityFact::ReadOnly), _) | (_, ReceiverMutabilityFact::ReadOnly) => {
                ReceiverMutabilityFact::ReadOnly
            }
            _ => ReceiverMutabilityFact::Unknown,
        });
    }
    user_override.or(inferred)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceEqualsOverrideFact {
    pub type_name: String,
    pub provenance: FactProvenance,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecursionKind {
    Direct,
    Mutual,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecursionFact {
    pub method: MethodKey,
    pub calls: MethodKey,
    pub kind: RecursionKind,
    pub provenance: FactProvenance,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConstructorRecursionFact {
    pub constructor: ConstructorKey,
    pub calls: ConstructorKey,
    pub kind: RecursionKind,
    pub provenance: FactProvenance,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ControlFlowFactKind {
    AssignmentInCondition,
    TailRecursiveSelfCall,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ControlFlowFact {
    pub method: MethodKey,
    pub kind: ControlFlowFactKind,
    pub provenance: FactProvenance,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum UnresolvedTargetKind {
    MethodCall,
    ConstructorCall,
    ConstructorDelegation,
    FieldAccess,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnresolvedTargetFact {
    pub enclosing_type: String,
    pub enclosing_member: Option<String>,
    pub kind: UnresolvedTargetKind,
    pub target_name: String,
    pub receiver_type: Option<JavaType>,
    pub arg_types: Vec<JavaType>,
    pub is_anonymous_class: bool,
    pub provenance: FactProvenance,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DispatchRequirementKind {
    NeedsSubtypeDispatch,
    NeedsClosedRuntimeCaseSplit,
    NeedsInstanceof,
    NeedsDowncast,
    NeedsOwnedPolymorphicStorage,
    NeedsBorrowedTraitView,
    NeedsPublicExtensibleApi,
    RejectTraitObject,
    NeedsUnknownRuntimeObject,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DispatchRequirementFact {
    pub type_name: String,
    pub requirement: DispatchRequirementKind,
    pub provenance: FactProvenance,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExceptionKind {
    Checked,
    Unchecked,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExceptionFact {
    pub type_name: String,
    /// Original Java binary name, before source flattening or Rust renaming.
    pub binary_name: Option<String>,
    pub kind: ExceptionKind,
    pub provenance: FactProvenance,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatchFact {
    pub method: MethodKey,
    pub clause_index: usize,
    pub types: Vec<JavaType>,
    pub assignable_from: Vec<JavaType>,
    pub provenance: FactProvenance,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HierarchyOverride {
    pub type_name: String,
    pub strategy: HierarchyStrategy,
    pub provenance: FactProvenance,
}

impl HierarchyOverride {
    /// Whether this representation is only a fallback when no parsed source
    /// definition is available. Keep planning and effective fact lookup on the
    /// same precedence policy; explicit user overrides remain authoritative.
    pub(crate) fn is_source_fallback(&self) -> bool {
        matches!(
            self.provenance,
            FactProvenance::ExternalLibraryPack | FactProvenance::BuiltinExternalModel
        ) || (self.provenance != FactProvenance::UserOverride
            && matches!(self.strategy, HierarchyStrategy::ErasedObject))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HierarchyStrategy {
    ConcreteStruct,
    ClosedEnum {
        enum_name: String,
        variants: Vec<String>,
    },
    DynTrait {
        trait_name: String,
    },
    ErasedObject,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypeCapabilityOverride {
    pub type_name: String,
    pub copy: Option<bool>,
    pub clone: Option<bool>,
    pub string_like: Option<bool>,
    pub sequence_like: Option<JavaType>,
    pub implements: Vec<JavaType>,
    pub extends: Option<JavaType>,
    pub final_type: Option<bool>,
    pub object_safe_trait: Option<bool>,
    pub provenance: FactProvenance,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FactDiagnostic {
    code: &'static str,
    message: String,
}

impl FactDiagnostic {
    pub fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }

    pub fn code(&self) -> &'static str {
        self.code
    }

    pub fn message(&self) -> &str {
        &self.message
    }

    pub fn into_parts(self) -> (&'static str, String) {
        (self.code, self.message)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct HierarchyEdgeFact {
    pub super_name: String,
    pub sub_name: String,
}

/// A boxed adapter generated from a source interface's instantiated ancestry.
/// Unlike a name-only hierarchy edge, this preserves the generic ABI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceInterfaceUpcastFact {
    pub source_type: JavaType,
    pub target_type: JavaType,
    pub type_params: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClosedHierarchyFact {
    pub type_name: String,
    pub closed: bool,
    pub provenance: FactProvenance,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SealedPermitsFact {
    pub type_name: String,
    pub permitted_subtypes: Vec<String>,
    pub provenance: FactProvenance,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObjectSafetyFact {
    pub type_name: String,
    pub object_safe: bool,
    pub violations: Vec<ObjectSafetyViolation>,
    pub provenance: FactProvenance,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GenericParameterVarianceFact {
    pub type_name: String,
    pub parameter_index: usize,
    pub consumed: bool,
    pub produced: bool,
    pub provenance: FactProvenance,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ObjectSafetyViolation {
    ExplicitNonObjectSafeFact {
        provenance: FactProvenance,
    },
    StaticMethod {
        method_name: String,
    },
    SelfReferentialReturn {
        method_name: String,
    },
    NestedSelfReferentialReturn {
        method_name: String,
    },
    SelfReferentialParameter {
        method_name: String,
        param_name: String,
    },
    NestedSelfReferentialParameter {
        method_name: String,
        param_name: String,
    },
    FieldMember {
        field_name: String,
    },
    ConstructorMember,
    UnsupportedMember,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FactProvenance {
    ParsedSource,
    BuiltinExternalModel,
    ExternalLibraryPack,
    CorpusAnalysis,
    UserOverride,
    ConservativeFallback,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OwnedRecoveryCapability {
    Copy,
    ExplicitClone { java_ty: JavaType },
    CloneBoxAdapter { java_ty: JavaType },
    FactoryCopy { java_ty: JavaType },
    ImmutableSharedHandle { java_ty: JavaType },
    FacadeOwnedExternalHandle { java_ty: JavaType },
    FfiOwnedHandle { java_ty: JavaType },
    ConservativeClone,
    NonCloneable,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnedRecoveryCapabilityFact {
    pub type_name: String,
    pub capability: OwnedRecoveryCapability,
    pub provenance: FactProvenance,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NodeId(pub usize);

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CaptureFacts {
    pub owners: Vec<CaptureOwner>,
    pub outer_field_plans: Vec<OuterFieldCapturePlan>,
    pub has_lifetime_observers: bool,
}

/// Source-proven environment reduction; storage is admitted after solving.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OuterFieldCapturePlan {
    pub inner_type: String,
    pub outer_type: String,
    pub fields: Vec<OuterCapturedField>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OuterCapturedField {
    pub key: FieldKey,
    pub rust_name: String,
    pub java_ty: JavaType,
}

impl CaptureFacts {
    pub(crate) fn outer_field_plan(&self, type_name: &str) -> Option<&OuterFieldCapturePlan> {
        if self.has_lifetime_observers {
            return None;
        }
        let key = crate::stdlib::canonical_external_receiver_type_key(type_name);
        let mut plans = self.outer_field_plans.iter().filter(|plan| {
            crate::stdlib::canonical_external_receiver_type_key(&plan.inner_type) == key
        });
        let plan = plans.next()?;
        plans.all(|other| other == plan).then_some(plan)
    }
    pub fn outer_this_capture_for_type(&self, type_name: &str) -> Option<&Capture> {
        self.owners
            .iter()
            .filter(|owner| owner.kind == CaptureOwnerKind::InnerClass)
            .filter(|owner| {
                owner.name.as_deref().is_some_and(|name| {
                    crate::stdlib::canonical_external_receiver_type_key(name)
                        == crate::stdlib::canonical_external_receiver_type_key(type_name)
                }) || owner.target_type.as_ref().is_some_and(|target| {
                    java_type_name(target).is_some_and(|target_name| {
                        crate::stdlib::canonical_external_receiver_type_key(target_name)
                            == crate::stdlib::canonical_external_receiver_type_key(type_name)
                    })
                })
            })
            .flat_map(|owner| owner.captures.iter())
            .find(|capture| capture.source == CaptureSource::OuterThis)
    }

    pub fn outer_this_type_for_type(&self, type_name: &str) -> Option<&str> {
        let capture = self.outer_this_capture_for_type(type_name)?;
        java_type_name(&capture.ty)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CaptureOwner {
    pub id: NodeId,
    pub kind: CaptureOwnerKind,
    pub name: Option<String>,
    pub target_type: Option<JavaType>,
    pub origin: CaptureOrigin,
    pub captures: Vec<Capture>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaptureOwnerKind {
    Lambda,
    MethodReference,
    LocalClass,
    AnonymousClass,
    InnerClass,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum CaptureOrigin {
    Method {
        type_name: String,
        method_name: String,
    },
    Constructor {
        type_name: String,
    },
    Type {
        type_name: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Capture {
    /// Resolver declaration identity; external capture facts may omit it.
    pub binding: Option<crate::binding_id::BindingId>,
    pub name: String,
    pub source: CaptureSource,
    pub ty: JavaType,
    pub effectively_final: bool,
    pub mutable_after_capture: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CaptureSource {
    Local,
    Parameter,
    ThisField,
    /// A lambda or bound reference retains its lexical Java receiver, not a
    /// snapshot of that receiver's current fields.
    This,
    OuterThis,
}

impl FactSet {
    pub(crate) fn exception_binary_name_for<'a>(&'a self, name: &'a str) -> &'a str {
        self.exception_facts
            .iter()
            .find(|fact| fact.type_name == name && fact.binary_name.is_some())
            .and_then(|fact| fact.binary_name.as_deref())
            .unwrap_or(name)
    }

    pub fn external_lookup_index(&self) -> ExternalFactLookupIndex<'_> {
        ExternalFactLookupIndex::new(self)
    }

    pub fn hierarchy_lookup_index(&self) -> HierarchyFactLookupIndex<'_> {
        HierarchyFactLookupIndex::new(self)
    }

    /// How values of `type_name` are held. `Value` for anything unknown, so a
    /// caller cannot mistake "not analysed" for "shared".
    pub fn storage_strategy_for(
        &self,
        type_name: &str,
    ) -> crate::storage_strategy::StorageStrategy {
        self.storage_strategies.strategy(type_name)
    }

    /// Where values of `type_name` live; see
    /// [`crate::storage_strategy::StoragePlacement`].
    pub fn storage_placement_for(
        &self,
        type_name: &str,
    ) -> crate::storage_strategy::StoragePlacement {
        self.storage_strategies.placement(type_name)
    }

    /// Which pointer `type_name`'s shared handle must be; see
    /// [`crate::storage_strategy::SharedHandle`].
    pub fn shared_handle_for(&self, type_name: &str) -> crate::storage_strategy::SharedHandle {
        self.storage_strategies.handle(type_name)
    }

    pub fn constructor_self_escapes_for(&self, type_name: &str) -> bool {
        self.storage_strategies
            .facts(type_name)
            .is_some_and(|facts| facts.constructor_self_escapes())
    }

    pub(crate) fn invalidate_source_interface_projection_catalog(&mut self) {
        self.source_interface_projection_plans.clear();
        self.source_interface_projection_context=None;
    }

    pub fn extend_from(&mut self, other: FactSet) {
        // Default/library additions cannot erase explicit deployment setup.
        // There is currently one supported profile, so two selected values
        // necessarily agree; distinct future profiles need conflict handling.
        self.native_process_launch_profile = self.native_process_launch_profile
            .or(other.native_process_launch_profile);
        self.native_executable_class_profile = self.native_executable_class_profile
            .or(other.native_executable_class_profile);
        // Never union binding receipts from different original environments.
        // Plain stdlib/derived fact additions have no independent source
        // universe; public translation entries validate the complete inputs.
        match (&self.original_raw_collection_context,&other.original_raw_collection_context) {
            (Some(left),Some(right)) if !left.same_universe(right)=>self.original_raw_collection_context=None,
            (None,Some(right))=>self.original_raw_collection_context=Some(right.clone()),
            _=>{},
        }
        match (&self.original_object_equals_context,&other.original_object_equals_context) {
            (Some(left),Some(right)) if !left.same_universe(right)=>self.original_object_equals_context=None,
            (None,Some(right))=>self.original_object_equals_context=Some(right.clone()),
            _=>{},
        }
        match (&self.original_object_hash_context,&other.original_object_hash_context) {
            (Some(left),Some(right)) if !left.same_universe(right)=>self.original_object_hash_context=None,
            (None,Some(right))=>self.original_object_hash_context=Some(right.clone()),
            _=>{},
        }
        match (&self.original_anonymous_class_context,&other.original_anonymous_class_context) {
            (Some(left),Some(right)) if !left.same_universe(right)=>self.original_anonymous_class_context=None,
            (None,Some(right))=>self.original_anonymous_class_context=Some(right.clone()),
            _=>{},
        }
        // Either fact universe can be partial; no union of published proofs.
        self.invalidate_source_interface_projection_catalog();
        self.native_charset_base_layouts.extend_from(other.native_charset_base_layouts);
        self.native_hash_map_parent_layouts.extend_from(other.native_hash_map_parent_layouts);
        self.native_array_list_parent_layouts.extend_from(other.native_array_list_parent_layouts);
        self.native_gzip_bases.extend_from(other.native_gzip_bases);
        self.native_checked_tree_map_fields.extend_from(other.native_checked_tree_map_fields);
        self.native_generic_field_object.extend_from(other.native_generic_field_object);
        self.native_generic_field_comparable.extend_from(other.native_generic_field_comparable);
        self.source_spliterator_ancestry.extend_from(other.source_spliterator_ancestry);
        self.disable_builtin_external_packs |= other.disable_builtin_external_packs;
        self.java_string_identity_representation |= other.java_string_identity_representation;
        self.storage_strategies
            .extend_from(other.storage_strategies);
        self.source_hierarchy_carrier_variants
            .extend(other.source_hierarchy_carrier_variants);
        self.notes.extend(other.notes);
        self.captures.owners.extend(other.captures.owners);
        self.captures
            .outer_field_plans
            .extend(other.captures.outer_field_plans);
        self.captures.has_lifetime_observers |= other.captures.has_lifetime_observers;
        self.hierarchy_overrides.extend(other.hierarchy_overrides);
        self.closed_hierarchy_facts
            .extend(other.closed_hierarchy_facts);
        self.sealed_permits_facts.extend(other.sealed_permits_facts);
        self.object_safety_facts.extend(other.object_safety_facts);
        self.source_interface_upcast_facts
            .extend(other.source_interface_upcast_facts);
        self.generic_parameter_variance_facts
            .extend(other.generic_parameter_variance_facts);
        self.type_capability_overrides
            .extend(other.type_capability_overrides);
        self.owned_recovery_capability_facts
            .extend(other.owned_recovery_capability_facts);
        self.field_nullability_facts
            .extend(other.field_nullability_facts);
        self.trivial_accessor_facts
            .extend(other.trivial_accessor_facts);
        self.external_api_effect_facts
            .extend(other.external_api_effect_facts);
        self.external_api_argument_effect_facts
            .extend(other.external_api_argument_effect_facts);
        self.external_ffi_handover_facts
            .extend(other.external_ffi_handover_facts);
        self.external_constructor_argument_effect_facts
            .extend(other.external_constructor_argument_effect_facts);
        self.external_conversion_adapter_facts
            .extend(other.external_conversion_adapter_facts);
        self.external_crate_api_mapping_facts
            .extend(other.external_crate_api_mapping_facts);
        self.external_crate_type_mapping_facts
            .extend(other.external_crate_type_mapping_facts);
        self.external_original_reference_provider_facts
            .extend(other.external_original_reference_provider_facts);
        self.external_crate_constructor_mapping_facts
            .extend(other.external_crate_constructor_mapping_facts);
        self.facade_abi_facts.extend(other.facade_abi_facts);
        self.native_return_allocations
            .extend(other.native_return_allocations);
        self.native_argument_allocations
            .extend(other.native_argument_allocations);
        self.native_retained_inputs.extend(other.native_retained_inputs);
        self.external_rust_result_facts
            .extend(other.external_rust_result_facts);
        self.external_rust_return_type_facts
            .extend(other.external_rust_return_type_facts);
        self.external_constructor_rust_result_facts
            .extend(other.external_constructor_rust_result_facts);
        self.external_constructor_facts
            .extend(other.external_constructor_facts);
        self.external_field_facts.extend(other.external_field_facts);
        self.external_field_value_facts
            .extend(other.external_field_value_facts);
        self.source_equals_override_facts
            .extend(other.source_equals_override_facts);
        self.method_effect_facts.extend(other.method_effect_facts);
        self.recursion_facts.extend(other.recursion_facts);
        self.constructor_recursion_facts
            .extend(other.constructor_recursion_facts);
        self.control_flow_facts.extend(other.control_flow_facts);
        self.unresolved_target_facts
            .extend(other.unresolved_target_facts);
        self.dispatch_requirement_facts
            .extend(other.dispatch_requirement_facts);
        self.exception_facts.extend(other.exception_facts);
        self.catch_facts.extend(other.catch_facts);
        self.external_library_packs
            .extend(other.external_library_packs);
        self.unsupported_external_api_facts
            .extend(other.unsupported_external_api_facts);
        self.unsupported_external_constructor_facts
            .extend(other.unsupported_external_constructor_facts);
        self.unsupported_external_field_facts
            .extend(other.unsupported_external_field_facts);
    }

    pub fn field_nullability_for(
        &self,
        type_name: &str,
        field_name: &str,
    ) -> Option<NullabilityState> {
        let direct = |fact: &&FieldNullabilityFact| {
            external_type_name_directly_matches(&fact.field.type_name, type_name)
                && external_field_name_matches(&fact.field.field_name, field_name)
        };
        self.field_nullability_facts
            .iter()
            .rev()
            .find(|fact| {
                direct(fact) && fact.provenance == FieldNullabilityProvenance::ExternalOverride
            })
            .or_else(|| {
                self.field_nullability_facts
                    .iter()
                    .rev()
                    .find(|fact| direct(fact))
            })
            .or_else(|| {
                if field_nullability_simple_owner_alias_is_ambiguous(
                    &self.field_nullability_facts,
                    type_name,
                    field_name,
                ) {
                    return None;
                }
                self.field_nullability_facts.iter().rev().find(|fact| {
                    external_type_name_matches(&fact.field.type_name, type_name)
                        && external_field_name_matches(&fact.field.field_name, field_name)
                        && fact.provenance == FieldNullabilityProvenance::ExternalOverride
                })
            })
            .or_else(|| {
                if field_nullability_simple_owner_alias_is_ambiguous(
                    &self.field_nullability_facts,
                    type_name,
                    field_name,
                ) {
                    return None;
                }
                self.field_nullability_facts.iter().rev().find(|fact| {
                    external_type_name_matches(&fact.field.type_name, type_name)
                        && external_field_name_matches(&fact.field.field_name, field_name)
                })
            })
            .map(|fact| fact.state)
    }

    pub fn trivial_accessor_for(
        &self,
        type_name: &str,
        method_name: &str,
    ) -> Option<&TrivialAccessorFact> {
        self.trivial_accessor_facts
            .iter()
            .rev()
            .find(|fact| method_key_directly_matches(&fact.method, type_name, method_name))
            .or_else(|| {
                if trivial_accessor_simple_owner_alias_is_ambiguous(
                    &self.trivial_accessor_facts,
                    type_name,
                    method_name,
                ) {
                    return None;
                }
                self.trivial_accessor_facts
                    .iter()
                    .rev()
                    .find(|fact| method_key_matches(&fact.method, type_name, method_name))
            })
    }

    pub(crate) fn external_api_effect_for(
        &self,
        method_name: &str,
    ) -> Option<&ExternalApiEffectFact> {
        self.external_api_effect_facts
            .iter()
            .rev()
            .find(|fact| {
                fact.method_name == method_name && fact.provenance == FactProvenance::UserOverride
            })
            .or_else(|| {
                self.external_api_effect_facts
                    .iter()
                    .rev()
                    .find(|fact| fact.method_name == method_name)
            })
    }

    pub fn external_api_effect_for_receiver(
        &self,
        receiver_type: Option<&str>,
        method_name: &str,
    ) -> Option<&ExternalApiEffectFact> {
        self.external_api_effect_for_receiver_with_arity(receiver_type, method_name, None)
    }

    pub fn external_api_effect_for_receiver_with_arity(
        &self,
        receiver_type: Option<&str>,
        method_name: &str,
        arg_count: Option<usize>,
    ) -> Option<&ExternalApiEffectFact> {
        let index = ExternalFactLookupIndex::new(self);
        index.external_api_effect_for_receiver_with_arity(receiver_type, method_name, arg_count)
    }

    pub(crate) fn external_api_effect_for_receiver_with_arity_or_rust_name(
        &self,
        receiver_type: Option<&str>,
        method_name: &str,
        arg_count: Option<usize>,
    ) -> Option<&ExternalApiEffectFact> {
        self.external_api_effect_for_receiver_with_arity(receiver_type, method_name, arg_count)
            .or_else(|| {
                receiver_type.and_then(|receiver_type| {
                    find_external_crate_api_mapping_for_rust_name(
                        &self.external_crate_api_mapping_facts,
                        receiver_type,
                        method_name,
                        arg_count,
                    )
                    .and_then(|mapping| {
                        self.external_api_effect_for_receiver_with_arity(
                            Some(&mapping.receiver_type),
                            &mapping.method_name,
                            arg_count.or(mapping.arg_count),
                        )
                    })
                    .or_else(|| {
                        find_external_crate_api_mapping_for_rust_name(
                            &self.external_crate_api_mapping_facts,
                            receiver_type,
                            method_name,
                            None,
                        )
                        .and_then(|mapping| {
                            self.external_api_effect_for_receiver_with_arity(
                                Some(&mapping.receiver_type),
                                &mapping.method_name,
                                arg_count.or(mapping.arg_count),
                            )
                        })
                    })
                })
            })
    }

    pub fn external_api_effect_for_call(
        &self,
        receiver_type: Option<&str>,
        method_name: &str,
        arg_types: &[JavaType],
    ) -> Option<&ExternalApiEffectFact> {
        let index = ExternalFactLookupIndex::new(self);
        index.external_api_effect_for_call(receiver_type, method_name, arg_types)
    }

    pub fn external_api_argument_effect_for_receiver(
        &self,
        receiver_type: Option<&str>,
        method_name: &str,
        parameter_index: usize,
    ) -> Option<&ExternalApiArgumentEffectFact> {
        self.external_api_argument_effect_for_receiver_with_arity(
            receiver_type,
            method_name,
            None,
            parameter_index,
        )
    }

    pub fn external_api_argument_effect_for_receiver_with_arity(
        &self,
        receiver_type: Option<&str>,
        method_name: &str,
        arg_count: Option<usize>,
        parameter_index: usize,
    ) -> Option<&ExternalApiArgumentEffectFact> {
        let arity_matches = |fact: &ExternalApiArgumentEffectFact| match arg_count {
            Some(arg_count) => fact.arg_count == Some(arg_count),
            None => fact.arg_count.is_none(),
        };
        let generic_arity_matches =
            |fact: &ExternalApiArgumentEffectFact| arg_count.is_some() && fact.arg_count.is_none();
        find_external_api_argument_effect_for_receiver(
            &self.external_api_argument_effect_facts,
            receiver_type,
            method_name,
            arity_matches,
            parameter_index,
            Some(FactProvenance::UserOverride),
        )
        .or_else(|| {
            self.external_api_argument_effect_facts
                .iter()
                .rev()
                .find(|fact| {
                    external_method_name_matches(&fact.method_name, method_name)
                        && arity_matches(fact)
                        && fact.receiver_type.is_none()
                        && fact.parameter_index == parameter_index
                        && fact.provenance == FactProvenance::UserOverride
                })
        })
        .or_else(|| {
            find_external_api_argument_effect_for_receiver(
                &self.external_api_argument_effect_facts,
                receiver_type,
                method_name,
                arity_matches,
                parameter_index,
                None,
            )
        })
        .or_else(|| {
            self.external_api_argument_effect_facts
                .iter()
                .rev()
                .find(|fact| {
                    external_method_name_matches(&fact.method_name, method_name)
                        && arity_matches(fact)
                        && fact.receiver_type.is_none()
                        && fact.parameter_index == parameter_index
                })
        })
        .or_else(|| {
            find_external_api_argument_effect_for_receiver(
                &self.external_api_argument_effect_facts,
                receiver_type,
                method_name,
                generic_arity_matches,
                parameter_index,
                Some(FactProvenance::UserOverride),
            )
        })
        .or_else(|| {
            self.external_api_argument_effect_facts
                .iter()
                .rev()
                .find(|fact| {
                    external_method_name_matches(&fact.method_name, method_name)
                        && generic_arity_matches(fact)
                        && fact.receiver_type.is_none()
                        && fact.parameter_index == parameter_index
                        && fact.provenance == FactProvenance::UserOverride
                })
        })
        .or_else(|| {
            find_external_api_argument_effect_for_receiver(
                &self.external_api_argument_effect_facts,
                receiver_type,
                method_name,
                generic_arity_matches,
                parameter_index,
                None,
            )
        })
        .or_else(|| {
            self.external_api_argument_effect_facts
                .iter()
                .rev()
                .find(|fact| {
                    external_method_name_matches(&fact.method_name, method_name)
                        && generic_arity_matches(fact)
                        && fact.receiver_type.is_none()
                        && fact.parameter_index == parameter_index
                })
        })
        .or_else(|| {
            if arg_count.is_some() {
                return None;
            }
            self.unambiguous_explicit_arity_external_api_argument_effect(|fact| {
                external_method_name_matches(&fact.method_name, method_name)
                    && !external_api_argument_effect_simple_owner_alias_is_ambiguous(
                        &self.external_api_argument_effect_facts,
                        receiver_type,
                        method_name,
                        |_| true,
                        parameter_index,
                        Some(FactProvenance::UserOverride),
                    )
                    && external_optional_type_name_matches(
                        fact.receiver_type.as_deref(),
                        receiver_type,
                    )
                    && fact.parameter_index == parameter_index
                    && fact.provenance == FactProvenance::UserOverride
            })
        })
        .or_else(|| {
            if arg_count.is_some() {
                return None;
            }
            self.unambiguous_explicit_arity_external_api_argument_effect(|fact| {
                external_method_name_matches(&fact.method_name, method_name)
                    && fact.receiver_type.is_none()
                    && fact.parameter_index == parameter_index
                    && fact.provenance == FactProvenance::UserOverride
            })
        })
        .or_else(|| {
            if arg_count.is_some() {
                return None;
            }
            self.unambiguous_explicit_arity_external_api_argument_effect(|fact| {
                external_method_name_matches(&fact.method_name, method_name)
                    && !external_api_argument_effect_simple_owner_alias_is_ambiguous(
                        &self.external_api_argument_effect_facts,
                        receiver_type,
                        method_name,
                        |_| true,
                        parameter_index,
                        None,
                    )
                    && external_optional_type_name_matches(
                        fact.receiver_type.as_deref(),
                        receiver_type,
                    )
                    && fact.parameter_index == parameter_index
            })
        })
        .or_else(|| {
            if arg_count.is_some() {
                return None;
            }
            self.unambiguous_explicit_arity_external_api_argument_effect(|fact| {
                external_method_name_matches(&fact.method_name, method_name)
                    && fact.receiver_type.is_none()
                    && fact.parameter_index == parameter_index
            })
        })
        .filter(|fact| {
            receiver_type
                .is_none_or(|owner| self.model_fact_applies_to_owner(owner, fact.provenance))
        })
    }

    fn unambiguous_explicit_arity_external_api_argument_effect(
        &self,
        matches: impl Fn(&ExternalApiArgumentEffectFact) -> bool,
    ) -> Option<&ExternalApiArgumentEffectFact> {
        let mut selected = None;
        for fact in self.external_api_argument_effect_facts.iter().rev() {
            if fact.arg_count.is_none() || !matches(fact) {
                continue;
            }
            let Some(current) = selected else {
                selected = Some(fact);
                continue;
            };
            if !external_api_argument_effects_agree(current, fact) {
                return None;
            }
        }
        selected
    }

    pub(crate) fn external_api_argument_effect_for_key(
        &self,
        key: &CallableKey,
        parameter_index: usize,
    ) -> Option<&ExternalApiArgumentEffectFact> {
        if key.kind() != CallableKind::Method || parameter_index >= key.arity() {
            return None;
        }
        self.external_api_argument_effect_facts
            .iter()
            .rev()
            .find(|fact| {
                fact.callable_key().is_some_and(|fact_key| {
                    fact_key.owner_type() == key.owner_type()
                        && fact_key.member_name() == key.member_name()
                        && fact_key.kind() == key.kind()
                        && fact.parameter_index == parameter_index
                })
            })
            .or_else(|| {
                self.external_api_argument_effect_for_receiver_with_arity(
                    Some(key.owner_type()),
                    key.member_name(),
                    Some(key.arity()),
                    parameter_index,
                )
            })
    }

    pub fn external_ffi_argument_handover_for_receiver(
        &self,
        receiver_type: Option<&str>,
        method_name: &str,
        parameter_index: usize,
        parameter_type: &JavaType,
    ) -> Option<&ExternalFfiHandoverFact> {
        find_external_ffi_handover_for_receiver(
            &self.external_ffi_handover_facts,
            receiver_type,
            method_name,
            ExternalFfiHandoverSlot::Argument { parameter_index },
            parameter_type,
        )
    }

    pub fn external_ffi_receiver_handover_for_receiver(
        &self,
        receiver_type: Option<&str>,
        method_name: &str,
        receiver_java_ty: &JavaType,
    ) -> Option<&ExternalFfiHandoverFact> {
        find_external_ffi_handover_for_receiver(
            &self.external_ffi_handover_facts,
            receiver_type,
            method_name,
            ExternalFfiHandoverSlot::Receiver,
            receiver_java_ty,
        )
    }

    pub fn external_constructor_argument_effect_for(
        &self,
        type_name: &str,
        arg_count: usize,
        parameter_index: usize,
    ) -> Option<&ExternalConstructorArgumentEffectFact> {
        find_external_constructor_argument_effect_for(
            &self.external_constructor_argument_effect_facts,
            type_name,
            arg_count,
            parameter_index,
            FactProvenance::UserOverride,
        )
        .or_else(|| {
            find_external_constructor_argument_effect_for(
                &self.external_constructor_argument_effect_facts,
                type_name,
                arg_count,
                parameter_index,
                FactProvenance::ExternalLibraryPack,
            )
        })
    }

    pub fn external_conversion_adapter_for(
        &self,
        from_type: &str,
        to_type: &str,
    ) -> Option<&ExternalConversionAdapterFact> {
        find_external_conversion_adapter_for(
            &self.external_conversion_adapter_facts,
            from_type,
            to_type,
            FactProvenance::UserOverride,
        )
        .or_else(|| {
            find_external_conversion_adapter_for(
                &self.external_conversion_adapter_facts,
                from_type,
                to_type,
                FactProvenance::ExternalLibraryPack,
            )
        })
    }

    /// Source declarations own their ABI. A familiar external leaf alias must
    /// not override that declaration; explicit user mappings remain deliberate.
    pub(crate) fn model_fact_applies_to_owner(
        &self,
        owner: &str,
        provenance: FactProvenance,
    ) -> bool {
        crate::effective_facts::fact_precedence_key(provenance)
            >= crate::effective_facts::fact_precedence_key(FactProvenance::ParsedSource)
            || !crate::effective_facts::EffectiveFacts::new(self)
                .has_parsed_source_type_capability_for_name(owner)
    }

    pub(crate) fn facade_abi_for_key(&self, key: &CallableKey) -> Option<&FacadeAbiFact> {
        self.facade_abi_facts
            .iter()
            .rev()
            .find(|fact| &fact.key == key && fact.provenance == FactProvenance::UserOverride)
            .or_else(|| {
                self.facade_abi_facts.iter().rev().find(|fact| {
                    &fact.key == key
                        && self.model_fact_applies_to_owner(key.owner_type(), fact.provenance)
                })
            })
    }

    pub fn facade_abi_for_external_method(
        &self,
        receiver_type: &str,
        method_name: &str,
        arg_count: usize,
    ) -> Option<&FacadeAbiFact> {
        // Zero parameters are a complete argument descriptor, not unknown
        // overload information. Use the same selection/authority checks as
        // the actual empty-argument call, including typed Instance/Static rows.
        if arg_count == 0 {
            return self.facade_abi_for_external_call(receiver_type, method_name, 0, &[]);
        }
        self.facade_abi_for_key(&CallableKey::method(
            receiver_type,
            method_name,
            Staticness::Unknown,
            arg_count,
        ))
    }

    pub(crate) fn native_argument_allocation_for_abi(
        &self,
        abi: &FacadeAbiFact,
    ) -> Option<&NativeArgumentAllocationContract> {
        let contract = self.native_argument_allocations.get(&abi.key)?;
        (contract.rust_path == abi.rust_path).then_some(contract)
    }

    pub(crate) fn native_retained_input_for_abi(
        &self, abi: &FacadeAbiFact,
    ) -> Option<&NativeRetainedInputContract> {
        let contract = self.native_retained_inputs.get(&abi.key)?;
        (contract.rust_path == abi.rust_path).then_some(contract)
    }

    pub(crate) fn native_return_allocation_for(
        &self,
        receiver: &str,
        method: &str,
        arity: usize,
    ) -> Option<&NativeReturnAllocationContract> {
        let abi = self.facade_abi_for_external_method(receiver, method, arity)?;
        let contract = self.native_return_allocations.get(&abi.key)?;
        // This builtin String snapshot layout belongs to its selected native
        // implementation, not a replacement backend with the same Java name.
        if matches!(receiver, "String" | "java.lang.String")
            && matches!(method, "getBytes" | "get_bytes")
            && crate::native_jdk_string::owner(
                &crate::java_ir::JavaType::String,
                &crate::effective_facts::EffectiveFacts::new(self),
            ).is_none()
        {
            return None;
        }
        (contract.rust_path == abi.rust_path).then_some(contract)
    }

    pub fn facade_abi_for_call(
        &self,
        key: &CallableKey,
        arg_types: &[JavaType],
    ) -> Option<&FacadeAbiFact> {
        find_facade_abi_for_call(
            self.facade_abi_facts.iter().rev().filter(|fact| {
                callable_key_header_directly_matches(&fact.key, key)
                    && self.model_fact_applies_to_owner(key.owner_type(), fact.provenance)
                    && builtin_facade_operation_owner_is_eligible(fact, key.owner_type())
            }),
            arg_types,
            self,
        )
        .or_else(|| {
            // For a null invocation, an applicable direct declaration owns
            // both overload ambiguity and physical null transport. Neither
            // failure may be retried against weaker owner aliases. Keep the
            // existing non-null fallback, and null calls with no applicable
            // direct declaration, unchanged.
            if arg_types.iter().any(facade_null_operand)
                && self.facade_abi_facts.iter().rev().any(|fact| {
                    callable_key_header_directly_matches(&fact.key, key)
                        && self.model_fact_applies_to_owner(key.owner_type(), fact.provenance)
                        && builtin_facade_operation_owner_is_eligible(fact, key.owner_type())
                        && facade_invocation_widening_cost(fact.key.params(), arg_types, self).is_some()
                })
            {
                return None;
            }
            if callable_key_simple_owner_alias_is_ambiguous(
                self.facade_abi_facts.iter().map(|fact| &fact.key),
                key,
            ) {
                return None;
            }
            find_facade_abi_for_call(
                self.facade_abi_facts.iter().rev().filter(|fact| {
                    callable_key_header_matches(&fact.key, key)
                        && self.model_fact_applies_to_owner(key.owner_type(), fact.provenance)
                    && builtin_facade_operation_owner_is_eligible(fact, key.owner_type())
                }),
                arg_types,
                self,
            )
        })
    }

    pub fn facade_abi_for_external_call(
        &self,
        receiver_type: &str,
        method_name: &str,
        arg_count: usize,
        arg_types: &[JavaType],
    ) -> Option<&FacadeAbiFact> {
        self.facade_abi_for_call(
            &CallableKey::method(receiver_type, method_name, Staticness::Unknown, arg_count),
            arg_types,
        )
    }

    pub fn external_crate_api_mapping_for_receiver(
        &self,
        receiver_type: &str,
        method_name: &str,
        arg_count: Option<usize>,
    ) -> Option<&ExternalCrateApiMappingFact> {
        find_external_crate_api_mapping_for_receiver(
            &self.external_crate_api_mapping_facts,
            receiver_type,
            method_name,
            arg_count,
            Some(FactProvenance::UserOverride),
        )
        .or_else(|| {
            find_external_crate_api_mapping_for_receiver(
                &self.external_crate_api_mapping_facts,
                receiver_type,
                method_name,
                None,
                Some(FactProvenance::UserOverride),
            )
        })
        .or_else(|| {
            find_external_crate_api_mapping_for_receiver(
                &self.external_crate_api_mapping_facts,
                receiver_type,
                method_name,
                arg_count,
                None,
            )
        })
        .or_else(|| {
            find_external_crate_api_mapping_for_receiver(
                &self.external_crate_api_mapping_facts,
                receiver_type,
                method_name,
                None,
                None,
            )
        })
    }

    pub fn external_crate_constructor_mapping_for(
        &self,
        type_name: &str,
        arg_count: usize,
    ) -> Option<&ExternalCrateConstructorMappingFact> {
        find_external_crate_constructor_mapping_for(
            &self.external_crate_constructor_mapping_facts,
            type_name,
            arg_count,
            Some(FactProvenance::UserOverride),
        )
        .or_else(|| {
            find_external_crate_constructor_mapping_for(
                &self.external_crate_constructor_mapping_facts,
                type_name,
                arg_count,
                None,
            )
        })
    }

    pub(crate) fn external_crate_type_mapping_for(
        &self,
        type_name: &str,
    ) -> Option<&ExternalCrateTypeMappingFact> {
        find_external_crate_type_mapping_for(
            &self.external_crate_type_mapping_facts,
            type_name,
            Some(FactProvenance::UserOverride),
        )
        .or_else(|| {
            find_external_crate_type_mapping_for(
                &self.external_crate_type_mapping_facts,
                type_name,
                None,
            )
        })
    }

    pub fn external_crate_reference_identity_method_for(&self, type_name: &str) -> Option<&str> {
        self.external_crate_type_mapping_for(type_name)
            .and_then(|fact| fact.reference_identity_method.as_deref())
    }

    pub fn external_crate_rust_type_name_for(&self, type_name: &str) -> Option<&str> {
        self.external_crate_type_mapping_for(type_name)
            .map(|fact| fact.rust_type_name.as_str())
            .or_else(|| {
                find_external_crate_constructor_type_mapping_for(
                    &self.external_crate_constructor_mapping_facts,
                    type_name,
                    Some(FactProvenance::UserOverride),
                )
                .or_else(|| {
                    find_external_crate_constructor_type_mapping_for(
                        &self.external_crate_constructor_mapping_facts,
                        type_name,
                        None,
                    )
                })
                .and_then(|fact| fact.rust_type_name.as_deref())
            })
    }

    pub fn external_rust_result_for_receiver(
        &self,
        receiver_type: Option<&str>,
        method_name: &str,
        arg_count: Option<usize>,
    ) -> Option<&ExternalRustResultFact> {
        self.find_external_rust_result(receiver_type, method_name, arg_count, true)
            .or_else(|| self.find_external_rust_result(None, method_name, arg_count, true))
            .or_else(|| {
                self.find_external_rust_result(receiver_type, method_name, arg_count, false)
            })
            .or_else(|| self.find_external_rust_result(None, method_name, arg_count, false))
            .filter(|fact| {
                receiver_type
                    .is_none_or(|owner| self.model_fact_applies_to_owner(owner, fact.provenance))
            })
    }

    fn find_external_rust_result(
        &self,
        receiver_type: Option<&str>,
        method_name: &str,
        arg_count: Option<usize>,
        user_override_only: bool,
    ) -> Option<&ExternalRustResultFact> {
        find_external_rust_result_for_receiver(
            &self.external_rust_result_facts,
            receiver_type,
            method_name,
            arg_count,
            user_override_only,
        )
    }

    pub fn external_rust_return_type_for_receiver(
        &self,
        receiver_type: Option<&str>,
        method_name: &str,
        arg_count: Option<usize>,
    ) -> Option<&ExternalRustReturnTypeFact> {
        self.find_external_rust_return_type(receiver_type, method_name, arg_count, true)
            .or_else(|| self.find_external_rust_return_type(None, method_name, arg_count, true))
            .or_else(|| {
                self.find_external_rust_return_type(receiver_type, method_name, arg_count, false)
            })
            .or_else(|| self.find_external_rust_return_type(None, method_name, arg_count, false))
    }

    fn find_external_rust_return_type(
        &self,
        receiver_type: Option<&str>,
        method_name: &str,
        arg_count: Option<usize>,
        user_override_only: bool,
    ) -> Option<&ExternalRustReturnTypeFact> {
        find_external_rust_return_type_for_receiver(
            &self.external_rust_return_type_facts,
            receiver_type,
            method_name,
            arg_count,
            user_override_only,
        )
    }

    pub fn external_constructor_rust_result_for(
        &self,
        type_name: &str,
        arg_count: usize,
    ) -> Option<&ExternalConstructorRustResultFact> {
        find_external_constructor_rust_result_for(
            &self.external_constructor_rust_result_facts,
            type_name,
            arg_count,
            FactProvenance::UserOverride,
        )
        .or_else(|| {
            find_external_constructor_rust_result_for(
                &self.external_constructor_rust_result_facts,
                type_name,
                arg_count,
                FactProvenance::ExternalLibraryPack,
            )
        })
        .or_else(|| {
            // A builtin Java signature does not establish the ABI of a selected
            // replacement backend. Its explicit result fact, if any, won above.
            if self.external_rust_crate_mapping_pack_for_type(type_name).is_some()
                || self.external_crate_type_mapping_for(type_name).is_some_and(|fact| fact.provenance != FactProvenance::BuiltinExternalModel)
                || self.external_crate_constructor_mapping_for(type_name, arg_count).is_some_and(|fact| fact.provenance != FactProvenance::BuiltinExternalModel)
                || {
                    let ty = JavaType::Named { name: type_name.to_string(), args: vec![] };
                    let effective = crate::effective_facts::EffectiveFacts::new(self);
                    effective.parsed_source_controls_native_carrier(&ty)
                        || effective.object_representation_override_strategy_for(&ty).is_some_and(|selected| {
                            self.hierarchy_overrides.iter().any(|fact| {
                                std::ptr::eq(selected, &fact.strategy)
                                    && fact.provenance != FactProvenance::BuiltinExternalModel
                            })
                        })
                }
            {
                return None;
            }
            find_external_constructor_rust_result_for(
                &self.external_constructor_rust_result_facts,
                type_name,
                arg_count,
                FactProvenance::BuiltinExternalModel,
            )
        })
    }

    pub fn external_constructor_for(
        &self,
        type_name: &str,
        arg_types: &[JavaType],
    ) -> Option<&ExternalConstructorFact> {
        self.find_external_constructor_for(type_name, arg_types, true)
            .or_else(|| self.find_external_constructor_for(type_name, arg_types, false))
    }

    pub fn external_field_for(
        &self,
        type_name: &str,
        field_name: &str,
    ) -> Option<&ExternalFieldFact> {
        let index = ExternalFactLookupIndex::new(self);
        index.external_field_for(type_name, field_name)
    }

    pub fn external_field_value_for(
        &self,
        type_name: &str,
        field_name: &str,
    ) -> Option<&ExternalFieldValueFact> {
        let index = ExternalFactLookupIndex::new(self);
        index.external_field_value_for(type_name, field_name)
    }

    fn find_external_constructor_for(
        &self,
        type_name: &str,
        arg_types: &[JavaType],
        direct_match_only: bool,
    ) -> Option<&ExternalConstructorFact> {
        if !direct_match_only
            && external_constructor_simple_owner_alias_is_ambiguous(
                &self.external_constructor_facts,
                type_name,
                arg_types,
            )
        {
            return None;
        }
        self.external_constructor_facts.iter().rev().find(|fact| {
            let type_matches = if direct_match_only {
                external_type_name_directly_matches(&fact.type_name, type_name)
            } else {
                external_type_name_matches(&fact.type_name, type_name)
            };
            type_matches
                && (fact.arg_types == arg_types
                    || fact.provenance == FactProvenance::UserOverride
                    || (fact.provenance == FactProvenance::ExternalLibraryPack
                        && fact.arg_types.len() == arg_types.len()))
        })
    }

    pub fn external_library_pack_for_type(
        &self,
        type_name: &str,
    ) -> Option<&ExternalLibraryPackFact> {
        let index = ExternalFactLookupIndex::new(self);
        index.external_library_pack_for_type(type_name)
    }

    pub fn external_rust_crate_mapping_pack_for_type(
        &self,
        type_name: &str,
    ) -> Option<&ExternalLibraryPackFact> {
        let index = ExternalFactLookupIndex::new(self);
        index.external_rust_crate_mapping_pack_for_type(type_name)
    }

    pub fn unsupported_external_api_for_receiver(
        &self,
        receiver_type: &str,
        method_name: &str,
    ) -> Option<&UnsupportedExternalApiFact> {
        self.unsupported_external_api_facts
            .iter()
            .rev()
            .find(|fact| {
                external_type_name_directly_matches(&fact.receiver_type, receiver_type)
                    && fact.method_name == method_name
            })
            .or_else(|| {
                if unsupported_external_api_simple_owner_alias_is_ambiguous(
                    &self.unsupported_external_api_facts,
                    receiver_type,
                    method_name,
                ) {
                    return None;
                }
                self.unsupported_external_api_facts
                    .iter()
                    .rev()
                    .find(|fact| {
                        external_type_name_matches(&fact.receiver_type, receiver_type)
                            && fact.method_name == method_name
                    })
            })
    }

    pub fn unsupported_external_constructor_for(
        &self,
        type_name: &str,
        arg_count: usize,
    ) -> Option<&UnsupportedExternalConstructorFact> {
        self.unsupported_external_constructor_facts
            .iter()
            .rev()
            .find(|fact| {
                external_type_name_directly_matches(&fact.type_name, type_name)
                    && fact.arg_count == arg_count
            })
            .or_else(|| {
                if unsupported_external_constructor_simple_owner_alias_is_ambiguous(
                    &self.unsupported_external_constructor_facts,
                    type_name,
                    arg_count,
                ) {
                    return None;
                }
                self.unsupported_external_constructor_facts
                    .iter()
                    .rev()
                    .find(|fact| {
                        external_type_name_matches(&fact.type_name, type_name)
                            && fact.arg_count == arg_count
                    })
            })
    }

    pub fn unsupported_external_field_for(
        &self,
        type_name: &str,
        field_name: &str,
    ) -> Option<&UnsupportedExternalFieldFact> {
        self.unsupported_external_field_facts
            .iter()
            .rev()
            .find(|fact| {
                external_type_name_directly_matches(&fact.field.type_name, type_name)
                    && external_field_name_matches(&fact.field.field_name, field_name)
            })
            .or_else(|| {
                if unsupported_external_field_simple_owner_alias_is_ambiguous(
                    &self.unsupported_external_field_facts,
                    type_name,
                    field_name,
                ) {
                    return None;
                }
                self.unsupported_external_field_facts
                    .iter()
                    .rev()
                    .find(|fact| {
                        external_type_name_matches(&fact.field.type_name, type_name)
                            && external_field_name_matches(&fact.field.field_name, field_name)
                    })
            })
    }

    pub fn recursion_facts_for(&self, type_name: &str, method_name: &str) -> Vec<&RecursionFact> {
        let direct = self
            .recursion_facts
            .iter()
            .filter(|fact| method_key_directly_matches(&fact.method, type_name, method_name))
            .collect::<Vec<_>>();
        if !direct.is_empty()
            || method_key_simple_owner_alias_is_ambiguous(
                self.recursion_facts.iter().map(|fact| &fact.method),
                type_name,
                method_name,
            )
        {
            return direct;
        }
        self.recursion_facts
            .iter()
            .filter(|fact| method_key_matches(&fact.method, type_name, method_name))
            .collect()
    }

    pub fn method_effect_for(
        &self,
        type_name: &str,
        method_name: &str,
    ) -> Option<&MethodEffectFact> {
        self.method_effect_facts
            .iter()
            .rev()
            .find(|fact| {
                method_key_directly_matches(&fact.method, type_name, method_name)
                    && fact.provenance == FactProvenance::UserOverride
            })
            .or_else(|| {
                if method_key_simple_owner_alias_is_ambiguous(
                    self.method_effect_facts.iter().map(|fact| &fact.method),
                    type_name,
                    method_name,
                ) {
                    return None;
                }
                self.method_effect_facts.iter().rev().find(|fact| {
                    method_key_matches(&fact.method, type_name, method_name)
                        && fact.provenance == FactProvenance::UserOverride
                })
            })
            .or_else(|| {
                self.method_effect_facts.iter().rev().find(|fact| {
                    method_key_directly_matches(&fact.method, type_name, method_name)
                        && self.model_fact_applies_to_owner(type_name, fact.provenance)
                })
            })
            .or_else(|| {
                if method_key_simple_owner_alias_is_ambiguous(
                    self.method_effect_facts.iter().map(|fact| &fact.method),
                    type_name,
                    method_name,
                ) {
                    return None;
                }
                self.method_effect_facts.iter().rev().find(|fact| {
                    method_key_matches(&fact.method, type_name, method_name)
                        && self.model_fact_applies_to_owner(type_name, fact.provenance)
                })
            })
    }

    /// Joins receiver-mutability evidence independently of the other method
    /// effect dimensions. Summary and primary-source analysis can contribute
    /// separate facts for one method; a later `Unknown` summary must not hide
    /// a concrete mutating body.
    pub fn method_receiver_mutability_for(
        &self,
        type_name: &str,
        method_name: &str,
    ) -> Option<ReceiverMutabilityFact> {
        let direct = self
            .method_effect_facts
            .iter()
            .filter(|fact| method_key_directly_matches(&fact.method, type_name, method_name))
            .collect::<Vec<_>>();
        if !direct.is_empty() {
            return join_method_receiver_mutability(direct);
        }
        if method_key_simple_owner_alias_is_ambiguous(
            self.method_effect_facts.iter().map(|fact| &fact.method),
            type_name,
            method_name,
        ) {
            return None;
        }
        join_method_receiver_mutability(
            self.method_effect_facts
                .iter()
                .filter(|fact| method_key_matches(&fact.method, type_name, method_name)),
        )
    }

    pub fn source_equals_override_for(&self, type_name: &str) -> Option<&SourceEqualsOverrideFact> {
        self.source_equals_override_facts
            .iter()
            .rev()
            .find(|fact| external_type_name_directly_matches(&fact.type_name, type_name))
            .or_else(|| {
                if source_equals_override_simple_owner_alias_is_ambiguous(
                    &self.source_equals_override_facts,
                    type_name,
                ) {
                    return None;
                }
                self.source_equals_override_facts
                    .iter()
                    .rev()
                    .find(|fact| external_type_name_matches(&fact.type_name, type_name))
            })
    }

    pub fn method_has_thrown_exceptions(&self, type_name: &str, method_name: &str) -> bool {
        self.method_effect_for(type_name, method_name)
            .is_some_and(|fact| self.thrown_types_include_checked_exception(&fact.thrown))
    }

    pub fn thrown_types_include_checked_exception(&self, thrown: &[JavaType]) -> bool {
        thrown.iter().any(|ty| {
            java_type_name(ty).and_then(|name| self.exception_kind_for(name))
                != Some(ExceptionKind::Unchecked)
        })
    }

    pub fn has_method_throw_effects(&self) -> bool {
        self.method_effect_facts
            .iter()
            .any(|fact| !fact.thrown.is_empty())
    }

    pub fn has_control_flow_fact(
        &self,
        type_name: &str,
        method_name: &str,
        kind: ControlFlowFactKind,
    ) -> bool {
        self.control_flow_facts.iter().any(|fact| {
            method_key_directly_matches(&fact.method, type_name, method_name) && fact.kind == kind
        }) || (!method_key_simple_owner_alias_is_ambiguous(
            self.control_flow_facts.iter().map(|fact| &fact.method),
            type_name,
            method_name,
        ) && self.control_flow_facts.iter().any(|fact| {
            method_key_matches(&fact.method, type_name, method_name) && fact.kind == kind
        }))
    }

    pub fn dispatch_requirements_for(&self, type_name: &str) -> Vec<DispatchRequirementKind> {
        let mut requirements = Vec::new();
        for fact in &self.dispatch_requirement_facts {
            if external_type_name_directly_matches(&fact.type_name, type_name)
                && !requirements.contains(&fact.requirement)
            {
                requirements.push(fact.requirement);
            }
        }
        if !requirements.is_empty()
            || dispatch_requirement_simple_owner_alias_is_ambiguous(
                &self.dispatch_requirement_facts,
                type_name,
            )
        {
            return requirements;
        }
        for fact in &self.dispatch_requirement_facts {
            if external_type_name_matches(&fact.type_name, type_name)
                && !requirements.contains(&fact.requirement)
            {
                requirements.push(fact.requirement);
            }
        }
        requirements
    }

    pub fn dispatch_requirement_facts_for(&self, type_name: &str) -> Vec<&DispatchRequirementFact> {
        let direct = self
            .dispatch_requirement_facts
            .iter()
            .filter(|fact| external_type_name_directly_matches(&fact.type_name, type_name))
            .collect::<Vec<_>>();
        if !direct.is_empty()
            || dispatch_requirement_simple_owner_alias_is_ambiguous(
                &self.dispatch_requirement_facts,
                type_name,
            )
        {
            return direct;
        }
        self.dispatch_requirement_facts
            .iter()
            .filter(|fact| external_type_name_matches(&fact.type_name, type_name))
            .collect()
    }

    pub fn exception_kind_for(&self, type_name: &str) -> Option<ExceptionKind> {
        self.exception_facts
            .iter()
            .rev()
            .find(|fact| {
                external_type_name_directly_matches(&fact.type_name, type_name)
                    && fact.kind != ExceptionKind::Unknown
            })
            .or_else(|| {
                if exception_simple_owner_alias_is_ambiguous(&self.exception_facts, type_name) {
                    return None;
                }
                self.exception_facts.iter().rev().find(|fact| {
                    exception_type_name_matches(&fact.type_name, type_name)
                        && fact.kind != ExceptionKind::Unknown
                })
            })
            .or_else(|| {
                self.exception_facts
                    .iter()
                    .rev()
                    .find(|fact| external_type_name_directly_matches(&fact.type_name, type_name))
            })
            .or_else(|| {
                if exception_simple_owner_alias_is_ambiguous(&self.exception_facts, type_name) {
                    return None;
                }
                self.exception_facts
                    .iter()
                    .rev()
                    .find(|fact| exception_type_name_matches(&fact.type_name, type_name))
            })
            .map(|fact| fact.kind)
    }

    pub fn catch_facts_for(&self, type_name: &str, method_name: &str) -> Vec<&CatchFact> {
        let direct = self
            .catch_facts
            .iter()
            .filter(|fact| method_key_directly_matches(&fact.method, type_name, method_name))
            .collect::<Vec<_>>();
        if !direct.is_empty()
            || method_key_simple_owner_alias_is_ambiguous(
                self.catch_facts.iter().map(|fact| &fact.method),
                type_name,
                method_name,
            )
        {
            return direct;
        }
        self.catch_facts
            .iter()
            .filter(|fact| method_key_matches(&fact.method, type_name, method_name))
            .collect()
    }

    pub fn type_capabilities_for(&self, java_ty: &JavaType) -> TypeCapabilities {
        crate::effective_facts::EffectiveFacts::new(self).type_capabilities_for(java_ty)
    }

    pub fn sequence_element_type_for(&self, java_ty: &JavaType) -> Option<JavaType> {
        crate::effective_facts::EffectiveFacts::new(self).sequence_element_type_for(java_ty)
    }

    pub fn is_copy_type(&self, java_ty: &JavaType) -> bool {
        crate::effective_facts::EffectiveFacts::new(self).is_copy_type(java_ty)
    }

    pub fn is_clone_type(&self, java_ty: &JavaType) -> bool {
        crate::effective_facts::EffectiveFacts::new(self).is_clone_type(java_ty)
    }

    pub fn explicit_clone_capability_for(&self, java_ty: &JavaType) -> Option<bool> {
        crate::effective_facts::EffectiveFacts::new(self).explicit_clone_capability_for(java_ty)
    }

    pub fn is_string_like_type(&self, java_ty: &JavaType) -> bool {
        crate::effective_facts::EffectiveFacts::new(self).is_string_like_type(java_ty)
    }

    pub fn can_recover_owned_from_borrowed(&self, java_ty: &JavaType) -> bool {
        crate::effective_facts::EffectiveFacts::new(self).can_recover_owned_from_borrowed(java_ty)
    }

    pub fn owned_recovery_capability_for(&self, java_ty: &JavaType) -> OwnedRecoveryCapability {
        crate::effective_facts::EffectiveFacts::new(self).owned_recovery_capability_for(java_ty)
    }

    pub fn owned_recovery_capability_fact_for(
        &self,
        java_ty: &JavaType,
    ) -> Option<&OwnedRecoveryCapabilityFact> {
        crate::effective_facts::EffectiveFacts::new(self)
            .owned_recovery_capability_fact_for(java_ty)
    }

    pub fn object_safe_trait_fact_for_name(&self, type_name: &str) -> Option<bool> {
        crate::effective_facts::EffectiveFacts::new(self).object_safe_trait_fact_for_name(type_name)
    }

    pub fn generic_parameter_is_input_only(&self, type_name: &str, parameter_index: usize) -> bool {
        let matching = self.generic_parameter_variance_facts.iter().filter(|fact| {
            fact.parameter_index == parameter_index
                && external_type_name_matches(&fact.type_name, type_name)
        });
        let mut found = false;
        for fact in matching {
            found = true;
            if !fact.consumed || fact.produced {
                return false;
            }
        }
        found
    }

    pub fn object_safe_trait_fact_for(&self, java_ty: &JavaType) -> Option<bool> {
        crate::effective_facts::EffectiveFacts::new(self).object_safe_trait_fact_for(java_ty)
    }

    pub fn object_safety_fact_for_name(&self, type_name: &str) -> Option<&ObjectSafetyFact> {
        crate::effective_facts::EffectiveFacts::new(self).object_safety_fact_for_name(type_name)
    }

    pub fn object_safety_violation_for_name(
        &self,
        type_name: &str,
    ) -> Option<ObjectSafetyViolation> {
        crate::effective_facts::EffectiveFacts::new(self)
            .object_safety_violation_for_name(type_name)
    }

    pub fn has_object_representation_facts(&self, java_ty: &JavaType) -> bool {
        crate::effective_facts::EffectiveFacts::new(self).has_object_representation_facts(java_ty)
    }

    pub fn extends_type_for(&self, java_ty: &JavaType) -> Option<JavaType> {
        crate::effective_facts::EffectiveFacts::new(self).extends_type_for(java_ty)
    }

    pub fn extends_type_name_for(&self, type_name: &str) -> Option<String> {
        let java_ty = JavaType::Named {
            name: type_name.to_string(),
            args: Vec::new(),
        };
        match self.extends_type_for(&java_ty)? {
            JavaType::String => Some("String".to_string()),
            JavaType::Named { name, .. } | JavaType::Unknown(name) => Some(name),
            _ => None,
        }
    }

    pub fn implemented_types_for(&self, java_ty: &JavaType) -> Vec<JavaType> {
        crate::effective_facts::EffectiveFacts::new(self).implemented_types_for(java_ty)
    }

    pub fn cast_type_capability_policy(
        &self,
        actual: &JavaType,
        target: &JavaType,
    ) -> crate::effective_facts::CastTypeCapabilityPolicy {
        crate::effective_facts::EffectiveFacts::new(self)
            .cast_type_capability_policy(actual, target)
    }

    pub fn instanceof_target_capability_policy(
        &self,
        target: &JavaType,
    ) -> crate::effective_facts::InstanceOfTargetCapabilityPolicy {
        crate::effective_facts::EffectiveFacts::new(self)
            .instanceof_target_capability_policy(target)
    }

    pub fn is_final_type(&self, java_ty: &JavaType) -> bool {
        crate::effective_facts::EffectiveFacts::new(self).is_final_type(java_ty)
    }

    pub fn hierarchy_edges_for_type(&self, java_ty: &JavaType) -> Vec<HierarchyEdgeFact> {
        crate::effective_facts::EffectiveFacts::new(self).hierarchy_edges_for_type(java_ty)
    }

    pub fn reachable_hierarchy_edges_for_type(&self, java_ty: &JavaType) -> Vec<HierarchyEdgeFact> {
        self.reachable_hierarchy_edges_for_type_with_stats(java_ty)
            .into_parts()
            .0
    }

    pub fn hierarchy_subtype_policy(
        &self,
        subtype: &JavaType,
        supertype: &JavaType,
    ) -> HierarchySubtypePolicy {
        let result = self.reachable_hierarchy_edges_for_type_with_stats(subtype);
        let reaches = match (java_type_name(subtype), java_type_name(supertype)) {
            (Some(sub_name), Some(super_name)) if sub_name == super_name => true,
            (Some(sub_name), Some(super_name)) => {
                hierarchy_edges_reach_with_platform(self, sub_name, super_name, result.edges())
            }
            _ => false,
        };
        HierarchySubtypePolicy::new(reaches)
    }

    pub fn reachable_hierarchy_edges_for_type_with_stats(
        &self,
        java_ty: &JavaType,
    ) -> HierarchyReachabilityResult {
        let Some(sub_name) = java_type_name(java_ty).map(str::to_string) else {
            return HierarchyReachabilityResult {
                edges: Vec::new(),
                stats: WorklistStats::default(),
                diagnostics: Vec::new(),
            };
        };
        let initial_edges = self.direct_hierarchy_edges_for_type(java_ty);
        let domain = self.hierarchy_reachability_domain(&sub_name);
        let policy = WorklistSaturationPolicy::new(domain.iteration_budget());
        let result = saturate_worklist(
            initial_edges.clone(),
            initial_edges,
            policy,
            |edges, edge, inserter| {
                let super_ty = JavaType::Named {
                    name: edge.super_name.clone(),
                    args: Vec::new(),
                };
                for next_edge in self.direct_hierarchy_edges_for_type(&super_ty) {
                    if next_edge.super_name == sub_name {
                        continue;
                    }
                    let reachable_edge = HierarchyEdgeFact {
                        super_name: next_edge.super_name,
                        sub_name: sub_name.clone(),
                    };
                    if !edges.contains(&reachable_edge) {
                        edges.push(reachable_edge.clone());
                        inserter.insert(reachable_edge);
                    }
                }
            },
            |stats| {
                HierarchyReachabilityDiagnostic::new(
                    "hierarchy_reachability_budget_exhausted",
                    format!(
                        "hierarchy reachability exceeded finite worklist budget after {} processed items",
                        stats.processed_items()
                    ),
                )
            },
        );
        let (mut edges, stats, diagnostics) = result.into_parts();
        edges.sort_by(|left, right| {
            left.super_name
                .cmp(&right.super_name)
                .then_with(|| left.sub_name.cmp(&right.sub_name))
        });
        HierarchyReachabilityResult {
            edges,
            stats,
            diagnostics,
        }
    }

    pub fn hierarchy_reachability_domain(&self, root_type_name: &str) -> FiniteFactDomain {
        let type_count = self.hierarchy_type_names(root_type_name).len();
        FiniteFactDomain::new(type_count, type_count)
    }

    fn direct_hierarchy_edges_for_type(&self, java_ty: &JavaType) -> Vec<HierarchyEdgeFact> {
        let Some(sub_name) = java_type_name(java_ty).map(str::to_string) else {
            return Vec::new();
        };
        let mut edges = Vec::new();
        if let Some(super_name) = self
            .extends_type_for(java_ty)
            .as_ref()
            .and_then(java_type_name)
        {
            edges.push(HierarchyEdgeFact {
                super_name: super_name.to_string(),
                sub_name: sub_name.clone(),
            });
        }
        edges.extend(
            self.implemented_types_for(java_ty)
                .iter()
                .filter_map(java_type_name)
                .map(|super_name| HierarchyEdgeFact {
                    super_name: super_name.to_string(),
                    sub_name: sub_name.clone(),
                }),
        );
        edges
    }

    fn hierarchy_type_names(&self, seed_type_name: &str) -> HashSet<String> {
        let mut names = HashSet::from([seed_type_name.to_string()]);
        names.extend(self.hierarchy_fact_type_names());
        names
    }

    fn hierarchy_fact_type_names(&self) -> HashSet<String> {
        let mut names = HashSet::new();
        for override_fact in &self.type_capability_overrides {
            names.insert(override_fact.type_name.clone());
            if let Some(extends) = &override_fact.extends
                && let Some(name) = java_type_name(extends)
            {
                names.insert(name.to_string());
            }
            for implemented in &override_fact.implements {
                if let Some(name) = java_type_name(implemented) {
                    names.insert(name.to_string());
                }
            }
        }
        names
    }

    pub fn closed_hierarchy_fact_for_name(&self, type_name: &str) -> Option<bool> {
        crate::effective_facts::EffectiveFacts::new(self).closed_hierarchy_fact_for_name(type_name)
    }

    pub fn closed_hierarchy_variants_for(
        &self,
        type_name: &str,
        direct_subtypes: &[String],
    ) -> Option<Vec<String>> {
        crate::effective_facts::EffectiveFacts::new(self)
            .closed_hierarchy_variants_for(type_name, direct_subtypes)
    }

    pub fn sealed_permitted_subtypes_for(&self, type_name: &str) -> Option<Vec<String>> {
        crate::effective_facts::EffectiveFacts::new(self)
            .sealed_permitted_subtypes_for(type_name)
            .map(crate::effective_facts::EffectiveFact::into_value)
    }

    pub fn type_capability_overrides_for(
        &self,
        java_ty: &JavaType,
    ) -> impl Iterator<Item = &TypeCapabilityOverride> {
        let type_name = capability_type_name(java_ty);
        self.type_capability_overrides
            .iter()
            .filter(move |override_fact| Some(override_fact.type_name.as_str()) == type_name)
    }

    pub fn diagnostics(&self) -> Vec<FactDiagnostic> {
        type_capability_override_conflicts(&self.type_capability_overrides)
    }
}

pub(crate) fn external_pack_owns_type(pack: &ExternalLibraryPackFact, type_name: &str) -> bool {
    external_pack_directly_owns_type(pack, type_name)
        || external_type_name_directly_matches(&pack.package_prefix, type_name)
}

fn external_pack_directly_owns_type(pack: &ExternalLibraryPackFact, type_name: &str) -> bool {
    type_name == pack.package_prefix
        || type_name
            .strip_prefix(&pack.package_prefix)
            .is_some_and(|suffix| suffix.starts_with('.'))
}

pub(crate) fn external_type_name_matches(fact_type_name: &str, query_type_name: &str) -> bool {
    if fact_type_name == query_type_name {
        return true;
    }
    thread_local! {
        static CACHE: std::cell::RefCell<HashMap<String, HashMap<String, bool>>> =
            std::cell::RefCell::new(HashMap::new());
    }
    let (left, right) = if fact_type_name <= query_type_name {
        (fact_type_name, query_type_name)
    } else {
        (query_type_name, fact_type_name)
    };
    if let Some(cached) = CACHE.with(|cache| {
        cache
            .borrow()
            .get(left)
            .and_then(|matches| matches.get(right))
            .copied()
    }) {
        return cached;
    }
    let fact_aliases = external_type_name_aliases(fact_type_name);
    let query_aliases = external_type_name_aliases(query_type_name);
    let matches = fact_aliases.iter().any(|fact_alias| {
        query_aliases
            .iter()
            .any(|query_alias| query_alias == fact_alias)
    });
    CACHE.with(|cache| {
        cache
            .borrow_mut()
            .entry(left.to_string())
            .or_default()
            .insert(right.to_string(), matches)
    });
    matches
}

/// Alias-union index for repeated membership queries against a stable set of
/// Java type names. This is equivalent to asking whether any stored name
/// matches the query with [`external_type_name_matches`], but avoids the
/// stored-set cross product at each call site.
#[derive(Debug, Clone, Default)]
pub(crate) struct ExternalTypeNameSetIndex {
    aliases: HashSet<String>,
}

/// Alias-to-row index for an immutable ordered fact collection. Candidate
/// rows retain original order, including distinct facts with identical names.
/// Use the same alias expansion as pairwise external name matching, rather
/// than approximating it with a simple-name or canonical-name key.
#[derive(Debug)]
pub(crate) struct ExternalTypeNameLookupIndex {
    by_alias: HashMap<String, Vec<usize>>,
    by_query: RefCell<HashMap<String, Rc<[usize]>>>,
}

impl ExternalTypeNameLookupIndex {
    pub(crate) fn new<'a>(names: impl IntoIterator<Item = &'a str>) -> Self {
        let mut by_alias = HashMap::<String, Vec<usize>>::new();
        for (index, name) in names.into_iter().enumerate() {
            for alias in external_type_name_aliases(name).iter() {
                by_alias.entry(alias.clone()).or_default().push(index);
            }
        }
        Self {
            by_alias,
            by_query: RefCell::new(HashMap::new()),
        }
    }

    pub(crate) fn matching_indices(&self, name: &str) -> Rc<[usize]> {
        if let Some(indices) = self.by_query.borrow().get(name) {
            return indices.clone();
        }
        let mut indices = Vec::new();
        for alias in external_type_name_aliases(name).iter() {
            if let Some(candidates) = self.by_alias.get(alias) {
                indices.extend_from_slice(candidates);
            }
        }
        indices.sort_unstable();
        indices.dedup();
        let indices = Rc::<[usize]>::from(indices);
        self.by_query
            .borrow_mut()
            .insert(name.to_string(), indices.clone());
        indices
    }
}

impl ExternalTypeNameSetIndex {
    pub(crate) fn new<'a>(names: impl IntoIterator<Item = &'a String>) -> Self {
        let mut aliases = HashSet::new();
        for name in names {
            aliases.extend(external_type_name_aliases(name).iter().cloned());
        }
        Self { aliases }
    }

    pub(crate) fn matches(&self, name: &str) -> bool {
        external_type_name_aliases(name)
            .iter()
            .any(|alias| self.aliases.contains(alias))
    }
}

/// Runtime-owned operations cannot borrow authority from another package's
/// same-named class. Explicit provider rows keep their own selection rules.
fn builtin_facade_operation_owner_is_eligible(fact: &FacadeAbiFact, query_owner: &str) -> bool {
    if fact.provenance == FactProvenance::BuiltinExternalModel
        && fact.key.kind() == CallableKind::Method
    {
        match fact.key.owner_type() {
            "ByteBuffer" | "java.nio.ByteBuffer" | "JavaNioByteBuffer"
                if matches!(fact.key.member_name(), "get" | "put" | "mark" | "reset"
                    | "clear" | "rewind" | "position" | "limit" | "flip") => {
                return matches!(query_owner, "ByteBuffer" | "java.nio.ByteBuffer" | "JavaNioByteBuffer");
            }
            "CharBuffer" | "java.nio.CharBuffer" | "JavaNioCharBuffer"
                if matches!(fact.key.member_name(), "get" | "put" | "position") => {
                return matches!(query_owner, "CharBuffer" | "java.nio.CharBuffer" | "JavaNioCharBuffer");
            }
            _ => {}
        }
    }
    if fact.provenance == FactProvenance::BuiltinExternalModel
        && fact.key.kind() == CallableKind::Method
        && matches!(fact.key.owner_type(), "StringReader" | "java.io.StringReader")
        && matches!(fact.key.member_name(), "read" | "read_0" | "mark" | "reset")
    {
        return matches!(query_owner, "StringReader" | "java.io.StringReader");
    }
    true
}

fn callable_key_header_matches(fact: &CallableKey, query: &CallableKey) -> bool {
    callable_key_non_owner_header_matches(fact, query)
        && external_type_name_matches(fact.owner_type(), query.owner_type())
}

// Reject unrelated members before computing owner aliases. These scalar
// predicates are shared by direct and alias fallback lookup; neither candidate
// ordering nor source/override precedence changes.
fn callable_key_non_owner_header_matches(fact: &CallableKey, query: &CallableKey) -> bool {
    fact.member_name() == query.member_name()
        && fact.kind() == query.kind()
        && (fact.staticness() == query.staticness()
            || fact.staticness() == Staticness::Unknown
            || query.staticness() == Staticness::Unknown)
        && fact.arity() == query.arity()
        && (fact.generic_arity().is_none()
            || query.generic_arity().is_none()
            || fact.generic_arity() == query.generic_arity())
}

fn callable_key_header_directly_matches(fact: &CallableKey, query: &CallableKey) -> bool {
    callable_key_non_owner_header_matches(fact, query)
        && external_type_name_directly_matches(fact.owner_type(), query.owner_type())
}

fn callable_key_simple_owner_alias_is_ambiguous<'a>(
    keys: impl Iterator<Item = &'a CallableKey>,
    query: &CallableKey,
) -> bool {
    package_simple_owner_alias_is_ambiguous(
        keys.filter_map(|key| {
            (key.member_name() == query.member_name()
                && key.kind() == query.kind()
                && (key.staticness() == query.staticness()
                    || key.staticness() == Staticness::Unknown
                    || query.staticness() == Staticness::Unknown)
                && key.arity() == query.arity()
                && (key.generic_arity().is_none()
                    || query.generic_arity().is_none()
                    || key.generic_arity() == query.generic_arity()))
            .then_some(key.owner_type())
        }),
        query.owner_type(),
    )
}

fn find_facade_abi_for_call<'a>(
    facts: impl Iterator<Item = &'a FacadeAbiFact>,
    arg_types: &[JavaType],
    model: &FactSet,
) -> Option<&'a FacadeAbiFact> {
    if !arg_types.iter().any(facade_null_operand) {
        return facts.filter_map(|fact| {
            facade_invocation_widening_cost(fact.key.params(), arg_types, model)
                .map(|cost| (fact, cost))
        }).max_by_key(|(fact, (phase, cost))| (
            fact.provenance == FactProvenance::UserOverride,
            std::cmp::Reverse(*phase),
            callable_key_param_specificity(fact.key.params()),
            std::cmp::Reverse(*cost),
        )).map(|(fact, _)| fact);
    }
    let candidates = facts.filter_map(|fact| {
        facade_invocation_widening_cost(fact.key.params(), arg_types, model)
            .map(|cost| (fact, cost))
    }).collect::<Vec<_>>();
    let rank = |(fact, (phase, _cost)): &(&FacadeAbiFact, (u8, usize))| (
        fact.provenance == FactProvenance::UserOverride,
        std::cmp::Reverse(*phase),
        callable_key_param_specificity(fact.key.params()),
    );
    let best = candidates.iter().max_by_key(|candidate| rank(candidate))?;
    let best_rank = rank(best);
    let candidates = candidates.iter().filter(|candidate| rank(candidate) == best_rank)
        .map(|candidate| candidate.0).collect::<Vec<_>>();
    // A null value supplies no independent reference type. Accept one ABI
    // only when its formals are at least as specific as every competing
    // best-ranked ABI at every operand. Conversion cost cannot choose between
    // crossed overloads with null and a nonnull argument. Equivalent alias rows retain
    // the existing tie order; unrelated reference overloads remain unresolved.
    let winner = candidates.iter().copied().filter(|candidate| candidates.iter().all(|other| {
        candidate.key.params().iter().zip(other.key.params())
            .all(|(left, right)| facade_null_formal_at_least_as_specific(left, right, model))
    })).last()?;
    // Applicability/ambiguity belongs to Java descriptors. Only after choosing
    // the most-specific declaration may its Rust ABI be checked for an actual
    // null transport. Dropping unrepresentable candidates earlier would turn
    // ambiguous Java calls into arbitrary successful facade calls.
    let represents_new_nulls = winner.key.params().iter().zip(arg_types).enumerate()
        .all(|(index, (formal, actual))| !facade_null_operand(actual)
            || type_pattern_matches_java_type(formal, actual)
            || matches!(winner.args.get(index), Some(FacadeSlot::Optional(_))));
    represents_new_nulls.then_some(winner)
}

fn facade_null_operand(actual: &JavaType) -> bool {
    matches!(actual, JavaType::Unknown(name) if name == "null")
}
fn facade_null_reference_formal(ty: &JavaType) -> bool {
    matches!(ty, JavaType::String | JavaType::Named { .. } | JavaType::Array(_))
}
fn facade_null_formal_at_least_as_specific(left: &TypePattern, right: &TypePattern, model: &FactSet) -> bool {
    if left == right { return true; }
    let formal = |pattern: &TypePattern| match pattern {
        TypePattern::Exact(key) | TypePattern::Erased(key) => Some(crate::parser::parse_hierarchy_type(key.as_str())),
        _ => None,
    };
    let (Some(left), Some(right)) = (formal(left), formal(right)) else { return false; };
    if let (JavaType::Primitive(left), JavaType::Primitive(right)) = (&left, &right) {
        return crate::types::primitive_widening_steps(*left, *right).is_some();
    }
    facade_null_reference_subtype(&left, &right, model)
}
fn facade_null_reference_subtype(left: &JavaType, right: &JavaType, model: &FactSet) -> bool {
    if left == right { return true; }
    if !facade_null_reference_formal(left) || !facade_null_reference_formal(right) { return false; }
    // Object is a language superclass of every reference. Its builtin spelling
    // must still be current: a SOURCE class called Object is not that root.
    if let JavaType::Named { name, args } = right
        && args.is_empty() && matches!(name.as_str(), "Object" | "java.lang.Object")
        && model.model_fact_applies_to_owner(name, FactProvenance::BuiltinExternalModel)
    { return true; }
    if let JavaType::Array(left_element) = left {
        if let JavaType::Array(right_element) = right {
            // Primitive array elements are invariant; reference elements use
            // ordinary array covariance, including nested primitive arrays.
            return left_element == right_element
                || facade_null_reference_subtype(left_element, right_element, model);
        }
        if let JavaType::Named { name, args } = right
            && args.is_empty()
            && matches!(name.as_str(), "Cloneable" | "java.lang.Cloneable" | "Serializable" | "java.io.Serializable")
            && model.model_fact_applies_to_owner(name, FactProvenance::BuiltinExternalModel)
        { return true; }
    }
    model.hierarchy_subtype_policy(left, right).reaches()
}

// Runtime ABI selection follows Java invocation conversions. Keep ordinary
// fact-pattern matching exact: a fact describing an int value is not evidence
// about every smaller primitive. Only the selected call may widen arguments.
pub(crate) fn native_invocation_unboxed_primitive(
    ty: &JavaType,
    facts: &FactSet,
) -> Option<crate::java_ir::PrimitiveType> {
    let ty = crate::types::optional_element_type(ty).unwrap_or_else(|| ty.clone());
    let JavaType::Named { name, args } = &ty else { return None; };
    if !args.is_empty() || !facts.model_fact_applies_to_owner(name, FactProvenance::BuiltinExternalModel) {
        return None;
    }
    crate::stdlib::boxed_primitive_type(&crate::stdlib::canonical_external_receiver_type_key(name))
}

fn facade_invocation_widening_cost(
    params: &[TypePattern], arg_types: &[JavaType], facts: &FactSet,
) -> Option<(u8, usize)> {
    if params.len() != arg_types.len() {
        return None;
    }
    params.iter().zip(arg_types).try_fold((0, 0), |(phase, cost), (pattern, actual)| {
        if type_pattern_matches_java_type(pattern, actual) {
            return Some((phase, cost));
        }
        let TypePattern::Exact(key) = pattern else { return None; };
        let formal = crate::parser::parse_hierarchy_type(key.as_str());
        if facade_null_operand(actual) && facade_null_reference_formal(&formal) {
            // Null is a strict reference invocation conversion, never an
            // unboxing or primitive conversion. Formal specificity is checked
            // jointly across applicable overloads by the caller.
            return Some((phase, cost));
        }
        if arg_types.iter().any(facade_null_operand)
            && facade_null_reference_subtype(crate::types::without_nullable(actual), &formal, facts)
        {
            // Mixed null/reference calls need every strictly applicable
            // reference overload before most-specific selection. Preserve
            // the existing no-null applicability/ranking path unchanged.
            return Some((phase, cost));
        }
        let unboxed = native_invocation_unboxed_primitive(actual, facts);
        // A known reference widening remains in Java's strict invocation
        // phase, ahead of primitive unboxing. Object is the least specific
        // reference target; the ordinary exact-pattern path stays unchanged.
        if unboxed.is_some() && let JavaType::Named { name, .. } = &formal
            && facts.model_fact_applies_to_owner(name, FactProvenance::BuiltinExternalModel)
            && facts.hierarchy_subtype_policy(
                &crate::types::optional_element_type(actual).unwrap_or_else(|| actual.clone()), &formal,
            ).reaches()
        {
            let broad = crate::stdlib::canonical_external_receiver_type_key(name) == "Object";
            return Some((phase, cost + if broad { 100 } else { 1 }));
        }
        let JavaType::Primitive(to) = formal else { return None; };
        let (from, invocation_phase) = match actual {
            JavaType::Primitive(from) => (*from, 0),
            _ => (unboxed?, 1),
        };
        crate::types::primitive_widening_steps(from, to)
            .map(|steps| (phase.max(invocation_phase), cost + usize::from(steps)))
    })
}

fn callable_key_params_match_java_types(params: &[TypePattern], arg_types: &[JavaType]) -> bool {
    params.len() == arg_types.len()
        && params
            .iter()
            .zip(arg_types)
            .all(|(pattern, arg_ty)| type_pattern_matches_java_type(pattern, arg_ty))
}

fn callable_key_param_specificity(params: &[TypePattern]) -> usize {
    params
        .iter()
        .map(|pattern| match pattern {
            TypePattern::Any => 0,
            TypePattern::TypeParam(_) => 1,
            TypePattern::Erased(_) => 2,
            TypePattern::Exact(_) => 3,
        })
        .sum()
}

pub fn callable_type_pattern_specificity(pattern: &TypePattern) -> usize {
    callable_key_param_specificity(std::slice::from_ref(pattern))
}

pub fn callable_type_patterns_specificity(patterns: &[TypePattern]) -> usize {
    callable_key_param_specificity(patterns)
}

fn type_pattern_matches_java_type(pattern: &TypePattern, java_ty: &JavaType) -> bool {
    if let Some(element_ty) = crate::types::optional_element_type(java_ty)
        && type_pattern_matches_java_type(pattern, &element_ty)
    {
        return true;
    }
    match pattern {
        TypePattern::Any | TypePattern::TypeParam(_) => true,
        TypePattern::Exact(type_key) => type_key_matches_java_type(type_key.as_str(), java_ty),
        TypePattern::Erased(type_key) => {
            let erased = erase_java_type_for_pattern(java_ty);
            type_key_matches_java_type(type_key.as_str(), &erased)
        }
    }
}

pub fn type_pattern_matches_external_java_type(pattern: &TypePattern, java_ty: &JavaType) -> bool {
    type_pattern_matches_java_type(pattern, java_ty)
}

pub fn type_patterns_match_external_java_types(
    patterns: &[TypePattern],
    java_types: &[JavaType],
) -> bool {
    callable_key_params_match_java_types(patterns, java_types)
}

fn erase_java_type_for_pattern(java_ty: &JavaType) -> JavaType {
    match java_ty {
        JavaType::Nullable(inner) => JavaType::Nullable(Box::new(erase_java_type_for_pattern(inner))),
        JavaType::Named { name, .. } => JavaType::Named {
            name: name.clone(),
            args: Vec::new(),
        },
        JavaType::Array(element) => JavaType::Array(Box::new(erase_java_type_for_pattern(element))),
        other => other.clone(),
    }
}

fn type_key_matches_java_type(type_name: &str, java_ty: &JavaType) -> bool {
    if let JavaType::Nullable(inner) = java_ty {
        return type_key_matches_java_type(type_name, inner);
    }
    let normalized = type_name.trim();
    if let Some(element_name) = normalized.strip_suffix("[]") {
        return matches!(
            java_ty,
            JavaType::Array(element) if type_key_matches_java_type(element_name, element)
        );
    }
    match java_ty {
        JavaType::Nullable(inner) => type_key_matches_java_type(type_name, inner),
        JavaType::Primitive(primitive) => primitive_type_name_matches(normalized, *primitive),
        JavaType::Named { name, .. } | JavaType::Unknown(name) => {
            external_type_name_matches(normalized, name)
        }
        JavaType::Array(_) => false,
        JavaType::Intersection(bounds) => bounds
            .iter()
            .any(|bound| type_key_matches_java_type(normalized, bound)),
        JavaType::Void => matches!(normalized, "void" | "Void" | "()"),
        JavaType::String => {
            external_type_name_matches(normalized, "String")
                || external_type_name_matches(normalized, "java.lang.String")
        }
        JavaType::Wildcard(_) => matches!(normalized, "Object" | "java.lang.Object"),
    }
}

fn primitive_type_name_matches(type_name: &str, primitive: crate::java_ir::PrimitiveType) -> bool {
    let java_name = match primitive {
        crate::java_ir::PrimitiveType::Boolean => "boolean",
        crate::java_ir::PrimitiveType::Byte => "byte",
        crate::java_ir::PrimitiveType::Short => "short",
        crate::java_ir::PrimitiveType::Char => "char",
        crate::java_ir::PrimitiveType::Int => "int",
        crate::java_ir::PrimitiveType::Long => "long",
        crate::java_ir::PrimitiveType::Float => "float",
        crate::java_ir::PrimitiveType::Double => "double",
    };
    type_name.eq_ignore_ascii_case(java_name)
}

fn external_optional_type_name_matches(
    fact_type_name: Option<&str>,
    query_type_name: Option<&str>,
) -> bool {
    match (fact_type_name, query_type_name) {
        (Some(fact_type_name), Some(query_type_name)) => {
            external_type_name_matches(fact_type_name, query_type_name)
        }
        (None, None) => true,
        _ => false,
    }
}

fn external_optional_type_name_directly_matches(
    fact_type_name: Option<&str>,
    query_type_name: Option<&str>,
) -> bool {
    match (fact_type_name, query_type_name) {
        (Some(fact_type_name), Some(query_type_name)) => {
            external_type_name_directly_matches(fact_type_name, query_type_name)
        }
        (None, None) => true,
        _ => false,
    }
}

fn external_method_name_matches(fact_method_name: &str, query_method_name: &str) -> bool {
    if fact_method_name == query_method_name {
        return true;
    }
    let fact_aliases = external_method_name_aliases(fact_method_name);
    external_method_name_aliases(query_method_name)
        .iter()
        .any(|query_alias| {
            fact_aliases
                .iter()
                .any(|fact_alias| fact_alias == query_alias)
        })
}

fn external_api_argument_effects_agree(
    first: &ExternalApiArgumentEffectFact,
    second: &ExternalApiArgumentEffectFact,
) -> bool {
    first.parameter_type == second.parameter_type
        && first.null_message_function == second.null_message_function
        && first.parameter_nullability == second.parameter_nullability
        && first.argument_mutability == second.argument_mutability
        && first.alias_policy == second.alias_policy
        && first.provenance == second.provenance
}

/// Every spelling an external type name can be matched under.
///
/// Memoized because it is a **pure function of its argument** that sits on the
/// hottest path in the translator: `external_type_name_matches` is called once
/// per external-pack member during a linear scan, and it recomputed the alias
/// list — `to_snake_case`, `canonical_external_receiver_type_key`, and several
/// `String` allocations — for *both* names on every comparison.
///
/// Profiled on a seven-method file with one context-summary source: 38% of
/// samples under `external_type_name_matches`, with `to_snake_case` (14.6%),
/// `canonical_external_receiver_type_key` (13.8%) and ~25% in
/// `malloc`/`free`/`realloc` as the self-time leaders. The names repeat
/// constantly across the scan, so almost all of that work was recomputation.
///
/// Safe to cache per thread precisely because it depends on nothing but the
/// string: no facts, no program, no configuration.
fn external_type_name_aliases(type_name: &str) -> Rc<[String]> {
    thread_local! {
        static CACHE: std::cell::RefCell<HashMap<String, Rc<[String]>>> =
            std::cell::RefCell::new(HashMap::new());
    }
    if let Some(cached) = CACHE.with(|cache| cache.borrow().get(type_name).cloned()) {
        return cached;
    }
    let aliases = Rc::<[String]>::from(external_type_name_aliases_uncached(type_name));
    CACHE.with(|cache| {
        cache
            .borrow_mut()
            .insert(type_name.to_string(), aliases.clone())
    });
    aliases
}

fn external_type_name_aliases_uncached(type_name: &str) -> Vec<String> {
    let mut aliases = external_direct_type_name_aliases(type_name).to_vec();
    let canonical = crate::stdlib::canonical_external_receiver_type_key(type_name);
    aliases.extend(nested_type_suffix_aliases(type_name));
    if let Some(simple) = package_qualified_simple_alias(type_name) {
        aliases.extend([
            simple.to_string(),
            crate::stdlib::canonical_external_receiver_type_key(simple),
            crate::parser::to_snake_case(simple),
        ]);
    }
    if let Some(canonical_simple) = package_qualified_simple_alias(&canonical) {
        aliases.extend([
            canonical_simple.to_string(),
            crate::stdlib::canonical_external_receiver_type_key(canonical_simple),
            crate::parser::to_snake_case(canonical_simple),
        ]);
    }
    aliases.sort();
    aliases.dedup();
    aliases
}

fn exception_type_name_matches(fact_type_name: &str, query_type_name: &str) -> bool {
    if external_type_name_matches(fact_type_name, query_type_name) {
        return true;
    }
    let fact_aliases = nested_type_suffix_aliases(fact_type_name);
    let query_aliases = nested_type_suffix_aliases(query_type_name);
    fact_aliases.iter().any(|fact_alias| {
        query_aliases
            .iter()
            .any(|query_alias| query_alias == fact_alias)
            || external_type_name_matches(fact_alias, query_type_name)
    }) || query_aliases
        .iter()
        .any(|query_alias| external_type_name_matches(fact_type_name, query_alias))
}

fn nested_type_suffix_aliases(type_name: &str) -> Vec<String> {
    let segments = type_name.split('.').collect::<Vec<_>>();
    let Some(first_type_segment) = segments
        .iter()
        .position(|segment| segment.chars().next().is_some_and(char::is_uppercase))
    else {
        return Vec::new();
    };
    if first_type_segment + 1 >= segments.len() {
        return Vec::new();
    }
    let suffix = segments[first_type_segment..].join(".");
    let simple = segments.last().copied().unwrap_or(&suffix);
    vec![
        suffix.clone(),
        crate::stdlib::canonical_external_receiver_type_key(&suffix),
        crate::parser::to_snake_case(&suffix),
        simple.to_string(),
        crate::stdlib::canonical_external_receiver_type_key(simple),
        crate::parser::to_snake_case(simple),
    ]
}

fn package_qualified_simple_alias(type_name: &str) -> Option<&str> {
    let (prefix, simple) = type_name.rsplit_once('.')?;
    if prefix
        .split('.')
        .any(|segment| segment.chars().next().is_some_and(char::is_lowercase))
    {
        Some(simple)
    } else {
        None
    }
}

fn nested_type_leaf_alias(type_name: &str) -> bool {
    let Some((prefix, _simple)) = type_name.rsplit_once('.') else {
        return false;
    };
    !prefix
        .split('.')
        .any(|segment| segment.chars().next().is_some_and(char::is_lowercase))
}

fn external_type_name_directly_matches(fact_type_name: &str, query_type_name: &str) -> bool {
    if fact_type_name == query_type_name {
        return true;
    }
    let fact_aliases = external_direct_type_name_aliases(fact_type_name);
    let query_aliases = external_direct_type_name_aliases(query_type_name);
    fact_aliases.iter().any(|fact_alias| {
        query_aliases
            .iter()
            .any(|query_alias| query_alias == fact_alias)
    })
}

fn external_direct_type_name_aliases(type_name: &str) -> Rc<[String]> {
    // Direct matching intentionally excludes leaf/nested suffix aliases.
    // Its spelling calculation is nevertheless just as pure as the broader
    // alias calculation, and is shared by every method-effect lookup.
    thread_local! {
        static CACHE: RefCell<HashMap<String, Rc<[String]>>> = RefCell::new(HashMap::new());
    }
    if let Some(aliases) = CACHE.with(|cache| cache.borrow().get(type_name).cloned()) {
        return aliases;
    }
    let canonical = crate::stdlib::canonical_external_receiver_type_key(type_name);
    let snake = crate::parser::to_snake_case(type_name);
    let mut aliases = vec![type_name.to_string(), canonical, snake];
    aliases.sort();
    aliases.dedup();
    let aliases = Rc::<[String]>::from(aliases);
    CACHE.with(|cache| {
        cache
            .borrow_mut()
            .insert(type_name.to_string(), aliases.clone())
    });
    aliases
}

fn external_field_name_matches(fact_field_name: &str, query_field_name: &str) -> bool {
    if fact_field_name == query_field_name {
        return true;
    }
    let fact_aliases = external_field_name_aliases(fact_field_name);
    let query_aliases = external_field_name_aliases(query_field_name);
    fact_aliases.iter().any(|fact_alias| {
        query_aliases
            .iter()
            .any(|query_alias| query_alias == fact_alias)
    })
}

fn external_field_name_aliases(field_name: &str) -> Vec<String> {
    let canonical = crate::parser::to_snake_case(field_name);
    let mut aliases = vec![field_name.to_string(), canonical];
    aliases.sort();
    aliases.dedup();
    aliases
}

fn method_key_directly_matches(method: &MethodKey, type_name: &str, method_name: &str) -> bool {
    external_type_name_directly_matches(&method.type_name, type_name)
        && (method.method_name == method_name
            || crate::parser::to_snake_case(&method.method_name) == method_name)
}

fn method_key_matches(method: &MethodKey, type_name: &str, method_name: &str) -> bool {
    external_type_name_matches(&method.type_name, type_name)
        && (method.method_name == method_name
            || crate::parser::to_snake_case(&method.method_name) == method_name)
}

fn method_key_simple_owner_alias_is_ambiguous<'a>(
    methods: impl Iterator<Item = &'a MethodKey>,
    type_name: &str,
    method_name: &str,
) -> bool {
    package_simple_owner_alias_is_ambiguous(
        methods.filter_map(|method| {
            (method.method_name == method_name
                || crate::parser::to_snake_case(&method.method_name) == method_name)
                .then_some(method.type_name.as_str())
        }),
        type_name,
    )
}

fn source_equals_override_simple_owner_alias_is_ambiguous(
    facts: &[SourceEqualsOverrideFact],
    type_name: &str,
) -> bool {
    package_simple_owner_alias_is_ambiguous(
        facts.iter().map(|fact| fact.type_name.as_str()),
        type_name,
    )
}

fn dispatch_requirement_simple_owner_alias_is_ambiguous(
    facts: &[DispatchRequirementFact],
    type_name: &str,
) -> bool {
    package_simple_owner_alias_is_ambiguous(
        facts.iter().map(|fact| fact.type_name.as_str()),
        type_name,
    )
}

fn exception_simple_owner_alias_is_ambiguous(facts: &[ExceptionFact], type_name: &str) -> bool {
    package_simple_owner_alias_is_ambiguous(
        facts.iter().map(|fact| fact.type_name.as_str()),
        type_name,
    )
}

fn field_nullability_simple_owner_alias_is_ambiguous(
    facts: &[FieldNullabilityFact],
    type_name: &str,
    field_name: &str,
) -> bool {
    package_simple_owner_alias_is_ambiguous(
        facts.iter().filter_map(|fact| {
            external_field_name_matches(&fact.field.field_name, field_name)
                .then_some(fact.field.type_name.as_str())
        }),
        type_name,
    )
}

fn trivial_accessor_simple_owner_alias_is_ambiguous(
    facts: &[TrivialAccessorFact],
    type_name: &str,
    method_name: &str,
) -> bool {
    package_simple_owner_alias_is_ambiguous(
        facts.iter().filter_map(|fact| {
            (fact.method.method_name == method_name
                || crate::parser::to_snake_case(&fact.method.method_name) == method_name)
                .then_some(fact.method.type_name.as_str())
        }),
        type_name,
    )
}

fn external_constructor_simple_owner_alias_is_ambiguous(
    facts: &[ExternalConstructorFact],
    type_name: &str,
    arg_types: &[JavaType],
) -> bool {
    package_simple_owner_alias_is_ambiguous(
        facts.iter().filter_map(|fact| {
            (fact.arg_types == arg_types
                || fact.provenance == FactProvenance::UserOverride
                || (fact.provenance == FactProvenance::ExternalLibraryPack
                    && fact.arg_types.len() == arg_types.len()))
            .then_some(fact.type_name.as_str())
        }),
        type_name,
    )
}

fn find_external_constructor_argument_effect_for<'a>(
    facts: &'a [ExternalConstructorArgumentEffectFact],
    type_name: &str,
    arg_count: usize,
    parameter_index: usize,
    provenance: FactProvenance,
) -> Option<&'a ExternalConstructorArgumentEffectFact> {
    facts
        .iter()
        .rev()
        .find(|fact| {
            fact.type_name == type_name
                && fact.arg_count == arg_count
                && fact.parameter_index == parameter_index
                && fact.provenance == provenance
        })
        .or_else(|| {
            facts.iter().rev().find(|fact| {
                external_type_name_directly_matches(&fact.type_name, type_name)
                    && fact.arg_count == arg_count
                    && fact.parameter_index == parameter_index
                    && fact.provenance == provenance
            })
        })
        .or_else(|| {
            if external_constructor_argument_effect_simple_owner_alias_is_ambiguous(
                facts,
                type_name,
                arg_count,
                parameter_index,
                provenance,
            ) {
                return None;
            }
            facts.iter().rev().find(|fact| {
                external_type_name_matches(&fact.type_name, type_name)
                    && fact.arg_count == arg_count
                    && fact.parameter_index == parameter_index
                    && fact.provenance == provenance
            })
        })
}

fn external_constructor_argument_effect_simple_owner_alias_is_ambiguous(
    facts: &[ExternalConstructorArgumentEffectFact],
    type_name: &str,
    arg_count: usize,
    parameter_index: usize,
    provenance: FactProvenance,
) -> bool {
    package_simple_owner_alias_is_ambiguous(
        facts.iter().filter_map(|fact| {
            (fact.arg_count == arg_count
                && fact.parameter_index == parameter_index
                && fact.provenance == provenance)
                .then_some(fact.type_name.as_str())
        }),
        type_name,
    )
}

fn find_external_api_argument_effect_for_receiver<'a>(
    facts: &'a [ExternalApiArgumentEffectFact],
    receiver_type: Option<&str>,
    method_name: &str,
    arity_matches: impl Fn(&ExternalApiArgumentEffectFact) -> bool + Copy,
    parameter_index: usize,
    provenance: Option<FactProvenance>,
) -> Option<&'a ExternalApiArgumentEffectFact> {
    facts
        .iter()
        .rev()
        .find(|fact| {
            external_method_name_matches(&fact.method_name, method_name)
                && arity_matches(fact)
                && external_optional_type_name_directly_matches(
                    fact.receiver_type.as_deref(),
                    receiver_type,
                )
                && fact.parameter_index == parameter_index
                && provenance.is_none_or(|provenance| fact.provenance == provenance)
        })
        .or_else(|| {
            if external_api_argument_effect_simple_owner_alias_is_ambiguous(
                facts,
                receiver_type,
                method_name,
                arity_matches,
                parameter_index,
                provenance,
            ) {
                return None;
            }
            facts.iter().rev().find(|fact| {
                external_method_name_matches(&fact.method_name, method_name)
                    && arity_matches(fact)
                    && external_optional_type_name_matches(
                        fact.receiver_type.as_deref(),
                        receiver_type,
                    )
                    && fact.parameter_index == parameter_index
                    && provenance.is_none_or(|provenance| fact.provenance == provenance)
            })
        })
}

fn external_api_argument_effect_simple_owner_alias_is_ambiguous(
    facts: &[ExternalApiArgumentEffectFact],
    receiver_type: Option<&str>,
    method_name: &str,
    arity_matches: impl Fn(&ExternalApiArgumentEffectFact) -> bool,
    parameter_index: usize,
    provenance: Option<FactProvenance>,
) -> bool {
    let Some(receiver_type) = receiver_type else {
        return false;
    };
    package_simple_owner_alias_is_ambiguous(
        facts.iter().filter_map(|fact| {
            (external_method_name_matches(&fact.method_name, method_name)
                && arity_matches(fact)
                && fact.parameter_index == parameter_index
                && provenance.is_none_or(|provenance| fact.provenance == provenance))
            .then_some(fact.receiver_type.as_deref())
            .flatten()
        }),
        receiver_type,
    )
}

fn external_api_effect_receiver_matches_for_fact(
    fact: &ExternalApiEffectFact,
    receiver_type: Option<&str>,
    broad_match_is_ambiguous: bool,
    external_pack_directly_owns_receiver: bool,
) -> bool {
    if optional_external_type_name_directly_matches(fact.receiver_type.as_deref(), receiver_type) {
        return true;
    }
    if fact.provenance == FactProvenance::ExternalLibraryPack
        && !external_pack_directly_owns_receiver
        && receiver_type.is_some_and(|receiver_type| !receiver_type.contains('.'))
        && fact
            .receiver_type
            .as_deref()
            .is_some_and(nested_type_leaf_alias)
    {
        return false;
    }
    !broad_match_is_ambiguous
        && external_optional_type_name_matches(fact.receiver_type.as_deref(), receiver_type)
}

fn find_external_crate_api_mapping_for_receiver<'a>(
    facts: &'a [ExternalCrateApiMappingFact],
    receiver_type: &str,
    method_name: &str,
    arg_count: Option<usize>,
    provenance: Option<FactProvenance>,
) -> Option<&'a ExternalCrateApiMappingFact> {
    facts
        .iter()
        .rev()
        .find(|fact| {
            external_crate_api_mapping_signature_matches(fact, method_name, arg_count, provenance)
                && external_type_name_directly_matches(&fact.receiver_type, receiver_type)
        })
        .or_else(|| {
            if external_crate_api_mapping_simple_owner_alias_is_ambiguous(
                facts,
                receiver_type,
                method_name,
                arg_count,
                provenance,
            ) {
                return None;
            }
            facts.iter().rev().find(|fact| {
                external_crate_api_mapping_signature_matches(
                    fact,
                    method_name,
                    arg_count,
                    provenance,
                ) && external_type_name_matches(&fact.receiver_type, receiver_type)
            })
        })
}

fn external_crate_api_mapping_signature_matches(
    fact: &ExternalCrateApiMappingFact,
    method_name: &str,
    arg_count: Option<usize>,
    provenance: Option<FactProvenance>,
) -> bool {
    fact.method_name == method_name
        && fact.arg_count == arg_count
        && provenance.is_none_or(|provenance| fact.provenance == provenance)
}

fn external_crate_api_mapping_simple_owner_alias_is_ambiguous(
    facts: &[ExternalCrateApiMappingFact],
    receiver_type: &str,
    method_name: &str,
    arg_count: Option<usize>,
    provenance: Option<FactProvenance>,
) -> bool {
    package_simple_owner_alias_is_ambiguous(
        facts.iter().filter_map(|fact| {
            external_crate_api_mapping_signature_matches(fact, method_name, arg_count, provenance)
                .then_some(fact.receiver_type.as_str())
        }),
        receiver_type,
    )
}

fn find_external_crate_api_mapping_for_rust_name<'a>(
    facts: &'a [ExternalCrateApiMappingFact],
    receiver_type: &str,
    rust_name: &str,
    arg_count: Option<usize>,
) -> Option<&'a ExternalCrateApiMappingFact> {
    facts
        .iter()
        .rev()
        .find(|fact| {
            external_crate_api_rust_name_mapping_signature_matches(fact, rust_name, arg_count)
                && external_type_name_directly_matches(&fact.receiver_type, receiver_type)
        })
        .or_else(|| {
            if external_crate_api_rust_name_mapping_simple_owner_alias_is_ambiguous(
                facts,
                receiver_type,
                rust_name,
                arg_count,
            ) {
                return None;
            }
            facts.iter().rev().find(|fact| {
                external_crate_api_rust_name_mapping_signature_matches(fact, rust_name, arg_count)
                    && external_type_name_matches(&fact.receiver_type, receiver_type)
            })
        })
}

fn external_crate_api_rust_name_mapping_signature_matches(
    fact: &ExternalCrateApiMappingFact,
    rust_name: &str,
    arg_count: Option<usize>,
) -> bool {
    fact.rust_name == rust_name && fact.arg_count == arg_count
}

fn external_crate_api_rust_name_mapping_simple_owner_alias_is_ambiguous(
    facts: &[ExternalCrateApiMappingFact],
    receiver_type: &str,
    rust_name: &str,
    arg_count: Option<usize>,
) -> bool {
    package_simple_owner_alias_is_ambiguous(
        facts.iter().filter_map(|fact| {
            external_crate_api_rust_name_mapping_signature_matches(fact, rust_name, arg_count)
                .then_some(fact.receiver_type.as_str())
        }),
        receiver_type,
    )
}

fn find_external_crate_constructor_mapping_for<'a>(
    facts: &'a [ExternalCrateConstructorMappingFact],
    type_name: &str,
    arg_count: usize,
    provenance: Option<FactProvenance>,
) -> Option<&'a ExternalCrateConstructorMappingFact> {
    facts
        .iter()
        .rev()
        .find(|fact| {
            external_crate_constructor_mapping_signature_matches(fact, arg_count, provenance)
                && external_type_name_directly_matches(&fact.type_name, type_name)
        })
        .or_else(|| {
            if external_crate_constructor_mapping_simple_owner_alias_is_ambiguous(
                facts, type_name, arg_count, provenance,
            ) {
                return None;
            }
            facts.iter().rev().find(|fact| {
                external_crate_constructor_mapping_signature_matches(fact, arg_count, provenance)
                    && external_type_name_matches(&fact.type_name, type_name)
            })
        })
}

fn find_external_crate_constructor_type_mapping_for<'a>(
    facts: &'a [ExternalCrateConstructorMappingFact],
    type_name: &str,
    provenance: Option<FactProvenance>,
) -> Option<&'a ExternalCrateConstructorMappingFact> {
    facts
        .iter()
        .rev()
        .find(|fact| {
            fact.rust_type_name.is_some()
                && provenance.is_none_or(|provenance| fact.provenance == provenance)
                && external_type_name_directly_matches(&fact.type_name, type_name)
        })
        .or_else(|| {
            if external_crate_constructor_type_mapping_simple_owner_alias_is_ambiguous(
                facts, type_name, provenance,
            ) {
                return None;
            }
            facts.iter().rev().find(|fact| {
                fact.rust_type_name.is_some()
                    && provenance.is_none_or(|provenance| fact.provenance == provenance)
                    && external_type_name_matches(&fact.type_name, type_name)
            })
        })
}

fn external_crate_constructor_mapping_signature_matches(
    fact: &ExternalCrateConstructorMappingFact,
    arg_count: usize,
    provenance: Option<FactProvenance>,
) -> bool {
    fact.arg_count == arg_count && provenance.is_none_or(|provenance| fact.provenance == provenance)
}

fn external_crate_constructor_mapping_simple_owner_alias_is_ambiguous(
    facts: &[ExternalCrateConstructorMappingFact],
    type_name: &str,
    arg_count: usize,
    provenance: Option<FactProvenance>,
) -> bool {
    package_simple_owner_alias_is_ambiguous(
        facts.iter().filter_map(|fact| {
            external_crate_constructor_mapping_signature_matches(fact, arg_count, provenance)
                .then_some(fact.type_name.as_str())
        }),
        type_name,
    )
}

fn external_crate_constructor_type_mapping_simple_owner_alias_is_ambiguous(
    facts: &[ExternalCrateConstructorMappingFact],
    type_name: &str,
    provenance: Option<FactProvenance>,
) -> bool {
    package_simple_owner_alias_is_ambiguous(
        facts.iter().filter_map(|fact| {
            (fact.rust_type_name.is_some()
                && provenance.is_none_or(|provenance| fact.provenance == provenance))
            .then_some(fact.type_name.as_str())
        }),
        type_name,
    )
}

fn find_external_crate_type_mapping_for<'a>(
    facts: &'a [ExternalCrateTypeMappingFact],
    type_name: &str,
    provenance: Option<FactProvenance>,
) -> Option<&'a ExternalCrateTypeMappingFact> {
    facts
        .iter()
        .rev()
        .find(|fact| {
            provenance.is_none_or(|provenance| fact.provenance == provenance)
                && external_type_name_directly_matches(&fact.type_name, type_name)
        })
        .or_else(|| {
            if external_crate_type_mapping_simple_owner_alias_is_ambiguous(
                facts, type_name, provenance,
            ) {
                return None;
            }
            facts.iter().rev().find(|fact| {
                provenance.is_none_or(|provenance| fact.provenance == provenance)
                    && external_type_name_matches(&fact.type_name, type_name)
            })
        })
}

fn external_crate_type_mapping_simple_owner_alias_is_ambiguous(
    facts: &[ExternalCrateTypeMappingFact],
    type_name: &str,
    provenance: Option<FactProvenance>,
) -> bool {
    package_simple_owner_alias_is_ambiguous(
        facts.iter().filter_map(|fact| {
            provenance
                .is_none_or(|provenance| fact.provenance == provenance)
                .then_some(fact.type_name.as_str())
        }),
        type_name,
    )
}

fn find_external_ffi_handover_for_receiver<'a>(
    facts: &'a [ExternalFfiHandoverFact],
    receiver_type: Option<&str>,
    method_name: &str,
    slot: ExternalFfiHandoverSlot,
    parameter_type: &JavaType,
) -> Option<&'a ExternalFfiHandoverFact> {
    facts
        .iter()
        .rev()
        .find(|fact| {
            external_ffi_handover_signature_matches(fact, method_name, slot, parameter_type)
                && fact.receiver_type.as_deref() == receiver_type
        })
        .or_else(|| {
            facts.iter().rev().find(|fact| {
                external_ffi_handover_signature_matches(fact, method_name, slot, parameter_type)
                    && optional_external_type_name_directly_matches(
                        fact.receiver_type.as_deref(),
                        receiver_type,
                    )
            })
        })
        .or_else(|| {
            if external_ffi_handover_simple_owner_alias_is_ambiguous(
                facts,
                receiver_type,
                method_name,
                slot,
                parameter_type,
            ) {
                return None;
            }
            facts.iter().rev().find(|fact| {
                external_ffi_handover_signature_matches(fact, method_name, slot, parameter_type)
                    && external_optional_type_name_matches(
                        fact.receiver_type.as_deref(),
                        receiver_type,
                    )
            })
        })
        .or_else(|| {
            facts.iter().rev().find(|fact| {
                external_ffi_handover_signature_matches(fact, method_name, slot, parameter_type)
                    && fact.receiver_type.is_none()
            })
        })
}

fn external_ffi_handover_signature_matches(
    fact: &ExternalFfiHandoverFact,
    method_name: &str,
    slot: ExternalFfiHandoverSlot,
    parameter_type: &JavaType,
) -> bool {
    fact.method_name == method_name
        && fact.slot == slot
        && fact
            .parameter_type
            .as_ref()
            .is_none_or(|fact_ty| fact_ty == parameter_type)
}

fn external_ffi_handover_simple_owner_alias_is_ambiguous(
    facts: &[ExternalFfiHandoverFact],
    receiver_type: Option<&str>,
    method_name: &str,
    slot: ExternalFfiHandoverSlot,
    parameter_type: &JavaType,
) -> bool {
    let Some(receiver_type) = receiver_type else {
        return false;
    };
    package_simple_owner_alias_is_ambiguous(
        facts.iter().filter_map(|fact| {
            external_ffi_handover_signature_matches(fact, method_name, slot, parameter_type)
                .then_some(fact.receiver_type.as_deref())
                .flatten()
        }),
        receiver_type,
    )
}

fn find_external_rust_result_for_receiver<'a>(
    facts: &'a [ExternalRustResultFact],
    receiver_type: Option<&str>,
    method_name: &str,
    arg_count: Option<usize>,
    user_override_only: bool,
) -> Option<&'a ExternalRustResultFact> {
    facts
        .iter()
        .rev()
        .find(|fact| {
            external_rust_result_signature_matches(fact, method_name, arg_count, user_override_only)
                && fact.receiver_type.as_deref() == receiver_type
        })
        .or_else(|| {
            facts.iter().rev().find(|fact| {
                external_rust_result_signature_matches(
                    fact,
                    method_name,
                    arg_count,
                    user_override_only,
                ) && optional_external_type_name_directly_matches(
                    fact.receiver_type.as_deref(),
                    receiver_type,
                )
            })
        })
        .or_else(|| {
            if external_rust_result_simple_owner_alias_is_ambiguous(
                facts,
                receiver_type,
                method_name,
                arg_count,
                user_override_only,
            ) {
                return None;
            }
            facts.iter().rev().find(|fact| {
                external_rust_result_signature_matches(
                    fact,
                    method_name,
                    arg_count,
                    user_override_only,
                ) && external_optional_type_name_matches(
                    fact.receiver_type.as_deref(),
                    receiver_type,
                )
            })
        })
}

fn external_rust_result_signature_matches(
    fact: &ExternalRustResultFact,
    method_name: &str,
    arg_count: Option<usize>,
    user_override_only: bool,
) -> bool {
    fact.method_name == method_name
        && fact.arg_count == arg_count
        && (!user_override_only || fact.provenance == FactProvenance::UserOverride)
}

fn external_rust_result_simple_owner_alias_is_ambiguous(
    facts: &[ExternalRustResultFact],
    receiver_type: Option<&str>,
    method_name: &str,
    arg_count: Option<usize>,
    user_override_only: bool,
) -> bool {
    let Some(receiver_type) = receiver_type else {
        return false;
    };
    package_simple_owner_alias_is_ambiguous(
        facts.iter().filter_map(|fact| {
            external_rust_result_signature_matches(fact, method_name, arg_count, user_override_only)
                .then_some(fact.receiver_type.as_deref())
                .flatten()
        }),
        receiver_type,
    )
}

fn find_external_rust_return_type_for_receiver<'a>(
    facts: &'a [ExternalRustReturnTypeFact],
    receiver_type: Option<&str>,
    method_name: &str,
    arg_count: Option<usize>,
    user_override_only: bool,
) -> Option<&'a ExternalRustReturnTypeFact> {
    facts
        .iter()
        .rev()
        .find(|fact| {
            external_rust_return_type_signature_matches(
                fact,
                method_name,
                arg_count,
                user_override_only,
            ) && fact.receiver_type.as_deref() == receiver_type
        })
        .or_else(|| {
            facts.iter().rev().find(|fact| {
                external_rust_return_type_signature_matches(
                    fact,
                    method_name,
                    arg_count,
                    user_override_only,
                ) && optional_external_type_name_directly_matches(
                    fact.receiver_type.as_deref(),
                    receiver_type,
                )
            })
        })
        .or_else(|| {
            if external_rust_return_type_simple_owner_alias_is_ambiguous(
                facts,
                receiver_type,
                method_name,
                arg_count,
                user_override_only,
            ) {
                return None;
            }
            facts.iter().rev().find(|fact| {
                external_rust_return_type_signature_matches(
                    fact,
                    method_name,
                    arg_count,
                    user_override_only,
                ) && external_optional_type_name_matches(
                    fact.receiver_type.as_deref(),
                    receiver_type,
                )
            })
        })
}

fn external_rust_return_type_signature_matches(
    fact: &ExternalRustReturnTypeFact,
    method_name: &str,
    arg_count: Option<usize>,
    user_override_only: bool,
) -> bool {
    fact.method_name == method_name
        && fact.arg_count == arg_count
        && (!user_override_only || fact.provenance == FactProvenance::UserOverride)
}

fn external_rust_return_type_simple_owner_alias_is_ambiguous(
    facts: &[ExternalRustReturnTypeFact],
    receiver_type: Option<&str>,
    method_name: &str,
    arg_count: Option<usize>,
    user_override_only: bool,
) -> bool {
    let Some(receiver_type) = receiver_type else {
        return false;
    };
    package_simple_owner_alias_is_ambiguous(
        facts.iter().filter_map(|fact| {
            external_rust_return_type_signature_matches(
                fact,
                method_name,
                arg_count,
                user_override_only,
            )
            .then_some(fact.receiver_type.as_deref())
            .flatten()
        }),
        receiver_type,
    )
}

fn find_external_constructor_rust_result_for<'a>(
    facts: &'a [ExternalConstructorRustResultFact],
    type_name: &str,
    arg_count: usize,
    provenance: FactProvenance,
) -> Option<&'a ExternalConstructorRustResultFact> {
    facts
        .iter()
        .rev()
        .find(|fact| {
            fact.type_name == type_name
                && fact.arg_count == arg_count
                && fact.provenance == provenance
        })
        .or_else(|| {
            facts.iter().rev().find(|fact| {
                external_type_name_directly_matches(&fact.type_name, type_name)
                    && fact.arg_count == arg_count
                    && fact.provenance == provenance
            })
        })
        .or_else(|| {
            if external_constructor_rust_result_simple_owner_alias_is_ambiguous(
                facts, type_name, arg_count, provenance,
            ) {
                return None;
            }
            facts.iter().rev().find(|fact| {
                external_type_name_matches(&fact.type_name, type_name)
                    && fact.arg_count == arg_count
                    && fact.provenance == provenance
            })
        })
}

fn external_constructor_rust_result_simple_owner_alias_is_ambiguous(
    facts: &[ExternalConstructorRustResultFact],
    type_name: &str,
    arg_count: usize,
    provenance: FactProvenance,
) -> bool {
    package_simple_owner_alias_is_ambiguous(
        facts.iter().filter_map(|fact| {
            (fact.arg_count == arg_count && fact.provenance == provenance)
                .then_some(fact.type_name.as_str())
        }),
        type_name,
    )
}

fn find_external_conversion_adapter_for<'a>(
    facts: &'a [ExternalConversionAdapterFact],
    from_type: &str,
    to_type: &str,
    provenance: FactProvenance,
) -> Option<&'a ExternalConversionAdapterFact> {
    facts
        .iter()
        .rev()
        .find(|fact| {
            fact.from_type == from_type && fact.to_type == to_type && fact.provenance == provenance
        })
        .or_else(|| {
            facts.iter().rev().find(|fact| {
                external_type_name_directly_matches(&fact.from_type, from_type)
                    && external_type_name_directly_matches(&fact.to_type, to_type)
                    && fact.provenance == provenance
            })
        })
        .or_else(|| {
            if external_conversion_adapter_simple_endpoint_alias_is_ambiguous(
                facts, from_type, to_type, provenance,
            ) {
                return None;
            }
            facts.iter().rev().find(|fact| {
                external_type_name_matches(&fact.from_type, from_type)
                    && external_type_name_matches(&fact.to_type, to_type)
                    && fact.provenance == provenance
            })
        })
}

fn external_conversion_adapter_simple_endpoint_alias_is_ambiguous(
    facts: &[ExternalConversionAdapterFact],
    from_type: &str,
    to_type: &str,
    provenance: FactProvenance,
) -> bool {
    package_simple_owner_alias_is_ambiguous(
        facts.iter().filter_map(|fact| {
            (fact.provenance == provenance && external_type_name_matches(&fact.to_type, to_type))
                .then_some(fact.from_type.as_str())
        }),
        from_type,
    ) || package_simple_owner_alias_is_ambiguous(
        facts.iter().filter_map(|fact| {
            (fact.provenance == provenance
                && external_type_name_matches(&fact.from_type, from_type))
            .then_some(fact.to_type.as_str())
        }),
        to_type,
    )
}

fn optional_external_type_name_directly_matches(
    fact_type_name: Option<&str>,
    query_type_name: Option<&str>,
) -> bool {
    match (fact_type_name, query_type_name) {
        (Some(fact_type_name), Some(query_type_name)) => {
            external_type_name_directly_matches(fact_type_name, query_type_name)
        }
        (None, None) => true,
        _ => false,
    }
}

fn unsupported_external_constructor_simple_owner_alias_is_ambiguous(
    facts: &[UnsupportedExternalConstructorFact],
    type_name: &str,
    arg_count: usize,
) -> bool {
    package_simple_owner_alias_is_ambiguous(
        facts
            .iter()
            .filter_map(|fact| (fact.arg_count == arg_count).then_some(fact.type_name.as_str())),
        type_name,
    )
}

fn unsupported_external_api_simple_owner_alias_is_ambiguous(
    facts: &[UnsupportedExternalApiFact],
    receiver_type: &str,
    method_name: &str,
) -> bool {
    package_simple_owner_alias_is_ambiguous(
        facts.iter().filter_map(|fact| {
            (fact.method_name == method_name).then_some(fact.receiver_type.as_str())
        }),
        receiver_type,
    )
}

fn unsupported_external_field_simple_owner_alias_is_ambiguous(
    facts: &[UnsupportedExternalFieldFact],
    type_name: &str,
    field_name: &str,
) -> bool {
    package_simple_owner_alias_is_ambiguous(
        facts.iter().filter_map(|fact| {
            external_field_name_matches(&fact.field.field_name, field_name)
                .then_some(fact.field.type_name.as_str())
        }),
        type_name,
    )
}

fn package_simple_owner_alias_is_ambiguous<'a>(
    owners: impl Iterator<Item = &'a str>,
    type_name: &str,
) -> bool {
    let mut package_owners = HashSet::new();
    for owner in owners {
        let Some(simple_owner) = package_qualified_simple_alias(owner) else {
            continue;
        };
        if external_type_name_directly_matches(simple_owner, type_name) {
            package_owners.insert(owner);
            if package_owners.len() > 1 {
                return true;
            }
        }
    }
    false
}

fn capability_type_name(java_ty: &JavaType) -> Option<&str> {
    java_type_name(java_ty)
}

fn java_type_name(java_ty: &JavaType) -> Option<&str> {
    match java_ty {
        JavaType::String => Some("String"),
        JavaType::Named { name, .. } | JavaType::Unknown(name) => Some(name),
        _ => None,
    }
}

fn type_capability_override_conflicts(overrides: &[TypeCapabilityOverride]) -> Vec<FactDiagnostic> {
    let mut diagnostics = Vec::new();
    for user_override in overrides
        .iter()
        .filter(|fact| fact.provenance == FactProvenance::UserOverride)
    {
        for source_fact in overrides.iter().filter(|fact| {
            fact.provenance == FactProvenance::ParsedSource
                && fact.type_name == user_override.type_name
        }) {
            collect_type_capability_conflicts(source_fact, user_override, &mut diagnostics);
        }
    }
    diagnostics
}

fn collect_type_capability_conflicts(
    source_fact: &TypeCapabilityOverride,
    user_override: &TypeCapabilityOverride,
    diagnostics: &mut Vec<FactDiagnostic>,
) {
    push_bool_conflict(
        "copy",
        source_fact.copy,
        user_override.copy,
        user_override,
        diagnostics,
    );
    push_bool_conflict(
        "clone",
        source_fact.clone,
        user_override.clone,
        user_override,
        diagnostics,
    );
    push_bool_conflict(
        "string_like",
        source_fact.string_like,
        user_override.string_like,
        user_override,
        diagnostics,
    );
    push_bool_conflict(
        "final_type",
        source_fact.final_type,
        user_override.final_type,
        user_override,
        diagnostics,
    );
    push_bool_conflict(
        "object_safe_trait",
        source_fact.object_safe_trait,
        user_override.object_safe_trait,
        user_override,
        diagnostics,
    );
    push_java_type_conflict(
        "sequence_like",
        source_fact.sequence_like.as_ref(),
        user_override.sequence_like.as_ref(),
        user_override,
        diagnostics,
    );
    push_java_type_conflict(
        "extends",
        source_fact.extends.as_ref(),
        user_override.extends.as_ref(),
        user_override,
        diagnostics,
    );
    if !source_fact.implements.is_empty()
        && !user_override.implements.is_empty()
        && source_fact.implements != user_override.implements
    {
        diagnostics.push(FactDiagnostic::new(
            "type_capability_override_conflict",
            format!(
                "type capability override for {} conflicts with source-proven implements facts",
                user_override.type_name
            ),
        ));
    }
}

fn push_bool_conflict(
    field: &str,
    source_value: Option<bool>,
    override_value: Option<bool>,
    override_fact: &TypeCapabilityOverride,
    diagnostics: &mut Vec<FactDiagnostic>,
) {
    if let (Some(source_value), Some(override_value)) = (source_value, override_value)
        && source_value != override_value
    {
        diagnostics.push(FactDiagnostic::new(
            "type_capability_override_conflict",
            format!(
                "type capability override for {} sets {field}={override_value}, conflicting with source-proven {field}={source_value}",
                override_fact.type_name
            ),
        ));
    }
}

fn push_java_type_conflict(
    field: &str,
    source_value: Option<&JavaType>,
    override_value: Option<&JavaType>,
    override_fact: &TypeCapabilityOverride,
    diagnostics: &mut Vec<FactDiagnostic>,
) {
    if let (Some(source_value), Some(override_value)) = (source_value, override_value)
        && source_value != override_value
    {
        diagnostics.push(FactDiagnostic::new(
            "type_capability_override_conflict",
            format!(
                "type capability override for {} sets {field}={override_value:?}, conflicting with source-proven {field}={source_value:?}",
                override_fact.type_name
            ),
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::java_ir::PrimitiveType;

    mod pack_member_fallback_contracts {
        use super::*;

        fn pack(prefix: &str) -> ExternalLibraryPackFact {
            ExternalLibraryPackFact {
                pack_name: "example.pack".into(), package_prefix: prefix.into(),
                mode: ExternalLibraryMode::RustCrateMapping, coverage: ExternalApiCoverage::Mapped,
                rust_target: Some("example_runtime".into()), string_abi: ExternalStringAbi::Utf8,
                provenance: FactProvenance::ExternalLibraryPack,
            }
        }

        fn member(family: usize, owner: &str) -> FactSet {
            let mut facts = FactSet::default();
            let provenance = FactProvenance::ExternalLibraryPack;
            match family {
                0 => facts.external_api_effect_facts.push(ExternalApiEffectFact {
                    method_name: "read".into(), receiver_type: Some(owner.into()), arg_count: Some(0),
                    parameter_patterns: None, role: ExternalApiRole::Getter,
                    receiver_mutability: ReceiverMutabilityFact::ReadOnly,
                    return_type: Some(JavaType::Primitive(PrimitiveType::Int)),
                    return_nullability: NullabilityState::DefinitelyNonNull, thrown: vec![], provenance,
                }),
                1 => facts.external_constructor_facts.push(ExternalConstructorFact {
                    type_name: owner.into(), arg_types: vec![], provenance,
                }),
                2 => facts.external_field_facts.push(ExternalFieldFact {
                    field: FieldKey::named(owner, "value"), field_type: Some(JavaType::String),
                    field_kind: ExternalFieldKind::InstanceField, provenance,
                }),
                3 => facts.external_crate_api_mapping_facts.push(ExternalCrateApiMappingFact {
                    receiver_type: owner.into(), method_name: "read".into(), arg_count: Some(0),
                    rust_name: "read".into(), provenance,
                }),
                4 => facts.external_crate_type_mapping_facts.push(ExternalCrateTypeMappingFact {
                    type_name: owner.into(), rust_type_name: "Widget".into(),
                    reference_identity_method: None, provenance,
                }),
                5 => facts.external_crate_constructor_mapping_facts.push(ExternalCrateConstructorMappingFact {
                    pack_name: Some("unrelated.label".into()), type_name: owner.into(), arg_count: 0,
                    rust_type_name: Some("Widget".into()), rust_name: "new".into(), provenance,
                }),
                _ => unreachable!(),
            }
            facts
        }

        // Old pack-first scan is deliberately independent of the new owner
        // preselection. Keep winner order and structural duplicate semantics.
        fn old_fallback<'a>(facts: &'a FactSet, query: &str) -> Option<&'a ExternalLibraryPackFact> {
            let lookup = facts.external_lookup_index();
            let matches = facts.external_library_packs.iter()
                .filter(|pack| lookup.external_pack_has_member_for_type(pack, query))
                .collect::<Vec<_>>();
            let selected = *matches.last()?;
            if !query.contains('.') && matches.iter().any(|pack| **pack != *selected) {
                return None;
            }
            Some(selected)
        }

        fn old_public<'a>(facts: &'a FactSet, query: &str, mapped: bool) -> Option<&'a ExternalLibraryPackFact> {
            facts.external_library_packs.iter().rev().find(|pack|
                (!mapped || pack.mode == ExternalLibraryMode::RustCrateMapping)
                    && external_pack_directly_owns_type(pack, query))
                .or_else(|| facts.external_library_packs.iter().rev().find(|pack|
                    (!mapped || pack.mode == ExternalLibraryMode::RustCrateMapping)
                        && external_pack_owns_type(pack, query)))
                .or_else(|| old_fallback(facts, query)
                    .filter(|pack| !mapped || pack.mode == ExternalLibraryMode::RustCrateMapping))
        }

        fn position(facts: &FactSet, selected: Option<&ExternalLibraryPackFact>) -> Option<usize> {
            selected.map(|selected| facts.external_library_packs.iter()
                .position(|pack| std::ptr::eq(pack, selected)).unwrap())
        }

        fn compare(facts: &FactSet, query: &str) {
            let lookup = facts.external_lookup_index();
            assert_eq!(position(facts, lookup.external_pack_with_member_for_type(query)),
                position(facts, old_fallback(facts, query)), "fallback {query}");
            assert_eq!(position(facts, facts.external_library_pack_for_type(query)),
                position(facts, old_public(facts, query, false)), "public {query}");
            assert_eq!(position(facts, facts.external_rust_crate_mapping_pack_for_type(query)),
                position(facts, old_public(facts, query, true)), "mapped {query}");
        }

        #[test]
        fn all_six_member_families_preserve_package_identity_and_ownership() {
            for family in 0..6 {
                let mut facts = member(family, "example.Widget");
                facts.external_library_packs.push(pack("example"));
                let lookup = facts.external_lookup_index();
                assert!(lookup.external_pack_with_member_for_type("Widget").is_some(), "family {family}");
                assert!(lookup.external_pack_with_member_for_type("example.Widget").is_some());
                assert!(lookup.external_pack_with_member_for_type("other.Widget").is_none());
                for query in ["Widget", "example.Widget", "other.Widget", "example_widget", "Missing"] {
                    compare(&facts, query);
                }
                facts.external_library_packs[0].package_prefix = "unrelated".into();
                assert!(facts.external_lookup_index().external_pack_with_member_for_type("Widget").is_none(),
                    "matching a member does not prove another pack owns it");
            }
            let mut global = member(0, "example.Widget");
            global.external_api_effect_facts[0].receiver_type = None;
            global.external_library_packs.push(pack("example"));
            assert!(global.external_lookup_index().external_pack_with_member_for_type("Widget").is_none());
        }

        #[test]
        fn duplicates_ambiguity_last_winner_and_mapping_mode_order_remain_distinct() {
            let mut facts = member(3, "example.Outer.Inner");
            let original = pack("example");
            facts.external_library_packs = vec![original.clone(), original.clone()];
            let lookup = facts.external_lookup_index();
            assert_eq!(position(&facts, lookup.external_pack_with_member_for_type("Inner")), Some(1));
            for axis in 0..5 {
                let mut different = original.clone();
                match axis {
                    0 => different.rust_target = Some("other_runtime".into()),
                    1 => different.coverage = ExternalApiCoverage::Conservative,
                    2 => different.string_abi = ExternalStringAbi::Utf16,
                    3 => different.provenance = FactProvenance::UserOverride,
                    _ => different.mode = ExternalLibraryMode::ExternalFactModel,
                }
                facts.external_library_packs[1] = different;
                assert!(facts.external_lookup_index().external_pack_with_member_for_type("Inner").is_none());
                assert_eq!(position(&facts, facts.external_lookup_index()
                    .external_pack_with_member_for_type("example.outer.inner")), Some(1));
                for query in ["Inner", "Outer.Inner", "Outer_Inner", "Outer$Inner", "example.Outer.Inner", "other.Inner"] {
                    compare(&facts, query);
                }
            }
            // Mapping-mode filtering happens after the common fallback winner:
            // prefiltering packs would incorrectly turn ambiguous Inner positive.
            assert!(facts.external_rust_crate_mapping_pack_for_type("Inner").is_none());
            // Direct qualified mapping remains a separate, earlier selection.
            assert_eq!(position(&facts, facts.external_rust_crate_mapping_pack_for_type("example.Outer.Inner")), Some(0));
        }

        #[test]
        fn fresh_queries_observe_append_extend_in_place_changes_and_reordering() {
            let mut facts = FactSet::default();
            facts.external_library_packs.push(pack("example"));
            assert!(facts.external_library_pack_for_type("Widget").is_none());
            facts.extend_from(member(1, "example.Widget"));
            assert!(facts.external_library_pack_for_type("Widget").is_some());
            compare(&facts, "Widget");
            let mut competing = facts.external_library_packs[0].clone();
            competing.pack_name = "other.pack".into();
            facts.external_library_packs.push(competing);
            assert!(facts.external_library_pack_for_type("Widget").is_none());
            facts.external_library_packs[1] = facts.external_library_packs[0].clone();
            assert!(facts.external_library_pack_for_type("Widget").is_some());
            facts.external_constructor_facts[0].type_name = "foreign.Widget".into();
            assert!(facts.external_library_pack_for_type("Widget").is_none());
            facts.external_library_packs[1].package_prefix = "foreign".into();
            assert_eq!(position(&facts, facts.external_library_pack_for_type("Widget")), Some(1));
            facts.external_library_packs.swap(0, 1);
            assert_eq!(position(&facts, facts.external_library_pack_for_type("Widget")), Some(0));
            facts.external_library_packs[0].provenance = FactProvenance::UserOverride;
            for query in ["Widget", "foreign.Widget", "example.Widget"] { compare(&facts, query); }
        }

        #[test]
        fn actual_builtin_catalog_queries_match_the_old_scan() {
            let facts = crate::external_packs::builtin_external_library_pack_facts();
            assert!(!facts.external_library_packs.is_empty());
            for query in ["java.nio.ByteBuffer", "ByteBuffer", "java.io.PrintWriter", "PrintWriter",
                "java.math.BigInteger", "BigInteger", "other.BigInteger", "unknown.Missing"] {
                compare(facts, query);
            }
            for owner in facts.external_constructor_facts.iter().take(3).map(|fact| fact.type_name.as_str()) {
                compare(facts, owner);
                compare(facts, owner.rsplit('.').next().unwrap());
            }
        }

        #[test]
        fn member_matching_work_is_independent_of_pack_count() {
            let mut facts = FactSet::default();
            for family in 0..6 { facts.extend_from(member(family, "example.Widget")); }
            facts.external_library_packs.push(pack("example"));
            for count in [1, 24] {
                facts.external_library_packs.resize(count, pack("example"));
                EXTERNAL_PACK_MEMBER_MATCH_COUNT.with(|calls| calls.set(0));
                assert!(facts.external_lookup_index().external_pack_with_member_for_type("Widget").is_some());
                assert_eq!(EXTERNAL_PACK_MEMBER_MATCH_COUNT.with(std::cell::Cell::get), 6,
                    "query matching visits the six member lists once, not once per pack");
            }
            facts.external_library_packs.clear();
            EXTERNAL_PACK_MEMBER_MATCH_COUNT.with(|calls| calls.set(0));
            assert!(facts.external_lookup_index().external_pack_with_member_for_type("Widget").is_none());
            assert_eq!(EXTERNAL_PACK_MEMBER_MATCH_COUNT.with(std::cell::Cell::get), 0);
        }
    }


    #[test]
    fn facade_overloads_rank_legal_primitive_invocation_conversions() {
        let model = FactSet::default();
        let abi = |formal: &str| FacadeAbiFact {
            key: CallableKey::method_with_params("NumericFacade", "take", Staticness::Instance,
                vec![TypePattern::Exact(TypeKey::named(formal))]),
            rust_path: format!("NumericFacade::take_{formal}"),
            receiver: ReceiverAbi::BorrowedSelf,
            args: vec![FacadeSlot::Owned], return_slot: FacadeSlot::Owned,
            result: ResultAbi::Plain, borrow_source: None, borrowed_return_recovery: None,
            provenance: FactProvenance::BuiltinExternalModel,
        };
        let candidates = vec![abi("int"), abi("long"), abi("double")];
        for actual in [PrimitiveType::Byte, PrimitiveType::Short, PrimitiveType::Char, PrimitiveType::Int] {
            let selected = find_facade_abi_for_call(candidates.iter(), &[JavaType::Primitive(actual)], &model).unwrap();
            assert_eq!(selected.rust_path, "NumericFacade::take_int");
        }
        let selected = find_facade_abi_for_call(candidates.iter().rev(), &[JavaType::Primitive(PrimitiveType::Byte)], &model).unwrap();
        assert_eq!(selected.rust_path, "NumericFacade::take_int");
        let selected = find_facade_abi_for_call(candidates.iter(), &[JavaType::Primitive(PrimitiveType::Long)], &model).unwrap();
        assert_eq!(selected.rust_path, "NumericFacade::take_long");
        let narrow = [abi("short"), abi("char")];
        for actual in [PrimitiveType::Int, PrimitiveType::Boolean, PrimitiveType::Double] {
            assert!(find_facade_abi_for_call(narrow.iter(), &[JavaType::Primitive(actual)], &model).is_none());
        }
        assert!(!callable_key_params_match_java_types(candidates[0].key.params(), &[JavaType::Primitive(PrimitiveType::Byte)]));
        let mut override_abi = abi("int");
        override_abi.rust_path = "UserFacade::take".into();
        override_abi.provenance = FactProvenance::UserOverride;
        let with_override = [abi("int"), override_abi];
        assert_eq!(find_facade_abi_for_call(with_override.iter(), &[JavaType::Primitive(PrimitiveType::Byte)], &model).unwrap().rust_path, "UserFacade::take");
    }

    #[test]
    fn facade_unboxing_preserves_strict_reference_overloads_and_source_identity() {
        let abi = |formal: &str| FacadeAbiFact {
            key: CallableKey::method_with_params("BoxedFacade", "take", Staticness::Instance,
                vec![TypePattern::exact(formal)]),
            rust_path: format!("BoxedFacade::take_{formal}"),
            receiver: ReceiverAbi::BorrowedSelf, args: vec![FacadeSlot::Owned],
            return_slot: FacadeSlot::Owned, result: ResultAbi::Plain, borrow_source: None,
            borrowed_return_recovery: None, provenance: FactProvenance::BuiltinExternalModel,
        };
        let integer = crate::parser::parse_hierarchy_type("java.lang.Integer");
        let nullable = crate::types::optional_java_type(integer.clone());
        let model = FactSet::default();
        for actual in [integer.clone(), nullable.clone()] {
            let primitives = [abi("int"), abi("long"), abi("double")];
            assert_eq!(find_facade_abi_for_call(primitives.iter(), &[actual.clone()], &model).unwrap().rust_path, "BoxedFacade::take_int");
            let strict = [abi("int"), abi("Object")];
            assert_eq!(find_facade_abi_for_call(strict.iter(), &[actual.clone()], &model).unwrap().rust_path, "BoxedFacade::take_Object");
            let mut reference = abi("Object");
            reference.key = CallableKey::method_with_params("BoxedFacade", "take", Staticness::Instance, vec![TypePattern::Any]);
            reference.rust_path = "BoxedFacade::take_generic_reference".into();
            assert_eq!(find_facade_abi_for_call([abi("int"), reference].iter(), &[actual.clone()], &model).unwrap().rust_path, "BoxedFacade::take_generic_reference");
            let strict = [abi("int"), abi("Object"), abi("Number")];
            assert_eq!(find_facade_abi_for_call(strict.iter().rev(), &[actual.clone()], &model).unwrap().rust_path, "BoxedFacade::take_Number");
            let exact = [abi("int"), abi("Number"), abi("java.lang.Integer")];
            assert_eq!(find_facade_abi_for_call(exact.iter(), &[actual], &model).unwrap().rust_path, "BoxedFacade::take_java.lang.Integer");
        }
        let narrowed = [abi("short"), abi("char")];
        assert!(find_facade_abi_for_call(narrowed.iter(), &[nullable], &model).is_none());
        assert!(!callable_key_params_match_java_types(abi("int").key.params(), &[integer]));
        let mut source = FactSet::default();
        source.type_capability_overrides.push(TypeCapabilityOverride {
            type_name: "Integer".into(), copy: None, clone: None, string_like: None,
            sequence_like: None, implements: vec![], extends: None, final_type: None,
            object_safe_trait: None, provenance: FactProvenance::ParsedSource,
        });
        assert!(native_invocation_unboxed_primitive(&crate::parser::parse_hierarchy_type("Integer"), &source).is_none());
    }

    #[test]
    fn native_retained_inputs_follow_the_selected_provider() {
        let mut facts = crate::stdlib::rust_stdlib_signature_facts();
        let mut replacement = facts.facade_abi_for_external_method("java.util.regex.Pattern", "matcher", 1).unwrap().clone();
        assert_eq!(facts.native_retained_input_for_abi(&replacement).unwrap().inputs, [(0, vec![], vec![])]);
        replacement.rust_path = "OtherPattern::matcher".into();
        replacement.provenance = FactProvenance::UserOverride;
        facts.facade_abi_facts.push(replacement.clone());
        let selected = facts.facade_abi_for_external_method("java.util.regex.Pattern", "matcher", 1).unwrap();
        assert!(facts.native_retained_input_for_abi(selected).is_none());
        facts.native_retained_inputs.insert(replacement.key.clone(), NativeRetainedInputContract {
            rust_path: replacement.rust_path.clone(), inputs: vec![],
        });
        let selected = facts.facade_abi_for_external_method("java.util.regex.Pattern", "matcher", 1).unwrap();
        assert!(facts.native_retained_input_for_abi(selected).unwrap().inputs.is_empty());
    }

    #[test]
    fn native_argument_allocations_follow_the_selected_provider() {
        let mut facts = crate::stdlib::rust_stdlib_signature_facts();
        let mut replacement = facts.facade_abi_for_external_method("java.nio.ByteBuffer", "wrap", 1).unwrap().clone();
        assert!(facts.native_argument_allocation_for_abi(&replacement).is_some());
        replacement.rust_path = "OtherBuffer::wrap".into();
        replacement.provenance = FactProvenance::UserOverride;
        facts.facade_abi_facts.push(replacement.clone());
        let selected = facts.facade_abi_for_external_method("java.nio.ByteBuffer", "wrap", 1).unwrap();
        assert!(facts.native_argument_allocation_for_abi(selected).is_none());
        facts.native_argument_allocations.insert(replacement.key.clone(), NativeArgumentAllocationContract {
            rust_path: replacement.rust_path.clone(), arguments: vec![],
        });
        let selected = facts.facade_abi_for_external_method("java.nio.ByteBuffer", "wrap", 1).unwrap();
        assert_eq!(facts.native_argument_allocation_for_abi(selected).unwrap().rust_path, "OtherBuffer::wrap");
    }

    #[test]
    fn native_return_allocations_follow_the_selected_provider() {
        let mut facts = crate::stdlib::rust_stdlib_signature_facts();
        assert!(
            facts
                .native_return_allocation_for("java.nio.ByteBuffer", "array", 0)
                .is_some()
        );
        let mut replacement = facts
            .facade_abi_for_external_method("java.nio.ByteBuffer", "array", 0)
            .unwrap()
            .clone();
        replacement.rust_path = "OtherBuffer::array".into();
        replacement.provenance = FactProvenance::UserOverride;
        facts.facade_abi_facts.push(replacement.clone());
        assert!(
            facts
                .native_return_allocation_for("java.nio.ByteBuffer", "array", 0)
                .is_none()
        );
        facts.native_return_allocations.insert(
            replacement.key.clone(),
            NativeReturnAllocationContract {
                rust_path: replacement.rust_path,
                allocations: vec![],
            },
        );
        assert!(
            facts
                .native_return_allocation_for("java.nio.ByteBuffer", "array", 0)
                .unwrap()
                .allocations
                .is_empty()
        );
    }

    #[test]
    fn constructor_pack_group_does_not_make_unrelated_types_competing_owners() {
        let parsed = crate::external_packs::parse_external_pack_manifest(
            "external-pack dep.group example.Number rust-crate-mapping mapped target=number_runtime\nexternal-pack dep.group example.Mode rust-crate-mapping mapped target=number_runtime\nexternal-pack-constructor dep.group example.Number 1 mapped rust-type=Number rust=new rust-result=true\n",
        );
        assert!(!parsed.diagnostics().has_errors());
        let facts = parsed.facts();
        for name in ["Number", "example.Number"] {
            let pack = facts.external_library_pack_for_type(name).unwrap();
            assert_eq!(pack.package_prefix, "example.Number");
        }
        assert!(
            facts
                .external_library_pack_for_type("other.Number")
                .is_none()
        );
    }

    #[test]
    fn duplicate_pack_evidence_preserves_unambiguous_simple_owner() {
        let parsed = crate::external_packs::parse_external_pack_manifest(
            "external-pack dep.widget example.Widget rust-crate-mapping mapped target=widget_runtime\nexternal-pack-api dep.widget example.Widget size mapped getter read-only definitely-non-null args=0 return=int\n",
        );
        assert!(!parsed.diagnostics().has_errors());
        let mut facts = parsed.facts().clone();
        assert!(facts.external_library_pack_for_type("Widget").is_some());
        facts.extend_from(parsed.facts().clone());
        assert!(facts.external_library_pack_for_type("Widget").is_some());
        let mut competing = parsed.facts().external_library_packs[0].clone();
        competing.pack_name = "other.widget".into();
        competing.rust_target = Some("other_runtime".into());
        facts.external_library_packs.push(competing);
        assert!(facts.external_library_pack_for_type("Widget").is_none());
        assert!(
            facts
                .external_library_pack_for_type("example.Widget")
                .is_some()
        );
    }

    #[test]
    fn callable_header_prefilter_preserves_direct_and_alias_matching() {
        let mut keys = Vec::new();
        for owner in [
            "pkg.Outer.Inner",
            "Outer.Inner",
            "Outer_Inner",
            "other.Inner",
        ] {
            for member in ["read", "write"] {
                for staticness in [
                    Staticness::Static,
                    Staticness::Instance,
                    Staticness::Unknown,
                ] {
                    for arity in [0, 1] {
                        for kind in [CallableKind::Method, CallableKind::Constructor] {
                            for generic_arity in [None, Some(0), Some(1)] {
                                let mut key = CallableKey::method(owner, member, staticness, arity);
                                key.kind = kind;
                                key.generic_arity = generic_arity;
                                keys.push(key);
                            }
                        }
                    }
                }
            }
        }
        for fact in &keys {
            for query in &keys {
                // Keep an independent copy of the previous owner-first rule.
                let reference = |owner_matches: bool| {
                    owner_matches
                        && fact.member_name() == query.member_name()
                        && fact.kind() == query.kind()
                        && (fact.staticness() == query.staticness()
                            || fact.staticness() == Staticness::Unknown
                            || query.staticness() == Staticness::Unknown)
                        && fact.arity() == query.arity()
                        && (fact.generic_arity().is_none()
                            || query.generic_arity().is_none()
                            || fact.generic_arity() == query.generic_arity())
                };
                assert_eq!(
                    callable_key_header_matches(fact, query),
                    reference(external_type_name_matches(
                        fact.owner_type(),
                        query.owner_type()
                    )),
                    "alias {fact:?} {query:?}"
                );
                assert_eq!(
                    callable_key_header_directly_matches(fact, query),
                    reference(external_type_name_directly_matches(
                        fact.owner_type(),
                        query.owner_type()
                    )),
                    "direct {fact:?} {query:?}"
                );
            }
        }
    }

    #[test]
    fn hierarchy_lookup_index_saturates_only_queried_types_and_memoizes_them() {
        let mut facts = FactSet::default();
        facts
            .type_capability_overrides
            .push(TypeCapabilityOverride {
                type_name: "pkg.Child".to_string(),
                copy: None,
                clone: None,
                string_like: None,
                sequence_like: None,
                implements: Vec::new(),
                extends: Some(JavaType::Named {
                    name: "pkg.Parent".to_string(),
                    args: Vec::new(),
                }),
                final_type: None,
                object_safe_trait: None,
                provenance: FactProvenance::ParsedSource,
            });
        let child = JavaType::Named {
            name: "pkg.Child".to_string(),
            args: Vec::new(),
        };
        let index = facts.hierarchy_lookup_index();

        assert!(index.reachable_by_sub_name.borrow().is_empty());
        let first = index.reachable_hierarchy_edges_for_type_with_stats(&child);
        assert_eq!(index.reachable_by_sub_name.borrow().len(), 1);
        let second = index.reachable_hierarchy_edges_for_type_with_stats(&child);
        assert_eq!(index.reachable_by_sub_name.borrow().len(), 1);
        assert_eq!(first, second);
    }

    #[test]
    fn receiver_mutability_join_does_not_let_unknown_summary_hide_mutating_body() {
        let mut facts = FactSet::default();
        for receiver_mutability in [
            ReceiverMutabilityFact::MutatesReceiver,
            ReceiverMutabilityFact::Unknown,
        ] {
            facts.method_effect_facts.push(MethodEffectFact {
                method: MethodKey::named("Worker", "run"),
                receiver_mutability,
                return_nullability: NullabilityState::Unknown,
                thrown: Vec::new(),
                provenance: FactProvenance::ParsedSource,
            });
        }

        assert_eq!(
            facts.method_receiver_mutability_for("Worker", "run"),
            Some(ReceiverMutabilityFact::MutatesReceiver)
        );
    }

    #[test]
    fn external_api_effect_rust_name_fallback_refuses_ambiguous_simple_owner_alias() {
        let mut facts = FactSet::default();
        for (owner, java_method, return_type) in [
            ("a.Item", "a_java_method", JavaType::String),
            (
                "b.Item",
                "b_java_method",
                JavaType::Primitive(PrimitiveType::Int),
            ),
        ] {
            facts
                .external_crate_api_mapping_facts
                .push(ExternalCrateApiMappingFact {
                    receiver_type: owner.to_string(),
                    method_name: java_method.to_string(),
                    arg_count: Some(1),
                    rust_name: "shared_rust_name".to_string(),
                    provenance: FactProvenance::ExternalLibraryPack,
                });
            facts.external_api_effect_facts.push(ExternalApiEffectFact {
                method_name: java_method.to_string(),
                receiver_type: Some(owner.to_string()),
                arg_count: Some(1),
                parameter_patterns: None,
                role: ExternalApiRole::Getter,
                receiver_mutability: ReceiverMutabilityFact::ReadOnly,
                return_type: Some(return_type),
                return_nullability: NullabilityState::DefinitelyNonNull,
                thrown: Vec::new(),
                provenance: FactProvenance::ExternalLibraryPack,
            });
        }

        assert_eq!(
            facts
                .external_api_effect_for_receiver_with_arity_or_rust_name(
                    Some("a.Item"),
                    "shared_rust_name",
                    Some(1),
                )
                .and_then(|fact| fact.return_type.as_ref()),
            Some(&JavaType::String)
        );
        assert_eq!(
            facts
                .external_api_effect_for_receiver_with_arity_or_rust_name(
                    Some("b.Item"),
                    "shared_rust_name",
                    Some(1),
                )
                .and_then(|fact| fact.return_type.as_ref()),
            Some(&JavaType::Primitive(PrimitiveType::Int))
        );
        assert!(
            facts
                .external_api_effect_for_receiver_with_arity_or_rust_name(
                    Some("Item"),
                    "shared_rust_name",
                    Some(1),
                )
                .is_none()
        );
    }

    #[test]
    fn mapped_receiver_effect_lookup_preserves_forward_fact_precedence() {
        let mut facts = FactSet::default();
        for return_type in [JavaType::String, JavaType::Primitive(PrimitiveType::Int)] {
            facts.external_api_effect_facts.push(ExternalApiEffectFact {
                method_name: "value".to_string(),
                receiver_type: Some("example.JavaOwner".to_string()),
                arg_count: Some(0),
                parameter_patterns: None,
                role: ExternalApiRole::Getter,
                receiver_mutability: ReceiverMutabilityFact::ReadOnly,
                return_type: Some(return_type),
                return_nullability: NullabilityState::DefinitelyNonNull,
                thrown: Vec::new(),
                provenance: FactProvenance::ExternalLibraryPack,
            });
        }

        let index = facts.external_lookup_index();
        let effect = index
            .external_api_effect_for_mapped_receiver_with_arity("value", 0, |receiver| {
                receiver == "example.JavaOwner"
            })
            .expect("mapped receiver should resolve");
        assert_eq!(effect.return_type, Some(JavaType::String));
    }

    #[test]
    fn external_type_name_set_index_matches_pairwise_alias_membership() {
        let names = [
            "org.jgrapht.Graph".to_string(),
            "Outer.Inner".to_string(),
            "java.io.InputStream".to_string(),
        ];
        let index = ExternalTypeNameSetIndex::new(&names);
        for query in [
            "Graph",
            "org_jgrapht_graph",
            "Outer$Inner",
            "JavaIoInputStream",
            "UnrelatedType",
        ] {
            assert_eq!(
                index.matches(query),
                names
                    .iter()
                    .any(|name| external_type_name_matches(name, query)),
                "indexed membership diverged for {query}"
            );
        }
    }

    #[test]
    fn external_type_name_lookup_index_matches_ordered_pairwise_rows() {
        let names = [
            "example.BoxedThing",
            "BoxedThing",
            "example.Outer.Inner",
            "other.BoxedThing",
            "example.BoxedThing",
        ];
        let index = ExternalTypeNameLookupIndex::new(names);
        for query in [
            "BoxedThing",
            "example.BoxedThing",
            "example_boxed_thing",
            "Outer$Inner",
            "Inner",
            "example.Outer.Inner",
            "Missing",
        ] {
            let expected = names
                .iter()
                .enumerate()
                .filter_map(|(index, name)| {
                    external_type_name_matches(name, query).then_some(index)
                })
                .collect::<Vec<_>>();
            let actual = index.matching_indices(query);
            assert_eq!(actual.as_ref(), expected.as_slice(), "{query}");
            assert!(Rc::ptr_eq(&actual, &index.matching_indices(query)));
        }
    }

    #[test]
    fn direct_type_alias_memo_preserves_qualified_owner_distinctions() {
        for name in [
            "example.BoxedThing",
            "other.BoxedThing",
            "Outer.Inner",
            "Outer$Inner",
        ] {
            let mut expected = vec![
                name.to_string(),
                crate::stdlib::canonical_external_receiver_type_key(name),
                crate::parser::to_snake_case(name),
            ];
            expected.sort();
            expected.dedup();
            let actual = external_direct_type_name_aliases(name);
            assert_eq!(actual.as_ref(), expected.as_slice());
            assert!(Rc::ptr_eq(
                &actual,
                &external_direct_type_name_aliases(name)
            ));
        }
        assert!(!external_type_name_directly_matches(
            "example.BoxedThing",
            "other.BoxedThing"
        ));
        assert!(!external_type_name_directly_matches(
            "example.BoxedThing",
            "BoxedThing"
        ));
    }
}

#[cfg(test)]
mod constructor_backend_result_contracts {
    use super::*;
    fn mapping(facts: &mut FactSet) {
        facts.external_library_packs.push(ExternalLibraryPackFact {
            pack_name: "writer_backend".into(), package_prefix: "java.io".into(),
            mode: ExternalLibraryMode::RustCrateMapping, coverage: ExternalApiCoverage::Mapped,
            rust_target: Some("mapped_writer".into()), string_abi: ExternalStringAbi::Utf8,
            provenance: FactProvenance::ExternalLibraryPack,
        });
        facts.external_constructor_facts.push(ExternalConstructorFact {
            type_name: "java.io.OutputStreamWriter".into(),
            arg_types: vec![JavaType::Unknown("_".into())],
            provenance: FactProvenance::ExternalLibraryPack,
        });
        facts.external_crate_constructor_mapping_facts.push(ExternalCrateConstructorMappingFact {
            pack_name: Some("writer_backend".into()), type_name: "java.io.OutputStreamWriter".into(),
            arg_count: 1, rust_type_name: Some("MappedWriter".into()), rust_name: "new".into(),
            provenance: FactProvenance::ExternalLibraryPack,
        });
    }
    #[test]
    fn selected_mapped_constructor_cannot_borrow_builtin_result_abi() {
        let mut facts = crate::stdlib::rust_stdlib_signature_facts();
        assert!(facts.external_constructor_rust_result_for("java.io.OutputStreamWriter",1).unwrap().returns_result);
        mapping(&mut facts);
        let ty=JavaType::Named{name:"java.io.OutputStreamWriter".into(),args:vec![]};
        let target=crate::call_plan::plan_new_target_with_facts(&ty,None,&crate::representation::RepresentationPlan::default(),&facts,1);
        assert!(target.external_crate().is_some(),"the selected backend is genuinely a mapped constructor");
        assert!(facts.external_constructor_rust_result_for("java.io.OutputStreamWriter",1).is_none());
        assert!(!crate::call_plan::external_constructor_returns_rust_result(&ty,1,&facts));
        facts.external_constructor_rust_result_facts.push(ExternalConstructorRustResultFact{type_name:"java.io.OutputStreamWriter".into(),arg_count:1,returns_result:true,provenance:FactProvenance::ExternalLibraryPack});
        assert!(facts.external_constructor_rust_result_for("java.io.OutputStreamWriter",1).unwrap().returns_result);
        facts.external_constructor_rust_result_facts.push(ExternalConstructorRustResultFact{type_name:"java.io.OutputStreamWriter".into(),arg_count:1,returns_result:false,provenance:FactProvenance::UserOverride});
        assert!(!facts.external_constructor_rust_result_for("java.io.OutputStreamWriter",1).unwrap().returns_result);
    }
    #[test]
    fn constructor_result_backend_veto_retains_unmodified_native_and_explicit_abi() {
        let mut facts=crate::stdlib::rust_stdlib_signature_facts();
        for name in ["FileOutputStream","java.io.FileOutputStream","OutputStreamWriter","java.io.OutputStreamWriter","BufferedWriter","java.io.BufferedWriter"] {
            for arity in [1,2] {assert!(facts.external_constructor_rust_result_for(name,arity).unwrap().returns_result);}
        }
        facts.hierarchy_overrides.push(HierarchyOverride{type_name:"java.io.BufferedWriter".into(),strategy:HierarchyStrategy::ConcreteStruct,provenance:FactProvenance::UserOverride});
        assert!(facts.external_constructor_rust_result_for("java.io.BufferedWriter",2).is_none());
        facts.external_constructor_rust_result_facts.push(ExternalConstructorRustResultFact{type_name:"java.io.BufferedWriter".into(),arg_count:2,returns_result:true,provenance:FactProvenance::UserOverride});
        assert!(facts.external_constructor_rust_result_for("java.io.BufferedWriter",2).unwrap().returns_result);
    }
}

#[cfg(test)]
mod selected_primitive_schema_contracts {
    use super::*;
    use crate::java_ir::PrimitiveType;
    fn model(formals:&[&str])->FactSet {
        let mut facts=FactSet::default();
        for formal in formals {
            let patterns=vec![TypePattern::exact(*formal)];
            facts.facade_abi_facts.push(FacadeAbiFact {
                key:CallableKey::method_with_params("NativeFactory","make",Staticness::Static,patterns.clone()),
                rust_path:format!("NativeFactory::make_{formal}"),receiver:ReceiverAbi::AssociatedFunction,
                args:vec![FacadeSlot::Owned],return_slot:FacadeSlot::Owned,result:ResultAbi::Plain,
                borrow_source:None,borrowed_return_recovery:None,provenance:FactProvenance::BuiltinExternalModel,
            });
            facts.external_api_effect_facts.push(ExternalApiEffectFact {
                receiver_type:Some("NativeFactory".into()),method_name:"make".into(),arg_count:Some(1),parameter_patterns:Some(patterns),
                role:ExternalApiRole::Getter,receiver_mutability:ReceiverMutabilityFact::ReadOnly,
                return_type:Some(JavaType::Named{name:format!("Result_{formal}"),args:vec![]}),return_nullability:NullabilityState::DefinitelyNonNull,
                thrown:vec![],provenance:FactProvenance::BuiltinExternalModel,
            });
        }
        facts
    }
    #[test]
    fn selected_primitive_schema_uses_the_same_runtime_descriptor_and_specificity() {
        let facts=model(&["double","long","int"]);let index=ExternalFactLookupIndex::new(&facts);
        for primitive in [PrimitiveType::Byte,PrimitiveType::Char,PrimitiveType::Short,PrimitiveType::Int] {
            let args=[JavaType::Primitive(primitive)];
            let abi=facts.facade_abi_for_external_call("NativeFactory","make",1,&args).unwrap();
            let effect=index.external_api_effect_for_selected_primitive_invocation("NativeFactory","make",&args).unwrap();
            assert_eq!(abi.key.params(),effect.parameter_patterns.as_ref().unwrap());
            assert_eq!(effect.return_type,Some(JavaType::Named{name:"Result_int".into(),args:vec![]}));
        }
        let args=[JavaType::Primitive(PrimitiveType::Long)];
        assert_eq!(index.external_api_effect_for_selected_primitive_invocation("NativeFactory","make",&args).unwrap().return_type,Some(JavaType::Named{name:"Result_long".into(),args:vec![]}));
        assert!(index.external_api_effect_for_call(Some("NativeFactory"),"make",&[JavaType::Primitive(PrimitiveType::Byte)]).is_none(),"ordinary exact fact matching must remain exact");
    }
    #[test]
    fn selected_primitive_schema_rejects_narrowing_boolean_reference_and_unknown() {
        let facts=model(&["short"]);let index=ExternalFactLookupIndex::new(&facts);
        for arg in [JavaType::Primitive(PrimitiveType::Int),JavaType::Primitive(PrimitiveType::Boolean),JavaType::Primitive(PrimitiveType::Double),JavaType::String,JavaType::Unknown("call".into())] {
            assert!(index.external_api_effect_for_selected_primitive_invocation("NativeFactory","make",&[arg]).is_none());
        }
    }
    #[test]
    fn selected_primitive_schema_refuses_conflicting_provider_recipes_and_descriptors() {
        let mut facts=model(&["long"]);let mut conflict=facts.facade_abi_facts[0].clone();conflict.rust_path="OtherProvider::make".into();facts.facade_abi_facts.push(conflict);
        assert!(ExternalFactLookupIndex::new(&facts).external_api_effect_for_selected_primitive_invocation("NativeFactory","make",&[JavaType::Primitive(PrimitiveType::Int)]).is_none());
        facts.facade_abi_facts.pop();facts.external_api_effect_facts[0].provenance=FactProvenance::UserOverride;
        assert!(ExternalFactLookupIndex::new(&facts).external_api_effect_for_selected_primitive_invocation("NativeFactory","make",&[JavaType::Primitive(PrimitiveType::Int)]).is_none(),"logical and physical selected providers must agree");
    }
    #[test]
    fn selected_primitive_schema_keeps_exact_unknown_override_terminal() {
        let mut facts=model(&["long"]);let mut selected=facts.external_api_effect_facts[0].clone();selected.provenance=FactProvenance::UserOverride;selected.parameter_patterns=Some(vec![TypePattern::exact("int")]);selected.return_type=None;facts.external_api_effect_facts.push(selected);
        let found=ExternalFactLookupIndex::new(&facts).external_api_effect_for_selected_primitive_invocation("NativeFactory","make",&[JavaType::Primitive(PrimitiveType::Int)]).unwrap();
        assert_eq!(found.provenance,FactProvenance::UserOverride);assert!(found.return_type.is_none());
    }
}

#[cfg(test)]
#[path = "string_reader_facade_owner_tests.rs"]
mod string_reader_facade_owner_contracts;

#[cfg(test)]
#[path = "facts_nullary_facade_lookup_tests.rs"]
mod nullary_facade_lookup_contracts;

#[cfg(test)]
mod native_process_launch_profile_contracts {
    use super::{FactSet, NativeProcessLaunchProfile};

    #[test]
    fn deployment_profile_survives_default_and_selected_fact_merges() {
        let selected = Some(NativeProcessLaunchProfile::LinuxGnu64Utf8Classpath);
        assert_eq!(FactSet::default().native_process_launch_profile, None);
        for (left, right, expected) in [
            (None, None, None),
            (None, selected, selected),
            (selected, None, selected),
            (selected, selected, selected),
        ] {
            let mut facts = FactSet {
                native_process_launch_profile: left,
                ..FactSet::default()
            };
            facts.extend_from(FactSet {
                native_process_launch_profile: right,
                ..FactSet::default()
            });
            assert_eq!(facts.native_process_launch_profile, expected);
            assert_eq!(facts.clone().native_process_launch_profile, expected);
            assert!(facts.original_raw_collection_context.is_none());
            assert!(facts.original_object_equals_context.is_none());
            assert!(facts.original_object_hash_context.is_none());
            assert!(facts.original_anonymous_class_context.is_none());
        }
    }
}
