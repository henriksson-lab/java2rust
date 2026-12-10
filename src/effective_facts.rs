use crate::facts::{
    DispatchRequirementKind, ExternalFactLookupIndex, ExternalLibraryPackFact, FactProvenance,
    FactSet, HierarchyEdgeFact, HierarchyOverride, HierarchyStrategy, ObjectSafetyFact,
    ObjectSafetyViolation, OwnedRecoveryCapability, OwnedRecoveryCapabilityFact,
    TypeCapabilityOverride,
};
use crate::java_ir::JavaType;
use crate::slot_shape::TypeCapabilities;
use crate::types::{
    contains_wildcard_type, is_known_raw_generic_type, is_optional_or_result_type,
    is_raw_generic_counterpart, is_unchecked_generic_counterpart,
};
use std::{cell::RefCell, ops::Range, rc::Rc};

#[derive(Default)]
struct TypeFactLookupSession {
    facts_address: usize,
    capabilities: Option<crate::facts::ExternalTypeNameLookupIndex>,
    hierarchy: Option<crate::facts::ExternalTypeNameLookupIndex>,
    parsed_source_names: Option<std::collections::HashSet<String>>,
    default_native_owners: std::collections::HashMap<String, bool>,
}

thread_local! {
    static TYPE_FACT_LOOKUP_SESSION: RefCell<Option<TypeFactLookupSession>> = const {
        RefCell::new(None)
    };
}

/// Keep indexes only while the selected FactSet is immutably borrowed. The
/// session owns names and row numbers, never references or dereferenced raw
/// pointers. Other FactSets still use the ordinary scan. Nesting and unwinding
/// restore the previous session, so allocation reuse cannot leak old facts.
pub(crate) fn with_type_fact_lookup_session<R>(facts: &FactSet, f: impl FnOnce() -> R) -> R {
    TYPE_FACT_LOOKUP_SESSION.with(|slot| {
        let previous = slot.replace(Some(TypeFactLookupSession {
            facts_address: std::ptr::from_ref(facts) as usize,
            ..Default::default()
        }));
        struct Restore<'a> {
            slot: &'a RefCell<Option<TypeFactLookupSession>>,
            previous: Option<TypeFactLookupSession>,
        }
        impl Drop for Restore<'_> {
            fn drop(&mut self) {
                self.slot.replace(self.previous.take());
            }
        }
        let _restore = Restore { slot, previous };
        f()
    })
}

/// Cache only a facts-dependent backend veto during the existing immutable
/// borrow. Exact query spelling matters for SOURCE and configured aliases;
/// lexical TypeEnv checks and physical header readiness remain caller-owned.
pub(crate) fn native_backend_owner_in_lookup_session(
    facts: &FactSet,
    owner: &str,
    compute: impl FnOnce() -> bool,
) -> bool {
    let address = std::ptr::from_ref(facts) as usize;
    let cached = TYPE_FACT_LOOKUP_SESSION.with(|slot| {
        slot.borrow()
            .as_ref()
            .filter(|session| session.facts_address == address)
            .and_then(|session| session.default_native_owners.get(owner).copied())
    });
    if let Some(value) = cached {
        return value;
    }
    // Computing calls other EffectiveFacts lookups. Release the session
    // borrow first, and never cache a different FactSet in this session.
    let value = compute();
    TYPE_FACT_LOOKUP_SESSION.with(|slot| {
        if let Some(session) = slot
            .borrow_mut()
            .as_mut()
            .filter(|session| session.facts_address == address)
        {
            session.default_native_owners.insert(owner.to_owned(), value);
        }
    });
    value
}

#[derive(Clone, Copy)]
enum TypeFactKind {
    Capabilities,
    Hierarchy,
}

struct TypeFactCandidates {
    indices: Option<Rc<[usize]>>,
    range: Range<usize>,
}

impl Iterator for TypeFactCandidates {
    type Item = usize;
    fn next(&mut self) -> Option<usize> {
        let index = self.range.next()?;
        Some(
            self.indices
                .as_ref()
                .map_or(index, |indices| indices[index]),
        )
    }
}

fn type_fact_candidates(facts: &FactSet, kind: TypeFactKind, name: &str) -> TypeFactCandidates {
    let indices = TYPE_FACT_LOOKUP_SESSION.with(|slot| {
        let mut session = slot.borrow_mut();
        let session = session
            .as_mut()
            .filter(|session| session.facts_address == std::ptr::from_ref(facts) as usize)?;
        let index = match kind {
            TypeFactKind::Capabilities => session.capabilities.get_or_insert_with(|| {
                crate::facts::ExternalTypeNameLookupIndex::new(
                    facts
                        .type_capability_overrides
                        .iter()
                        .map(|fact| fact.type_name.as_str()),
                )
            }),
            TypeFactKind::Hierarchy => session.hierarchy.get_or_insert_with(|| {
                crate::facts::ExternalTypeNameLookupIndex::new(
                    facts
                        .hierarchy_overrides
                        .iter()
                        .map(|fact| fact.type_name.as_str()),
                )
            }),
        };
        Some(index.matching_indices(name))
    });
    let count = indices.as_ref().map_or_else(
        || match kind {
            TypeFactKind::Capabilities => facts.type_capability_overrides.len(),
            TypeFactKind::Hierarchy => facts.hierarchy_overrides.len(),
        },
        |indices| indices.len(),
    );
    TypeFactCandidates {
        indices,
        range: 0..count,
    }
}

#[derive(Debug, Clone, Copy)]
pub struct EffectiveFacts<'a> {
    facts: &'a FactSet,
    external_index: Option<&'a ExternalFactLookupIndex<'a>>,
    nested_collection_views: &'a [(JavaType, crate::slot_shape::ViewShape)],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EffectiveFact<T> {
    value: T,
    provenance: FactProvenance,
}

impl<T> EffectiveFact<T> {
    pub fn new(value: T, provenance: FactProvenance) -> Self {
        Self { value, provenance }
    }

    pub fn value(&self) -> &T {
        &self.value
    }

    pub fn provenance(&self) -> FactProvenance {
        self.provenance
    }

    pub fn into_value(self) -> T {
        self.value
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CastTypeCapabilityPolicy {
    actual: JavaType,
    target: JavaType,
    optional_or_result: bool,
    raw_or_wildcard: bool,
    unchecked_generic: bool,
}

impl CastTypeCapabilityPolicy {
    pub fn new(
        actual: JavaType,
        target: JavaType,
        optional_or_result: bool,
        raw_or_wildcard: bool,
        unchecked_generic: bool,
    ) -> Self {
        Self {
            actual,
            target,
            optional_or_result,
            raw_or_wildcard,
            unchecked_generic,
        }
    }

    pub fn actual(&self) -> &JavaType {
        &self.actual
    }

    pub fn target(&self) -> &JavaType {
        &self.target
    }

    pub fn optional_or_result(&self) -> bool {
        self.optional_or_result
    }

    pub fn raw_or_wildcard(&self) -> bool {
        self.raw_or_wildcard
    }

    pub fn unchecked_generic(&self) -> bool {
        self.unchecked_generic
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstanceOfTargetCapabilityPolicy {
    target: JavaType,
    primitive_target: bool,
    raw_or_wildcard_target: bool,
}

impl InstanceOfTargetCapabilityPolicy {
    pub fn new(target: JavaType, primitive_target: bool, raw_or_wildcard_target: bool) -> Self {
        Self {
            target,
            primitive_target,
            raw_or_wildcard_target,
        }
    }

    pub fn target(&self) -> &JavaType {
        &self.target
    }

    pub fn primitive_target(&self) -> bool {
        self.primitive_target
    }

    pub fn raw_or_wildcard_target(&self) -> bool {
        self.raw_or_wildcard_target
    }
}

impl<'a> EffectiveFacts<'a> {
    /// Where values of `type_name` live.
    pub fn storage_placement_for(
        &self,
        type_name: &str,
    ) -> crate::storage_strategy::StoragePlacement {
        self.facts.storage_placement_for(type_name)
    }

    /// Which pointer `type_name`'s shared handle must be.
    pub fn shared_handle_for(&self, type_name: &str) -> crate::storage_strategy::SharedHandle {
        self.facts.shared_handle_for(type_name)
    }

    /// How values of `type_name` are held; see [`FactSet::storage_strategy_for`].
    pub fn storage_strategy_for(
        &self,
        type_name: &str,
    ) -> crate::storage_strategy::StorageStrategy {
        self.facts.storage_strategy_for(type_name)
    }

    pub fn new(facts: &'a FactSet) -> Self {
        Self {
            nested_collection_views: &[],
            facts,
            external_index: None,
        }
    }

    /// Underlying immutable facts for projections which also need the slot
    /// storage helpers. Keep contextual lookups on `EffectiveFacts` itself.
    pub(crate) fn base_facts(&self) -> &'a FactSet {
        self.facts
    }

    pub(crate) fn has_parsed_source_definition(&self, ty: &JavaType) -> bool {
        capability_type_name(ty)
            .is_some_and(|name| self.has_parsed_source_type_capability_for_name(name))
    }

    pub(crate) fn parsed_source_controls_native_carrier(&self, ty: &JavaType) -> bool {
        self.has_parsed_source_definition(ty)
            && !self.type_capability_overrides_for(ty).any(|fact| {
                fact.provenance == FactProvenance::UserOverride
                    && (fact.sequence_like.is_some() || fact.string_like == Some(true))
            })
    }

    pub fn with_external_index(
        facts: &'a FactSet,
        external_index: &'a ExternalFactLookupIndex<'a>,
    ) -> Self {
        Self {
            facts,
            external_index: Some(external_index),
            nested_collection_views: &[],
        }
    }

    pub(crate) fn with_nested_collection_views<'b>(
        self,
        views: &'b [(JavaType, crate::slot_shape::ViewShape)],
    ) -> EffectiveFacts<'b>
    where
        'a: 'b,
    {
        EffectiveFacts {
            facts: self.facts,
            external_index: self.external_index,
            nested_collection_views: if views.is_empty() {
                self.nested_collection_views
            } else {
                views
            },
        }
    }

    pub(crate) fn nested_collection_view(
        &self,
        ty: &JavaType,
    ) -> Option<&crate::slot_shape::ViewShape> {
        self.nested_collection_views
            .iter()
            .find_map(|(key, view)| (key == ty).then_some(view))
    }

    pub fn generic_parameter_is_input_only(&self, type_name: &str, parameter_index: usize) -> bool {
        self.facts
            .generic_parameter_is_input_only(type_name, parameter_index)
    }

    pub fn uses_java_string_identity_representation(&self) -> bool {
        self.facts.java_string_identity_representation
    }

    pub fn hierarchy_overrides(&self) -> &'a [HierarchyOverride] {
        &self.facts.hierarchy_overrides
    }

    pub(crate) fn allows_platform_hierarchy_fallback(&self, name: &str) -> bool {
        !self.has_parsed_source_type_capability_for_name(name)
            && !self
                .hierarchy_overrides_for_name(name)
                .any(|fact| fact.provenance == FactProvenance::UserOverride)
    }

    pub fn external_library_pack_for_type(
        &self,
        type_name: &str,
    ) -> Option<&'a ExternalLibraryPackFact> {
        match self.external_index {
            Some(index) => index.external_library_pack_for_type(type_name),
            None => self.facts.external_library_pack_for_type(type_name),
        }
    }

    pub fn external_rust_crate_mapping_pack_for_type(
        &self,
        type_name: &str,
    ) -> Option<&'a ExternalLibraryPackFact> {
        match self.external_index {
            Some(index) => index.external_rust_crate_mapping_pack_for_type(type_name),
            None => self
                .facts
                .external_rust_crate_mapping_pack_for_type(type_name),
        }
    }

    pub fn external_crate_rust_type_name_for(&self, type_name: &str) -> Option<&'a str> {
        self.facts.external_crate_rust_type_name_for(type_name)
    }

    pub(crate) fn external_crate_reference_identity_method_for(
        &self,
        type_name: &str,
    ) -> Option<&'a str> {
        self.facts
            .external_crate_reference_identity_method_for(type_name)
    }

    pub fn dispatch_requirements_for(&self, type_name: &str) -> Vec<DispatchRequirementKind> {
        self.facts.dispatch_requirements_for(type_name)
    }

    pub fn hierarchy_edges_for_type(&self, java_ty: &JavaType) -> Vec<HierarchyEdgeFact> {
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

    pub fn extends_type_for(&self, java_ty: &JavaType) -> Option<JavaType> {
        self.type_capabilities_for(java_ty).extends().cloned()
    }

    pub fn implemented_types_for(&self, java_ty: &JavaType) -> Vec<JavaType> {
        self.type_capabilities_for(java_ty).implements().to_vec()
    }

    pub fn cast_type_capability_policy(
        &self,
        actual: &JavaType,
        target: &JavaType,
    ) -> CastTypeCapabilityPolicy {
        CastTypeCapabilityPolicy::new(
            actual.clone(),
            target.clone(),
            is_optional_or_result_type(actual) || is_optional_or_result_type(target),
            contains_wildcard_type(actual)
                || contains_wildcard_type(target)
                || is_raw_generic_counterpart(actual, target),
            is_unchecked_generic_counterpart(actual, target),
        )
    }

    pub fn instanceof_target_capability_policy(
        &self,
        target: &JavaType,
    ) -> InstanceOfTargetCapabilityPolicy {
        InstanceOfTargetCapabilityPolicy::new(
            target.clone(),
            matches!(target, JavaType::Primitive(_)),
            contains_wildcard_type(target)
                || matches!(target, JavaType::Wildcard(_))
                || is_known_raw_generic_type(target),
        )
    }

    pub fn object_safe_trait_fact_for_name(&self, type_name: &str) -> Option<bool> {
        self.object_safe_trait_fact_for_name_with_provenance(type_name)
            .map(EffectiveFact::into_value)
    }

    pub fn object_safe_trait_fact_for_name_with_provenance(
        &self,
        type_name: &str,
    ) -> Option<EffectiveFact<bool>> {
        let override_fact = self
            .facts
            .type_capability_overrides
            .iter()
            .filter(|override_fact| {
                object_safety_type_name_matches(&override_fact.type_name, type_name)
            })
            .filter_map(|override_fact| {
                override_fact
                    .object_safe_trait
                    .map(|value| EffectiveFact::new(value, override_fact.provenance))
            })
            .max_by_key(effective_fact_precedence_key);
        let source_fact = self
            .facts
            .object_safety_facts
            .iter()
            .filter(|fact| object_safety_type_name_matches(&fact.type_name, type_name))
            .map(|fact| EffectiveFact::new(fact.object_safe, fact.provenance))
            .max_by_key(effective_fact_precedence_key);
        effective_fact_max_by_precedence(override_fact, source_fact)
    }

    fn object_safety_fact_for_name_with_effective_precedence(
        &self,
        type_name: &str,
    ) -> Option<&'a ObjectSafetyFact> {
        self.facts
            .object_safety_facts
            .iter()
            .filter(|fact| object_safety_type_name_matches(&fact.type_name, type_name))
            .max_by_key(|fact| fact_precedence_key(fact.provenance))
    }

    pub fn object_safety_violation_for_name(
        &self,
        type_name: &str,
    ) -> Option<ObjectSafetyViolation> {
        let object_safe = self.object_safe_trait_fact_for_name_with_provenance(type_name)?;
        if *object_safe.value() {
            return None;
        }
        self.object_safety_fact_for_name_with_effective_precedence(type_name)
            .filter(|fact| fact.provenance == object_safe.provenance())
            .and_then(|fact| fact.violations.first().cloned())
            .or(Some(ObjectSafetyViolation::ExplicitNonObjectSafeFact {
                provenance: object_safe.provenance(),
            }))
    }

    pub fn object_safe_trait_fact_for(&self, java_ty: &JavaType) -> Option<bool> {
        capability_type_name(java_ty)
            .and_then(|type_name| self.object_safe_trait_fact_for_name(type_name))
    }

    pub fn object_safety_fact_for_name(&self, type_name: &str) -> Option<&'a ObjectSafetyFact> {
        self.object_safety_fact_for_name_with_effective_precedence(type_name)
    }

    pub fn closed_hierarchy_fact_for_name(&self, type_name: &str) -> Option<bool> {
        self.closed_hierarchy_fact_for_name_with_provenance(type_name)
            .map(EffectiveFact::into_value)
    }

    pub fn closed_hierarchy_fact_for_name_with_provenance(
        &self,
        type_name: &str,
    ) -> Option<EffectiveFact<bool>> {
        self.facts
            .closed_hierarchy_facts
            .iter()
            .filter(|fact| type_name_matches(&fact.type_name, type_name))
            .map(|fact| EffectiveFact::new(fact.closed, fact.provenance))
            .max_by_key(effective_fact_precedence_key)
    }

    pub fn sealed_permitted_subtypes_for(
        &self,
        type_name: &str,
    ) -> Option<EffectiveFact<Vec<String>>> {
        self.facts
            .sealed_permits_facts
            .iter()
            .filter(|fact| type_name_matches(&fact.type_name, type_name))
            .map(|fact| EffectiveFact::new(fact.permitted_subtypes.clone(), fact.provenance))
            .max_by_key(effective_fact_precedence_key)
    }

    pub fn closed_hierarchy_variants_for(
        &self,
        type_name: &str,
        direct_subtypes: &[String],
    ) -> Option<Vec<String>> {
        if self.closed_hierarchy_fact_for_name(type_name) != Some(true) {
            return None;
        }
        if direct_subtypes.is_empty() {
            return None;
        }
        let all_variants_are_final = direct_subtypes.iter().all(|subtype| {
            self.is_final_type(&JavaType::Named {
                name: subtype.clone(),
                args: Vec::new(),
            })
        });
        all_variants_are_final.then(|| direct_subtypes.to_vec())
    }

    pub fn is_final_type(&self, java_ty: &JavaType) -> bool {
        self.type_capabilities_for(java_ty).is_final_type()
    }

    pub fn has_object_representation_facts(&self, java_ty: &JavaType) -> bool {
        self.object_safe_trait_fact_for(java_ty).is_some()
            || capability_type_name(java_ty).is_some_and(|type_name| {
                self.hierarchy_overrides_for_name(type_name)
                    .any(|override_fact| {
                        !fallback_override_conflicts_with_parsed_source(
                            override_fact,
                            type_name,
                            self.facts,
                        )
                    })
                    || self.closed_hierarchy_fact_for_name(type_name).is_some()
            })
    }

    pub fn has_parsed_source_type_capability_for_name(&self, type_name: &str) -> bool {
        if let Some(found) = TYPE_FACT_LOOKUP_SESSION.with(|slot| {
            let mut session = slot.borrow_mut();
            let session = session.as_mut().filter(|session| {
                session.facts_address == std::ptr::from_ref(self.facts) as usize
            })?;
            let names = session.parsed_source_names.get_or_insert_with(|| {
                self.facts
                    .type_capability_overrides
                    .iter()
                    .filter(|capability| capability.provenance == FactProvenance::ParsedSource)
                    .flat_map(|capability| {
                        [
                            capability.type_name.clone(),
                            crate::java_naming::rust_name_for_java_named_type(
                                &capability.type_name,
                            ),
                        ]
                    })
                    .collect()
            });
            Some(names.contains(type_name))
        }) {
            return found;
        }
        self.facts
            .type_capability_overrides
            .iter()
            .any(|capability| {
                capability.provenance == FactProvenance::ParsedSource
                    && source_type_name_matches(&capability.type_name, type_name)
            })
    }

    pub(crate) fn has_external_final_erased_facade_for_name(&self, name: &str) -> bool {
        if self.has_parsed_source_type_capability_for_name(name) {
            return false;
        }
        let erased = JavaType::Named {
            name: name.to_string(),
            args: Vec::new(),
        };
        (matches!(
            self.object_representation_override_strategy_for(&erased),
            Some(HierarchyStrategy::ErasedObject)
        ) && self.is_final_type(&erased))
            || crate::external_packs::builtin_external_final_erased_object_type(name)
    }

    pub fn object_representation_override_strategy_for(
        &self,
        java_ty: &JavaType,
    ) -> Option<&'a HierarchyStrategy> {
        // Modeled functional interfaces have a concrete runtime facade whose
        // Rc-backed callable performs dispatch. Derived open-hierarchy facts
        // must not erase that ABI merely because source implementors exist.
        if self.native_functional_carrier(java_ty).is_some() {
            return Some(&HierarchyStrategy::ConcreteStruct);
        }
        let type_name = capability_type_name(java_ty)?;
        self.hierarchy_overrides_for_name(type_name)
            .filter(|override_fact| {
                !fallback_override_conflicts_with_parsed_source(
                    override_fact,
                    type_name,
                    self.facts,
                )
            })
            .max_by_key(|override_fact| {
                (
                    fact_precedence_key(override_fact.provenance),
                    hierarchy_strategy_specificity_rank(&override_fact.strategy),
                )
            })
            .map(|override_fact| &override_fact.strategy)
    }

    pub(crate) fn native_functional_carrier(
        &self,
        java_ty: &JavaType,
    ) -> Option<crate::stdlib::FunctionalInterfaceShape> {
        let name = capability_type_name(java_ty)?;
        // Most queried types are not SAMs. Reject them before any source or
        // override lookup, retaining the cheap path for ordinary slot queries.
        let shape = crate::stdlib::functional_interface_shape(
            &crate::stdlib::canonical_external_receiver_type_key(name),
        )?;
        if matches!(name, "AutoCloseable" | "java.lang.AutoCloseable")
            && (!crate::native_operation_backend::default_owner("java.lang.AutoCloseable", self.facts)
                || !crate::native_operation_backend::default_member("java.lang.AutoCloseable", "close", 0, &[], self.facts))
        {
            return None;
        }
        if self.has_parsed_source_type_capability_for_name(name)
            || self.hierarchy_overrides_for_name(name).any(|fact| {
                fact.provenance == FactProvenance::UserOverride
                    && fact.strategy != HierarchyStrategy::ConcreteStruct
            })
        {
            return None;
        }
        Some(shape)
    }

    /// Modeled cursors own shared operation/state handles internally; cloning
    /// preserves cursor identity without an outer allocation wrapper.
    pub(crate) fn native_list_cursor_element_type(&self, java_ty: &JavaType) -> Option<JavaType> {
        self.native_cursor_element_type_for_names(
            java_ty,
            &["ListIterator", "java.util.ListIterator", "JavaListIterator"],
        )
    }

    /// These concrete native text facades retain their mutable allocation
    /// internally, including widening a builder/buffer to CharSequence.
    pub(crate) fn native_text_reference_carrier(&self, java_ty: &JavaType) -> bool {
        let ty = crate::types::optional_element_type(java_ty).unwrap_or_else(|| java_ty.clone());
        let Some(name) = capability_type_name(&ty) else {
            return false;
        };
        matches!(
            crate::stdlib::canonical_external_receiver_type_key(name).as_str(),
            "StringBuilder" | "StringBuffer" | "CharSequence" | "CharBuffer"
        ) && self.allows_platform_hierarchy_fallback(name)
    }

    /// Exact default-JDK Throwable carriers own shared exception identity and
    /// suppressed state internally. SOURCE/native-base inheritance does not
    /// establish this permission for a source owner's distinct allocation.
    pub(crate) fn native_throwable_reference_carrier(&self, java_ty: &JavaType) -> bool {
        let ty = crate::types::optional_element_type(java_ty).unwrap_or_else(|| java_ty.clone());
        let JavaType::Named { name, args } = &ty else { return false; };
        if !args.is_empty() || crate::stdlib::jdk_exception_binary_name(name).is_none()
            || !crate::stdlib::is_known_throwable_carrier_type(name)
            || !self.allows_platform_hierarchy_fallback(name)
            || self.external_rust_crate_mapping_pack_for_type(name).is_some()
            || self.facts.external_crate_type_mapping_for(name)
                .is_some_and(|fact| fact.provenance != FactProvenance::BuiltinExternalModel)
            || self.object_representation_override_strategy_for(&ty).is_some_and(|selected| {
                self.facts.hierarchy_overrides.iter().any(|fact| {
                    std::ptr::eq(selected, &fact.strategy)
                        && fact.provenance != FactProvenance::BuiltinExternalModel
                })
            })
        { return false; }
        true
    }

    /// These native values own their reference-counted Java state internally.
    /// An owned Rust Clone retains identity rather than copying the payload.
    pub(crate) fn native_shared_reference_carrier(&self, java_ty: &JavaType) -> bool {
        let ty = crate::types::optional_element_type(java_ty).unwrap_or_else(|| java_ty.clone());
        let Some(name) = capability_type_name(&ty) else { return false; };
        // A replacement Rust backend supplies its own identity and clone ABI.
        // The builtin model cannot certify that its Clone retains a Java header.
        if self.external_rust_crate_mapping_pack_for_type(name).is_some()
            || self.facts.external_crate_type_mapping_for(name)
                .is_some_and(|fact| fact.provenance != FactProvenance::BuiltinExternalModel)
            || self.object_representation_override_strategy_for(&ty).is_some_and(|selected| {
                self.facts.hierarchy_overrides.iter().any(|fact| {
                    std::ptr::eq(selected, &fact.strategy)
                        && fact.provenance != FactProvenance::BuiltinExternalModel
                })
            })
        {
            return false;
        }
        if self.native_erased_object_carrier(java_ty)
            || self.native_throwable_reference_carrier(java_ty)
            || self.native_boxed_character(java_ty) {
            return true;
        }
        if self.native_input_stream_reference_environment(&ty) { return true; }
        if self.native_default_unix_path_reference_carrier(&ty) { return true; }
        if self.native_print_writer_reference_carrier(&ty) { return true; }
        if self.native_date_reference_carrier(&ty) { return true; }
        if self.native_utc_calendar_owner(&ty).is_some() { return true; }
        if self.native_charset_reference_carrier(&ty) { return true; }
        if crate::stdlib::native_decimal_symbols_facts::selected(name, self.facts)
            && !self.parsed_source_controls_native_carrier(&ty)
        {
            return true;
        }
        // Selected coder roots clone an owning header and share lifecycle,
        // replacement and cursor state. Type spelling or arbitrary Clone alone
        // does not establish this physical contract.
        if crate::native_charset_coder_provider::selected_in_env(
            &ty, &crate::types::TypeEnv::default(), self.facts,
        ).is_some() { return true; }
        if self.native_url_reference_carrier(&ty) { return true; }
        if self.native_reflection_constructor_reference_carrier(&ty) { return true; }
        // The immutable File wrapper retains a real original Arc. Its finite
        // current provider receipt, not its spelling or arbitrary Rust Clone,
        // permits reference alias copies; lowering replays lexical slot proof.
        if matches!(name, "File" | "java.io.File" | "FileInputStream" | "java.io.FileInputStream")
            && crate::external_original_reference_provider::selected(
                &ty, &crate::types::TypeEnv::default(), self.facts,
            ).is_some_and(|recipe| recipe.is_default_native_file() || recipe.is_default_native_file_input_stream()) {
            return true;
        }
        capability_type_name(&ty).is_some_and(|name| {
            crate::stdlib::NATIVE_SHARED_REFERENCE_TYPES
                .contains(&crate::stdlib::canonical_external_receiver_type_key(name).as_str())
                && self.allows_platform_hierarchy_fallback(name)
        })
    }

    /// The selected FIS is a local descriptor-owning header, including when
    /// Java spells its class with a fully qualified name. No base-stream or
    /// SOURCE owner acquires this physical ABI from its leaf name.
    pub(crate) fn native_file_input_stream_reference_carrier(&self, java_ty: &JavaType) -> bool {
        let ty = crate::types::without_nullable(java_ty);
        matches!(ty, JavaType::Named { name, args } if args.is_empty()
            && matches!(name.as_str(), "FileInputStream" | "java.io.FileInputStream"))
            && crate::external_original_reference_provider::selected(
                ty, &crate::types::TypeEnv::default(), self.facts,
            ).is_some_and(|recipe| recipe.is_default_native_file_input_stream())
    }

    /// The finite current default Unix owner has an intrinsic immutable Arc.
    /// This selects its physical header, not all implementations of Path and
    /// not the represented runtime Class (which remains the concrete owner).
    /// Lexical users must replay the provider receipt in their TYPE environment;
    /// prepared binders retain their distinct identity before facts-only render.
    pub(crate) fn native_default_unix_path_reference_carrier(&self, java_ty: &JavaType) -> bool {
        let ty = crate::types::without_nullable(java_ty);
        matches!(ty, JavaType::Named { name, args } if args.is_empty()
            && matches!(name.as_str(), "Path" | "java.nio.file.Path"))
            && crate::external_original_reference_provider::selected(
                ty, &crate::types::TypeEnv::default(), self.facts,
            ).is_some_and(|recipe| recipe.is_default_native_unix_path())
    }

    /// The selected native Date retains mutable millis in its own owning header.
    pub(crate) fn native_date_reference_carrier(&self, java_ty: &JavaType) -> bool {
        let ty = crate::types::without_nullable(java_ty);
        matches!(ty, JavaType::Named { name, args } if args.is_empty()
            && matches!(name.as_str(), "Date" | "java.util.Date"))
            && crate::external_original_reference_provider::selected(
                ty, &crate::types::TypeEnv::default(), self.facts,
            ).is_some_and(|recipe| recipe.is_default_native_date())
    }

    pub(crate) fn native_utc_calendar_owner(&self, java_ty: &JavaType) -> Option<&'static str> {
        let JavaType::Named { name, args } = crate::types::without_nullable(java_ty) else { return None; };
        if !self.uses_java_string_identity_representation()
            || !args.is_empty() || self.has_parsed_source_type_capability_for_name(name) { return None; }
        let canonical = match name.as_str() {
            "Calendar" | "java.util.Calendar" => "java.util.Calendar",
            "GregorianCalendar" | "java.util.GregorianCalendar" => "java.util.GregorianCalendar",
            _ => return None,
        };
        (crate::native_operation_backend::default_owner(canonical, self.facts)
            && crate::native_operation_backend::default_owner("java.util.Calendar", self.facts))
            .then_some(canonical)
    }

    /// Native Charset copies retain the descriptor allocation and all original
    /// Object operations. The independent provider receipt validates executable
    /// ABI/backend authority without calling shared-reference classification.
    pub(crate) fn native_charset_reference_carrier(&self, java_ty: &JavaType) -> bool {
        let ty = crate::types::without_nullable(java_ty);
        matches!(ty, JavaType::Named { name, args } if args.is_empty()
            && matches!(name.as_str(), "Charset" | "java.nio.charset.Charset"))
            && crate::external_original_reference_provider::selected(
                ty, &crate::types::TypeEnv::default(), self.facts,
            ).is_some_and(|recipe| recipe.is_default_native_charset())
    }

    pub(crate) fn native_reflection_constructor_reference_carrier(&self, ty: &JavaType) -> bool {
        crate::native_reflection_provider::selected_constructor(crate::types::without_nullable(ty), self.facts)
    }

    pub(crate) fn native_reflection_reference_carrier_name(&self, ty: &JavaType) -> Option<&'static str> {
        if self.native_reflection_constructor_reference_carrier(ty) {
            return Some(crate::native_reflection_provider::CONSTRUCTOR_PHYSICAL_OWNER);
        }
        crate::native_reflection_provider::selected_public_method_type(ty, self.facts)
            .then_some(crate::native_reflection_provider::METHOD_PHYSICAL_OWNER)
    }

    /// The selected URL retains its monitor, field Strings and service world
    /// in its intrinsic Arc. Spelling alone never certifies a value facade.
    pub(crate) fn native_url_reference_carrier(&self, java_ty: &JavaType) -> bool {
        let ty = crate::types::without_nullable(java_ty);
        matches!(ty, JavaType::Named { name, args } if args.is_empty()
            && matches!(name.as_str(), "URL" | "java.net.URL"))
            && crate::external_original_reference_provider::selected(
                ty, &crate::types::TypeEnv::default(), self.facts,
            ).is_some_and(|recipe| recipe.is_default_native_url())
    }

    /// The exact builtin PrintWriter owns its state intrinsically. A SOURCE
    /// subclass or replacement backend has no authority from this spelling.
    pub(crate) fn native_print_writer_reference_carrier(&self, java_ty: &JavaType) -> bool {
        let ty=crate::types::without_nullable(java_ty);
        matches!(ty,JavaType::Named{name,args} if args.is_empty()
            && matches!(name.as_str(),"PrintWriter"|"java.io.PrintWriter"))
            && crate::external_original_reference_provider::selected(
                ty,&crate::types::TypeEnv::default(),self.facts,
            ).is_some_and(|recipe|recipe.is_default_native_print_writer())
    }

    /// The actual local InputStream operation view retains Rc-backed byte or
    /// dispatch state. This proves alias retention, not an Object provider or
    /// a runtime Class. The old qualified opaque facade is a different ABI.
    pub(crate) fn native_input_stream_reference_environment(&self, java_ty: &JavaType) -> bool {
        use crate::facts::{FacadeSlot, FactProvenance, ReceiverAbi, ResultAbi};
        let ty = crate::types::without_nullable(java_ty);
        if !matches!(ty, JavaType::Named { name, args } if name == "InputStream" && args.is_empty())
            || self.parsed_source_controls_native_carrier(ty)
        { return false; }
        for owner in ["InputStream", "java.io.InputStream"] {
            if !self.allows_platform_hierarchy_fallback(owner)
                || crate::native_jdk_string::replacement_backend_selected(owner, self)
                || self.facts.hierarchy_overrides.iter().any(|row|
                    crate::facts::external_type_name_matches(&row.type_name, owner)
                        && row.provenance != FactProvenance::BuiltinExternalModel)
            { return false; }
            let Some(abi) = self.facts.facade_abi_for_external_call(owner, "read", 0, &[]) else { return false; };
            if abi.provenance != FactProvenance::BuiltinExternalModel
                || abi.rust_path != "InputStream::read_0" || abi.receiver != ReceiverAbi::BorrowedSelf
                || !abi.args.is_empty() || abi.return_slot != FacadeSlot::Owned
                || abi.result != ResultAbi::ResultWrapped
                || abi.borrow_source.is_some() || abi.borrowed_return_recovery.is_some()
            { return false; }
        }
        true
    }

    /// Object's domain describes its erased reference header, not an outer
    /// allocation around the concrete Java payload. Parsed source names win.
    pub(crate) fn native_erased_object_carrier(&self, java_ty: &JavaType) -> bool {
        let ty = crate::types::optional_element_type(java_ty)
            .unwrap_or_else(|| java_ty.clone());
        matches!(&ty, JavaType::Named { name, args } if args.is_empty()
            && matches!(crate::stdlib::canonical_external_receiver_type_key(name).as_str(),
                "Object" | "java.lang.Object")
            && self.allows_platform_hierarchy_fallback(name))
    }

    pub(crate) fn native_appendable_reference_carrier(&self, ty: &JavaType) -> bool {
        let ty = crate::types::optional_element_type(ty).unwrap_or_else(|| ty.clone());
        matches!(&ty, JavaType::Named { name, args } if args.is_empty()
            && crate::java_append_plan::native_appendable_bound_name(name)
            && self.allows_platform_hierarchy_fallback(name))
    }

    pub(crate) fn native_sequence_reference_carrier(&self, ty: &JavaType) -> bool {
        let ty = crate::types::optional_element_type(ty).unwrap_or_else(|| ty.clone());
        capability_type_name(&ty).is_some_and(|name|
            crate::stdlib::canonical_external_receiver_type_key(name) == "CharSequence"
                && self.allows_platform_hierarchy_fallback(name))
    }

    /// Boolean is a boxed primitive, but never a java.lang.Number wrapper.
    pub(crate) fn native_boxed_boolean(&self, ty: &JavaType) -> bool {
        let ty = crate::types::optional_element_type(ty).unwrap_or_else(|| ty.clone());
        matches!(&ty, JavaType::Named { name, args } if args.is_empty()
            && self.allows_platform_hierarchy_fallback(name)
            && crate::stdlib::canonical_external_receiver_type_key(name) == "Boolean")
    }

    /// The default Character owns an immutable Arc header. Primitive char is
    /// still a Copy JavaCodeUnit and Character never acquires Number access.
    pub(crate) fn native_boxed_character(&self, ty: &JavaType) -> bool {
        let ty = crate::types::optional_element_type(ty).unwrap_or_else(|| ty.clone());
        matches!(&ty, JavaType::Named { name, args } if args.is_empty()
            && crate::native_character_original_provider::selected(name, self.facts).is_some())
    }

    pub(crate) fn native_boxed_number_primitive(&self, ty: &JavaType) -> Option<crate::java_ir::PrimitiveType> {
        let ty = crate::types::optional_element_type(ty).unwrap_or_else(|| ty.clone());
        let JavaType::Named { name, args } = &ty else { return None; };
        if !args.is_empty() || !self.allows_platform_hierarchy_fallback(name) { return None; }
        let canonical = crate::stdlib::canonical_external_receiver_type_key(name);
        let primitive = crate::stdlib::boxed_primitive_type(&canonical)?;
        crate::java_number_plan::numeric_wrapper_rust_name(primitive)?;
        Some(primitive)
    }

    pub(crate) fn native_number_reference_carrier(&self, ty: &JavaType) -> bool {
        let ty = crate::types::optional_element_type(ty).unwrap_or_else(|| ty.clone());
        capability_type_name(&ty).is_some_and(|name|
            crate::stdlib::canonical_external_receiver_type_key(name) == "Number"
                && self.allows_platform_hierarchy_fallback(name))
    }

    pub(crate) fn native_matcher_reference_carrier(&self, ty: &JavaType) -> bool {
        let ty = crate::types::optional_element_type(ty).unwrap_or_else(|| ty.clone());
        capability_type_name(&ty).is_some_and(|name|
            crate::stdlib::canonical_external_receiver_type_key(name) == "Matcher"
                && self.allows_platform_hierarchy_fallback(name))
    }

    /// Cursor element domains flow independently of the cursor's own handle.
    /// Physical read element of the closed native Enumeration carrier. This
    /// does not make Enumeration an Iterator or authorize Iterator operations.
    pub(crate) fn native_enumeration_element_type(&self, java_ty: &JavaType) -> Option<JavaType> {
        let ty = crate::types::optional_element_type(java_ty).unwrap_or_else(|| java_ty.clone());
        let JavaType::Named { name, args } = &ty else { return None; };
        if !matches!(name.as_str(), "Enumeration" | "java.util.Enumeration") || args.len() != 1
            || !self.allows_platform_hierarchy_fallback(name)
            || !self.allows_platform_hierarchy_fallback("java.util.Enumeration")
            || [name.as_str(), "java.util.Enumeration"].into_iter().any(|owner|
                crate::native_jdk_string::replacement_backend_selected(owner, self)
                || self.type_capability_overrides_for(&JavaType::Named { name: owner.into(), args: vec![] })
                    .any(|fact| fact.provenance == FactProvenance::UserOverride))
        { return None; }
        let child = crate::types::generic_read_type_preserving_optional(&args[0]);
        let nullable = crate::types::optional_element_type(&child);
        let base = nullable.clone().unwrap_or(child);
        let read = if matches!(base, JavaType::Wildcard(None) | JavaType::Wildcard(Some(crate::java_ir::WildcardBound::Super(_)))) {
            JavaType::Named { name: "java.lang.Object".into(), args: vec![] }
        } else { base };
        Some(if nullable.is_some() { crate::types::nullable_java_type(read) } else { read })
    }

    pub(crate) fn native_cursor_element_type(&self, java_ty: &JavaType) -> Option<JavaType> {
        self.native_cursor_element_type_for_names(
            java_ty,
            &[
                "Spliterator",
                "Iterator",
                "java.util.Iterator",
                "JavaIterator",
                "ListIterator",
                "java.util.ListIterator",
                "JavaListIterator",
            ],
        )
    }

    fn native_cursor_element_type_for_names(
        &self,
        java_ty: &JavaType,
        names: &[&str],
    ) -> Option<JavaType> {
        let ty = crate::types::optional_element_type(java_ty).unwrap_or_else(|| java_ty.clone());
        let JavaType::Named { name, args } = ty else {
            return None;
        };
        if args.len() != 1
            || !names.contains(&crate::stdlib::canonical_external_receiver_type_key(&name).as_str())
            || self.has_parsed_source_type_capability_for_name(&name)
            || self.hierarchy_overrides_for_name(&name).any(|fact| {
                fact.provenance == FactProvenance::UserOverride
                    && fact.strategy != HierarchyStrategy::ConcreteStruct
            })
        {
            return None;
        }
        Some(args[0].clone())
    }

    pub(crate) fn native_iterable_element_type(&self, java_ty: &JavaType) -> Option<JavaType> {
        let effective =
            crate::types::optional_element_type(java_ty).unwrap_or_else(|| java_ty.clone());
        let JavaType::Named { name, args } = &effective else {
            return None;
        };
        if crate::stdlib::canonical_external_receiver_type_key(name) != "Iterable"
            || args.len() != 1
        {
            return None;
        }
        self.native_functional_carrier(&effective)?;
        Some(crate::types::generic_read_type(&args[0]))
    }

    pub(crate) fn native_iterable_list_projection_element(
        &self,
        actual: &JavaType,
        target: &JavaType,
    ) -> Option<JavaType> {
        let element = self.native_iterable_element_type(actual)?;
        let target = crate::types::optional_element_type(target).unwrap_or_else(|| target.clone());
        let JavaType::Named { name, args } = &target else {
            return None;
        };
        if crate::stdlib::canonical_external_receiver_type_key(name) != "List"
            || self.parsed_source_controls_native_carrier(&target)
            || !(args.is_empty()
                || (args.len() == 1 && {
                    let target = crate::types::generic_read_type(&args[0]);
                    target == element
                        || crate::types::optional_element_type(&element).as_ref() == Some(&target)
                }))
        {
            return None;
        }
        Some(element)
    }

    /// Common authority for the native payloads implemented by the retained
    /// collection runtime, preserving parsed source precedence.
    pub(crate) fn retained_native_collection_kind(
        &self,
        java_ty: &JavaType,
    ) -> Option<crate::stdlib::JavaCollectionKind> {
        let ty = crate::types::optional_element_type(java_ty).unwrap_or_else(|| java_ty.clone());
        if self.parsed_source_controls_native_carrier(&ty) {
            return None;
        }
        let kind = crate::stdlib::java_collection_kind_for_type(&ty)?;
        matches!(
            kind,
            crate::stdlib::JavaCollectionKind::List
                | crate::stdlib::JavaCollectionKind::Set
                | crate::stdlib::JavaCollectionKind::InsertionOrderedSet
        )
        .then_some(kind)
    }

    /// These sequence values carry concrete factory policy (null acceptance,
    /// List membership and iteration behavior), even in an unaliased local.
    /// Queue alone is not enough: priority/blocking backends remain distinct.
    pub(crate) fn native_collection_requires_runtime_policy(&self, java_ty: &JavaType) -> bool {
        let ty = crate::types::optional_element_type(java_ty).unwrap_or_else(|| java_ty.clone());
        self.retained_native_collection_kind(&ty).is_some()
            && matches!(&ty, JavaType::Named { name, .. } | JavaType::Unknown(name)
                if matches!(crate::stdlib::canonical_external_receiver_type_key(name).rsplit('.').next().unwrap_or(name),
                    "Deque" | "ArrayDeque" | "LinkedList"))
    }

    /// Map payloads have two child domains; they are not the one-element
    /// collection runtime. Hash/linked maps can share a canonical retained
    /// map ABI while retaining insertion order. Sorted/comparator backends
    /// keep their separate contract until explicitly supported.
    pub(crate) fn retained_native_map_kind(
        &self,
        java_ty: &JavaType,
    ) -> Option<crate::stdlib::JavaCollectionKind> {
        let ty = crate::types::optional_element_type(java_ty).unwrap_or_else(|| java_ty.clone());
        if self.parsed_source_controls_native_carrier(&ty) {
            return None;
        }
        let kind = crate::stdlib::java_collection_kind_for_type(&ty)?;
        matches!(
            kind,
            crate::stdlib::JavaCollectionKind::Map
                | crate::stdlib::JavaCollectionKind::InsertionOrderedMap
        )
        .then_some(kind)
    }

    /// Allocation retention is shared policy; payload rendering and operations
    /// still distinguish one-element collections from two-element maps.
    pub(crate) fn retained_native_container_kind(
        &self,
        java_ty: &JavaType,
    ) -> Option<crate::stdlib::JavaCollectionKind> {
        self.retained_native_collection_kind(java_ty)
            .or_else(|| self.retained_native_map_kind(java_ty))
    }

    /// A native entry is a product of Java values, not a new collection
    /// allocation. Its components can still retain collection/array handles.
    pub(crate) fn native_map_entry_type_args(
        &self,
        java_ty: &JavaType,
    ) -> Option<(JavaType, JavaType)> {
        let ty = crate::types::optional_element_type(java_ty).unwrap_or_else(|| java_ty.clone());
        if self.parsed_source_controls_native_carrier(&ty) {
            return None;
        }
        let JavaType::Named { name, args } = ty else {
            return None;
        };
        if args.len() != 2
            || !matches!(
                crate::stdlib::canonical_external_receiver_type_key(&name).as_str(),
                "Entry" | "Map.Entry" | "java.util.Map.Entry"
            )
        {
            return None;
        }
        Some((args[0].clone(), args[1].clone()))
    }

    pub(crate) fn native_map_entry_constructor(&self, ty: &JavaType) -> bool {
        if self.parsed_source_controls_native_carrier(ty) {
            return false;
        }
        matches!(ty, JavaType::Named { name, .. }
            if matches!(name.rsplit('.').next().unwrap_or(name).trim(),
                "SimpleEntry" | "SimpleImmutableEntry"))
    }

    fn hierarchy_overrides_for_name(
        &self,
        type_name: &str,
    ) -> impl Iterator<Item = &'a HierarchyOverride> {
        type_fact_candidates(self.facts, TypeFactKind::Hierarchy, type_name)
            .map(|index| &self.facts.hierarchy_overrides[index])
            .filter(move |override_fact| type_name_matches(&override_fact.type_name, type_name))
    }

    pub fn owned_recovery_capability_for(&self, java_ty: &JavaType) -> OwnedRecoveryCapability {
        if let Some(fact) = self.owned_recovery_capability_fact_for(java_ty) {
            return fact.capability.clone();
        }
        if let Some(element_ty) = crate::types::optional_element_type(java_ty) {
            return match self.owned_recovery_capability_for(&element_ty) {
                OwnedRecoveryCapability::Copy
                | OwnedRecoveryCapability::ImmutableSharedHandle { .. }
                | OwnedRecoveryCapability::ExplicitClone { .. }
                | OwnedRecoveryCapability::CloneBoxAdapter { .. }
                | OwnedRecoveryCapability::FactoryCopy { .. } => {
                    OwnedRecoveryCapability::ExplicitClone {
                        java_ty: java_ty.clone(),
                    }
                }
                OwnedRecoveryCapability::ConservativeClone => {
                    OwnedRecoveryCapability::ConservativeClone
                }
                OwnedRecoveryCapability::NonCloneable
                | OwnedRecoveryCapability::FacadeOwnedExternalHandle { .. }
                | OwnedRecoveryCapability::FfiOwnedHandle { .. } => {
                    OwnedRecoveryCapability::NonCloneable
                }
            };
        }
        if self.is_copy_type(java_ty) {
            return OwnedRecoveryCapability::Copy;
        }
        if self.native_throwable_reference_carrier(java_ty) || self.native_boxed_character(java_ty) {
            return OwnedRecoveryCapability::ExplicitClone {
                java_ty: java_ty.clone(),
            };
        }
        if self.native_jdk_string_owner(java_ty).is_some() {
            return OwnedRecoveryCapability::ExplicitClone {
                java_ty: java_ty.clone(),
            };
        }
        if self.explicit_clone_capability_for(java_ty) == Some(true) {
            return OwnedRecoveryCapability::ExplicitClone {
                java_ty: java_ty.clone(),
            };
        }
        if self.is_clone_type(java_ty) {
            return OwnedRecoveryCapability::ConservativeClone;
        }
        OwnedRecoveryCapability::NonCloneable
    }

    pub fn owned_recovery_capability_fact_for(
        &self,
        java_ty: &JavaType,
    ) -> Option<&'a OwnedRecoveryCapabilityFact> {
        let type_name = capability_type_name(java_ty)?;
        self.facts
            .owned_recovery_capability_facts
            .iter()
            .filter(|fact| type_name_matches(&fact.type_name, type_name))
            .max_by_key(|fact| fact_precedence_key(fact.provenance))
    }

    pub(crate) fn native_jdk_string_owner(&self, java_ty: &JavaType) -> Option<crate::native_jdk_string::NativeJdkStringOwner> {
        crate::native_jdk_string::owner(java_ty, self)
    }

    pub fn is_string_like_type(&self, java_ty: &JavaType) -> bool {
        self.native_jdk_string_owner(java_ty).is_some() || self.type_capabilities_for(java_ty).is_string_like()
    }

    pub fn is_copy_type(&self, java_ty: &JavaType) -> bool {
        self.type_capabilities_for(java_ty).is_copy()
    }

    pub fn is_clone_type(&self, java_ty: &JavaType) -> bool {
        self.type_capabilities_for(java_ty).is_clone()
    }

    pub fn explicit_clone_capability_for(&self, java_ty: &JavaType) -> Option<bool> {
        self.explicit_clone_capability_for_with_provenance(java_ty)
            .map(EffectiveFact::into_value)
    }

    pub fn explicit_clone_capability_for_with_provenance(
        &self,
        java_ty: &JavaType,
    ) -> Option<EffectiveFact<bool>> {
        self.type_capability_overrides_for(java_ty)
            .filter_map(|override_fact| {
                override_fact
                    .clone
                    .map(|value| EffectiveFact::new(value, override_fact.provenance))
            })
            .max_by_key(effective_fact_precedence_key)
    }

    pub fn can_recover_owned_from_borrowed(&self, java_ty: &JavaType) -> bool {
        !matches!(
            self.owned_recovery_capability_for(java_ty),
            OwnedRecoveryCapability::NonCloneable
        )
    }

    pub fn sequence_element_type_for(&self, java_ty: &JavaType) -> Option<JavaType> {
        self.type_capabilities_for(java_ty).sequence_like().cloned()
    }

    pub fn type_capabilities_for(&self, java_ty: &JavaType) -> TypeCapabilities {
        let mut capabilities = TypeCapabilities::conservative(java_ty);
        let mut override_facts = self
            .type_capability_overrides_for(java_ty)
            .collect::<Vec<_>>();
        override_facts.sort_by_key(|override_fact| fact_precedence_key(override_fact.provenance));
        for override_fact in override_facts {
            apply_type_capability_override(&mut capabilities, override_fact);
        }
        capabilities
    }

    pub fn type_capability_overrides_for(
        &self,
        java_ty: &JavaType,
    ) -> impl Iterator<Item = &'a TypeCapabilityOverride> {
        let type_name = capability_type_name(java_ty);
        let candidates = type_name
            .map(|name| type_fact_candidates(self.facts, TypeFactKind::Capabilities, name));
        candidates
            .into_iter()
            .flatten()
            .map(|index| &self.facts.type_capability_overrides[index])
            .filter(move |override_fact| {
                type_name
                    .is_some_and(|type_name| type_name_matches(&override_fact.type_name, type_name))
            })
    }
}

#[cfg(test)]
#[path = "native_input_stream_environment_tests.rs"]
mod native_input_stream_environment_contracts;

#[cfg(test)]
#[path = "native_path_carrier_render_tests.rs"]
mod native_path_carrier_render_contracts;
#[cfg(test)]
#[path = "native_print_writer_carrier_render_tests.rs"]
mod native_print_writer_carrier_render_contracts;

fn effective_fact_max_by_precedence<T>(
    left: Option<EffectiveFact<T>>,
    right: Option<EffectiveFact<T>>,
) -> Option<EffectiveFact<T>> {
    match (left, right) {
        (Some(left), Some(right)) => {
            if fact_precedence_key(right.provenance()) > fact_precedence_key(left.provenance()) {
                Some(right)
            } else {
                Some(left)
            }
        }
        (Some(left), None) => Some(left),
        (None, Some(right)) => Some(right),
        (None, None) => None,
    }
}

fn effective_fact_precedence_key<T>(fact: &EffectiveFact<T>) -> u8 {
    fact_precedence_key(fact.provenance())
}

pub(crate) fn fact_precedence_key(provenance: FactProvenance) -> u8 {
    match provenance {
        FactProvenance::ConservativeFallback => 0,
        FactProvenance::CorpusAnalysis => 1,
        FactProvenance::BuiltinExternalModel | FactProvenance::ExternalLibraryPack => 2,
        FactProvenance::ParsedSource => 3,
        FactProvenance::UserOverride => 4,
    }
}

fn hierarchy_strategy_specificity_rank(strategy: &HierarchyStrategy) -> u8 {
    match strategy {
        HierarchyStrategy::ConcreteStruct => 0,
        HierarchyStrategy::DynTrait { .. }
        | HierarchyStrategy::ClosedEnum { .. }
        | HierarchyStrategy::ErasedObject => 1,
    }
}

fn type_name_matches(fact_type_name: &str, query_type_name: &str) -> bool {
    crate::facts::external_type_name_matches(fact_type_name, query_type_name)
}

// External models deliberately accept leaf aliases. Source ownership must not:
// a source `Character` is not evidence for `java.lang.Character`. Retain the
// full owner when comparing its emitted (flattened) Rust spelling.
fn source_type_name_matches(source_name: &str, query_name: &str) -> bool {
    source_name == query_name
        || crate::java_naming::rust_name_for_java_named_type(source_name) == query_name
}

#[cfg(test)]
mod source_identity_tests {
    use super::source_type_name_matches;

    #[test]
    fn source_identity_does_not_import_external_leaf_aliases() {
        assert!(source_type_name_matches("Character", "Character"));
        assert!(!source_type_name_matches(
            "Character",
            "java.lang.Character"
        ));
        assert!(!source_type_name_matches(
            "other.Character",
            "java.lang.Character"
        ));
        assert!(source_type_name_matches(
            "other.Character",
            "OtherCharacter"
        ));
        assert!(source_type_name_matches("Outer.Inner", "Outer_Inner"));
    }
}

fn fallback_override_conflicts_with_parsed_source(
    override_fact: &HierarchyOverride,
    query_type_name: &str,
    facts: &FactSet,
) -> bool {
    override_fact.is_source_fallback()
        && type_fact_candidates(facts, TypeFactKind::Capabilities, query_type_name).any(|index| {
            let capability = &facts.type_capability_overrides[index];
            capability.provenance == FactProvenance::ParsedSource
                && type_name_matches(&capability.type_name, query_type_name)
        })
}

#[cfg(test)]
mod type_fact_lookup_session_tests {
    use super::*;

    #[test]
    fn native_text_reference_carriers_respect_source_and_user_override_precedence() {
        let mut facts = facts_for(false);
        let query = |name: &str, facts: &FactSet| {
            EffectiveFacts::new(facts)
                .native_text_reference_carrier(&crate::parser::parse_hierarchy_type(name))
        };
        for name in ["StringBuilder", "java.lang.StringBuffer", "CharSequence", "CharBuffer", "java.nio.CharBuffer"] {
            assert!(query(name, &facts), "{name}");
        }
        assert!(!query("String", &facts));
        let mut source = facts.type_capability_overrides[0].clone();
        source.type_name = "StringBuilder".into();
        source.provenance = FactProvenance::ParsedSource;
        facts.type_capability_overrides.push(source);
        assert!(!query("StringBuilder", &facts));
        facts.hierarchy_overrides.push(HierarchyOverride {
            type_name: "CharSequence".into(),
            strategy: HierarchyStrategy::ErasedObject,
            provenance: FactProvenance::UserOverride,
        });
        assert!(!query("CharSequence", &facts));
        assert!(query("StringBuffer", &facts));
        let mut source = facts.type_capability_overrides[0].clone();
        source.type_name = "CharBuffer".into();
        source.provenance = FactProvenance::ParsedSource;
        facts.type_capability_overrides.push(source);
        assert!(!query("CharBuffer", &facts));
        assert!(query("java.nio.CharBuffer", &facts));
    }

    #[test]
    fn erased_object_headers_respect_parsed_source_authority() {
        let mut facts = facts_for(false);
        let query = |name: &str, facts: &FactSet| {
            let ty = crate::parser::parse_hierarchy_type(name);
            let effective = EffectiveFacts::new(facts);
            (effective.native_erased_object_carrier(&ty),
                effective.native_shared_reference_carrier(&ty))
        };
        assert_eq!(query("Object", &facts), (true, true));
        assert_eq!(query("java.lang.Object", &facts), (true, true));
        let mut source = facts.type_capability_overrides[0].clone();
        source.type_name = "Object".into();
        source.provenance = FactProvenance::ParsedSource;
        facts.type_capability_overrides.push(source);
        assert_eq!(query("Object", &facts), (false, false));
        assert_eq!(query("java.lang.Object", &facts), (true, true));
        facts.hierarchy_overrides.push(HierarchyOverride {
            type_name: "java.lang.Object".into(),
            strategy: HierarchyStrategy::ConcreteStruct,
            provenance: FactProvenance::UserOverride,
        });
        assert_eq!(query("java.lang.Object", &facts), (false, false));
    }

    #[test]
    fn native_shared_reference_carriers_require_the_selected_platform_representation() {
        let mut facts = facts_for(false);
        let query = |name: &str, facts: &FactSet| {
            EffectiveFacts::new(facts)
                .native_shared_reference_carrier(&crate::parser::parse_hierarchy_type(name))
        };
        for name in [
            "Pattern",
            "java.util.regex.Pattern",
            "Matcher",
            "java.util.regex.Matcher",
            "SplittableRandom",
            "java.util.SplittableRandom",
            "StringBuffer",
            "StringWriter",
            "java.io.OutputStreamWriter",
            "BufferedWriter",
            "java.io.BufferedWriter",
            "Writer",
            "PrintStream",
            "java.io.PrintStream",
            "java.lang.Appendable",
        ] {
            assert!(query(name, &facts), "{name}");
        }
        assert!(!query("Random", &facts));
        let mut source_pattern = facts.type_capability_overrides[0].clone();
        source_pattern.type_name = "Pattern".into();
        source_pattern.provenance = FactProvenance::ParsedSource;
        facts.type_capability_overrides.push(source_pattern);
        assert!(!query("Pattern", &facts));
        assert!(query("java.util.regex.Pattern", &facts));
        let mut source_matcher = facts.type_capability_overrides[0].clone();
        source_matcher.type_name = "Matcher".into();
        source_matcher.provenance = FactProvenance::ParsedSource;
        facts.type_capability_overrides.push(source_matcher);
        assert!(!query("Matcher", &facts));
        assert!(query("java.util.regex.Matcher", &facts));
        let mut source = facts.type_capability_overrides[0].clone();
        source.type_name = "SplittableRandom".into();
        source.provenance = FactProvenance::ParsedSource;
        facts.type_capability_overrides.push(source);
        assert!(!query("SplittableRandom", &facts));
        // A lexical source name does not replace an explicitly qualified JDK
        // owner. The mixed source/native regression exercises both together.
        assert!(query("java.util.SplittableRandom", &facts));
        assert!(query("StringBuffer", &facts));
        let mut source = facts.type_capability_overrides[0].clone();
        source.type_name = "Appendable".into();
        source.provenance = FactProvenance::ParsedSource;
        facts.type_capability_overrides.push(source);
        assert!(!query("Appendable", &facts));
        assert!(query("java.lang.Appendable", &facts));
        let mut source = facts.type_capability_overrides[0].clone();
        source.type_name = "PrintStream".into();
        source.provenance = FactProvenance::ParsedSource;
        facts.type_capability_overrides.push(source);
        assert!(!query("PrintStream", &facts));
        assert!(query("java.io.PrintStream", &facts));
    }

    #[test]
    fn native_throwable_reference_carriers_require_exact_jdk_owner_and_default_backend() {
        let facts = facts_for(false);
        let query = |name: &str, facts: &FactSet| {
            let ty = crate::parser::parse_hierarchy_type(name);
            let effective = EffectiveFacts::new(facts);
            (effective.native_throwable_reference_carrier(&ty), effective.native_shared_reference_carrier(&ty))
        };
        for name in ["Exception", "java.lang.Exception", "Throwable", "java.lang.Throwable",
            "RuntimeException", "java.lang.IllegalStateException", "java.io.IOException", "AssertionError"] {
            assert_eq!(query(name, &facts), (true, true), "{name}");
            let nullable = JavaType::Nullable(Box::new(crate::parser::parse_hierarchy_type(name)));
            assert!(EffectiveFacts::new(&facts).native_throwable_reference_carrier(&nullable));
        }
        for name in ["foreign.Exception", "foreign.Throwable", "foreign.IOException", "MissingItems", "NotAnException"] {
            assert_eq!(query(name, &facts), (false, false), "foreign/suffix spelling is not a native header: {name}");
        }
        for name in ["Object", "java.lang.Object"] {
            assert_eq!(query(name, &facts), (false, true), "Object keeps only its independent erased-reference capability");
        }
        assert!(!EffectiveFacts::new(&facts).native_throwable_reference_carrier(
            &JavaType::Named { name: "Exception".into(), args: vec![JavaType::String] }));
        let mut source_facts = facts.clone();
        let mut source = source_facts.type_capability_overrides[0].clone();
        source.type_name = "Exception".into(); source.provenance = FactProvenance::ParsedSource;
        source_facts.type_capability_overrides.push(source);
        assert_eq!(query("Exception", &source_facts), (false, false));
        assert_eq!(query("java.lang.Exception", &source_facts), (true, true), "qualified platform owner survives lexical SOURCE shadow");
        let mut replaced = facts.clone();
        replaced.external_crate_type_mapping_facts.push(crate::facts::ExternalCrateTypeMappingFact {
            type_name: "java.lang.Exception".into(), rust_type_name: "JavaException".into(),
            reference_identity_method: Some("same_exception".into()), provenance: FactProvenance::UserOverride,
        });
        for name in ["Exception", "java.lang.Exception"] {
            assert_eq!(query(name, &replaced), (false, false), "same Rust spelling is not default runtime authority");
        }
        for provenance in [FactProvenance::UserOverride, FactProvenance::ExternalLibraryPack] {
            let mut overridden = facts.clone();
            overridden.hierarchy_overrides.push(HierarchyOverride {
                type_name: "java.lang.Exception".into(), strategy: HierarchyStrategy::ConcreteStruct, provenance,
            });
            assert_eq!(query("java.lang.Exception", &overridden), (false, false));
        }
    }

    #[test]
    fn native_throwable_owned_recovery_clones_header_and_keeps_explicit_override_precedence() {
        let mut facts = facts_for(false);
        let ty = crate::parser::parse_hierarchy_type("java.lang.Exception");
        let nullable = JavaType::Nullable(Box::new(ty.clone()));
        for actual in [&ty, &nullable] {
            assert_eq!(EffectiveFacts::new(&facts).owned_recovery_capability_for(actual),
                OwnedRecoveryCapability::ExplicitClone { java_ty: actual.clone() });
        }
        facts.owned_recovery_capability_facts.push(crate::facts::OwnedRecoveryCapabilityFact {
            type_name: "java.lang.Exception".into(), capability: OwnedRecoveryCapability::NonCloneable,
            provenance: FactProvenance::UserOverride,
        });
        for actual in [&ty, &nullable] {
            assert_eq!(EffectiveFacts::new(&facts).owned_recovery_capability_for(actual), OwnedRecoveryCapability::NonCloneable,
                "explicit owned-recovery authority wins before intrinsic native header/nullable derivation");
        }
        facts.owned_recovery_capability_facts.clear();
        facts.external_crate_type_mapping_facts.push(crate::facts::ExternalCrateTypeMappingFact {
            type_name: "java.lang.Exception".into(), rust_type_name: "JavaException".into(),
            reference_identity_method: None, provenance: FactProvenance::UserOverride,
        });
        assert!(!EffectiveFacts::new(&facts).native_throwable_reference_carrier(&ty));
        assert!(!matches!(EffectiveFacts::new(&facts).owned_recovery_capability_for(&ty),
            OwnedRecoveryCapability::ExplicitClone { .. }), "a replacement does not gain the default runtime clone proof");
    }

    #[test]
    fn native_charset_coder_shared_headers_require_current_root_and_lossless_profile() {
        let mut facts = crate::stdlib::rust_stdlib_signature_facts();
        for kind in crate::native_charset_coder_provider::Kind::ALL {
            let ty = kind.java_type();
            assert!(!EffectiveFacts::new(&facts).native_shared_reference_carrier(&ty));
            facts.java_string_identity_representation = true;
            for ty in [ty.clone(), JavaType::Nullable(Box::new(ty.clone()))] {
                assert!(EffectiveFacts::new(&facts).native_shared_reference_carrier(&ty));
            }
            for name in [format!("foreign.{}", kind.short()), format!("{}<T>", kind.owner())] {
                assert!(!EffectiveFacts::new(&facts).native_shared_reference_carrier(&crate::parser::parse_hierarchy_type(&name)));
            }
            let mut changed = facts.clone();
            changed.external_crate_type_mapping_facts.push(crate::facts::ExternalCrateTypeMappingFact {
                type_name: kind.owner().into(), rust_type_name: "ReplacementCoder".into(),
                reference_identity_method: None, provenance: FactProvenance::UserOverride,
            });
            assert!(!EffectiveFacts::new(&changed).native_shared_reference_carrier(&ty));
            let parsed = crate::parser::parse_java_source(&format!("class {} {{}}", kind.short()));
            let mut leaf_source = facts.clone();
            leaf_source.extend_from(crate::resolve::declaration_facts_from_program(&parsed.program));
            assert!(!EffectiveFacts::new(&leaf_source).native_shared_reference_carrier(
                &crate::parser::parse_hierarchy_type(kind.short())));
            assert!(EffectiveFacts::new(&leaf_source).native_shared_reference_carrier(&ty),
                "an unrelated SOURCE leaf does not control the qualified platform owner");
            // Declaration facts consume namespace-normalized IR; parsing a
            // package clause alone does not qualify top-level declaration names.
            let mut canonical = parsed.program.clone();
            canonical.types[0].name = kind.owner().into();
            let mut source = facts.clone();
            source.extend_from(crate::resolve::declaration_facts_from_program(&canonical));
            assert!(!EffectiveFacts::new(&source).native_shared_reference_carrier(&ty));
            facts.java_string_identity_representation = false;
        }
    }

    #[test]
    fn native_shared_writer_carrier_requires_the_selected_native_backend() {
        let mut facts = facts_for(false);
        let ty = crate::parser::parse_hierarchy_type("java.io.BufferedWriter");
        let nullable = JavaType::Nullable(Box::new(ty.clone()));
        assert!(EffectiveFacts::new(&facts).native_shared_reference_carrier(&ty));
        assert!(EffectiveFacts::new(&facts).native_shared_reference_carrier(&nullable));
        facts.external_crate_type_mapping_facts.push(crate::facts::ExternalCrateTypeMappingFact {
            type_name: "java.io.BufferedWriter".into(), rust_type_name: "MappedWriter".into(),
            reference_identity_method: Some("same_writer".into()), provenance: FactProvenance::UserOverride,
        });
        for actual in [&ty, &nullable, &crate::parser::parse_hierarchy_type("BufferedWriter")] {
            assert!(!EffectiveFacts::new(&facts).native_shared_reference_carrier(actual));
        }
        facts.external_crate_type_mapping_facts.clear();
        for provenance in [FactProvenance::UserOverride, FactProvenance::ExternalLibraryPack] {
            facts.hierarchy_overrides.push(HierarchyOverride {
                type_name: "java.io.BufferedWriter".into(), strategy: HierarchyStrategy::ConcreteStruct,
                provenance,
            });
            assert!(!EffectiveFacts::new(&facts).native_shared_reference_carrier(&ty));
            facts.hierarchy_overrides.clear();
        }
        let mut source = facts.type_capability_overrides[0].clone();
        source.type_name = "BufferedWriter".into(); source.provenance = FactProvenance::ParsedSource;
        facts.type_capability_overrides.push(source);
        assert!(!EffectiveFacts::new(&facts).native_shared_reference_carrier(&crate::parser::parse_hierarchy_type("BufferedWriter")));
        assert!(EffectiveFacts::new(&facts).native_shared_reference_carrier(&ty));
    }

    #[test]
    fn parsed_source_name_index_retains_exact_emitted_identity_and_provenance() {
        let mut facts = facts_for(false);
        let mut source = facts.type_capability_overrides[0].clone();
        source.provenance = FactProvenance::ParsedSource;
        for name in [
            "Character",
            "other.Token",
            "Outer.Inner",
            "Outer$Inner",
            "Result",
        ] {
            source.type_name = name.to_string();
            facts.type_capability_overrides.push(source.clone());
        }
        source.type_name = "ExternalOnly".to_string();
        source.provenance = FactProvenance::UserOverride;
        facts.type_capability_overrides.push(source);
        let names = [
            "Character",
            "java.lang.Character",
            "other.Token",
            "Token",
            "OtherToken",
            "Outer.Inner",
            "Outer_Inner",
            "Outer$Inner",
            "Inner",
            "Result",
            "JavaResult",
            "ExternalOnly",
            "Missing",
        ];
        let expected = names.map(|name| {
            EffectiveFacts::new(&facts).has_parsed_source_type_capability_for_name(name)
        });
        with_type_fact_lookup_session(&facts, || {
            for (name, expected) in names.into_iter().zip(expected) {
                assert_eq!(
                    EffectiveFacts::new(&facts).has_parsed_source_type_capability_for_name(name),
                    expected,
                    "{name}"
                );
            }
            assert!(TYPE_FACT_LOOKUP_SESSION.with(|slot| {
                slot.borrow()
                    .as_ref()
                    .unwrap()
                    .parsed_source_names
                    .is_some()
            }));
        });
        for capability in &mut facts.type_capability_overrides {
            if capability.type_name == "Character" {
                capability.type_name = "Changed".to_string();
            }
        }
        with_type_fact_lookup_session(&facts, || {
            assert!(
                !EffectiveFacts::new(&facts)
                    .has_parsed_source_type_capability_for_name("Character")
            );
            assert!(
                EffectiveFacts::new(&facts).has_parsed_source_type_capability_for_name("Changed")
            );
        });
    }

    #[test]
    fn native_functional_carriers_keep_source_and_user_precedence() {
        let mut facts = facts_for(false);
        for name in [
            "IntSupplier",
            "Comparator",
            "Comparable",
            "BiFunction",
            "Runnable",
        ] {
            let ty = JavaType::Named {
                name: name.to_string(),
                args: Vec::new(),
            };
            facts.hierarchy_overrides.push(HierarchyOverride {
                type_name: name.to_string(),
                strategy: HierarchyStrategy::ErasedObject,
                provenance: FactProvenance::CorpusAnalysis,
            });
            let effective = EffectiveFacts::new(&facts);
            assert!(effective.native_functional_carrier(&ty).is_some());
            assert_eq!(
                effective.object_representation_override_strategy_for(&ty),
                Some(&HierarchyStrategy::ConcreteStruct)
            );
            facts.hierarchy_overrides.push(HierarchyOverride {
                type_name: name.to_string(),
                strategy: HierarchyStrategy::ErasedObject,
                provenance: FactProvenance::UserOverride,
            });
            let effective = EffectiveFacts::new(&facts);
            assert!(effective.native_functional_carrier(&ty).is_none());
            assert_eq!(
                effective.object_representation_override_strategy_for(&ty),
                Some(&HierarchyStrategy::ErasedObject)
            );
            facts.hierarchy_overrides.pop();
            let mut source = facts.type_capability_overrides[1].clone();
            source.type_name = name.to_string();
            facts.type_capability_overrides.push(source);
            assert!(
                EffectiveFacts::new(&facts)
                    .native_functional_carrier(&ty)
                    .is_none()
            );
            facts.type_capability_overrides.pop();
        }
    }

    #[test]
    fn deque_runtime_policy_preserves_source_precedence_and_backend_boundaries() {
        let mut facts = facts_for(false);
        let ty = |name: &str| JavaType::Named {
            name: name.into(),
            args: vec![JavaType::String],
        };
        for name in ["Deque", "java.util.ArrayDeque", "LinkedList"] {
            assert!(
                EffectiveFacts::new(&facts).native_collection_requires_runtime_policy(&ty(name))
            );
        }
        for name in ["Queue", "PriorityQueue", "ArrayBlockingQueue", "ArrayList"] {
            assert!(
                !EffectiveFacts::new(&facts).native_collection_requires_runtime_policy(&ty(name))
            );
        }
        let mut source = facts.type_capability_overrides[1].clone();
        source.type_name = "ArrayDeque".into();
        facts.type_capability_overrides.push(source);
        assert!(
            !EffectiveFacts::new(&facts)
                .native_collection_requires_runtime_policy(&ty("ArrayDeque"))
        );
    }

    #[test]
    fn native_list_cursor_contract_preserves_source_and_user_precedence() {
        let mut facts = facts_for(false);
        let ty = JavaType::Named {
            name: "ListIterator".into(),
            args: vec![JavaType::String],
        };
        assert_eq!(
            EffectiveFacts::new(&facts).native_list_cursor_element_type(&ty),
            Some(JavaType::String)
        );
        let mut source = facts.type_capability_overrides[1].clone();
        source.type_name = "ListIterator".into();
        facts.type_capability_overrides.push(source);
        assert!(
            EffectiveFacts::new(&facts)
                .native_list_cursor_element_type(&ty)
                .is_none()
        );
        facts.type_capability_overrides.pop();
        facts.hierarchy_overrides.push(HierarchyOverride {
            type_name: "ListIterator".into(),
            strategy: HierarchyStrategy::ErasedObject,
            provenance: FactProvenance::UserOverride,
        });
        assert!(
            EffectiveFacts::new(&facts)
                .native_list_cursor_element_type(&ty)
                .is_none()
        );
    }

    #[test]
    fn read_only_cursor_contract_keeps_qualified_elements_and_source_precedence() {
        let mut facts = facts_for(false);
        let ty = JavaType::Named {
            name: "Iterator".into(),
            args: vec![crate::types::optional_java_type(JavaType::String)],
        };
        assert_eq!(
            EffectiveFacts::new(&facts).native_cursor_element_type(&ty),
            Some(crate::types::optional_java_type(JavaType::String))
        );
        assert!(
            EffectiveFacts::new(&facts)
                .native_list_cursor_element_type(&ty)
                .is_none()
        );
        let mut source = facts.type_capability_overrides[1].clone();
        source.type_name = "Iterator".into();
        facts.type_capability_overrides.push(source);
        assert!(
            EffectiveFacts::new(&facts)
                .native_cursor_element_type(&ty)
                .is_none()
        );
        facts.type_capability_overrides.pop();
        facts.hierarchy_overrides.push(HierarchyOverride {
            type_name: "Iterator".into(),
            strategy: HierarchyStrategy::ErasedObject,
            provenance: FactProvenance::UserOverride,
        });
        assert!(
            EffectiveFacts::new(&facts)
                .native_cursor_element_type(&ty)
                .is_none()
        );
    }

    fn facts_for(copy: bool) -> FactSet {
        let mut facts = FactSet::default();
        for (type_name, provenance) in [
            ("example.Token", FactProvenance::ConservativeFallback),
            ("example.Token", FactProvenance::ParsedSource),
            ("other.Token", FactProvenance::ExternalLibraryPack),
            ("example.Token", FactProvenance::UserOverride),
        ] {
            facts
                .type_capability_overrides
                .push(TypeCapabilityOverride {
                    type_name: type_name.to_string(),
                    copy: Some(copy),
                    clone: Some(true),
                    string_like: None,
                    sequence_like: None,
                    implements: Vec::new(),
                    extends: None,
                    final_type: None,
                    object_safe_trait: None,
                    provenance,
                });
        }
        for (strategy, provenance) in [
            (
                HierarchyStrategy::ErasedObject,
                FactProvenance::BuiltinExternalModel,
            ),
            (
                HierarchyStrategy::ConcreteStruct,
                FactProvenance::ParsedSource,
            ),
            (
                HierarchyStrategy::DynTrait {
                    trait_name: "TokenView".to_string(),
                },
                FactProvenance::UserOverride,
            ),
            (
                HierarchyStrategy::DynTrait {
                    trait_name: "LastTokenView".to_string(),
                },
                FactProvenance::UserOverride,
            ),
        ] {
            facts.hierarchy_overrides.push(HierarchyOverride {
                type_name: "example.Token".to_string(),
                strategy,
                provenance,
            });
        }
        facts
    }

    fn snapshot(
        facts: &FactSet,
        name: &str,
    ) -> (
        Vec<TypeCapabilityOverride>,
        TypeCapabilities,
        Option<HierarchyStrategy>,
        bool,
    ) {
        let effective = EffectiveFacts::new(facts);
        let ty = JavaType::Named {
            name: name.to_string(),
            args: Vec::new(),
        };
        (
            effective
                .type_capability_overrides_for(&ty)
                .cloned()
                .collect(),
            effective.type_capabilities_for(&ty),
            effective
                .object_representation_override_strategy_for(&ty)
                .cloned(),
            effective.has_parsed_source_type_capability_for_name(name),
        )
    }

    #[test]
    fn scoped_type_fact_index_matches_ordered_scan_and_precedence() {
        let facts = facts_for(false);
        let names = [
            "example.Token",
            "Token",
            "example_token",
            "other.Token",
            "Missing",
        ];
        let expected = names.map(|name| snapshot(&facts, name));
        with_type_fact_lookup_session(&facts, || {
            for (name, expected) in names.into_iter().zip(&expected) {
                assert_eq!(&snapshot(&facts, name), expected, "{name}");
                assert!(
                    type_fact_candidates(&facts, TypeFactKind::Capabilities, name)
                        .indices
                        .is_some()
                );
            }
            assert_eq!(
                snapshot(&facts, "example.Token").2,
                Some(HierarchyStrategy::DynTrait {
                    trait_name: "LastTokenView".to_string()
                })
            );
        });
        assert!(TYPE_FACT_LOOKUP_SESSION.with(|slot| slot.borrow().is_none()));
    }

    #[test]
    fn scoped_type_fact_index_restores_nested_sessions_and_does_not_cache_mutations() {
        let mut outer = facts_for(false);
        let inner = facts_for(true);
        let original = snapshot(&outer, "Token");
        let other = snapshot(&inner, "Token");
        with_type_fact_lookup_session(&outer, || {
            assert_eq!(snapshot(&outer, "Token"), original);
            assert_eq!(snapshot(&inner, "Token"), other);
            let panic = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                with_type_fact_lookup_session(&inner, || {
                    assert_eq!(snapshot(&inner, "Token"), other);
                    assert_eq!(snapshot(&outer, "Token"), original);
                    panic!("test session restoration");
                });
            }));
            assert!(panic.is_err());
            assert_eq!(snapshot(&outer, "Token"), original);
            assert!(
                type_fact_candidates(&outer, TypeFactKind::Capabilities, "Token")
                    .indices
                    .is_some()
            );
            assert!(
                type_fact_candidates(&inner, TypeFactKind::Capabilities, "Token")
                    .indices
                    .is_none()
            );
        });
        assert!(TYPE_FACT_LOOKUP_SESSION.with(|slot| slot.borrow().is_none()));
        outer.type_capability_overrides[0].type_name = "Changed".to_string();
        outer.type_capability_overrides[3].copy = Some(true);
        outer
            .type_capability_overrides
            .push(outer.type_capability_overrides[3].clone());
        let changed = snapshot(&outer, "Token");
        assert_ne!(original, changed);
        with_type_fact_lookup_session(&outer, || assert_eq!(snapshot(&outer, "Token"), changed));
    }
}

fn object_safety_type_name_matches(fact_type_name: &str, query_type_name: &str) -> bool {
    type_name_matches(fact_type_name, query_type_name)
        || fact_type_name
            .rsplit('.')
            .next()
            .is_some_and(|simple| simple == query_type_name)
        || query_type_name
            .rsplit('.')
            .next()
            .is_some_and(|simple| simple == fact_type_name)
}

fn apply_type_capability_override(
    capabilities: &mut TypeCapabilities,
    override_fact: &TypeCapabilityOverride,
) {
    if let Some(copy) = override_fact.copy {
        capabilities.set_copy(copy);
    }
    if let Some(clone) = override_fact.clone {
        capabilities.set_clone(clone);
    }
    if let Some(string_like) = override_fact.string_like {
        capabilities.set_string_like(string_like);
    }
    if let Some(sequence_like) = &override_fact.sequence_like {
        capabilities.set_sequence_like(sequence_like.clone());
    }
    if !override_fact.implements.is_empty() {
        capabilities.set_implements(override_fact.implements.clone());
    }
    if let Some(extends) = &override_fact.extends {
        capabilities.set_extends(extends.clone());
    }
    if let Some(final_type) = override_fact.final_type {
        capabilities.set_final_type(final_type);
    }
    if let Some(object_safe_trait) = override_fact.object_safe_trait {
        capabilities.set_object_safe_trait(object_safe_trait);
    }
}

fn capability_type_name(java_ty: &JavaType) -> Option<&str> {
    java_type_name(java_ty)
}

fn java_type_name(java_ty: &JavaType) -> Option<&str> {
    match java_ty {
        JavaType::Nullable(inner) => java_type_name(inner),
        JavaType::String => Some("String"),
        JavaType::Named { name, .. } | JavaType::Unknown(name) => Some(name),
        _ => None,
    }
}

#[cfg(test)]
mod boxed_boolean_unboxing_authority_tests {
    use super::*;
    #[test]
    fn boxed_boolean_unboxing_uses_native_owner_not_number_or_source_spelling() {
        let facts = FactSet::default();
        let effective = EffectiveFacts::new(&facts);
        for name in ["Boolean", "java.lang.Boolean"] {
            let ty = JavaType::Named { name: name.into(), args: vec![] };
            assert!(effective.native_boxed_boolean(&ty));
            assert!(effective.native_boxed_boolean(&crate::types::nullable_java_type(ty.clone())));
            assert!(effective.native_boxed_number_primitive(&ty).is_none());
        }
        for name in ["q.Boolean", "Integer", "Number", "java.util.Optional"] {
            assert!(!effective.native_boxed_boolean(&JavaType::Named { name: name.into(), args: vec![] }));
        }
        let parsed = crate::parser::parse_java_source("class Boolean { boolean get() { return true; } }");
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        assert!(!EffectiveFacts::new(&resolved.facts).native_boxed_boolean(
            &JavaType::Named { name: "Boolean".into(), args: vec![] }));
    }
}
