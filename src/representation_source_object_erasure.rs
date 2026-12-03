//! Proof of the existing SOURCE header-to-Object erasure schema. This grants
//! reference preservation, never readonly effects or mutable payload access.
use super::*;
use crate::conversion_plan::DispatchCoercionPolicy;
use crate::slot_shape::{DispatchShape, OwnershipShape, RustSlotShape, ViewShape};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SourceObjectErasureReceipt {
    _private: (),
}

fn payload_type(ty: &JavaType) -> Option<&JavaType> {
    match ty {
        JavaType::Nullable(inner) if !matches!(inner.as_ref(), JavaType::Nullable(_)) => {
            Some(inner)
        }
        JavaType::Nullable(_) => None,
        _ => Some(ty),
    }
}
fn owner_name(ty: &JavaType) -> Option<&str> {
    match payload_type(ty)? {
        JavaType::Named { name, args } if args.is_empty() => Some(name),
        _ => None,
    }
}
fn owned_endpoint(shape: &RustSlotShape) -> bool {
    shape.ownership == OwnershipShape::Owned
        && shape.nested_native_allocations.is_empty()
        && shape.nested_collection_views.is_empty()
        && !shape.erased_reference_storage.has_nested()
}

impl RepresentationPlan {
    /// Certify precisely the two existing legacy Any erasure producers:
    /// Box::new(original Rc/Arc) and hierarchy.__java_clone_to_any().
    /// Other Object transports need their own executable header-factory proof.
    pub(crate) fn source_object_erasure_reference_receipt(
        &self,
        actual: &RustSlotShape,
        target: &RustSlotShape,
        facts: &FactSet,
        current: &Program,
    ) -> Option<SourceObjectErasureReceipt> {
        if self.world_plan().is_jvm()
            || !owned_endpoint(actual)
            || target.ownership != OwnershipShape::Owned
            || !matches!(target.view, ViewShape::Native | ViewShape::ErasedObjectView)
            || !target.nested_native_allocations.is_empty()
            || !target.nested_collection_views.is_empty()
            || target.erased_reference_storage.has_nested()
            || (actual.optional_element_type().is_some()
                && target.optional_element_type().is_none())
        {
            return None;
        }
        let effective = crate::effective_facts::EffectiveFacts::new(facts);
        for descriptor in [&target.java_ty, target.nominal_java_type()] {
            let name = owner_name(descriptor)?;
            if !matches!(name, "Object" | "java.lang.Object")
                || !effective.native_erased_object_carrier(descriptor)
                || !crate::native_operation_backend::default_owner("java.lang.Object", facts)
                || crate::native_jdk_string::replacement_backend_selected(name, &effective)
            {
                return None;
            }
        }
        let owner =
            self.current_source_owner_in_program(owner_name(&actual.java_ty)?, facts, current)?;
        if self.current_source_owner_in_program(
            owner_name(actual.nominal_java_type())?,
            facts,
            current,
        )? != owner
        {
            return None;
        }
        let declaration = self.current_source_declaration_in_program(owner, facts, current)?;
        if !matches!(declaration.kind, TypeKind::Class | TypeKind::Record)
            || !declaration.type_params.is_empty()
            || declaration.compiler_anonymous_origin.is_some()
        {
            return None;
        }
        let render_payload = |shape: &RustSlotShape| {
            let mut required = shape.clone();
            required.java_ty = payload_type(&shape.java_ty)?.clone();
            Some(crate::emit::emit_type(
                &crate::slot_render::rust_type_for_slot_with_facts_and_representations(
                    &required, facts, self,
                ),
            ))
        };
        if render_payload(target)? != "Box<dyn std::any::Any>" {
            return None;
        }
        let conversion =
            crate::conversion_plan::shape_coercion_plan_with_facts(actual, target, facts);
        if !conversion.unsupported_diagnostics().is_empty() {
            return None;
        }
        let representation = self.type_representation(owner)?.representation();
        match (representation, conversion.dispatch()) {
            (ObjectRepresentation::ConcreteStruct, DispatchCoercionPolicy::EraseObject) => {
                let placement = self.storage_placement_for(owner);
                if !placement.shared()
                    || !placement.is_implemented()
                    || placement != facts.storage_placement_for(owner)
                    || actual.view != ViewShape::Native
                    || actual.dispatch != DispatchShape::Concrete
                    || render_payload(actual)?
                        != placement.wrap(crate::java_naming::rust_name_for_java_named_type(owner))
                {
                    return None;
                }
            }
            (
                ObjectRepresentation::SourceHierarchyCarrier {
                    carrier_name,
                    variants,
                },
                DispatchCoercionPolicy::CloneHierarchyToErasedObject,
            ) => {
                if variants.is_empty()
                    || !matches!(actual.view, ViewShape::Native | ViewShape::EnumView)
                    || self.anonymous_class_base_requires_virtual_carrier(owner)
                    || !matches!(&actual.dispatch, DispatchShape::ClosedEnum { enum_name } if enum_name == carrier_name)
                    || render_payload(actual)?
                        != crate::java_naming::rust_name_for_java_named_type(carrier_name)
                {
                    return None;
                }
                let mut expected = BTreeSet::new();
                for candidate in all_types(current) {
                    if !self.source_erasure_current_descendant(candidate, owner, facts, current)? {
                        continue;
                    }
                    if candidate.modifiers.contains(&Modifier::Abstract) {
                        continue;
                    }
                    if !candidate.type_params.is_empty()
                        || candidate.compiler_anonymous_origin.is_some()
                    {
                        return None;
                    }
                    let placement = self.storage_placement_for(&candidate.name);
                    if !placement.shared()
                        || !placement.is_implemented()
                        || placement != facts.storage_placement_for(&candidate.name)
                    {
                        return None;
                    }
                    expected.insert(crate::java_naming::rust_name_for_java_named_type(
                        &candidate.name,
                    ));
                }
                let fact_variants = facts
                    .source_hierarchy_carrier_variants
                    .get(carrier_name)?
                    .iter()
                    .map(|name| {
                        self.current_source_owner_in_program(name, facts, current)
                            .map(crate::java_naming::rust_name_for_java_named_type)
                    })
                    .collect::<Option<BTreeSet<_>>>()?;
                if expected.len() != variants.len()
                    || fact_variants != expected
                    || variants.iter().any(|variant| !expected.contains(variant))
                {
                    return None;
                }
                // The emitter's __java_clone_to_any match boxes Clone::clone
                // of each exact payload header. Complete shared variants are
                // therefore sufficient even when their payloads are immutable.
            }
            _ => return None,
        }
        Some(SourceObjectErasureReceipt { _private: () })
    }

    fn source_erasure_current_descendant(
        &self,
        candidate: &TypeDecl,
        root: &str,
        facts: &FactSet,
        current: &Program,
    ) -> Option<bool> {
        let mut name = candidate.name.as_str();
        let mut seen = BTreeSet::new();
        loop {
            if name == root {
                return Some(true);
            }
            if !seen.insert(name.to_owned()) {
                return None;
            }
            let declaration = self.current_source_declaration_in_program(name, facts, current)?;
            let Some(written) = declaration.extends.as_deref() else {
                return (!self.declared_supertype_by_subtype.contains_key(name)).then_some(false);
            };
            let JavaType::Named { name: parent, .. } = crate::parser::parse_hierarchy_type(written)
            else {
                return None;
            };
            let saved = self.declared_supertype_by_subtype.get(name)?;
            let selected_parent = self.current_source_owner_in_program(&parent, facts, current);
            let saved_parent = self.current_source_owner_in_program(saved, facts, current);
            if parent != *saved && (selected_parent.is_none() || selected_parent != saved_parent) {
                return None;
            }
            let Some(parent_owner) = selected_parent else {
                return Some(false);
            };
            name = parent_owner;
        }
    }
}
