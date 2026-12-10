//! Shared eligibility for lowering a source Iterator view and certifying
//! that its mutations reach the original receiver.
use crate::effective_facts::EffectiveFacts;
use crate::facts::FactSet;
use crate::inherited_members::{
    InheritedInstanceMethodRef, inherited_instance_method_refs_for_type,
    source_ancestor_type_arguments,
};
use crate::java_ir::{JavaType, Member, MethodDecl, Modifier, PrimitiveType, Program, TypeDecl};
use crate::representation::RepresentationPlan;
use crate::rust_ir::RustType;
use crate::signature::SignaturePlan;
use crate::slot_render::rust_type_for_slot_with_facts_and_representations;
use crate::slot_shape::{OwnershipShape, RustSlotShape};
use crate::storage_strategy::StoragePlacement;

pub(crate) struct SourceIteratorPlan<'a> {
    pub(crate) placement: StoragePlacement,
    pub(crate) has_next: InheritedInstanceMethodRef<'a>,
    pub(crate) next: InheritedInstanceMethodRef<'a>,
    pub(crate) remove: Option<InheritedInstanceMethodRef<'a>>,
}

pub(crate) fn source_view<'a>(
    receiver: &'a TypeDecl,
    receiver_type: &JavaType,
    target: &RustSlotShape,
    program: &'a Program,
    facts: &FactSet,
    representations: &RepresentationPlan,
    signatures: &SignaturePlan,
) -> Option<SourceIteratorPlan<'a>> {
    if representations.world_plan().is_jvm() || target.ownership != OwnershipShape::Owned {
        return None;
    }
    let JavaType::Named { name, .. } = &target.java_ty else {
        return None;
    };
    if !matches!(
        crate::stdlib::canonical_external_receiver_type_key(name).as_str(),
        "Iterator" | "java.util.Iterator"
    ) || EffectiveFacts::new(facts)
        .native_cursor_element_type(&target.java_ty)
        .is_none()
    {
        return None;
    }
    let physical =
        |shape| rust_type_for_slot_with_facts_and_representations(shape, facts, representations);
    if !matches!(physical(target), RustType::Generic { base, .. }
        if base.rsplit("::").next() == Some("JavaIterator"))
    {
        return None;
    }
    let placement = representations.storage_placement_for(&receiver.name);
    if !placement.shared() || !placement.is_implemented() {
        return None;
    }

    let inherited = inherited_instance_method_refs_for_type(receiver, program);
    let select = |name| select_operation(receiver, &inherited, name);
    let has_next = select("hasNext")?;
    let next = select("next")?;
    let remove = select("remove");
    if has_next.method().return_type != JavaType::Primitive(PrimitiveType::Boolean)
        || remove
            .as_ref()
            .is_some_and(|operation| operation.method().return_type != JavaType::Void)
    {
        return None;
    }
    let JavaType::Named { args, .. } = receiver_type else { return None; };
    if args.len() != receiver.type_params.len() {
        return None;
    }
    let receiver_arguments = receiver.type_params.iter().cloned()
        .zip(args.iter().cloned()).collect::<std::collections::HashMap<_, _>>();
    let bindings = if std::ptr::eq(next.declaring_ty(), receiver) {
        receiver_arguments
    } else {
        source_ancestor_type_arguments(program, receiver, next.declaring_ty())?
            .into_iter().map(|(binder, argument)| {
                (binder, crate::resolve::substitute_method_type_variables(&argument, &receiver_arguments))
            }).collect()
    };
    let signature = signatures.method_signature(next.declaring_ty(), next.method())?;
    let signature = crate::shape_projection::specialize_source_method_signature(
        signature, next.method(), &bindings, representations,
    );
    // Keep the null shell and physical reference representation of the
    // specialized Java result when publishing it through the owning cursor.
    let item = crate::shape_projection::native_collection_stored_child_shape(
        target, 0, facts, representations,
    )?;
    if physical(signature.return_shape()?) != physical(&item) {
        return None;
    }
    Some(SourceIteratorPlan {
        placement,
        has_next,
        next,
        remove,
    })
}

fn select_operation<'a>(
    receiver: &'a TypeDecl,
    inherited: &[InheritedInstanceMethodRef<'a>],
    name: &str,
) -> Option<InheritedInstanceMethodRef<'a>> {
    let same_slot = |method: &MethodDecl| {
        method.name == name
            && method.params.is_empty()
            && !method.modifiers.contains(&Modifier::Static)
    };
    let mut declared = receiver.members.iter().filter_map(|member| match member {
        Member::Method(method) if same_slot(method) => Some(method),
        _ => None,
    });
    let selected = if let Some(method) = declared.next() {
        if declared.next().is_some() {
            return None;
        }
        InheritedInstanceMethodRef::new(
            &receiver.name,
            receiver,
            method,
            crate::java_signature::source_method_rust_name(method),
        )
    } else {
        let mut candidates = inherited
            .iter()
            .filter(|operation| same_slot(operation.method()));
        let operation = candidates.next()?;
        if candidates.next().is_some() {
            return None;
        }
        operation.clone()
    };
    (selected.method().modifiers.contains(&Modifier::Public) && selected.method().body.is_some())
        .then_some(selected)
}
