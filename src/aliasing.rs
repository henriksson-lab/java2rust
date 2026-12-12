//! Which inserted clones stand in for a Java alias that is actually observed.
//!
//! Java assigns object *references*. Rust's `=` on a struct moves the value, so
//! wherever the source of a reference assignment is still read afterwards,
//! lowering cannot move it and inserts a `clone()` instead. That substitutes
//! copy semantics for alias semantics.
//!
//! The substitution is invisible as long as nobody writes through either handle
//! afterwards, and a silently wrong answer as soon as somebody does:
//!
//! ```java
//! Node b = a;   // Java: one object, two names
//! a.v = 5;      // Rust:  two objects, one write
//! return b.v;   // Java 5, translation 0
//! ```
//!
//! Deciding which case a given clone is takes two facts that already exist
//! separately: *is a second handle created here* (syntax), and *is the other
//! handle still read after the write* (the backward liveness fixpoint in
//! [`crate::liveness`]). This module joins them.
//!
//! It is the detection half of audit 0002. The repair half needs a shared
//! representation — `Rc<RefCell<_>>` or an arena — that `ObjectRepresentation`
//! does not have, so until then the honest output is a diagnostic rather than a
//! clone that compiles and lies.

use std::collections::{HashMap, HashSet};

use crate::diagnostics::{DiagnosticBag, Severity};
use crate::facts::{FactSet, ReceiverMutabilityFact};
use crate::java_ir::{Block, Expr, JavaType, Member, Program, Stmt, TypeDecl, UnaryOp};
use crate::liveness::LivenessAnalysis;
use crate::representation::RepresentationPlan;
use crate::types::TypeEnv;
use crate::usage::{MethodUsageFacts, UsageFacts};

/// A clone that Java would not have made, where the difference is observable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ObservableAlias {
    native_allocation_preserved: bool,
    local_copy_site: Option<usize>,
    native_class_selection_current: bool,
    native_date_selection_current: bool,
    /// Actual binding-keyed physical slots at a direct local copy boundary.
    /// Nominal subtype names alone cannot certify an owning conversion.
    source_transfer_shapes: Option<(crate::slot_shape::RustSlotShape, crate::slot_shape::RustSlotShape)>,
    /// `Type.member`, for the diagnostic message.
    callable: String,
    /// The binding whose value is copied because it is still needed.
    original: String,
    /// The second handle Java would have created.
    alias: String,
    /// The handle the observed write goes through.
    mutated_through: String,
    /// The handle that still reads the object after that write.
    observed_through: String,
    /// The Java type whose reference was copied.
    aliased_ty: JavaType,
    /// The declared type of the original local, before an interface upcast.
    original_ty: Option<JavaType>,
    original_is_live_native_map_entry: bool,
    /// What the write was, for the message.
    mutation: MutationKind,
}

impl ObservableAlias {
    pub(crate) fn new(
        callable: String,
        original: String,
        alias: String,
        mutated_through: String,
        observed_through: String,
        aliased_ty: JavaType,
        original_ty: Option<JavaType>,
        original_is_live_native_map_entry: bool,
        mutation: MutationKind,
    ) -> Self {
        Self {
            native_allocation_preserved: false,
            local_copy_site: None,
            native_class_selection_current: false,
            native_date_selection_current: false,
            source_transfer_shapes: None,
            callable,
            original,
            alias,
            mutated_through,
            observed_through,
            aliased_ty,
            original_ty,
            original_is_live_native_map_entry,
            mutation,
        }
    }

    pub(crate) fn callable(&self) -> &str {
        &self.callable
    }

    pub(crate) fn original(&self) -> &str {
        &self.original
    }

    pub(crate) fn alias(&self) -> &str {
        &self.alias
    }

    pub(crate) fn mutated_through(&self) -> &str {
        &self.mutated_through
    }

    pub(crate) fn observed_through(&self) -> &str {
        &self.observed_through
    }

    pub(crate) fn mutation(&self) -> &MutationKind {
        &self.mutation
    }

    fn aliased_ty(&self) -> &JavaType {
        &self.aliased_ty
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum MutationKind {
    /// `x.f = …`
    FieldWrite { field: String },
    /// `x[i] = …`
    ElementWrite,
    /// `x.m(…)` where `m` was solved to write through its receiver.
    MutatingCall { method: String },
}

impl MutationKind {
    fn describe(&self, handle: &str) -> String {
        match self {
            MutationKind::FieldWrite { field } => format!("`{handle}.{field} = …`"),
            MutationKind::ElementWrite => format!("`{handle}[…] = …`"),
            MutationKind::MutatingCall { method } => {
                format!("`{handle}.{method}(…)`, which writes through its receiver")
            }
        }
    }
}

/// Every observable alias in the program, in source order per callable.
#[cfg(test)]
fn observable_aliases(program: &Program, usage: &UsageFacts) -> Vec<ObservableAlias> {
    observable_aliases_with_facts(program, usage, &FactSet::default())
}

/// Every observable alias, including fact-backed external receiver mutations.
#[cfg(test)]
pub(crate) fn observable_aliases_with_facts(
    program: &Program,
    usage: &UsageFacts,
    facts: &FactSet,
) -> Vec<ObservableAlias> {
    observable_aliases_with_signatures(program, usage, facts, None)
}

fn observable_aliases_with_signatures(
    program: &Program,
    usage: &UsageFacts,
    facts: &FactSet,
    signatures: Option<&crate::signature::SignaturePlan>,
) -> Vec<ObservableAlias> {
    let mut found = Vec::new();
    for ty in &program.types {
        collect_in_type(ty, usage, facts, signatures, &mut found);
    }
    found
}

/// Report observable aliases as errors. The message names both handles and
/// the write, because the fix is a source-level or representation-level
/// decision that a human has to make.
#[cfg(test)]
pub(crate) fn report_observable_aliases(
    program: &Program,
    support_program: &Program,
    usage: &UsageFacts,
    facts: &FactSet,
    representations: &RepresentationPlan,
    signatures: &crate::signature::SignaturePlan,
    into: &mut DiagnosticBag,
) {
    report_observable_aliases_with_emitted_transfers(
        program, support_program, usage, facts, representations, signatures, &HashSet::new(), into,
    );
}

pub(crate) fn report_observable_aliases_with_emitted_transfers(
    program: &Program,
    support_program: &Program,
    usage: &UsageFacts,
    facts: &FactSet,
    representations: &RepresentationPlan,
    signatures: &crate::signature::SignaturePlan,
    retained_local_transfers: &HashSet<usize>,
    into: &mut DiagnosticBag,
) {
    for alias in observable_aliases_with_signatures(program, usage, facts, Some(signatures)) {
        if alias.native_allocation_preserved
            || alias.local_copy_site.is_some_and(|site| retained_local_transfers.contains(&site))
            || alias.source_transfer_shapes.as_ref().is_some_and(|(actual, target)|
                representations.source_object_erasure_reference_receipt(actual, target, facts, support_program).is_some())
            || source_parent_reference_copy_is_represented(&alias, support_program, facts, representations)
            || native_throwable_suppression_alias_is_represented(&alias, support_program, facts)
            || native_protocol_reference_alias_is_represented(&alias, program, facts, representations)
            || native_class_reference_alias_is_represented(&alias, facts, representations)
            || native_date_reference_alias_is_represented(&alias, program, facts, representations)
            || direct_local_alias_mutation_is_represented(&alias, facts)
            || source_map_entry_alias_mutation_is_represented(&alias, program, representations)
            || source_same_type_reference_copy_is_represented(&alias, representations)
            || source_output_stream_alias_is_represented(&alias, representations, facts)
            || source_iterator_alias_mutation_is_represented(
                &alias,
                support_program,
                facts,
                representations,
                signatures,
            )
        {
            continue;
        }
        into.push(
            Severity::Error,
            "observable_alias",
            format!(
                "{}: `{} = {}` aliases one object in Java but is \
                 translated as a copy, and {} is still read through `{observed_through}` \
                 afterwards, so the two sides diverge",
                alias.callable(),
                alias.alias(),
                alias.original(),
                alias.mutation().describe(alias.mutated_through()),
                observed_through = alias.observed_through(),
            ),
            None,
        );
    }
}

fn source_output_stream_alias_is_represented(
    alias: &ObservableAlias,
    representations: &RepresentationPlan,
    facts: &FactSet,
) -> bool {
    use crate::{rust_ir::RustType, slot_shape::{DispatchShape, OwnershipShape}};

    let Some((actual, target)) = &alias.source_transfer_shapes else { return false; };
    let JavaType::Named { name, args } = crate::types::without_nullable(&actual.java_ty) else { return false; };
    let placement = crate::storage_strategy::effective_storage_placement(
        facts.storage_placement_for(name), representations.storage_placement_for(name),
    );
    if !args.is_empty() || actual.dispatch != DispatchShape::Concrete
        || !representations.has_native_source_output_stream(name)
        || placement != crate::storage_strategy::StoragePlacement::new(true, true, true)
    {
        return false;
    }
    let mut target = target.clone();
    target.ownership = OwnershipShape::Owned;
    let carrier = crate::slot_render::rust_type_for_slot_with_facts_and_representations(&target, facts, representations);
    let carrier = match &carrier {
        RustType::Option(child) => child.as_ref(),
        carrier => carrier,
    };
    matches!(carrier, RustType::Named(name) if matches!(name.as_str(), "OutputStream" | "JavaIoOutputStream"))
}

fn source_parent_reference_copy_is_represented(
    alias: &ObservableAlias,
    support_program: &Program,
    facts: &FactSet,
    representations: &RepresentationPlan,
) -> bool {
    let Some((actual, target)) = &alias.source_transfer_shapes else { return false; };
    let plan = crate::conversion_plan::plan_slot_conversion(
        actual.clone(), crate::conversion_plan::Slot::Assignment(target.clone()), facts,
    );
    representations.source_parent_wrap_reference_placement(&plan, facts, support_program)
        .is_some_and(|placement| placement.interior_mutable())
}

// Native Throwable clones share their suppression allocation. This permission
// covers that modeled mutation only; a SOURCE subclass still needs its actual
// original owner and cannot gain alias safety from its external base name.
fn native_throwable_suppression_alias_is_represented(
    alias: &ObservableAlias, program: &Program, facts: &FactSet,
) -> bool {
    if !matches!(alias.mutation(), MutationKind::MutatingCall { method }
        if matches!(method.as_str(), "addSuppressed" | "add_suppressed")) { return false; }
    let suppression_name = |name: &str| matches!(name, "addSuppressed" | "add_suppressed");
    // This analysis does not retain the selected member receipt. Decline any
    // replacement that could own the operation instead of this runtime method.
    if facts.facade_abi_facts.iter().any(|fact| suppression_name(fact.key.member_name()))
        || facts.external_crate_api_mapping_facts.iter().any(|fact| suppression_name(&fact.method_name))
        || facts.external_api_effect_facts.iter().any(|fact| suppression_name(&fact.method_name)
            && fact.provenance == crate::facts::FactProvenance::UserOverride)
    { return false; }
    let effective = crate::effective_facts::EffectiveFacts::new(facts);
    let context = alias.callable().rsplit_once('.').map(|(owner, _)| owner).unwrap_or("");
    let native = |ty: &JavaType| {
        let ty = crate::types::optional_element_type(ty).unwrap_or_else(|| ty.clone());
        let JavaType::Named { name, .. } = &ty else { return false; };
        effective.native_throwable_reference_carrier(&ty)
            && crate::inherited_members::find_type_decl_for_owner_context(program, context, name).is_none()
            && effective.external_rust_crate_mapping_pack_for_type(name).is_none()
            && effective.external_crate_rust_type_name_for(name).is_none()
    };
    native(alias.aliased_ty()) && alias.original_ty.as_ref().is_some_and(native)
}

fn native_protocol_reference_alias_is_represented(
    alias: &ObservableAlias, program: &Program, facts: &FactSet, representations: &RepresentationPlan,
) -> bool {
    let effective = crate::effective_facts::EffectiveFacts::new(facts);
    let protocol = |ty: &JavaType| effective.native_appendable_reference_carrier(ty)
        || effective.native_sequence_reference_carrier(ty)
        || effective.native_number_reference_carrier(ty);
    let Some(original) = alias.original_ty.as_ref() else { return false; };
    if crate::shape_projection::java_type_is_erased_object_storage(alias.aliased_ty()) && protocol(original) {
        // Object boxing owns a clone of this intrinsic capability header.
        return true;
    }
    if !protocol(alias.aliased_ty()) { return false; }
    if protocol(original) { return true; }
    let original = crate::types::optional_element_type(original).unwrap_or_else(|| original.clone());
    let JavaType::Named { name, .. } = &original else { return false; };
    let context = alias.callable().rsplit_once('.').map(|(owner, _)| owner).unwrap_or("");
    let Some(source) = crate::inherited_members::find_type_decl_for_owner_context(program, context, name) else { return false; };
    let supported = if effective.native_appendable_reference_carrier(alias.aliased_ty()) {
        crate::java_append_plan::source_type_implements_native_appendable(source, program, facts)
    } else if effective.native_number_reference_carrier(alias.aliased_ty()) {
        crate::java_number_plan::source_type_extends_native_number(source, program, facts)
    } else { crate::java_sequence_plan::source_type_implements_native_sequence(source, program, facts) };
    let placement = representations.storage_placement_for(&source.name);
    supported && placement.shared() && placement.is_implemented()
        && (!matches!(alias.mutation(), MutationKind::FieldWrite { .. }) || placement.interior_mutable())
}

fn source_iterator_alias_mutation_is_represented(
    alias: &ObservableAlias,
    program: &Program,
    facts: &FactSet,
    representations: &RepresentationPlan,
    signatures: &crate::signature::SignaturePlan,
) -> bool {
    let effective = crate::effective_facts::EffectiveFacts::new(facts);
    let target = crate::types::optional_element_type(alias.aliased_ty())
        .unwrap_or_else(|| alias.aliased_ty().clone());
    if effective.native_cursor_element_type(&target).is_none()
        || !matches!(&target, JavaType::Named { name, .. }
            if matches!(crate::stdlib::canonical_external_receiver_type_key(name).as_str(), "Iterator" | "java.util.Iterator"))
    {
        return false;
    }
    let Some(original) = alias.original_ty.as_ref() else {
        return false;
    };
    let original =
        crate::types::optional_element_type(original).unwrap_or_else(|| original.clone());
    let JavaType::Named { name, .. } = &original else {
        return false;
    };
    if effective.native_cursor_element_type(&original).is_some()
        && matches!(crate::stdlib::canonical_external_receiver_type_key(name).as_str(), "Iterator" | "java.util.Iterator")
        && facts.hierarchy_subtype_policy(&original, &target).reaches()
    {
        // The selected JavaIterator facade clones its Rc state, including
        // live source callbacks. Parsed source lookalikes are excluded by
        // native_cursor_element_type; no source payload copy is certified.
        return true;
    }
    let placement = representations.storage_placement_for(name);
    if !placement.shared()
        || !placement.is_implemented()
        || !facts.hierarchy_subtype_policy(&original, &target).reaches()
    {
        return false;
    }
    fn find<'a>(ty: &'a TypeDecl, name: &str) -> Option<&'a TypeDecl> {
        if ty.name == name {
            return Some(ty);
        }
        ty.members.iter().find_map(|member| match member {
            Member::Type(nested) => find(nested, name),
            _ => None,
        })
    }
    let Some(decl) = program.types.iter().find_map(|ty| find(ty, name)) else {
        return false;
    };
    let Some((actual, target)) = &alias.source_transfer_shapes else { return false; };
    if actual.dispatch != crate::slot_shape::DispatchShape::Concrete
        || !matches!(&actual.java_ty, JavaType::Named { name, .. } if name == &decl.name)
    {
        return false;
    }
    if alias.mutated_through() == alias.alias()
        && !matches!(alias.mutation(), MutationKind::MutatingCall { method }
            if matches!(method.as_str(), "hasNext" | "has_next" | "next" | "remove"))
    {
        return false;
    }
    crate::java_iterator_plan::source_view(
        decl, &actual.java_ty, target, program, facts, representations, signatures,
    ).is_some()
}

fn source_same_type_reference_copy_is_represented(
    alias: &ObservableAlias,
    representations: &RepresentationPlan,
) -> bool {
    let Some(original) = alias.original_ty.as_ref() else {
        return false;
    };
    if original != alias.aliased_ty() {
        return false;
    }
    let JavaType::Named { name, .. } = original else {
        return false;
    };
    if !representations
        .type_representation(name)
        .is_some_and(|entry| {
            matches!(
                entry.representation(),
                crate::representation::ObjectRepresentation::ConcreteStruct
            )
        })
    {
        return false;
    }
    // The emitted source carrier, rather than a declaration-only FactSet,
    // owns this proof. A stored array/field reference copies this canonical
    // handle. Plain payloads and unproved subtype conversions stay rejected.
    let placement = representations.storage_placement_for(name);
    placement.shared() && placement.interior_mutable() && placement.is_implemented()
}

fn source_map_entry_alias_mutation_is_represented(
    alias: &ObservableAlias,
    program: &Program,
    representations: &RepresentationPlan,
) -> bool {
    if !representations.source_map_entry_uses_value_carrier()
        || !matches!(alias.mutation(), MutationKind::MutatingCall { .. })
        || !matches!(alias.aliased_ty(), JavaType::Named { name, args } if args.len() == 2 && matches!(crate::stdlib::canonical_external_receiver_type_key(name).as_str(), "Entry" | "Map.Entry" | "java.util.Map.Entry"))
    {
        return false;
    }
    if alias.original_is_live_native_map_entry {
        return true;
    }
    let Some(JavaType::Named { name, .. }) = alias.original_ty.as_ref() else {
        return false;
    };
    fn find_source_type<'a>(ty: &'a TypeDecl, name: &str) -> Option<&'a TypeDecl> {
        if ty.name == name {
            return Some(ty);
        }
        ty.members.iter().find_map(|member| match member {
            Member::Type(nested) => find_source_type(nested, name),
            _ => None,
        })
    }
    let Some(source_type) = program
        .types
        .iter()
        .find_map(|ty| find_source_type(ty, name))
    else {
        return false;
    };
    if !crate::stdlib::source_type_directly_implements_jdk_map_entry(source_type) {
        return false;
    }
    let placement = representations.storage_placement_for(name);
    placement.shared() && placement.interior_mutable() && !placement.sync()
}

fn native_class_reference_alias_is_represented(
    alias:&ObservableAlias, facts:&FactSet, representations:&RepresentationPlan,
)->bool{
    if !alias.native_class_selection_current
        || !matches!(alias.mutation(),MutationKind::MutatingCall{..}){return false;}
    let Some((original,target))=&alias.source_transfer_shapes else{return false;};
    if crate::native_class_header::physical(original,facts,representations).is_none(){return false;}
    if crate::native_class_header::physical(target,facts,representations).is_some(){return true;}
    let effective=crate::effective_facts::EffectiveFacts::new(facts);
    if !effective.native_erased_object_carrier(&target.java_ty){return false;}
    let mut payload=target.clone();
    payload.java_ty=crate::types::without_nullable(&payload.java_ty).clone();
    payload.ownership=crate::slot_shape::OwnershipShape::Owned;
    payload.borrow_target=crate::slot_shape::BorrowTarget::Carrier;
    let rendered=crate::emit::emit_type(&crate::slot_render::rust_type_for_slot_with_facts_and_representations(&payload,facts,representations));
    // The Class erasure producer retains the complete original unit-marker
    // token in either canonical transport, including the legacy Any capsule.
    matches!(rendered.as_str(),"Box<dyn std::any::Any>"|"JavaErasedValue"|"JavaSyncErasedReference")
}

fn native_date_selected(ty: &JavaType, env: &TypeEnv, facts: &FactSet) -> bool {
    crate::external_original_reference_provider::selected(ty, env, facts)
        .is_some_and(|recipe| recipe.is_default_native_date())
}

fn native_date_object_destination_current(ty: &JavaType, env: &TypeEnv, facts: &FactSet) -> bool {
    let JavaType::Named { name, .. } = crate::types::without_nullable(ty) else { return false; };
    let effective = crate::effective_facts::EffectiveFacts::new(facts);
    effective.native_erased_object_carrier(ty)
        && !env.is_type_parameter_name(name)
        && !env.is_type_parameter_name(name.split('.').next().unwrap_or(name))
        && !env.local_type_prefix_blocks(name.split('.').next().unwrap_or(name))
        && !crate::call_plan::java_type_owner_is_parsed_source(name, env, facts)
        && [name.as_str(), "Object", "java.lang.Object"].into_iter().all(|owner|
            effective.external_rust_crate_mapping_pack_for_type(owner).is_none()
                && effective.external_crate_rust_type_name_for(owner).is_none())
}

// This is the same complete owning-header transfer used by the original
// provider erasure producer. Object virtual calls remain conservatively
// mutating: the proof certifies a shared owner rather than a readonly name.
fn native_date_reference_alias_is_represented(
    alias: &ObservableAlias, program: &Program, facts: &FactSet, representations: &RepresentationPlan,
) -> bool {
    if crate::stdlib::programs_declare_java_platform_facade_support_type(&[program]) { return false; }
    if !alias.native_date_selection_current { return false; }
    let Some((actual, target)) = &alias.source_transfer_shapes else { return false; };
    use crate::slot_shape::{BorrowTarget, DispatchShape, OwnershipShape, ViewShape};
    if actual.ownership != OwnershipShape::Owned || actual.dispatch != DispatchShape::Concrete
        || actual.view != ViewShape::Native || !actual.nested_native_allocations.is_empty()
        || !actual.nested_collection_views.is_empty() || actual.erased_reference_storage.has_nested()
        || target.ownership != OwnershipShape::Owned
        || !matches!(target.view, ViewShape::Native | ViewShape::ErasedObjectView)
        || !target.nested_native_allocations.is_empty() || !target.nested_collection_views.is_empty()
        || target.erased_reference_storage.has_nested()
        || (actual.optional_element_type().is_some() && target.optional_element_type().is_none())
    { return false; }
    let Some(recipe) = crate::external_original_reference_provider::selected(
        &actual.java_ty, &TypeEnv::default(), facts).filter(|r| r.is_default_native_date()) else { return false; };
    let mut source = actual.clone();
    source.java_ty = crate::types::without_nullable(&source.java_ty).clone();
    source.borrow_target = BorrowTarget::Carrier;
    let mut destination = target.clone();
    destination.java_ty = crate::types::without_nullable(&destination.java_ty).clone();
    let render = |shape| crate::emit::emit_type(&crate::slot_render::rust_type_for_slot_with_facts_and_representations(shape, facts, representations));
    if render(&source) != recipe.physical_owner() { return false; }
    let target_header = render(&destination);
    let represented = if crate::erased_reference_storage::canonical_header_slot(target, facts) {
        target_header == if target.native_allocation.sync() { "JavaSyncErasedReference" } else { "JavaErasedValue" }
    } else { !target.native_allocation.sync() && target_header == "Box<dyn std::any::Any>" };
    represented && crate::external_original_reference_runtime::factory_path(recipe, facts, target.native_allocation.sync()).is_some()
}

fn direct_local_alias_mutation_is_represented(alias: &ObservableAlias, facts: &FactSet) -> bool {
    if !matches!(
        alias.mutation(),
        MutationKind::FieldWrite { .. } | MutationKind::MutatingCall { .. }
    ) {
        return false;
    }
    let effective = crate::effective_facts::EffectiveFacts::new(facts);
    if effective.native_shared_reference_carrier(alias.aliased_ty())
        && alias.original_ty.as_ref().is_some_and(|original| {
            effective.native_shared_reference_carrier(original)
                && facts
                    .hierarchy_subtype_policy(original, alias.aliased_ty())
                    .reaches()
        })
    {
        return true;
    }
    if effective
        .native_list_cursor_element_type(alias.aliased_ty())
        .is_some()
        && alias
            .original_ty
            .as_ref()
            .is_some_and(|ty| effective.native_list_cursor_element_type(ty).is_some())
    {
        // This intrinsic handle works for local and field aliases. Parsed
        // source lookalikes are excluded by the shared carrier authority.
        return true;
    }
    if [
        alias.original(),
        alias.alias(),
        alias.mutated_through(),
        alias.observed_through(),
    ]
    .iter()
    .any(|handle| handle.contains('.'))
    {
        return false;
    }
    let JavaType::Named { name, .. } = alias.aliased_ty() else {
        return false;
    };
    let placement = facts.storage_placement_for(name);
    if placement.shared() && placement.interior_mutable() && placement.is_implemented() {
        return true;
    }
    // A native SAM or object-safe source interface retains the implementor's
    // canonical handle; its facade type need not have source storage placement.
    // Require the same subtype and implemented mutable-handle proofs as the
    // conversion, rather than treating every nominal interface alias as safe.
    let Some(JavaType::Named {
        name: original_name,
        ..
    }) = alias.original_ty.as_ref()
    else {
        return false;
    };
    if crate::shape_projection::java_type_is_erased_object_storage(alias.aliased_ty())
        && !effective.parsed_source_controls_native_carrier(alias.aliased_ty())
        && effective.parsed_source_controls_native_carrier(alias.original_ty.as_ref().unwrap())
    {
        // Source-to-Object boxing stores the canonical source reference, not
        // a copy of its payload. Require the implemented mutable carrier that
        // this observed mutation needs; a plain boxed source value is not proof.
        let source_placement = facts.storage_placement_for(original_name);
        return source_placement.shared()
            && source_placement.interior_mutable()
            && source_placement.is_implemented();
    }
    let source_interface_adapter = effective.has_parsed_source_type_capability_for_name(name)
        && facts.object_safe_trait_fact_for_name(name) == Some(true);
    if (!source_interface_adapter
        && effective
            .native_functional_carrier(alias.aliased_ty())
            .is_none())
        || !effective.has_parsed_source_type_capability_for_name(original_name)
        || !facts
            .hierarchy_subtype_policy(alias.original_ty.as_ref().unwrap(), alias.aliased_ty())
            .reaches()
    {
        return false;
    }
    let source_placement = facts.storage_placement_for(original_name);
    source_placement.shared()
        && source_placement.interior_mutable()
        && source_placement.is_implemented()
}

#[derive(Default)]
struct NativeAliasStorage<'a> {
    allocations: HashMap<crate::binding_id::BindingId, crate::storage_strategy::StoragePlacement>,
    shapes: HashMap<crate::binding_id::BindingId, &'a crate::slot_shape::RustSlotShape>,
    checked_map_sources: HashMap<crate::binding_id::BindingId, &'a crate::binding_id::BindingId>,
    params: HashMap<String, crate::binding_id::BindingId>,
    fields: HashMap<String, crate::storage_strategy::StoragePlacement>,
    signatures: Option<&'a crate::signature::SignaturePlan>,
    owner: Option<String>,
}

impl<'a> NativeAliasStorage<'a> {
    fn with_checked_map_sources(
        mut self, owner: &TypeDecl, method: &crate::java_ir::MethodDecl,
        signatures: &'a crate::signature::SignaturePlan,
    ) -> Self {
        for binding in self.shapes.keys() {
            if let Some(original) = signatures.checked_source_map_alias_original(owner, method, binding) {
                self.checked_map_sources.insert(binding.clone(), original);
            }
        }
        self
    }

    fn from_slots(
        params: &[crate::java_ir::Param],
        slots: &'a [crate::signature::ParamPlan],
        locals: &'a [crate::signature::LocalPlan],
        facts: &FactSet,
    ) -> Self {
        let mut result = Self::default();
        for (param, slot) in params.iter().zip(slots) {
            if let Some(binding) = &param.binding {
                result.params.insert(param.name.clone(), binding.clone());
                result.record(binding, slot.shape(), facts);
            }
        }
        for local in locals {
            result.record(local.binding(), local.shape(), facts);
        }
        result
    }

    fn with_fields(
        mut self,
        owner: &TypeDecl,
        signatures: &'a crate::signature::SignaturePlan,
        facts: &FactSet,
    ) -> Self {
        self.signatures = Some(signatures);
        self.owner = Some(owner.name.clone());
        for member in &owner.members {
            if let Member::Field(field) = member
                && let Some(shape) = signatures.field_shape_for_declared_field(owner, field)
                && let Some(placement) = Self::native_placement(shape, facts)
            {
                self.fields.insert(field.name.clone(), placement);
            }
        }
        self
    }

    fn record(
        &mut self,
        binding: &crate::binding_id::BindingId,
        shape: &'a crate::slot_shape::RustSlotShape,
        facts: &FactSet,
    ) {
        self.shapes.insert(binding.clone(), shape);
        if let Some(placement) = Self::native_placement(shape, facts) {
            self.allocations.insert(binding.clone(), placement);
        }
    }

    fn place_shape<'b>(
        &self,
        place: &Expr,
        binding_at: &impl Fn(&str) -> Option<&'b crate::binding_id::BindingId>,
        facts: &FactSet,
    ) -> Option<crate::slot_shape::RustSlotShape> {
        match place {
            Expr::Var(name, _) => match binding_at(name) {
                Some(binding) => self.shapes.get(binding).copied().cloned(),
                // A lexical binding shadows a same-named instance field even
                // when that binding has no supported storage witness.
                None => self
                    .signatures?
                    .field_shape(self.owner.as_deref()?, name)
                    .cloned(),
            },
            Expr::This => Some(crate::slot_shape::RustSlotShape::for_storage(
                JavaType::Named {
                    name: self.owner.clone()?,
                    args: vec![],
                },
            )),
            Expr::FieldAccess(receiver, field, _) => {
                let parent = self.place_shape(receiver, binding_at, facts)?;
                self.signatures?
                    .field_shape_for_receiver_type(&parent.java_ty, field)
            }
            Expr::ArrayAccess(receiver, _) => {
                let parent = self.place_shape(receiver, binding_at, facts)?;
                crate::shape_projection::indexed_read_shape_for_access_with_facts(&parent, facts)
            }
            _ => None,
        }
    }

    fn native_placement(
        shape: &crate::slot_shape::RustSlotShape,
        facts: &FactSet,
    ) -> Option<crate::storage_strategy::StoragePlacement> {
        let ty = crate::types::optional_element_type(&shape.java_ty)
            .unwrap_or_else(|| shape.java_ty.clone());
        let effective = crate::effective_facts::EffectiveFacts::new(facts);
        if (matches!(ty, JavaType::Array(_))
            || effective.retained_native_container_kind(&ty).is_some()
            || effective.native_iterable_element_type(&ty).is_some())
            && shape.native_allocation.shared()
            && shape.native_allocation.interior_mutable()
            && shape.native_allocation.is_implemented()
        {
            Some(shape.native_allocation)
        } else {
            None
        }
    }
}

fn collect_in_type(
    ty: &TypeDecl,
    usage: &UsageFacts,
    facts: &FactSet,
    signatures: Option<&crate::signature::SignaturePlan>,
    found: &mut Vec<ObservableAlias>,
) {
    for member in &ty.members {
        match member {
            Member::Method(method) => {
                if let Some(body) = &method.body {
                    let storage = signatures
                        .and_then(|signatures| {
                            signatures.method_signature(ty, method).map(|plan| {
                                NativeAliasStorage::from_slots(
                                    &method.params,
                                    plan.params(),
                                    plan.locals(),
                                    facts,
                                )
                                .with_fields(ty, signatures, facts)
                                .with_checked_map_sources(ty, method, signatures)
                            })
                        })
                        .unwrap_or_default();
                    let mut type_env =
                        aliasing_type_env(ty, &method.type_params, &method.type_param_bounds);
                    for param in &method.params {
                        type_env.insert_local(param.name.clone(), param.ty.clone());
                    }
                    collect_in_body(
                        body,
                        &format!("{}.{}", ty.name, method.name),
                        usage,
                        facts,
                        &type_env,
                        usage.source_method_usage(ty, method),
                        &storage,
                        found,
                    );
                }
            }
            Member::Constructor(constructor) => {
                if let Some(body) = &constructor.body {
                    let storage = signatures
                        .and_then(|signatures| {
                            signatures
                                .constructor_signature(ty, constructor)
                                .map(|plan| {
                                    NativeAliasStorage::from_slots(
                                        &constructor.params,
                                        plan.params(),
                                        plan.locals(),
                                        facts,
                                    )
                                    .with_fields(ty, signatures, facts)
                                })
                        })
                        .unwrap_or_default();
                    let mut type_env = aliasing_type_env(
                        ty,
                        &constructor.type_params,
                        &constructor.type_param_bounds,
                    );
                    for param in &constructor.params {
                        type_env.insert_local(param.name.clone(), param.ty.clone());
                    }
                    let constructor_usage = usage.source_constructor_usage(ty, constructor);
                    collect_in_body(
                        body,
                        &format!("{}.<init>", ty.name),
                        usage,
                        facts,
                        &type_env,
                        constructor_usage,
                        &storage,
                        found,
                    );
                }
            }
            Member::Type(nested) => collect_in_type(nested, usage, facts, signatures, found),
            _ => {}
        }
    }
}

fn aliasing_type_env(
    ty: &TypeDecl,
    member_type_params: &[String],
    member_type_param_bounds: &[Option<JavaType>],
) -> TypeEnv {
    let mut env = TypeEnv::new();
    insert_aliasing_type_param_bounds(&mut env, &ty.type_params, &ty.type_param_bounds);
    insert_aliasing_type_param_bounds(&mut env, member_type_params, member_type_param_bounds);
    for member in &ty.members {
        if let Member::Field(field) = member {
            env.insert_field(field.name.clone(), field.ty.clone());
        }
    }
    env
}

fn insert_aliasing_type_param_bounds(
    env: &mut TypeEnv,
    type_params: &[String],
    type_param_bounds: &[Option<JavaType>],
) {
    for (name, bound) in type_params.iter().zip(type_param_bounds.iter()) {
        if let Some(bound) = bound {
            env.insert_type_param_bound(name.clone(), bound.clone());
        }
    }
}

fn collect_in_body(
    body: &Block,
    callable: &str,
    usage: &UsageFacts,
    facts: &FactSet,
    type_env: &TypeEnv,
    method_usage: Option<&MethodUsageFacts>,
    native_storage: &NativeAliasStorage,
    found: &mut Vec<ObservableAlias>,
) {
    // Statement identity in the analysis is the address of the `Stmt`, so the
    // walk below must visit the very same tree that was analyzed.
    let liveness = LivenessAnalysis::for_body(body);

    let mut statements = Vec::new();
    collect_statements(body, &mut statements);

    let aliases = alias_points(&statements, &liveness, type_env);
    if aliases.is_empty() {
        return;
    }
    let mutations = mutation_sites(&statements, usage, facts, type_env, method_usage);

    for point in &aliases {
        // One report per alias point. A loop body that writes through the same
        // handle ten times is one defect, and ten copies of the same sentence
        // is how a diagnostic gets ignored.
        let Some(point_index) = statement_index(&statements, point.stmt) else {
            continue;
        };
        let Some((site, other)) = mutations.iter().find_map(|site| {
            let Some(site_index) = statement_index(&statements, site.stmt) else {
                return None;
            };
            if site_index <= point_index {
                return None;
            }
            let other = if site.handle == point.original {
                point.alias.clone()
            } else if point.alias.display() == site.handle {
                AliasHandle::Local(point.original.clone())
            } else {
                return None;
            };
            // The write is only observable if the *other* handle is still read
            // after it. Ordering falls out of this: a write that precedes the
            // declaration of `alias` cannot have `alias` live after it.
            alias_handle_is_observed_after(&other, &statements, &liveness, site.stmt)
                .then_some((site, other))
        }) else {
            continue;
        };
        let mut alias = ObservableAlias::new(
            callable.to_string(),
            point.original.clone(),
            point.alias.display(),
            site.handle.clone(),
            other.display(),
            point.ty.clone(),
            point.original_ty.clone(),
            point.original_is_live_native_map_entry,
            site.kind.clone(),
        );
        if !native_storage.shapes.is_empty() || !native_storage.fields.is_empty() {
            let binding_at = |name: &str| {
                if let Some(site) = liveness.declaration_site_at(point.stmt, name) {
                    statements.iter().find_map(|stmt| {
                        if std::ptr::from_ref::<Stmt>(*stmt) as usize != site {
                            return None;
                        }
                        match stmt {
                            Stmt::VarDecl { binding, .. } | Stmt::EnhancedFor { binding, .. } => {
                                binding.as_ref()
                            }
                            _ => None,
                        }
                    })
                } else {
                    native_storage.params.get(name)
                }
            };
            let placement_at = |name: &str| match binding_at(name) {
                Some(binding) => native_storage.allocations.get(binding),
                None => native_storage.fields.get(name),
            };
            // Preserve the exact physical slots selected for these bindings.
            // Field/array stores and reconstructed nominal shapes are not
            // admitted by this direct-local reference transfer proof.
            let copy = match point.stmt {
                Stmt::VarDecl { binding: Some(target), initializer: Some(Expr::Var(source, _)), .. }
                    if source == &point.original => native_storage.shapes.get(target)
                        .map(|target| (source.as_str(), (*target).clone())),
                Stmt::Assign { target: Expr::Var(target, _), value: Expr::Var(source, _) }
                    if source == &point.original => binding_at(target)
                        .and_then(|binding| native_storage.shapes.get(binding))
                        .map(|target| (source.as_str(), (*target).clone())),
                _ => None,
            };
            alias.source_transfer_shapes = copy.and_then(|(source, target)| {
                let binding = binding_at(source)?;
                let actual = native_storage.shapes.get(binding)?;
                Some(((*actual).clone(), target))
            });
            if matches!(point.stmt, Stmt::VarDecl { binding: Some(_), initializer: Some(Expr::Var(..)), .. }) {
                alias.local_copy_site = Some(std::ptr::from_ref(point.stmt) as usize);
            }
            alias.native_date_selection_current = point.original_ty.as_ref().is_some_and(|original|
                    native_date_selected(original, type_env, facts))
                && alias.source_transfer_shapes.as_ref().is_some_and(|(actual,target)|
                    native_date_selected(&actual.java_ty, type_env, facts)
                        && native_date_selected(actual.nominal_java_type(), type_env, facts)
                        && native_date_object_destination_current(&target.java_ty, type_env, facts));
            alias.native_class_selection_current = point.original_ty.as_ref().is_some_and(|original|
                crate::native_class_header::selected_in_env(original,type_env,facts).is_some())
                && alias.source_transfer_shapes.as_ref().is_some_and(|(actual,_)|
                    crate::native_class_header::selected_in_env(&actual.java_ty,type_env,facts).is_some());

            alias.native_allocation_preserved = matches!(point.stmt, Stmt::VarDecl { .. })
                && point.alias.local_name().is_some_and(|name| {
                    placement_at(&point.original)
                        .zip(placement_at(name))
                        .is_some_and(|(original, alias)| original == alias)
                });
            if let Stmt::VarDecl { binding: Some(target), initializer: Some(Expr::Var(source, _)), .. } = point.stmt
                && let Some(original) = native_storage.checked_map_sources.get(target)
                && binding_at(source) == Some(*original)
                && let Some(actual) = native_storage.shapes.get(*original)
                && let JavaType::Named { name, .. } = crate::types::without_nullable(&actual.java_ty)
            {
                let placement = facts.storage_placement_for(name);
                alias.native_allocation_preserved |= placement.shared()
                    && placement.is_implemented() && !placement.sync();
            }
            if matches!(point.stmt, Stmt::VarDecl { .. })
                && matches!(point.original_ty.as_ref(), Some(JavaType::Array(_)))
                && crate::shape_projection::java_type_is_erased_object_storage(&point.ty)
                && !crate::effective_facts::EffectiveFacts::new(facts)
                    .parsed_source_controls_native_carrier(&point.ty)
                && placement_at(&point.original)
                    .is_some_and(|placement| placement.shared() && placement.is_implemented())
            {
                // Erasure stores a capsule retaining this proven original
                // array owner. Object has no native array allocation shell,
                // so equality with the target's placement is neither needed
                // nor valid evidence for this reference-preserving boundary.
                alias.native_allocation_preserved = true;
            }
            if let Stmt::Assign { target: target @ Expr::ArrayAccess(receiver, _), value: Expr::Var(source, _) } = point.stmt {
                // An Object[] cell receives the original immutable Character
                // header through its checked reference-array codec. Replacing
                // that cell later does not clone or mutate the Character.
                // Preserve binding-keyed physical evidence: the root array's
                // shared placement alone cannot prove its element's identity.
                alias.native_allocation_preserved |= binding_at(source)
                    .and_then(|binding| native_storage.shapes.get(binding))
                    .zip(native_storage.place_shape(receiver, &binding_at, facts))
                    .zip(native_storage.place_shape(target, &binding_at, facts))
                    .is_some_and(|((source, array), target)| native_character_array_store_preserves_owner(source, &array, &target, type_env, facts));
            }
            if let Stmt::Assign { target, .. } = point.stmt {
                // The receiving place can be a nested array slot or an object
                // field, not merely a local root. Compare the actual stored
                // carrier, using the same field/index projections as emission.
                alias.native_allocation_preserved |= native_storage
                    .place_shape(target, &binding_at, facts)
                    .and_then(|shape| NativeAliasStorage::native_placement(&shape, facts))
                    .zip(placement_at(&point.original).copied())
                    .is_some_and(|(target, source)| target == source);
            }
        }
        found.push(alias);
    }
}

/// The codec stores the genuine current Character header, not a value clone.
/// This proof covers a cell transfer only, not arbitrary array/source aliases.
fn native_character_array_store_preserves_owner(
    source: &crate::slot_shape::RustSlotShape,
    array: &crate::slot_shape::RustSlotShape,
    target: &crate::slot_shape::RustSlotShape,
    env: &TypeEnv,
    facts: &FactSet,
) -> bool {
    use crate::slot_shape::{DispatchShape, OwnershipShape, ViewShape};
    if source.ownership != OwnershipShape::Owned || source.dispatch != DispatchShape::Concrete
        || source.view != ViewShape::Native || source.erased_reference_storage.has_nested()
        || !source.nested_native_allocations.is_empty() || !source.nested_collection_views.is_empty()
        || array.view != ViewShape::ReferenceArray
    { return false; }
    let Some(recipe) = crate::external_original_reference_provider::selected(&source.java_ty, env, facts)
        .filter(|recipe| recipe.is_default_native_character()) else { return false; };
    if crate::external_original_reference_runtime::factory_path(recipe, facts, array.native_allocation.sync()).is_none() {
        return false;
    }
    let mut required = source.clone();
    required.java_ty = crate::types::without_nullable(&required.java_ty).clone();
    let render = |shape| crate::emit::emit_type(&crate::slot_render::rust_type_for_slot_with_facts(shape, facts));
    if render(&required) != "JavaBoxedCharacter" { return false; }
    let effective = crate::effective_facts::EffectiveFacts::new(facts);
    if !effective.native_erased_object_carrier(&target.java_ty)
        || ["Object", "java.lang.Object"].iter().any(|owner|
            crate::native_jdk_string::replacement_backend_selected(owner, &effective))
    { return false; }
    let mut array_header = array.clone();
    array_header.java_ty = crate::types::without_nullable(&array_header.java_ty).clone();
    array_header.ownership = OwnershipShape::Owned;
    array_header.borrow_target = crate::slot_shape::BorrowTarget::Carrier;
    if !matches!(render(&array_header).as_str(), "JavaReferenceArrayView" | "JavaSyncReferenceArrayView") { return false; }
    let mut target_header = target.clone();
    target_header.java_ty = crate::types::without_nullable(&target_header.java_ty).clone();
    target_header.ownership = OwnershipShape::Owned;
    target_header.borrow_target = crate::slot_shape::BorrowTarget::Carrier;
    matches!(render(&target_header).as_str(), "Box<dyn std::any::Any>" | "JavaErasedValue" | "JavaSyncErasedReference")
}

fn statement_index(statements: &[&Stmt], needle: &Stmt) -> Option<usize> {
    statements
        .iter()
        .position(|stmt| std::ptr::eq(*stmt, needle))
}

struct AliasPoint<'a> {
    stmt: &'a Stmt,
    original: String,
    alias: AliasHandle,
    ty: JavaType,
    original_ty: Option<JavaType>,
    original_is_live_native_map_entry: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum AliasHandle {
    Local(String),
    ThisField(String),
    ObjectField { owner: String, field: String },
}

impl AliasHandle {
    fn local_name(&self) -> Option<&str> {
        match self {
            AliasHandle::Local(name) => Some(name),
            AliasHandle::ThisField(_) | AliasHandle::ObjectField { .. } => None,
        }
    }

    fn display(&self) -> String {
        match self {
            AliasHandle::Local(name) => name.clone(),
            AliasHandle::ThisField(field) => format!("this.{field}"),
            AliasHandle::ObjectField { owner, field } => format!("{owner}.{field}"),
        }
    }
}

/// `T b = a;` where `a` is read again afterwards — exactly the shape that makes
/// lowering insert a clone rather than move.
///
/// Restricted to declarations: the new handle is introduced here, which is what
/// lets a liveness query stand in for "after this point".
fn alias_points<'a>(
    statements: &[&'a Stmt],
    liveness: &LivenessAnalysis,
    type_env: &TypeEnv,
) -> Vec<AliasPoint<'a>> {
    let mut points = Vec::new();
    let mut local_types = HashMap::new();
    let mut live_native_map_entries = HashSet::new();
    for stmt in statements {
        match stmt {
            Stmt::VarDecl {
                ty,
                name,
                initializer,
                ..
            } => {
                if let Some(Expr::Var(source, _)) = initializer
                    && !java_type_is_value_like(ty)
                    && source != name
                    && liveness.binding_is_live_after(stmt, source) == Some(true)
                {
                    points.push(AliasPoint {
                        stmt,
                        original: source.clone(),
                        alias: AliasHandle::Local(name.clone()),
                        ty: ty.clone(),
                        original_ty: local_types
                            .get(source)
                            .or_else(|| type_env.local_type(source))
                            .or_else(|| type_env.field_type(source))
                            .cloned(),
                        original_is_live_native_map_entry: live_native_map_entries.contains(source),
                    });
                }
                if initializer.as_ref().is_some_and(|initializer| {
                    native_live_map_entry_initializer(initializer, &local_types)
                        || matches!(initializer, Expr::Var(source, _) if live_native_map_entries.contains(source))
                }) {
                    live_native_map_entries.insert(name.clone());
                }
                local_types.insert(name.clone(), ty.clone());
            }
            Stmt::Assign {
                target,
                value: Expr::Var(source, _),
            } => {
                let Some(source_ty) = local_types.get(source) else {
                    continue;
                };
                let Some(alias) = alias_storage_receiver(target) else {
                    continue;
                };
                if java_type_is_value_like(source_ty) || alias.local_name() == Some(source) {
                    continue;
                }
                if liveness.binding_is_live_after(stmt, source) != Some(true) {
                    continue;
                }
                points.push(AliasPoint {
                    stmt,
                    original: source.clone(),
                    alias,
                    ty: source_ty.clone(),
                    original_ty: Some(source_ty.clone()),
                    original_is_live_native_map_entry: live_native_map_entries.contains(source),
                });
            }
            Stmt::Assign {
                target: Expr::Var(name, _),
                value,
            } => {
                if !matches!(value, Expr::Var(source, _) if live_native_map_entries.contains(source)) {
                    live_native_map_entries.remove(name);
                }
            }
            _ => {}
        }
    }
    points
}

fn native_live_map_entry_initializer(
    initializer: &Expr,
    local_types: &HashMap<String, JavaType>,
) -> bool {
    let Expr::Call {
        receiver: Some(iterator),
        name: next_name,
        args: next_args,
        ..
    } = initializer
    else {
        return false;
    };
    let Expr::Call {
        receiver: Some(entry_set),
        name: iterator_name,
        args: iterator_args,
        ..
    } = iterator.as_ref()
    else {
        return false;
    };
    let Expr::Call {
        receiver: Some(map),
        name: entry_set_name,
        args: entry_set_args,
        ..
    } = entry_set.as_ref()
    else {
        return false;
    };
    let Expr::Var(map_name, _) = map.as_ref() else {
        return false;
    };
    next_name == "next"
        && next_args.is_empty()
        && iterator_name == "iterator"
        && iterator_args.is_empty()
        && matches!(entry_set_name.as_str(), "entrySet" | "entry_set")
        && entry_set_args.is_empty()
        && local_types.get(map_name).is_some_and(|ty| {
            crate::stdlib::java_collection_kind_for_type(ty)
                == Some(crate::stdlib::JavaCollectionKind::InsertionOrderedMap)
                || matches!(ty, JavaType::Named { name, .. } | JavaType::Unknown(name)
                    if matches!(name.as_str(), "HashMap" | "java.util.HashMap" | "TreeMap" | "java.util.TreeMap"))
        })
}

fn alias_storage_receiver(target: &Expr) -> Option<AliasHandle> {
    match target {
        Expr::FieldAccess(_, _, _) => alias_handle_for_storage_receiver(target),
        Expr::ArrayAccess(receiver, _)
        | Expr::MethodReference {
            receiver: Some(receiver),
            ..
        } => alias_handle_for_storage_receiver(receiver),
        _ => None,
    }
}

fn alias_handle_for_storage_receiver(receiver: &Expr) -> Option<AliasHandle> {
    match receiver {
        Expr::Var(alias, _) => Some(AliasHandle::Local(alias.clone())),
        Expr::This => None,
        Expr::FieldAccess(inner, field, _) if matches!(inner.as_ref(), Expr::This) => {
            Some(AliasHandle::ThisField(field.clone()))
        }
        Expr::FieldAccess(inner, field, _) => Some(AliasHandle::ObjectField {
            owner: reference_place_name(inner)?,
            field: field.clone(),
        }),
        _ => None,
    }
}

/// A stable field slot is distinct from the object containing it. This is a
/// diagnostic place identity, not a claim that either reference can be copied.
fn reference_place_name(expr: &Expr) -> Option<String> {
    match expr {
        Expr::Var(name, _) => Some(name.clone()),
        Expr::This => Some("this".into()),
        Expr::FieldAccess(owner, field, _) => {
            Some(format!("{}.{field}", reference_place_name(owner)?))
        }
        _ => None,
    }
}

fn alias_handle_is_observed_after(
    handle: &AliasHandle,
    statements: &[&Stmt],
    liveness: &LivenessAnalysis,
    after: &Stmt,
) -> bool {
    match handle {
        AliasHandle::Local(name) => liveness.binding_is_live_after(after, name) == Some(true),
        AliasHandle::ThisField(field) => statements
            .iter()
            .position(|stmt| std::ptr::eq(*stmt, after))
            .is_some_and(|index| {
                statements[index + 1..]
                    .iter()
                    .any(|stmt| stmt_reads_field_place(stmt, None, field))
            }),
        AliasHandle::ObjectField { owner, field } => statements
            .iter()
            .position(|stmt| std::ptr::eq(*stmt, after))
            .is_some_and(|index| {
                statements[index + 1..]
                    .iter()
                    .any(|stmt| stmt_reads_field_place(stmt, Some(owner), field))
            }),
    }
}

/// A primitive assignment copies in Java too, so it is never an alias.
///
/// Deliberately not a list of immutable library types: a type with no reachable
/// write cannot produce a mutation site, so it drops out of the join instead of
/// needing to be named here.
fn java_type_is_value_like(ty: &JavaType) -> bool {
    matches!(ty, JavaType::Primitive(_) | JavaType::Void)
}

struct MutationSite<'a> {
    stmt: &'a Stmt,
    handle: String,
    kind: MutationKind,
}

/// Writes that go *through* a local handle, rather than reassigning it.
///
/// Reassignment (`a = other`) rebinds the name and is already modelled by
/// liveness; it is the writes that reach the pointed-to object that a copy
/// fails to share.
fn mutation_sites<'a>(
    statements: &[&'a Stmt],
    usage: &UsageFacts,
    facts: &FactSet,
    type_env: &TypeEnv,
    method_usage: Option<&MethodUsageFacts>,
) -> Vec<MutationSite<'a>> {
    let mut sites = Vec::new();
    let stored_lambdas = stored_lambda_mutations(statements, usage, facts, type_env, method_usage);
    for stmt in statements {
        let mut here = Vec::new();
        collect_stmt_mutations(
            stmt,
            usage,
            facts,
            type_env,
            method_usage,
            &stored_lambdas,
            &mut here,
        );
        for (handle, kind) in here {
            sites.push(MutationSite { stmt, handle, kind });
        }
    }
    sites
}

fn stored_lambda_mutations(
    statements: &[&Stmt],
    usage: &UsageFacts,
    facts: &FactSet,
    type_env: &TypeEnv,
    method_usage: Option<&MethodUsageFacts>,
) -> HashMap<String, Vec<(String, MutationKind)>> {
    let mut stored = HashMap::new();
    for stmt in statements {
        if let Stmt::VarDecl {
            name,
            initializer: Some(Expr::Lambda { body, .. }),
            ..
        } = stmt
        {
            let mut mutations = Vec::new();
            collect_lambda_body_mutations(
                body,
                usage,
                facts,
                type_env,
                method_usage,
                &mut mutations,
            );
            if !mutations.is_empty() {
                stored.insert(name.clone(), mutations);
            }
        }
    }
    stored
}

fn collect_stmt_mutations(
    stmt: &Stmt,
    usage: &UsageFacts,
    facts: &FactSet,
    type_env: &TypeEnv,
    method_usage: Option<&MethodUsageFacts>,
    stored_lambdas: &HashMap<String, Vec<(String, MutationKind)>>,
    out: &mut Vec<(String, MutationKind)>,
) {
    match stmt {
        Stmt::Assign { target, value } => {
            push_write_target(target, out);
            if !matches!(value, Expr::Lambda { .. }) {
                collect_expr_mutations(
                    value,
                    usage,
                    facts,
                    type_env,
                    method_usage,
                    stored_lambdas,
                    out,
                );
            }
        }
        Stmt::VarDecl {
            initializer: Some(Expr::Lambda { .. }),
            ..
        } => {}
        _ => visit_stmt_exprs(stmt, &mut |expr| {
            collect_expr_mutations(
                expr,
                usage,
                facts,
                type_env,
                method_usage,
                stored_lambdas,
                out,
            )
        }),
    }
}

fn collect_lambda_body_mutations(
    body: &crate::java_ir::LambdaBody,
    usage: &UsageFacts,
    facts: &FactSet,
    type_env: &TypeEnv,
    method_usage: Option<&MethodUsageFacts>,
    out: &mut Vec<(String, MutationKind)>,
) {
    let stored_lambdas = HashMap::new();
    match body {
        crate::java_ir::LambdaBody::Expr(expr) => collect_expr_mutations(
            expr,
            usage,
            facts,
            type_env,
            method_usage,
            &stored_lambdas,
            out,
        ),
        crate::java_ir::LambdaBody::Block(block) => collect_block_mutations(
            block,
            usage,
            facts,
            type_env,
            method_usage,
            &stored_lambdas,
            out,
        ),
    }
}

fn collect_block_mutations(
    block: &Block,
    usage: &UsageFacts,
    facts: &FactSet,
    type_env: &TypeEnv,
    method_usage: Option<&MethodUsageFacts>,
    stored_lambdas: &HashMap<String, Vec<(String, MutationKind)>>,
    out: &mut Vec<(String, MutationKind)>,
) {
    let mut statements = Vec::new();
    collect_statements(block, &mut statements);
    for stmt in statements {
        collect_stmt_mutations(
            stmt,
            usage,
            facts,
            type_env,
            method_usage,
            stored_lambdas,
            out,
        );
    }
}

fn collect_expr_mutations(
    expr: &Expr,
    usage: &UsageFacts,
    facts: &FactSet,
    type_env: &TypeEnv,
    method_usage: Option<&MethodUsageFacts>,
    stored_lambdas: &HashMap<String, Vec<(String, MutationKind)>>,
    out: &mut Vec<(String, MutationKind)>,
) {
    match expr {
        Expr::Binary {
            op: crate::java_ir::BinaryOp::Assign | crate::java_ir::BinaryOp::CompoundAssign(_),
            left,
            right,
        } => {
            push_write_target(left, out);
            collect_expr_mutations(left,usage,facts,type_env,method_usage,stored_lambdas,out);
            collect_expr_mutations(
                right,
                usage,
                facts,
                type_env,
                method_usage,
                stored_lambdas,
                out,
            );
        }
        Expr::Unary {
            op: UnaryOp::PreInc | UnaryOp::PreDec | UnaryOp::PostInc | UnaryOp::PostDec,
            expr,
        } => {
            push_write_target(expr, out);
            collect_expr_mutations(
                expr,
                usage,
                facts,
                type_env,
                method_usage,
                stored_lambdas,
                out,
            );
        }
        Expr::Call {
            receiver: Some(receiver),
            name,
            args,
            resolved,
            ..
        } => {
            if let Some(handle) = reference_place_name(receiver) {
                if lambda_invocation_name(name)
                    && let Some(mutations) = stored_lambdas.get(&handle)
                {
                    out.extend(mutations.iter().cloned());
                }
                if call_writes_through_receiver(
                    resolved.as_ref(),
                    name,
                    args.len(),
                    receiver_java_type_for_handle(&handle, method_usage).as_ref(),
                    usage,
                    facts,
                    type_env,
                ) {
                    out.push((
                        handle.clone(),
                        MutationKind::MutatingCall {
                            method: name.clone(),
                        },
                    ));
                }
            }
            collect_expr_mutations(
                receiver,
                usage,
                facts,
                type_env,
                method_usage,
                stored_lambdas,
                out,
            );
            for arg in args {
                collect_expr_mutations(
                    arg,
                    usage,
                    facts,
                    type_env,
                    method_usage,
                    stored_lambdas,
                    out,
                );
            }
        }
        Expr::Lambda { body, .. } => {
            collect_lambda_body_mutations(body, usage, facts, type_env, method_usage, out)
        }
        _ => visit_subexpressions(expr, &mut |inner| {
            collect_expr_mutations(
                inner,
                usage,
                facts,
                type_env,
                method_usage,
                stored_lambdas,
                out,
            )
        }),
    }
}

fn lambda_invocation_name(name: &str) -> bool {
    matches!(name, "run")
}

fn push_write_target(target: &Expr, out: &mut Vec<(String, MutationKind)>) {
    match target {
        Expr::FieldAccess(receiver, field, _) => {
            if let Some(handle) = reference_place_name(receiver) {
                out.push((
                    handle.clone(),
                    MutationKind::FieldWrite {
                        field: field.clone(),
                    },
                ));
            }
        }
        Expr::ArrayAccess(receiver, _) => {
            if let Some(handle) = reference_place_name(receiver) {
                out.push((handle.clone(), MutationKind::ElementWrite));
            }
        }
        _ => {}
    }
}

/// Whether a call writes through its receiver, from the solved usage facts.
///
/// `mutates_self` is already a fixpoint over self-calls in [`crate::usage`], so
/// a method that only mutates by delegating is included. An unresolved call
/// answers `false`: over-reporting a divergence that is not there would train
/// readers to ignore the diagnostic, which costs more than the miss.
fn call_writes_through_receiver(
    resolved: Option<&crate::java_ir::ResolvedCall>,
    name: &str,
    arg_count: usize,
    receiver_ty: Option<&JavaType>,
    usage: &UsageFacts,
    facts: &FactSet,
    type_env: &TypeEnv,
) -> bool {
    if let Some(resolved) = resolved
        && usage
            .resolved_source_method_usage(resolved, name)
            .is_some_and(|facts| facts.mutates_self())
    {
        return true;
    }
    let receiver_type = receiver_ty.and_then(|receiver_ty| {
        crate::stdlib::external_api_receiver_owner_key(receiver_ty, type_env)
    });
    facts
        .external_api_effect_for_receiver_with_arity_or_rust_name(
            receiver_type.as_deref(),
            name,
            Some(arg_count),
        )
        .is_some_and(|effect| effect.receiver_mutability == ReceiverMutabilityFact::MutatesReceiver)
}

fn receiver_java_type_for_handle(
    handle: &str,
    method_usage: Option<&MethodUsageFacts>,
) -> Option<JavaType> {
    method_usage?.receiver_handle_java_type(handle).cloned()
}

fn collect_statements<'a>(block: &'a Block, out: &mut Vec<&'a Stmt>) {
    for stmt in &block.statements {
        out.push(stmt);
        collect_nested_statements(stmt, out);
    }
}

fn collect_nested_statements<'a>(stmt: &'a Stmt, out: &mut Vec<&'a Stmt>) {
    match stmt {
        Stmt::If {
            then_block,
            else_block,
            ..
        } => {
            collect_statements(then_block, out);
            if let Some(else_block) = else_block {
                collect_statements(else_block, out);
            }
        }
        Stmt::While { body, .. } | Stmt::DoWhile { body, .. } | Stmt::EnhancedFor { body, .. } => {
            collect_statements(body, out)
        }
        Stmt::For { init, body, .. } => {
            for stmt in init {
                out.push(stmt);
                collect_nested_statements(stmt, out);
            }
            collect_statements(body, out);
        }
        Stmt::Switch { cases, .. } => {
            for case in cases {
                for stmt in &case.statements {
                    out.push(stmt);
                    collect_nested_statements(stmt, out);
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
                out.push(stmt);
                collect_nested_statements(stmt, out);
            }
            collect_statements(body, out);
            for catch in catches {
                collect_statements(&catch.body, out);
            }
            if let Some(finally_block) = finally_block {
                collect_statements(finally_block, out);
            }
        }
        Stmt::Block(block) | Stmt::LabeledBlock { body: block, .. } => {
            collect_statements(block, out)
        }
        _ => {}
    }
}

/// The expressions a statement evaluates directly, not counting nested blocks —
/// those are reached through [`collect_statements`], which keeps each mutation
/// attributed to the statement liveness knows about.
fn visit_stmt_exprs(stmt: &Stmt, visit: &mut impl FnMut(&Expr)) {
    match stmt {
        Stmt::VarDecl { initializer, .. } => {
            if let Some(expr) = initializer {
                visit(expr);
            }
        }
        Stmt::Assign { target, value } => {
            visit(target);
            visit(value);
        }
        Stmt::Expr(expr) | Stmt::Throw(expr) => visit(expr),
        Stmt::Return(expr) => {
            if let Some(expr) = expr {
                visit(expr);
            }
        }
        Stmt::If { condition, .. }
        | Stmt::While { condition, .. }
        | Stmt::DoWhile { condition, .. } => visit(condition),
        Stmt::For {
            condition, update, ..
        } => {
            if let Some(condition) = condition {
                visit(condition);
            }
            for expr in update {
                visit(expr);
            }
        }
        Stmt::EnhancedFor { iterable, .. } => visit(iterable),
        Stmt::Switch { selector, .. } => visit(selector),
        Stmt::ConstructorInvocation { args, .. } => {
            for arg in args {
                visit(arg);
            }
        }
        _ => {}
    }
}

fn visit_subexpressions(expr: &Expr, visit: &mut impl FnMut(&Expr)) {
    match expr {
        Expr::FieldAccess(inner, _, _)
        | Expr::MethodReference {
            receiver: Some(inner),
            ..
        }
        | Expr::Cast { expr: inner, .. } => visit(inner),
        Expr::Unary { expr: inner, .. } | Expr::InstanceOf { expr: inner, .. } => visit(inner),
        Expr::ArrayAccess(receiver, index) => {
            visit(receiver);
            visit(index);
        }
        Expr::Binary { left, right, .. } => {
            visit(left);
            visit(right);
        }
        Expr::Ternary {
            origin: _,
            condition,
            then_expr,
            else_expr,
        } => {
            visit(condition);
            visit(then_expr);
            visit(else_expr);
        }
        Expr::Switch { selector, cases } => {
            visit(selector);
            for case in cases {
                visit(&case.value);
            }
        }
        Expr::Call { receiver, args, .. } => {
            if let Some(receiver) = receiver {
                visit(receiver);
            }
            for arg in args {
                visit(arg);
            }
        }
        Expr::New {
            qualifier, args, ..
        } => {
            if let Some(qualifier) = qualifier {
                visit(qualifier);
            }
            for arg in args {
                visit(arg);
            }
        }
        Expr::ArrayCreation {
            dimensions,
            initializer,
            ..
        } => {
            for dimension in dimensions {
                visit(dimension);
            }
            for expr in initializer.iter().flatten() {
                visit(expr);
            }
        }
        Expr::ArrayInitializer(exprs) => {
            for expr in exprs {
                visit(expr);
            }
        }
        Expr::Lambda { body, .. } => match body {
            crate::java_ir::LambdaBody::Expr(expr) => visit(expr),
            crate::java_ir::LambdaBody::Block(_) => {}
        },
        Expr::Literal(_)
        | Expr::Var(_, _)
        | Expr::This
        | Expr::Super
        | Expr::MethodReference { .. }
        | Expr::ClassLiteral(_, _)
        | Expr::Unsupported { .. }
        | Expr::Raw(_) => {}
    }
}

fn stmt_reads_field_place(stmt: &Stmt, receiver_name: Option<&str>, field: &str) -> bool {
    match stmt {
        Stmt::VarDecl { initializer, .. } => initializer
            .as_ref()
            .is_some_and(|expr| expr_reads_field_place(expr, receiver_name, field)),
        Stmt::Assign { value, .. } => expr_reads_field_place(value, receiver_name, field),
        Stmt::Expr(expr) | Stmt::Throw(expr) => expr_reads_field_place(expr, receiver_name, field),
        Stmt::Return(expr) => expr
            .as_ref()
            .is_some_and(|expr| expr_reads_field_place(expr, receiver_name, field)),
        Stmt::If {
            condition,
            then_block,
            else_block,
        } => {
            expr_reads_field_place(condition, receiver_name, field)
                || block_reads_field_place(then_block, receiver_name, field)
                || else_block
                    .as_ref()
                    .is_some_and(|block| block_reads_field_place(block, receiver_name, field))
        }
        Stmt::While {
            condition, body, ..
        }
        | Stmt::DoWhile {
            condition, body, ..
        } => {
            expr_reads_field_place(condition, receiver_name, field)
                || block_reads_field_place(body, receiver_name, field)
        }
        Stmt::For {
            init,
            condition,
            update,
            body,
            ..
        } => {
            init.iter()
                .any(|stmt| stmt_reads_field_place(stmt, receiver_name, field))
                || condition
                    .as_ref()
                    .is_some_and(|expr| expr_reads_field_place(expr, receiver_name, field))
                || update
                    .iter()
                    .any(|expr| expr_reads_field_place(expr, receiver_name, field))
                || block_reads_field_place(body, receiver_name, field)
        }
        Stmt::EnhancedFor { iterable, body, .. } => {
            expr_reads_field_place(iterable, receiver_name, field)
                || block_reads_field_place(body, receiver_name, field)
        }
        Stmt::Switch { selector, cases } => {
            expr_reads_field_place(selector, receiver_name, field)
                || cases.iter().any(|case| {
                    case.labels.iter().any(|label| match label {
                        crate::java_ir::SwitchLabel::Expr(expr) => {
                            expr_reads_field_place(expr, receiver_name, field)
                        }
                        _ => false,
                    }) || case
                        .statements
                        .iter()
                        .any(|stmt| stmt_reads_field_place(stmt, receiver_name, field))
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
                .any(|stmt| stmt_reads_field_place(stmt, receiver_name, field))
                || block_reads_field_place(body, receiver_name, field)
                || catches
                    .iter()
                    .any(|catch| block_reads_field_place(&catch.body, receiver_name, field))
                || finally_block
                    .as_ref()
                    .is_some_and(|block| block_reads_field_place(block, receiver_name, field))
        }
        Stmt::ConstructorInvocation { args, .. } => args
            .iter()
            .any(|arg| expr_reads_field_place(arg, receiver_name, field)),
        Stmt::Block(block) | Stmt::LabeledBlock { body: block, .. } => {
            block_reads_field_place(block, receiver_name, field)
        }
        Stmt::LocalType(_) | Stmt::Break(_) | Stmt::Continue(_) | Stmt::Unsupported(_) => false,
    }
}

fn block_reads_field_place(block: &Block, receiver_name: Option<&str>, field: &str) -> bool {
    block
        .statements
        .iter()
        .any(|stmt| stmt_reads_field_place(stmt, receiver_name, field))
}

fn expr_reads_field_place(expr: &Expr, receiver_name: Option<&str>, field: &str) -> bool {
    match expr {
        Expr::FieldAccess(receiver, name, _)
            if name == field
                && match receiver_name {
                    Some(owner) => reference_place_name(receiver).as_deref() == Some(owner),
                    None => matches!(receiver.as_ref(), Expr::This),
                } =>
        {
            true
        }
        Expr::Lambda { body, .. } => match body {
            crate::java_ir::LambdaBody::Expr(expr) => {
                expr_reads_field_place(expr, receiver_name, field)
            }
            crate::java_ir::LambdaBody::Block(block) => block
                .statements
                .iter()
                .any(|stmt| stmt_reads_field_place(stmt, receiver_name, field)),
        },
        _ => {
            let mut found = false;
            visit_subexpressions(expr, &mut |inner| {
                if expr_reads_field_place(inner, receiver_name, field) {
                    found = true;
                }
            });
            found
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::facts::{ExternalApiEffectFact, ExternalApiRole, FactProvenance, NullabilityState};
    use crate::parser::parse_java_source;

    #[test]
    fn stored_reference_alias_does_not_alias_the_containing_object() {
        let aliases = aliases_in(
            r#"
            class Cell { int x; }
            class Holder { Cell value; int noise; }
            class Audit { int run() {
                Cell c = new Cell(); Holder h = new Holder();
                h.value = c; h.noise = 7; return c.x;
            } }
        "#,
        );
        assert!(
            aliases.is_empty(),
            "owner mutation is not referent mutation: {aliases:?}"
        );
    }

    #[test]
    fn stored_reference_alias_detects_mutation_through_either_reference() {
        let aliases = aliases_in(
            r#"
            class Cell { int x; }
            class Holder { Cell value; }
            class Audit {
                int original() {
                    Cell c = new Cell(); Holder h = new Holder();
                    h.value = c; c.x = 7; return h.value.x;
                }
                int stored() {
                    Cell c = new Cell(); Holder h = new Holder();
                    h.value = c; h.value.x = 9; return c.x;
                }
            }
        "#,
        );
        assert_eq!(aliases.len(), 2, "{aliases:?}");
        assert!(
            aliases
                .iter()
                .all(|alias| alias.original() == "c" && alias.alias() == "h.value")
        );
    }

    /// Resolve first: a mutating-call mutation site is only visible once calls
    /// carry their declaring type, which is what the real pipeline feeds in.
    fn aliases_in(source: &str) -> Vec<ObservableAlias> {
        let parsed = parse_java_source(source);
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        let usage = crate::usage::analyze_usage(&resolved.program);
        observable_aliases(&resolved.program, &usage)
    }

    fn aliases_in_with_facts(source: &str, facts: &FactSet) -> Vec<ObservableAlias> {
        let parsed = parse_java_source(source);
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        let usage = crate::usage::analyze_usage_with_facts(&resolved.program, facts);
        observable_aliases_with_facts(&resolved.program, &usage, facts)
    }

    #[test]
    fn native_throwable_suppression_alias_requires_exact_native_owners() {
        for (owner, declaration, expected) in [
            ("Exception", "", true),
            ("java.lang.Exception", "", true),
            ("foreign.Exception", "", false),
            ("Exception", "class Exception { int n; void addSuppressed(Exception other) { n++; } Throwable[] getSuppressed() { return null; } }", false),
        ] {
            let source = format!("{declaration} class Audit {{ int run({owner} original, {owner} other) {{ {owner} alias = original; alias.addSuppressed(other); return original.getSuppressed().length; }} }}");
            let parsed = parse_java_source(&source);
            let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
            let semantic = crate::semantic_analysis::analyze_program(
                &resolved.program, &resolved.facts, &FactSet::default());
            let usage = crate::usage::analyze_usage_with_facts(&resolved.program, &semantic.facts);
            let aliases = observable_aliases_with_facts(&resolved.program, &usage, &semantic.facts);
            assert_eq!(aliases.len(), 1, "{owner}: {aliases:?}");
            assert_eq!(native_throwable_suppression_alias_is_represented(&aliases[0], &resolved.program, &semantic.facts), expected, "{owner}");
            if expected {
                let mut replaced = semantic.facts.clone();
                replaced.external_crate_api_mapping_facts.push(crate::facts::ExternalCrateApiMappingFact {
                    receiver_type: owner.into(), method_name: "addSuppressed".into(), arg_count: Some(1),
                    rust_name: "custom::mutate".into(), provenance: FactProvenance::UserOverride,
                });
                assert!(!native_throwable_suppression_alias_is_represented(&aliases[0], &resolved.program, &replaced));
            }

        }
    }

    #[test]
    fn source_interface_alias_requires_canonical_mutable_handle_evidence() {
        let aliases = aliases_in(include_str!(
            "../tests/corpus/numbers/NullableInterfaceAliasProbe.java"
        ));
        assert!(!aliases.is_empty());
        for alias in aliases {
            assert!(!direct_local_alias_mutation_is_represented(
                &alias,
                &FactSet::default(),
            ));
        }
    }

    fn external_record_set_flag_fact(mutability: ReceiverMutabilityFact) -> FactSet {
        external_set_flag_fact("Record", mutability)
    }

    fn external_set_flag_fact(receiver_type: &str, mutability: ReceiverMutabilityFact) -> FactSet {
        let mut facts = FactSet::default();
        facts.external_api_effect_facts.push(ExternalApiEffectFact {
            method_name: "setFlag".to_string(),
            receiver_type: Some(receiver_type.to_string()),
            arg_count: Some(1),
            parameter_patterns: None,
            role: ExternalApiRole::Setter,
            receiver_mutability: mutability,
            return_type: Some(JavaType::Void),
            return_nullability: NullabilityState::DefinitelyNonNull,
            thrown: Vec::new(),
            provenance: FactProvenance::ExternalLibraryPack,
        });
        facts
    }

    #[test]
    fn subexpression_visitor_sees_qualified_new_receiver() {
        let expr = Expr::New { origin: Default::default(),
            infer_type_arguments: false,
            ty: JavaType::Unknown("Inner".to_string()),
            qualifier: Some(Box::new(Expr::Var("outer".to_string(), Default::default()))),
            args: vec![Expr::Var("arg".to_string(), Default::default())],
            body: None,
            resolved: None,
        };
        let mut visited = Vec::new();

        visit_subexpressions(&expr, &mut |expr| {
            if let Expr::Var(name, _) = expr {
                visited.push(name.clone());
            }
        });

        assert_eq!(visited, vec!["outer".to_string(), "arg".to_string()]);
    }

    #[test]
    fn receiver_java_type_for_handle_uses_visible_binding_over_same_name_history() {
        let first = crate::binding_id::BindingId::new(
            crate::binding_id::BindingKind::Local,
            "handle".to_string(),
            0,
        );
        let second = crate::binding_id::BindingId::new(
            crate::binding_id::BindingKind::Local,
            "handle".to_string(),
            1,
        );
        let first_fact = crate::usage::BindingUseFacts::new(
            "handle",
            Some(first.clone()),
            JavaType::String,
            Vec::new(),
        );
        let second_fact = crate::usage::BindingUseFacts::new(
            "handle",
            Some(second.clone()),
            JavaType::Named {
                name: "Record".to_string(),
                args: Vec::new(),
            },
            Vec::new(),
        );
        let mut usage = MethodUsageFacts::default();
        usage.insert_binding_id_test_fact(first, first_fact);
        usage.insert_binding_id_test_fact(second, second_fact.clone());
        usage.insert_idless_compatibility_test_fact("handle", second_fact);

        assert_eq!(
            receiver_java_type_for_handle("handle", Some(&usage)),
            Some(JavaType::Named {
                name: "Record".to_string(),
                args: Vec::new(),
            })
        );
    }

    /// The archetype from audit 0002. Java prints 5; a copy prints 0.
    #[test]
    fn field_write_through_the_original_is_observed_through_the_alias() {
        let found = aliases_in(
            r#"
            public class Shared {
                static class Node { int v; }
                public int run() {
                    Node a = new Node();
                    Node b = a;
                    a.v = 5;
                    return b.v;
                }
            }
            "#,
        );
        assert_eq!(found.len(), 1, "expected one observable alias: {found:?}");
        assert_eq!(found[0].original(), "a");
        assert_eq!(found[0].alias(), "b");
        assert_eq!(found[0].mutated_through(), "a");
        assert_eq!(found[0].observed_through(), "b");
    }

    #[test]
    fn observable_alias_diagnostic_is_error_until_mutable_shared_handles_exist() {
        let source = r#"
            public class Shared {
                static class Node { int v; }
                public int run() {
                    Node a = new Node();
                    Node b = a;
                    a.v = 5;
                    return b.v;
                }
            }
            "#;
        let parsed = parse_java_source(source);
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        let usage = crate::usage::analyze_usage(&resolved.program);
        let mut diagnostics = DiagnosticBag::default();

        report_observable_aliases(
            &resolved.program,
            &resolved.program,
            &usage,
            &FactSet::default(),
            &RepresentationPlan::default(),
            &crate::signature::SignaturePlan::default(),
            &mut diagnostics,
        );

        let diagnostic = diagnostics
            .iter()
            .find(|diagnostic| diagnostic.code() == "observable_alias")
            .unwrap_or_else(|| panic!("expected observable_alias diagnostic: {diagnostics:?}"));
        assert_eq!(diagnostic.severity(), Severity::Error);
    }

    #[test]
    fn live_native_map_entry_alias_exemption_requires_supported_map_origin() {
        fn call(receiver: Expr, name: &str) -> Expr {
            Expr::Call { origin: Default::default(),
                type_args: Vec::new(),
                receiver: Some(Box::new(receiver)),
                name: name.to_string(),
                args: Vec::new(),
                resolved: None,
            }
        }
        let next = call(
            call(call(Expr::Var("map".to_string(), Default::default()), "entrySet"), "iterator"),
            "next",
        );
        let mut local_types = HashMap::new();
        local_types.insert(
            "map".to_string(),
            JavaType::Named {
                name: "java.util.LinkedHashMap".to_string(),
                args: Vec::new(),
            },
        );
        assert!(native_live_map_entry_initializer(&next, &local_types));
        local_types.insert(
            "map".to_string(),
            JavaType::Named {
                name: "java.util.TreeMap".to_string(),
                args: Vec::new(),
            },
        );
        assert!(native_live_map_entry_initializer(&next, &local_types));
        local_types.insert(
            "map".to_string(),
            JavaType::Named {
                name: "java.util.HashMap".to_string(),
                args: Vec::new(),
            },
        );
        assert!(native_live_map_entry_initializer(&next, &local_types));
        local_types.insert(
            "map".to_string(),
            JavaType::Named {
                name: "java.util.Map".to_string(),
                args: Vec::new(),
            },
        );
        assert!(!native_live_map_entry_initializer(&next, &local_types));
    }

    /// Symmetric: writing through the new handle is just as observable.
    #[test]
    fn field_write_through_the_alias_is_observed_through_the_original() {
        let found = aliases_in(
            r#"
            public class Shared {
                static class Node { int v; }
                public int run() {
                    Node a = new Node();
                    Node b = a;
                    b.v = 7;
                    return a.v;
                }
            }
            "#,
        );
        assert_eq!(found.len(), 1, "expected one observable alias: {found:?}");
        assert_eq!(found[0].mutated_through(), "b");
        assert_eq!(found[0].observed_through(), "a");
    }

    /// A copy and an alias are indistinguishable when nothing is written
    /// afterwards. Reporting these would bury the real ones.
    #[test]
    fn an_alias_nobody_writes_through_is_not_reported() {
        let found = aliases_in(
            r#"
            public class Shared {
                static class Node { int v; }
                public int run() {
                    Node a = new Node();
                    Node b = a;
                    return a.v + b.v;
                }
            }
            "#,
        );
        assert!(found.is_empty(), "no write, so no divergence: {found:?}");
    }

    /// The write happens after the last read of the other handle, so a copy
    /// still agrees with Java. This is the case the liveness join buys.
    #[test]
    fn a_write_after_the_other_handle_is_dead_is_not_reported() {
        let found = aliases_in(
            r#"
            public class Shared {
                static class Node { int v; }
                public int run() {
                    Node a = new Node();
                    Node b = a;
                    int seen = b.v;
                    a.v = 5;
                    return seen;
                }
            }
            "#,
        );
        assert!(found.is_empty(), "`b` is dead at the write: {found:?}");
    }

    /// Primitive assignment is a copy in Java too.
    #[test]
    fn primitive_locals_are_not_aliases() {
        let found = aliases_in(
            r#"
            public class Shared {
                public int run() {
                    int a = 1;
                    int b = a;
                    return a + b;
                }
            }
            "#,
        );
        assert!(found.is_empty(), "primitives copy in Java: {found:?}");
    }

    /// Storing a reference into an array element also creates a second live
    /// handle, even though the handle is the array carrier rather than a local
    /// declaration initialized from the source.
    #[test]
    fn array_element_alias_is_observed_after_original_field_write() {
        let found = aliases_in(
            r#"
            public class Shared {
                static class Node { int v; }
                public int run() {
                    Node a = new Node();
                    Node[] cell = new Node[1];
                    cell[0] = a;
                    a.v = 9;
                    return cell[0].v;
                }
            }
            "#,
        );
        assert_eq!(
            found.len(),
            1,
            "array element assignment should create an observable alias: {found:?}"
        );
        assert_eq!(found[0].original(), "a");
        assert_eq!(found[0].alias(), "cell");
        assert_eq!(found[0].mutated_through(), "a");
        assert_eq!(found[0].observed_through(), "cell");
    }

    #[test]
    fn primitive_array_element_assignment_is_not_an_object_alias() {
        let found = aliases_in(
            r#"
            public class Shared {
                public int run() {
                    int a = 1;
                    int[] cell = new int[1];
                    cell[0] = a;
                    a = 9;
                    return cell[0];
                }
            }
            "#,
        );
        assert!(found.is_empty(), "primitive values copy in Java: {found:?}");
    }

    #[test]
    fn erased_array_alias_requires_the_original_retained_owner_without_object_shell() {
        let parsed = parse_java_source(
            r#"
            class ErasedArrayAlias {
                static Object run() {
                    String[] values = new String[] { "before" };
                    Object alias = values;
                    values[0] = "after";
                    return alias;
                }
            }
        "#,
        );
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        let owner = &resolved.program.types[0];
        let method = owner
            .members
            .iter()
            .find_map(|member| match member {
                Member::Method(method) => Some(method),
                _ => None,
            })
            .unwrap();
        let body = method.body.as_ref().unwrap();
        let usage = crate::usage::analyze_usage(&resolved.program);
        let facts = FactSet::default();
        for retained in [false, true] {
            let shapes = body
                .statements
                .iter()
                .filter_map(|stmt| match stmt {
                    Stmt::VarDecl {
                        binding: Some(binding),
                        ty,
                        ..
                    } => {
                        let mut shape = crate::slot_shape::RustSlotShape::for_storage(ty.clone());
                        if retained && matches!(ty, JavaType::Array(_)) {
                            shape.require_native_allocation_at(
                                &[],
                                crate::storage_strategy::StoragePlacement::new(true, true, false),
                            );
                        }
                        Some((binding, shape))
                    }
                    _ => None,
                })
                .collect::<Vec<_>>();
            let mut storage = NativeAliasStorage::default();
            for (binding, shape) in &shapes {
                storage.record(binding, shape, &facts);
            }
            let mut found = vec![];
            collect_in_body(
                body,
                "ErasedArrayAlias.run",
                &usage,
                &facts,
                &TypeEnv::new(),
                usage.source_method_usage(owner, method),
                &storage,
                &mut found,
            );
            assert_eq!(found.len(), 1, "{found:?}");
            assert_eq!(found[0].native_allocation_preserved, retained, "{found:?}");
        }
    }

    #[test]
    fn retained_outer_array_does_not_prove_that_stored_rows_retain_identity() {
        let parsed = parse_java_source(
            r#"
            class Matrix {
                static int run() {
                    int[] row = new int[1];
                    int[][] rows = new int[1][];
                    rows[0] = row;
                    row[0] = 9;
                    return rows[0][0];
                }
            }
        "#,
        );
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        let ty = &resolved.program.types[0];
        let method = ty
            .members
            .iter()
            .find_map(|m| match m {
                Member::Method(m) => Some(m),
                _ => None,
            })
            .unwrap();
        let body = method.body.as_ref().unwrap();
        let facts = FactSet::default();
        let usage = crate::usage::analyze_usage(&resolved.program);
        let placement = crate::storage_strategy::StoragePlacement::new(true, true, false);
        for shared_row in [false, true] {
            let shapes = body
                .statements
                .iter()
                .filter_map(|s| match s {
                    Stmt::VarDecl {
                        binding: Some(binding),
                        ty,
                        ..
                    } => {
                        let mut shape = crate::slot_shape::RustSlotShape::for_storage(ty.clone());
                        shape.require_native_allocation_at(&[], placement);
                        if shared_row
                            && crate::types::two_dimensional_array_element_type(ty).is_some()
                        {
                            shape.require_native_allocation_at(&[0], placement);
                        }
                        Some((binding, shape))
                    }
                    _ => None,
                })
                .collect::<Vec<_>>();
            let mut storage = NativeAliasStorage::default();
            for (binding, shape) in &shapes {
                storage.record(binding, shape, &facts);
            }
            let mut found = vec![];
            collect_in_body(
                body,
                "Matrix.run",
                &usage,
                &facts,
                &TypeEnv::new(),
                usage.source_method_usage(ty, method),
                &storage,
                &mut found,
            );
            assert_eq!(found.len(), 1, "{found:?}");
            assert_eq!(found[0].native_allocation_preserved, shared_row);
        }
    }

    #[test]
    fn missing_local_storage_witness_does_not_fall_back_to_a_shadowed_field() {
        let parsed = parse_java_source(
            "class Shadow { int[][] rows; int run() { int[][] rows = null; return 0; } }",
        );
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        let ty = &resolved.program.types[0];
        let method = ty
            .members
            .iter()
            .find_map(|member| match member {
                Member::Method(method) => Some(method),
                _ => None,
            })
            .unwrap();
        let Stmt::VarDecl {
            binding: Some(binding),
            ..
        } = &method.body.as_ref().unwrap().statements[0]
        else {
            panic!("expected a bound local");
        };
        let usage = crate::usage::analyze_usage(&resolved.program);
        let facts = FactSet::default();
        let signatures = crate::signature::solve_signatures_with_facts(
            &resolved.program,
            &RepresentationPlan::default(),
            &usage,
            &facts,
        );
        let storage = NativeAliasStorage::default().with_fields(ty, &signatures, &facts);
        let place = Expr::Var("rows".into(), Default::default());
        assert!(
            storage
                .place_shape(&place, &|_| Some(binding), &facts)
                .is_none()
        );
        assert!(storage.place_shape(&place, &|_| None, &facts).is_some());
    }

    /// Storing a reference through a local receiver's field is the same alias
    /// shape as an array element: the receiver local is the later observed
    /// handle.
    #[test]
    fn field_storage_alias_is_observed_after_original_field_write() {
        let found = aliases_in(
            r#"
            public class Shared {
                static class Node { int v; }
                static class Holder { Node node; }
                public int run() {
                    Node a = new Node();
                    Holder holder = new Holder();
                    holder.node = a;
                    a.v = 11;
                    return holder.node.v;
                }
            }
            "#,
        );
        assert_eq!(
            found.len(),
            1,
            "field storage should create an observable alias: {found:?}"
        );
        assert_eq!(found[0].original(), "a");
        assert_eq!(found[0].alias(), "holder.node");
        assert_eq!(found[0].mutated_through(), "a");
        assert_eq!(found[0].observed_through(), "holder.node");
    }

    #[test]
    fn primitive_field_storage_is_not_an_object_alias() {
        let found = aliases_in(
            r#"
            public class Shared {
                static class Holder { int value; }
                public int run() {
                    int a = 1;
                    Holder holder = new Holder();
                    holder.value = a;
                    a = 11;
                    return holder.value;
                }
            }
            "#,
        );
        assert!(
            found.is_empty(),
            "primitive field values copy in Java: {found:?}"
        );
    }

    #[test]
    fn this_field_storage_alias_is_observed_after_original_field_write() {
        let found = aliases_in(
            r#"
            public class Shared {
                static class Node { int v; }
                Node node;
                public int run() {
                    Node a = new Node();
                    this.node = a;
                    a.v = 13;
                    return this.node.v;
                }
            }
            "#,
        );
        assert_eq!(
            found.len(),
            1,
            "this-field storage should create an observable alias: {found:?}"
        );
        assert_eq!(found[0].original(), "a");
        assert_eq!(found[0].alias(), "this.node");
        assert_eq!(found[0].mutated_through(), "a");
        assert_eq!(found[0].observed_through(), "this.node");
    }

    #[test]
    fn this_field_assignment_target_is_not_a_read_observation() {
        let found = aliases_in(
            r#"
            public class Shared {
                static class Node { int v; }
                Node node;
                public int run() {
                    Node a = new Node();
                    this.node = a;
                    a.v = 13;
                    this.node = new Node();
                    return 0;
                }
            }
            "#,
        );
        assert!(
            found.is_empty(),
            "rewriting the this-field should not count as observing the old value: {found:?}"
        );
    }

    #[test]
    fn this_field_storage_after_original_write_is_not_reported() {
        let found = aliases_in(
            r#"
            public class Shared {
                static class Node { int v; }
                Node node;
                public int run() {
                    Node a = new Node();
                    a.v = 13;
                    this.node = a;
                    return this.node.v;
                }
            }
            "#,
        );
        assert!(
            found.is_empty(),
            "a copy made after the write still observes the written value: {found:?}"
        );
    }

    /// A method solved as writing through its receiver is a mutation site, so
    /// the same divergence is found without a syntactic field write.
    #[test]
    fn a_receiver_mutating_call_is_a_mutation_site() {
        let found = aliases_in(
            r#"
            public class Shared {
                static class Counter {
                    int v;
                    void bump() { this.v = this.v + 1; }
                    int get() { return this.v; }
                }
                public int run() {
                    Counter a = new Counter();
                    Counter b = a;
                    a.bump();
                    return b.get();
                }
            }
            "#,
        );
        assert_eq!(
            found.len(),
            1,
            "`bump` writes through its receiver: {found:?}"
        );
        assert!(matches!(
            found[0].mutation(),
            MutationKind::MutatingCall { .. }
        ));
    }

    #[test]
    fn receiver_mutation_lookup_uses_resolved_overload_identity() {
        let found = aliases_in(
            r#"
            public class Shared {
                static class Counter {
                    int v;
                    int bump(int n) { return this.v + n; }
                    int bump(String text) { this.v = text.length(); return this.v; }
                    int get() { return this.v; }
                }
                public int run() {
                    Counter a = new Counter();
                    Counter b = a;
                    a.bump(0);
                    return b.get();
                }
            }
            "#,
        );
        assert!(
            found.is_empty(),
            "the read-only int overload must not inherit mutability from the String overload: {found:?}"
        );
    }

    #[test]
    fn external_receiver_mutability_fact_marks_alias_mutation_site() {
        let source = r#"
            import dep.Record;
            public class Shared {
                public int run(Record a) {
                    Record b = a;
                    a.setFlag(true);
                    return b.hashCode();
                }
            }
            "#;
        let found = aliases_in_with_facts(
            source,
            &external_record_set_flag_fact(ReceiverMutabilityFact::MutatesReceiver),
        );
        assert_eq!(
            found.len(),
            1,
            "external mutator should create an observable alias: {found:?}"
        );
        assert_eq!(found[0].original(), "a");
        assert_eq!(found[0].alias(), "b");
        assert_eq!(found[0].mutated_through(), "a");
        assert_eq!(found[0].observed_through(), "b");
        assert_eq!(
            found[0].mutation(),
            &MutationKind::MutatingCall {
                method: "setFlag".to_string()
            }
        );

        let read_only = aliases_in_with_facts(
            source,
            &external_record_set_flag_fact(ReceiverMutabilityFact::ReadOnly),
        );
        assert!(
            read_only.is_empty(),
            "read-only external facts must not report aliases: {read_only:?}"
        );
    }

    #[test]
    fn external_receiver_mutability_fact_uses_type_param_bound_owner() {
        let source = r#"
            import dep.Record;
            public class Shared<T extends Record> {
                public int run(T a) {
                    T b = a;
                    a.setFlag(true);
                    return b.hashCode();
                }
            }
            "#;
        let found = aliases_in_with_facts(
            source,
            &external_record_set_flag_fact(ReceiverMutabilityFact::MutatesReceiver),
        );
        assert_eq!(
            found.len(),
            1,
            "external mutator should use the type-parameter bound owner: {found:?}"
        );
        assert_eq!(found[0].original(), "a");
        assert_eq!(found[0].alias(), "b");
        assert_eq!(found[0].mutated_through(), "a");
        assert_eq!(found[0].observed_through(), "b");
    }

    #[test]
    fn external_receiver_mutability_fact_uses_array_owner_key() {
        let source = r#"
            public class Shared {
                public int run(String[] a) {
                    String[] b = a;
                    a.setFlag(true);
                    return b.length;
                }
            }
            "#;
        let found = aliases_in_with_facts(
            source,
            &external_set_flag_fact("Array", ReceiverMutabilityFact::MutatesReceiver),
        );
        assert_eq!(
            found.len(),
            1,
            "external mutator should use the shared Array owner key: {found:?}"
        );
        assert_eq!(found[0].original(), "a");
        assert_eq!(found[0].alias(), "b");
        assert_eq!(found[0].mutated_through(), "a");
        assert_eq!(found[0].observed_through(), "b");
    }

    /// A block-bodied lambda is nested inside an expression statement, so the
    /// ordinary statement walk used to skip its field write completely.
    #[test]
    fn block_lambda_field_write_is_an_observable_alias_mutation_site() {
        let found = aliases_in(
            r#"
            import java.util.Arrays;
            public class Shared {
                static class Node { int v; }
                public int run() {
                    Node a = new Node();
                    Node b = a;
                    Arrays.asList(1).forEach(value -> { a.v = 5; });
                    return b.v;
                }
            }
            "#,
        );
        assert_eq!(
            found.len(),
            1,
            "block lambda field write should be observable: {found:?}"
        );
        assert_eq!(found[0].mutated_through(), "a");
        assert_eq!(found[0].observed_through(), "b");
        assert_eq!(
            found[0].mutation(),
            &MutationKind::FieldWrite {
                field: "v".to_string()
            }
        );
    }

    #[test]
    fn stored_lambda_declaration_is_not_a_mutation_site() {
        let found = aliases_in(
            r#"
            public class Shared {
                static class Node { int v; }
                public int run() {
                    Node a = new Node();
                    Node b = a;
                    Runnable r = () -> { a.v = 5; };
                    return b.v;
                }
            }
            "#,
        );
        assert!(
            found.is_empty(),
            "creating a callback must not execute its write: {found:?}"
        );
    }

    #[test]
    fn stored_runnable_run_is_an_observable_alias_mutation_site() {
        let found = aliases_in(
            r#"
            public class Shared {
                static class Node { int v; }
                public int run() {
                    Node a = new Node();
                    Node b = a;
                    Runnable r = () -> { a.v = 5; };
                    r.run();
                    return b.v;
                }
            }
            "#,
        );
        assert_eq!(
            found.len(),
            1,
            "calling a stored runnable should expose its captured write: {found:?}"
        );
        assert_eq!(found[0].mutated_through(), "a");
        assert_eq!(found[0].observed_through(), "b");
        assert_eq!(
            found[0].mutation(),
            &MutationKind::FieldWrite {
                field: "v".to_string()
            }
        );
    }
}

#[cfg(test)]
#[path = "aliasing_native_character_tests.rs"]
mod native_character_store_contracts;

#[cfg(test)]
#[path = "aliasing_native_date_tests.rs"]
mod native_date_alias_contracts;

#[cfg(test)]
#[path = "aliasing_source_object_erasure_tests.rs"]
mod source_object_erasure_contracts;
