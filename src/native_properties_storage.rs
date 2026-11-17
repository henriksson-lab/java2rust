//! Fixed native Properties layout. It has Object operation boundaries, not
//! invented Properties<K,V> children or nominal Map storage.
use crate::effective_facts::EffectiveFacts;
use crate::facts::{FactProvenance, FactSet};
use crate::java_ir::JavaType;
use crate::representation::RepresentationPlan;
use crate::rust_ir::RustType;
use crate::slot_shape::{BorrowTarget, OwnershipShape, RustSlotShape, ViewShape};
use crate::storage_strategy::StoragePlacement;

#[derive(Clone, Copy, Debug)]
pub(crate) struct NativePropertiesOwner { _private: () }

fn required(ty: &JavaType) -> Option<(&JavaType, bool)> {
    match ty {
        JavaType::Nullable(inner) if !matches!(inner.as_ref(), JavaType::Nullable(_)) => Some((inner, true)),
        JavaType::Nullable(_) => None,
        ty => Some((ty, false)),
    }
}

pub(crate) fn default_owner(ty: &JavaType, facts: &FactSet) -> Option<NativePropertiesOwner> {
    let (ty, _) = required(ty)?;
    let JavaType::Named { name, args } = ty else { return None; };
    if !args.is_empty() || !matches!(name.as_str(), "Properties" | "java.util.Properties") { return None; }
    let effective = EffectiveFacts::new(facts);
    if effective.parsed_source_controls_native_carrier(ty)
        || [name.as_str(), "java.util.Properties"].into_iter().any(|owner| {
            !effective.allows_platform_hierarchy_fallback(owner)
                || crate::native_jdk_string::replacement_backend_selected(owner, &effective)
                || facts.hierarchy_overrides.iter().any(|fact|
                    matches!(fact.type_name.as_str(), "Properties" | "java.util.Properties")
                    && matches!(fact.provenance, FactProvenance::UserOverride | FactProvenance::ExternalLibraryPack))
                || effective.type_capability_overrides_for(&JavaType::Named { name: owner.into(), args: vec![] })
                    .any(|fact| matches!(fact.provenance, FactProvenance::UserOverride | FactProvenance::ExternalLibraryPack))
        })
        || effective.native_jdk_string_owner(&JavaType::String).is_none()
    { return None; }
    Some(NativePropertiesOwner { _private: () })
}

/// This is the runtime's own owning header; allocation placement selects its
/// domain but never wraps it in a guessed Rc/Arc/cell around the payload.
pub(crate) fn slot_rust_type(shape: &RustSlotShape, facts: &FactSet, reps: &RepresentationPlan) -> Option<RustType> {
    default_owner(&shape.java_ty, facts)?;
    default_owner(shape.nominal_java_type(), facts)?;
    // The fixed backend uses the owning native String header at its API. A
    // logically native owner alone cannot mix legacy Rust String signatures
    // with that header; actual semantic publication must settle this first.
    let string = RustSlotShape::for_storage(JavaType::String);
    if crate::slot_render::rust_type_for_slot_with_facts_and_representations(&string, facts, reps)
        != RustType::Named("JavaString".into()) { return None; }
    for ty in [&shape.java_ty, shape.nominal_java_type()] {
        let (JavaType::Named { name, .. }, _) = required(ty)? else { return None; };
        // Bare Properties can still be a Java binder. Only the original TYPE
        // declaration recipe publishes this qualified native owner to slots.
        if name != "java.util.Properties" || reps.current_parsed_source_owner(name).is_some() { return None; }
    }
    if shape.view != ViewShape::Native || !matches!(shape.dispatch, crate::slot_shape::DispatchShape::Concrete)
        || !shape.nested_native_allocations.is_empty() || !shape.nested_collection_views.is_empty()
        || shape.erased_reference_storage.paths().next().is_some()
    { return None; }
    let (_, nullable) = required(&shape.java_ty)?;
    let value = RustType::Named(if shape.native_allocation.sync() { "JavaSyncProperties" } else { "JavaProperties" }.into());
    let optional = |value| if nullable { RustType::Option(Box::new(value)) } else { value };
    if matches!(shape.ownership, OwnershipShape::SharedBorrow | OwnershipShape::MutableBorrow) {
        let reference = |value| RustType::Ref { mutable: shape.ownership == OwnershipShape::MutableBorrow, lifetime: None, inner: Box::new(value) };
        return Some(if shape.borrow_target == BorrowTarget::Carrier { reference(optional(value)) } else { optional(reference(value)) });
    }
    if shape.ownership != OwnershipShape::Owned { return None; }
    Some(optional(value))
}

/// Prove the actual rendered owning root before requesting original SOURCE
/// header storage. The container's internal cell does not make stored objects
/// mutable; only sharing and the selected synchronization domain transfer.
pub(crate) fn object_storage_domain(shape: &RustSlotShape, facts: &FactSet, reps: &RepresentationPlan) -> Option<StoragePlacement> {
    let rendered = slot_rust_type(shape, facts, reps)?;
    let mut owned = shape.clone();
    owned.ownership = OwnershipShape::Owned;
    owned.borrow_target = BorrowTarget::Payload;
    let expected = slot_rust_type(&owned, facts, reps)?;
    fn root(ty: &RustType) -> Option<&str> {
        match ty {
            RustType::Option(inner) | RustType::Ref { inner, .. } => root(inner),
            RustType::Named(name) => Some(name),
            _ => None,
        }
    }
    let expected_name = if shape.native_allocation.sync() { "JavaSyncProperties" } else { "JavaProperties" };
    if root(&rendered) != Some(expected_name) || root(&expected) != Some(expected_name) { return None; }
    Some(StoragePlacement::new(true, false, shape.native_allocation.sync()))
}

fn object_shape(sync: bool, nullable: bool, facts: &FactSet, reps: &RepresentationPlan) -> Option<RustSlotShape> {
    let java_ty = JavaType::Named { name: "java.lang.Object".into(), args: vec![] };
    let effective = EffectiveFacts::new(facts);
    if !effective.native_erased_object_carrier(&java_ty)
        || crate::native_jdk_string::replacement_backend_selected("java.lang.Object", &effective)
        || reps.current_parsed_source_owner("java.lang.Object").is_some()
    { return None; }
    let mut shape = RustSlotShape::for_storage(if nullable { crate::types::nullable_java_type(java_ty.clone()) } else { java_ty.clone() });
    shape.retain_nominal_java_type(&java_ty);
    shape.ownership = OwnershipShape::Owned;
    shape.native_allocation = StoragePlacement::new(true, false, sync);
    shape.erased_reference_storage.require_canonical_at(&[]);
    let rust = crate::slot_render::rust_type_for_slot_with_facts_and_representations(&shape, facts, reps);
    let expected = RustType::Named(if sync { "JavaSyncErasedReference" } else { "JavaErasedValue" }.into());
    let expected = if nullable { RustType::Option(Box::new(expected)) } else { expected };
    (rust == expected).then_some(shape)
}

/// All Object arguments retain Java null until the runtime operation's policy
/// check. Query views stay local even on Sync; stores require the actual domain.
pub(crate) fn argument_object_slot(parent: &RustSlotShape, facts: &FactSet, reps: &RepresentationPlan, stored: bool) -> Option<RustSlotShape> {
    let domain = object_storage_domain(parent, facts, reps)?;
    object_shape(stored && domain.sync(), true, facts, reps)
}
pub(crate) fn result_object_slot(parent: &RustSlotShape, facts: &FactSet, reps: &RepresentationPlan) -> Option<RustSlotShape> {
    let domain = object_storage_domain(parent, facts, reps)?;
    object_shape(domain.sync(), true, facts, reps)
}
pub(crate) fn property_names_item_shape(parent: &RustSlotShape, facts: &FactSet, reps: &RepresentationPlan) -> Option<RustSlotShape> {
    object_storage_domain(parent, facts, reps)?;
    object_shape(false, false, facts, reps)
}
pub(crate) fn property_names_result_shape(parent: &RustSlotShape, facts: &FactSet, reps: &RepresentationPlan) -> Option<RustSlotShape> {
    let item = property_names_item_shape(parent, facts, reps)?;
    let effective = EffectiveFacts::new(facts);
    if !effective.allows_platform_hierarchy_fallback("java.util.Enumeration")
        || crate::native_jdk_string::replacement_backend_selected("java.util.Enumeration", &effective)
        || reps.current_parsed_source_owner("java.util.Enumeration").is_some()
    { return None; }
    let nominal = JavaType::Named { name: "java.util.Enumeration".into(), args: vec![JavaType::Wildcard(None)] };
    // Transport the complete intrinsic item slot, including its canonical
    // header domain. Nominal wildcard remains a distinct Java descriptor.
    let mut shape = crate::shape_projection::native_cursor_shape_with_element("java.util.Enumeration", item);
    shape.retain_nominal_java_type(&nominal);
    let rendered = crate::slot_render::rust_type_for_slot_with_facts_and_representations(&shape, facts, reps);
    let expected = RustType::Generic { base: "Enumeration".into(), args: vec![RustType::Named("JavaErasedValue".into())] };
    (rendered == expected).then_some(shape)
}

#[cfg(test)]
#[path = "native_properties_storage_tests.rs"]
mod contracts;
