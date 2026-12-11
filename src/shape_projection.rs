use crate::effective_facts::EffectiveFacts;
use crate::facts::{DispatchRequirementKind, FacadeSlot, FactSet, HierarchyStrategy};
use crate::java_ir::JavaType;
use crate::representation::RepresentationPlan;
use crate::slot_shape::{DispatchShape, MutabilityShape, OwnershipShape, RustSlotShape, ViewShape};
use crate::types::{optional_element_type, optional_java_type};

/// Carry a solved interface argument domain into one SAM invocation value.
/// For Iterator<T>-style values the interface's T belongs below the result's
/// outer carrier; it must not turn that carrier into an unrelated allocation.
pub(crate) fn inherit_native_functional_value_domain(
    value: &mut RustSlotShape,
    parent: &RustSlotShape,
    source: crate::stdlib::FunctionalTypeSource,
) {
    let Some((index, projection)) = source.type_argument_projection() else {
        return;
    };
    if let Some(nominal_parent) = &parent.nominal_java_ty {
        let nominal_parent = optional_element_type(nominal_parent)
            .unwrap_or_else(|| nominal_parent.clone());
        if let JavaType::Named { name, args } = &nominal_parent
            && let Some(argument) = args.get(index)
            && let Some(sam) = crate::stdlib::functional_interface_shape(
                &crate::stdlib::canonical_external_receiver_type_key(name),
            )
        {
            let input = crate::types::generic_input_type(argument);
            let result = crate::types::generic_read_type(argument);
            let nominal_argument = match (
                sam.inputs().contains(&source), sam.returns() == Some(source),
            ) {
                (true, false) => Some(input),
                (false, true) => Some(result),
                // UnaryOperator/BinaryOperator share an input/result child.
                // Its physical descriptor alone cannot identify which value
                // is being projected when wildcard variance makes them differ.
                (true, true) if input == result => Some(input),
                _ => None,
            };
            if let Some(nominal_argument) = nominal_argument {
                let nominal_value = match source {
                    crate::stdlib::FunctionalTypeSource::TypeArgument(_) => nominal_argument,
                    crate::stdlib::FunctionalTypeSource::AppliedUnary { type_name, .. } => {
                        JavaType::Named {
                            name: type_name.to_string(),
                            args: vec![nominal_argument],
                        }
                    }
                    crate::stdlib::FunctionalTypeSource::Primitive(_) => unreachable!(),
                };
                value.retain_nominal_java_type(&nominal_value);
            }
        }
    }
    value.inherit_nested_collection_views(parent);
    // The selected SAM descriptor supplies the path mapping. Its result may
    // carry a canonical Object header independently of allocation placement.
    for path in parent.erased_reference_storage.paths() {
        if let Some(suffix) = path.strip_prefix(&[index]) {
            let mut path = projection.to_vec();
            path.extend_from_slice(suffix);
            value.erased_reference_storage.require_canonical_at(&path);
        }
    }
    for (path, placement) in &parent.nested_native_allocations {
        if let Some(suffix) = path.strip_prefix(&[index]) {
            let mut path = projection.to_vec();
            path.extend_from_slice(suffix);
            value.require_native_allocation_at(&path, *placement);
        }
    }
}

/// Storage projection shared by insertions, reads, display callbacks and
/// capability proofs. It must not replace an owned interface with a loan.
pub(crate) fn apply_source_interface_reference_dispatch(
    shape: &mut RustSlotShape,
    representations: &RepresentationPlan,
) {
    let java_ty = shape
        .optional_element_type()
        .unwrap_or_else(|| shape.java_ty.clone());
    match representations.dispatch_for(&java_ty) {
        dispatch @ (DispatchShape::ReferenceDynTrait { .. } | DispatchShape::SourceClassView { .. }) => {
            shape.dispatch=dispatch;
            shape.view=ViewShape::DynTraitView;
            // The child is an owning operation carrier. A read may loan that
            // carrier, never the payload of its retained original header.
            shape.borrow_target=crate::slot_shape::BorrowTarget::Carrier;
        },
        _=>{},
    }
}

pub(crate) fn native_collection_storage_value_shape(
    shape: RustSlotShape,
    facts: &FactSet,
    representations: &RepresentationPlan,
) -> RustSlotShape {
    let mut projected = storage_shape_for_java_type(representations, shape.java_ty.clone());
    projected.ownership = shape.ownership;
    projected.native_allocation = shape.native_allocation;
    projected.nested_native_allocations = shape.nested_native_allocations;
    projected.erased_reference_storage = shape.erased_reference_storage;
    // Facts-only native collection plans start with the default Native view.
    // A prepared SOURCE producer has a representation-owned erased header;
    // retain its storage projection instead of reverting only its view while
    // keeping BoxedDynTrait dispatch. Explicit/custom input views stay intact.
    let source_producer_view = shape.view == ViewShape::Native
        && projected.view == ViewShape::DynTraitView
        && matches!(projected.dispatch, DispatchShape::BoxedDynTrait { .. })
        && matches!(crate::types::without_nullable(&shape.java_ty), JavaType::Named { name, .. }
            if representations.source_producer_declaration_for_name(name, facts).is_some());
    if !source_producer_view { projected.view = shape.view; }
    projected.mutability = shape.mutability;
    projected.nested_collection_views = shape.nested_collection_views;
    projected.nominal_java_ty = shape.nominal_java_ty;
    if matches!(&shape.dispatch, DispatchShape::BoxedDynTrait { .. })
        && !matches!(projected.dispatch, DispatchShape::ReferenceDynTrait { .. })
    {
        projected.dispatch = shape.dispatch;
    }
    normalize_native_collection_storage_shape(projected, facts, representations)
}

pub(crate) fn normalize_native_collection_storage_shape(
    mut shape: RustSlotShape,
    facts: &FactSet,
    representations: &RepresentationPlan,
) -> RustSlotShape {
    // The generic-argument renderer owns conservative facade representation.
    if matches!(shape.dispatch, DispatchShape::ErasedObject) {
        let expected = crate::slot_render::rust_type_for_java_generic_arg_with_representations(
            &shape.java_ty,
            &EffectiveFacts::new(facts),
            representations,
        );
        if crate::slot_render::rust_type_for_slot_with_facts_and_representations(
            &shape,
            facts,
            representations,
        ) != expected
        {
            let mut concrete = shape.clone();
            concrete.dispatch = DispatchShape::Concrete;
            concrete.view = ViewShape::Native;
            if crate::slot_render::rust_type_for_slot_with_facts_and_representations(
                &concrete,
                facts,
                representations,
            ) == expected
            {
                shape = concrete;
            }
        }
    }
    shape
}

/// Physical read type for one native protocol child. An unbounded or
/// contravariant wildcard reads as Object; this is not an invariant-container
/// cast, and does not select representations for parsed source generic owners.
pub(crate) fn inherit_erased_array_element_domain(
    element: &mut RustSlotShape, original: &RustSlotShape, facts: &FactSet,
) {
    let effective = EffectiveFacts::new(facts);
    if original.native_allocation.sync()
        && effective.native_erased_object_carrier(&original.java_ty)
        && effective.native_erased_object_carrier(&element.java_ty)
    {
        element.require_native_allocation_at(&[],
            crate::storage_strategy::StoragePlacement::new(true, false, true));
    }
}

pub(crate) fn native_protocol_child_java_type(
    parent: &JavaType, index: usize, facts: &EffectiveFacts<'_>,
) -> Option<JavaType> {
    let parent = optional_element_type(parent).unwrap_or_else(|| parent.clone());
    if facts.parsed_source_controls_native_carrier(&parent) { return None; }
    let kind = crate::stdlib::java_collection_kind_for_type(&parent).is_some()
        || facts.native_iterable_element_type(&parent).is_some()
        || facts.native_cursor_element_type(&parent).is_some()
        || facts.native_map_entry_type_args(&parent).is_some()
        || facts.native_functional_carrier(&parent).is_some()
        || matches!(&parent, JavaType::Named { name, .. }
            if matches!(crate::stdlib::canonical_external_receiver_type_key(name).as_str(), "Stream" | "Spliterator"));
    if !kind { return None; }
    let child = RustSlotShape::native_child_type_at_path(&parent, &[index])?;
    let nullable = optional_element_type(&child);
    let base = nullable.clone().unwrap_or(child);
    let read = crate::types::generic_read_type(&base);
    let read = if matches!(read, JavaType::Wildcard(None)
        | JavaType::Wildcard(Some(crate::java_ir::WildcardBound::Super(_)))) {
        JavaType::Named { name: "java.lang.Object".into(), args: vec![] }
    } else { read };
    Some(if nullable.is_some() { optional_java_type(read) } else { read })
}

/// Follow physical native child reads without changing the structural path.
/// A source generic owner's own child representation is left untouched.
pub(crate) fn native_contract_path_java_type(
    root: &JavaType, path: &[usize], facts: &EffectiveFacts<'_>,
) -> Option<JavaType> {
    let mut child = root.clone();
    for index in path {
        child = native_protocol_child_java_type(&child, *index, facts)
            .or_else(|| RustSlotShape::native_child_type_at_path(&child, &[*index]))?;
    }
    Some(child)
}

/// Physical input Java type of a positively selected retained native facade.
/// This is the same read projection used by the generic-argument renderer;
/// Java's legal SAM input descriptor (notably ? super T -> T) stays separate.
/// Raw missing generic arguments remain unsupported rather than inventing a
/// nullable/default Object domain that existing producers did not solve.
pub(crate) fn retained_native_functional_input_java_type(
    parent: &JavaType,
    source: crate::stdlib::FunctionalTypeSource,
    facts: &EffectiveFacts<'_>,
) -> Option<JavaType> {
    use crate::stdlib::FunctionalTypeSource;
    facts.native_functional_carrier(parent)?;
    match source {
        FunctionalTypeSource::Primitive(primitive) => Some(JavaType::Primitive(primitive)),
        FunctionalTypeSource::TypeArgument(index) => native_protocol_child_java_type(parent,index,facts),
        FunctionalTypeSource::AppliedUnary {type_name,argument} => Some(JavaType::Named {
            name:type_name.into(),args:vec![native_protocol_child_java_type(parent,argument,facts)?],
        }),
    }
}

/// Inputs selected for an inline native SAM callback. This is the ordinary
/// lowering projection: retain solved Java-null shells and child domains,
/// without granting the retained facade's physical generic-read contract.
pub(crate) fn inline_native_functional_input_shapes(
    parent: &RustSlotShape,
    facts: &FactSet,
    representations: &RepresentationPlan,
) -> Option<Vec<RustSlotShape>> {
    let ty = parent.optional_element_type().unwrap_or_else(|| parent.java_ty.clone());
    let sam = EffectiveFacts::new(facts).native_functional_carrier(&ty)?;
    let JavaType::Named { args, .. } = &ty else { return None; };
    let mut inputs: Vec<_> = sam.input_types(args)?.iter()
        .map(|ty| storage_shape_for_java_type(representations, ty.clone()))
        .collect();
    for (input, source) in inputs.iter_mut().zip(sam.inputs()) {
        inherit_native_functional_value_domain(input, parent, *source);
    }
    Some(inputs)
}

/// Inputs of the concrete retained native callback header, not an inline
/// source Fn contract. Preserve all solved child domains before normalization
/// under the actual representation plan; a parent's own Sync allocation is
/// never evidence that its callback input is synchronized.
pub(crate) fn retained_native_functional_input_shapes(
    parent: &RustSlotShape,
    facts: &FactSet,
    representations: &RepresentationPlan,
) -> Option<Vec<RustSlotShape>> {
    if matches!(parent.view,crate::slot_shape::ViewShape::NativeConsumerWrite(_)) {
        return Some(vec![crate::java_consumer_write::input_shape_structural(parent,facts,representations)?]);
    }
    if matches!(parent.view,crate::slot_shape::ViewShape::IteratorBulkConsumer(_)) {
        return Some(vec![crate::java_iterator_plan::bulk_consumer_input(parent,facts,representations)?]);
    }
    let effective=EffectiveFacts::new(facts);
    let ty=crate::types::without_nullable(&parent.java_ty);
    let sam=effective.native_functional_carrier(ty)?;
    sam.inputs().iter().map(|source| {
        let java_ty=retained_native_functional_input_java_type(ty,*source,&effective)?;
        let mut shape=storage_arg_shape_with_effective_facts(java_ty,&effective);
        // Rebase nested source/native domains and descriptor first. The
        // helper records the declaration descriptor separately and never
        // overwrites the physical generic-read type selected above.
        inherit_native_functional_value_domain(&mut shape,parent,*source);
        shape=native_collection_storage_value_shape(shape,facts,representations);
        if !matches!(source,crate::stdlib::FunctionalTypeSource::Primitive(_)) {
            shape.ownership=OwnershipShape::Owned;
            shape.borrow_target=crate::slot_shape::BorrowTarget::Carrier;
        }
        Some(shape)
    }).collect()
}

pub(crate) fn native_collection_stored_child_shape(
    parent: &RustSlotShape,
    index: usize,
    facts: &FactSet,
    representations: &RepresentationPlan,
) -> Option<RustSlotShape> {
    if representations.world_plan().is_jvm(){return None;}
    let ty = native_protocol_child_java_type(&parent.java_ty, index, &EffectiveFacts::new(facts))
        .or_else(|| RustSlotShape::native_child_type_at_path(&parent.java_ty, &[index]))?;
    // Stored array references use the same null shell as construction and
    // indexed reads. Generic collection/protocol children retain their own
    // storage policy; an array element is not merely its raw Java TYPE.
    let ty = array_storage_element_java_type(&parent.java_ty, ty);
    let mut shape = native_collection_storage_value_shape(
        storage_arg_shape_with_effective_facts(ty, &EffectiveFacts::new(facts)),
        facts,
        representations,
    );
    shape.inherit_native_collection_child(parent, index);
    if crate::types::ndarray_array2_element_type(crate::types::without_nullable(&parent.java_ty)).is_none() {
        // A stored primitive array value is the same canonical SOURCE reference
        // as a declaration slot. A matrix row is instead a physical view into
        // its parent; its Java TYPE alone cannot invent a new owning header.
        apply_source_primitive_array_storage_policy(&mut shape, facts, representations);
    }
    // A selected native operation header lives at the stored element, not
    // around its Vec payload. Its domain is inherited only from that exact
    // structural path; allocation admission still requires the solver's
    // original-provider lineage. Do not relabel a managed WRITE witness.
    if shape.native_allocation.shared()
        && !shape.native_allocation.interior_mutable()
        && !shape.native_allocation.sync()
        && crate::java_spliterator_shape::NativeSpliteratorKind::for_java_type(&shape.java_ty).is_some()
        && !EffectiveFacts::new(facts).parsed_source_controls_native_carrier(&shape.java_ty)
        && matches!(shape.view, ViewShape::Native | ViewShape::ErasedObjectView)
        && matches!(crate::types::without_nullable(&shape.java_ty), JavaType::Named { name, .. }
            if crate::native_operation_backend::default_owner(name, facts))
    {
        shape.dispatch = DispatchShape::Concrete;
        shape.view = ViewShape::Native;
    }
    Some(shape)
}

/// The owning source header retained by an erased Map value is shared even
/// when its carrier has no explicit native allocation shell (e.g. Local
/// JavaErasedValue). Derive its domain from the same stored-child projection
/// used by emission, and require the selected structural Map value position.
pub(crate) fn native_map_erased_value_header_domain(
    root: &RustSlotShape, path: &[usize], facts: &FactSet,
    representations: &RepresentationPlan,
) -> Option<crate::storage_strategy::StoragePlacement> {
    let (last, prefix) = path.split_last()?;
    let mut parent = root.clone();
    for index in prefix { parent = native_collection_stored_child_shape(&parent, *index, facts, representations)?; }
    if *last != 1 || EffectiveFacts::new(facts).retained_native_map_kind(&parent.java_ty).is_none() { return None; }
    let child = native_collection_stored_child_shape(&parent, *last, facts, representations)?;
    EffectiveFacts::new(facts).native_erased_object_carrier(&child.java_ty)
        .then(|| crate::storage_strategy::StoragePlacement::new(true, false, child.native_allocation.sync()))
}

/// A declared native Object[] stores owning source references. Its Local
/// erased element need not have a native allocation shell: the retained source
/// itself must still have a shared header. Use emission's stored-child shape.
pub(crate) fn native_array_erased_element_header_domain(
    root: &RustSlotShape, path: &[usize], facts: &FactSet,
    representations: &RepresentationPlan,
) -> Option<crate::storage_strategy::StoragePlacement> {
    if path != [0] { return None; }
    let array = root.optional_element_type().unwrap_or_else(|| root.java_ty.clone());
    let JavaType::Array(component) = &array else { return None; };
    let effective = EffectiveFacts::new(facts);
    if !effective.native_erased_object_carrier(component) { return None; }
    // Nominal metadata must not contradict the declared array component.
    if let Some(nominal) = &root.nominal_java_ty {
        let JavaType::Array(component) = crate::types::without_nullable(nominal) else { return None; };
        if !effective.native_erased_object_carrier(component) { return None; }
    }
    let child = native_collection_stored_child_shape(root, 0, facts, representations)?;
    if !effective.native_erased_object_carrier(&child.java_ty) { return None; }
    Some(crate::storage_strategy::StoragePlacement::new(true, false, child.native_allocation.sync()))
}

/// Map views retain the map allocation while projecting one stored child
/// domain into the collection's element domain. Planning and emission must
/// agree on this carrier: it is a live collection, not a snapshot array.
pub(crate) fn retained_native_map_view_result_shape(
    parent: &RustSlotShape,
    method: crate::call_plan::NativeCollectionMethod,
    facts: &FactSet,
) -> Option<RustSlotShape> {
    use crate::call_plan::NativeCollectionMethod;
    let child = match method {
        NativeCollectionMethod::MapKeys => 0,
        NativeCollectionMethod::MapValues => 1,
        _ => return None,
    };
    if !parent.native_allocation.shared()
        || EffectiveFacts::new(facts)
            .retained_native_map_kind(&parent.java_ty)
            .is_none()
    {
        return None;
    }
    let map_ty = parent
        .optional_element_type()
        .unwrap_or_else(|| parent.java_ty.clone());
    let (key, value) = crate::stdlib::java_map_type_args(&map_ty)?;
    let mut view = parent.clone();
    view.java_ty = JavaType::Named {
        name: if child == 0 {
            "java.util.Set"
        } else {
            "java.util.Collection"
        }
        .into(),
        args: vec![if child == 0 {
            key.clone()
        } else {
            value.clone()
        }],
    };
    if let Some(nominal_parent) = &parent.nominal_java_ty {
        let nominal_map = optional_element_type(nominal_parent)
            .unwrap_or_else(|| nominal_parent.clone());
        if let Some((key, value)) = crate::stdlib::java_map_type_args(&nominal_map)
            && let JavaType::Named { name, .. } = &view.java_ty
        {
            let nominal_view = JavaType::Named {
                name: name.clone(),
                args: vec![if child == 0 { key.clone() } else { value.clone() }],
            };
            view.retain_nominal_java_type(&nominal_view);
        }
    }
    view.ownership = OwnershipShape::Owned;
    view.view = ViewShape::Native;
    view.nested_native_allocations = parent
        .nested_native_allocations
        .iter()
        .filter_map(|(path, placement)| {
            let suffix = path.strip_prefix(&[child])?;
            let mut projected = vec![0];
            projected.extend_from_slice(suffix);
            Some((projected, *placement))
        })
        .collect();
    // A value view maps map[V] (or map[K]) into collection element zero.
    // The other map child and the map owner's own erased-reference layout
    // do not describe values read through this new operation view.
    view.erased_reference_storage = parent.erased_reference_storage.child(child).prefix(&[0]);
    view.nested_collection_views.clear();
    view.inherit_nested_collection_views(parent);
    Some(view)
}

pub(crate) fn checked_tree_collection_shape(
    parent: &RustSlotShape,
    operation: crate::native_checked_tree_map_field::Operation,
    facts: &FactSet,
    representations: &RepresentationPlan,
) -> Option<RustSlotShape> {
    if parent.view != ViewShape::CheckedTreeMap {
        return None;
    }
    let (index, owner) = operation.view_child()?;
    let child = native_collection_stored_child_shape(parent, index, facts, representations)?;
    let mut shape = native_cursor_shape_with_element(owner, child);
    shape.view = ViewShape::CheckedTreeCollection;
    Some(shape)
}

pub(crate) fn checked_tree_local_type_matches(
    declared: &JavaType,
    actual: &RustSlotShape,
    facts: &FactSet,
) -> bool {
    if !matches!(actual.view, ViewShape::CheckedTreeCollection | ViewShape::CheckedTreeIterator) {
        return false;
    }
    let nominal = actual.nominal_java_type();
    if crate::slot_shape::java_types_have_same_erased_identity(declared, nominal) {
        return true;
    }
    let (JavaType::Named { name: declared, .. }, JavaType::Named { name: nominal, .. }) =
        (declared, nominal)
    else {
        return false;
    };
    nominal.strip_prefix("java.util.") == Some(declared.as_str())
        && EffectiveFacts::new(facts).allows_platform_hierarchy_fallback(declared)
}

pub(crate) fn native_cursor_shape_with_element(
    owner: &str,
    mut child: RustSlotShape,
) -> RustSlotShape {
    child.ownership = OwnershipShape::Owned;
    if matches!(child.view, ViewShape::Str | ViewShape::Slice) {
        child.view = ViewShape::Native;
    }
    let mut shape = RustSlotShape::for_storage(JavaType::Named {
        name: owner.into(),
        args: vec![child.java_ty.clone()],
    });
    shape.retain_nominal_java_type(&JavaType::Named {
        name: owner.into(),
        args: vec![child.nominal_java_type().clone()],
    });
    if child.native_allocation.shared() {
        shape.require_native_allocation_at(&[0], child.native_allocation);
    }
    for (path, allocation) in &child.nested_native_allocations {
        let mut path = path.clone();
        path.insert(0, 0);
        shape.require_native_allocation_at(&path, *allocation);
    }
    shape.nested_collection_views = child.nested_collection_views.clone();
    if child.view != ViewShape::Native {
        shape.nested_collection_views.push((
            child
                .optional_element_type()
                .unwrap_or_else(|| child.java_ty.clone()),
            child.view,
        ));
    }
    shape.erased_reference_storage = child.erased_reference_storage.prefix(&[0]);
    shape
}


/// A selected native collection iterator owns its operation state internally.
/// Only the stored child crosses from collection[0] to cursor[0]; the backing
/// collection's Rc/Mutex allocation is not an allocation around the cursor.
pub(crate) fn retained_native_collection_cursor_shape(
    parent:&RustSlotShape, method:crate::call_plan::NativeCollectionMethod,
    facts:&FactSet, representations:&RepresentationPlan,
)->Option<RustSlotShape>{
    use crate::call_plan::NativeCollectionMethod;
    let owner=match method{NativeCollectionMethod::Iterator=>"java.util.Iterator",NativeCollectionMethod::ListIterator=>"java.util.ListIterator",_=>return None};
    if parent.view == ViewShape::CheckedTreeCollection && method == NativeCollectionMethod::Iterator {
        let child = native_collection_stored_child_shape(parent, 0, facts, representations)?;
        let mut cursor = native_cursor_shape_with_element(owner, child);
        cursor.view = ViewShape::CheckedTreeIterator;
        return Some(cursor);
    }
    let effective=EffectiveFacts::new(facts);
    let JavaType::Named{name,..}=crate::types::without_nullable(&parent.java_ty)else{return None;};
    if !effective.allows_platform_hierarchy_fallback(name){return None;}
    // Existing kind recognition is leaf-based; require an actual native owner
    // before using it as a physical transport proof (foreign q.List declines).
    let key=crate::stdlib::canonical_external_receiver_type_key(name);
    let leaf=key.strip_prefix("java.util.").unwrap_or(&key);
    if leaf.contains('.') {return None;}
    let kind=effective.retained_native_collection_kind(&parent.java_ty)?;
    if method==NativeCollectionMethod::ListIterator
        && (kind!=crate::stdlib::JavaCollectionKind::List || parent.native_allocation.sync()) {return None;}
    let child=native_collection_stored_child_shape(parent,0,facts,representations)?;
    Some(native_cursor_shape_with_element(owner, child))
}

/// Retained element operations transfer an owned Java reference out of their
/// short storage loan. Successful indexed reads return exactly the stored
/// carrier; missing and stored-null queue values share one nullable carrier.
pub(crate) fn retained_native_collection_result_shape(
    parent: &RustSlotShape,
    method: crate::call_plan::NativeCollectionMethod,
    facts: &FactSet,
    representations: &RepresentationPlan,
) -> Option<RustSlotShape> {
    use crate::call_plan::NativeCollectionMethod;
    if parent.native_allocation.shared()
        && EffectiveFacts::new(facts)
            .retained_native_map_kind(&parent.java_ty)
            .is_some()
        && matches!(
            method,
            NativeCollectionMethod::MapGet
                | NativeCollectionMethod::MapInsert
                | NativeCollectionMethod::MapPutIfAbsent
                | NativeCollectionMethod::MapRemove
        )
    {
        let mut child = native_collection_stored_child_shape(parent, 1, facts, representations)?;
        child.ownership = OwnershipShape::Owned;
        child.borrow_target = crate::slot_shape::BorrowTarget::Carrier;
        if child.optional_element_type().is_none() {
            child.java_ty = optional_java_type(child.java_ty);
        }
        return Some(child);
    }
    if !(method.is_queue_endpoint()
        || matches!(
            method,
            crate::call_plan::NativeCollectionMethod::ListGet
                | crate::call_plan::NativeCollectionMethod::ListSet
                | crate::call_plan::NativeCollectionMethod::ListRemoveIndex
        ))
        || !parent.native_allocation.shared()
        || EffectiveFacts::new(facts)
            .retained_native_collection_kind(&parent.java_ty)
            .is_none()
    {
        return None;
    }
    let mut child = native_collection_stored_child_shape(parent, 0, facts, representations)?;
    child.ownership = OwnershipShape::Owned;
    child.borrow_target = crate::slot_shape::BorrowTarget::Carrier;
    if method.queue_endpoint_can_be_empty() && child.optional_element_type().is_none() {
        child.java_ty = optional_java_type(child.java_ty);
    }
    Some(child)
}

/// Instantiate a solved source contract without losing its physical views or
/// nullable carrier. Direct owner parameters additionally need the concrete
/// reference representation, not merely a different Java type spelling.
pub(crate) fn specialize_source_contract_shape(
    shape: &RustSlotShape,
    bindings: &std::collections::HashMap<String, JavaType>,
    representations: &RepresentationPlan,
) -> RustSlotShape {
    let specialized = substitute_slot_shape_java_types(shape, bindings, bindings);
    if specialized == *shape {
        return specialized;
    }
    let original = shape
        .optional_element_type()
        .unwrap_or_else(|| shape.java_ty.clone());
    if matches!(&original, JavaType::Named { name, args } if args.is_empty() && bindings.contains_key(name))
    {
        let nominal = specialized.nominal_java_type().clone();
        let mut physical = storage_shape_for_java_type(representations, specialized.java_ty);
        physical.retain_nominal_java_type(&nominal);
        physical.ownership = shape.ownership;
        physical.view = shape.view.clone();
        physical.borrow_target = if matches!(
            shape.ownership,
            OwnershipShape::SharedBorrow | OwnershipShape::MutableBorrow
        ) {
            crate::slot_shape::BorrowTarget::Carrier
        } else {
            shape.borrow_target
        };
        physical
    } else {
        specialized
    }
}

/// Specialize the declaring implementation's plan, not the concrete owner's
/// potentially covariant override slot. Shared by body and shell emission.
pub(crate) fn specialize_source_method_signature(
    signature: &crate::signature::MethodSignaturePlan,
    method: &crate::java_ir::MethodDecl,
    bindings: &std::collections::HashMap<String, JavaType>,
    representations: &RepresentationPlan,
) -> crate::signature::MethodSignaturePlan {
    let bindings =
        crate::java_type_substitution::without_shadowed_binders(bindings, &method.type_params);
    let project =
        |shape: &RustSlotShape| specialize_source_contract_shape(shape, &bindings, representations);
    let params = signature
        .params()
        .iter()
        .map(|param| {
            crate::signature::ParamPlan::new(
                param.name().to_string(),
                crate::resolve::substitute_method_type_variables(param.java_ty(), &bindings),
                param.is_varargs(),
                project(param.shape()),
                param.binding_mutable(),
            )
        })
        .collect();
    let mut locals =
        crate::java_type_substitution::specialized_locals(method, signature.locals(), &bindings);
    for (local, original) in locals.iter_mut().zip(signature.locals()) {
        *local.shape_mut() = project(original.shape());
    }
    crate::signature::MethodSignaturePlan::new(
        params,
        signature.return_shape().map(project),
        locals,
        signature.receiver(),
    )
}

pub(crate) fn project_native_iterable_list_view(
    actual: &RustSlotShape,
    target: &mut RustSlotShape,
    facts: &FactSet,
) -> bool {
    let Some(element) = EffectiveFacts::new(facts)
        .native_iterable_list_projection_element(&actual.java_ty, &target.java_ty)
    else {
        return false;
    };
    let optional = target.optional_element_type().is_some();
    let mut base = target
        .optional_element_type()
        .unwrap_or_else(|| target.java_ty.clone());
    if let JavaType::Named { args, .. } = &mut base {
        *args = vec![element];
    }
    target.java_ty = if optional {
        optional_java_type(base)
    } else {
        base
    };
    target.view = ViewShape::ListInterface;
    target.ownership = OwnershipShape::Owned;
    target.native_allocation = Default::default();
    target.nested_native_allocations = actual.nested_native_allocations.clone();
    target.inherit_nested_collection_views(actual);
    true
}

/// Reference casting changes the nominal type, not the Java null value.
/// Primitive targets are unboxing/numeric operations and retain their own
/// required-value checks instead of acquiring an Option result.
pub(crate) fn preserve_reference_cast_nullability(
    actual: &RustSlotShape,
    target: &mut RustSlotShape,
) {
    if !matches!(target.java_ty, JavaType::Primitive(_) | JavaType::Void)
        && (actual.optional_element_type().is_some()
            || crate::resolve::is_null_type(&actual.java_ty))
        && target.optional_element_type().is_none()
    {
        target.java_ty = optional_java_type(target.java_ty.clone());
    }
}

/// An owned concrete value widened to a source interface must remain owned.
/// Borrowing a temporary here creates a dangling trait view and disagrees with
/// the owned interface slot used by returns, locals and call arguments.
pub(crate) fn preserve_owned_interface_upcast(
    actual: &RustSlotShape,
    target: &mut RustSlotShape,
    facts: &FactSet,
) {
    if actual.ownership != OwnershipShape::Owned {
        return;
    }
    let DispatchShape::DynTrait { trait_name } = &target.dispatch else {
        return;
    };
    let target_type =
        optional_element_type(&target.java_ty).unwrap_or_else(|| target.java_ty.clone());
    let actual_type =
        optional_element_type(&actual.java_ty).unwrap_or_else(|| actual.java_ty.clone());
    let JavaType::Named { name, .. } = &target_type else {
        return;
    };
    if facts.object_safe_trait_fact_for_name(name) == Some(true)
        && facts
            .hierarchy_subtype_policy(&actual_type, &target_type)
            .reaches()
    {
        target.dispatch = DispatchShape::BoxedDynTrait {
            trait_name: trait_name.clone(),
        };
        target.ownership = OwnershipShape::Owned;
    }
}

/// Applies a resolver-specialized Java type to an already-solved Rust slot.
///
/// Signature solving may add `Optional` at any nesting depth.  A resolved
/// generic call supplies the concrete Java parameter type, but replacing the
/// shape wholesale would discard those nullability decisions.  This overlay
/// keeps optional wrappers from the solved ABI and takes nominal/generic
/// arguments from the resolver everywhere else. This physical overlay cannot
/// distinguish a new genuine Optional actual type from an old storage wrapper
/// when callers have already merged the two. Known Java bindings must instead
/// use `substitute_slot_shape_java_types` with separate nominal provenance.
pub(crate) fn specialize_slot_shape_java_type(
    shape: &RustSlotShape,
    specialized: &JavaType,
) -> RustSlotShape {
    let mut specialized_shape = shape.clone();
    specialized_shape.java_ty =
        specialize_java_type_preserving_optionality(&shape.java_ty, specialized);
    if let Some(nominal) = &shape.nominal_java_ty {
        let nominal = specialize_nominal_descriptor(
            nominal, &shape.java_ty, &specialized_shape.java_ty,
        );
        specialized_shape.retain_nominal_java_type(&nominal);
    }
    if !shape.nested_collection_views.is_empty() {
        fn project(
            old: &JavaType,
            new: &JavaType,
            views: &[(JavaType, ViewShape)],
            out: &mut Vec<(JavaType, ViewShape)>,
        ) {
            let old = crate::types::without_nullable(old);
            let new = crate::types::without_nullable(new);
            let old_element = optional_element_type(old);
            let new_element = optional_element_type(new);
            let old = old_element.as_ref().unwrap_or(old);
            let new = new_element.as_ref().unwrap_or(new);
            for (key, view) in views {
                if key == old && !out.iter().any(|(ty, _)| ty == new) {
                    out.push((new.clone(), view.clone()));
                }
            }
            match (old, new) {
                (JavaType::Named { args: old, .. }, JavaType::Named { args: new, .. })
                | (JavaType::Intersection(old), JavaType::Intersection(new)) => {
                    for (old, new) in old.iter().zip(new) {
                        project(old, new, views, out);
                    }
                }
                (JavaType::Array(old), JavaType::Array(new)) => project(old, new, views, out),
                (
                    JavaType::Wildcard(Some(crate::java_ir::WildcardBound::Extends(old))),
                    JavaType::Wildcard(Some(crate::java_ir::WildcardBound::Extends(new))),
                )
                | (
                    JavaType::Wildcard(Some(crate::java_ir::WildcardBound::Super(old))),
                    JavaType::Wildcard(Some(crate::java_ir::WildcardBound::Super(new))),
                ) => project(old, new, views, out),
                _ => {}
            }
        }
        let mut views = Vec::new();
        project(
            &shape.java_ty,
            &specialized_shape.java_ty,
            &shape.nested_collection_views,
            &mut views,
        );
        specialized_shape.nested_collection_views = views;
    }
    specialized_shape
}

/// Substitute known bindings without inferring nominal provenance from a
/// physical Optional tree. The maps are separate because a solved owner/SAM
/// may bind T to a nullable carrier while its Java declaration binds T to the
/// non-null type spelling. A genuine Java Optional used as an actual binding
/// remains part of the nominal descriptor and nests below any storage wrapper.
pub(crate) fn substitute_slot_shape_java_types(
    shape: &RustSlotShape,
    physical_bindings: &std::collections::HashMap<String, JavaType>,
    nominal_bindings: &std::collections::HashMap<String, JavaType>,
) -> RustSlotShape {
    let mut specialized = shape.clone();
    specialized.java_ty = crate::resolve::substitute_method_type_variables(
        &shape.java_ty, physical_bindings,
    );
    let nominal = crate::resolve::substitute_method_type_variables(
        shape.nominal_java_type(), nominal_bindings,
    );
    specialized.retain_nominal_java_type(&nominal);
    specialized.nested_collection_views = shape.nested_collection_views.iter()
        .map(|(ty, view)| (
            crate::resolve::substitute_method_type_variables(ty, physical_bindings),
            view.clone(),
        ))
        .collect();
    specialized
}

/// Replay only the qualifier differences recorded at a declaration boundary.
/// A genuine declared Optional has a matching node in both old trees and is
/// therefore retained, including when its generic child is specialized.
fn specialize_nominal_descriptor(
    nominal: &JavaType,
    physical: &JavaType,
    specialized: &JavaType,
) -> JavaType {
    if let JavaType::Nullable(inner) = physical {
        return specialize_nominal_descriptor(
            crate::types::without_nullable(nominal), inner,
            crate::types::without_nullable(specialized),
        );
    }
    if nominal == physical {
        return specialized.clone();
    }
    match (nominal, physical, specialized) {
        (
            JavaType::Named { name, args: nominal },
            JavaType::Named { args: physical, .. },
            JavaType::Named { name: specialized_name, args: specialized },
        ) if nominal.len() == physical.len() && physical.len() == specialized.len() => {
            JavaType::Named {
                name: if nominal.is_empty() { specialized_name } else { name }.clone(),
                args: nominal.iter().zip(physical).zip(specialized)
                    .map(|((nominal, physical), specialized)|
                        specialize_nominal_descriptor(nominal, physical, specialized))
                    .collect(),
            }
        }
        (JavaType::Array(nominal), JavaType::Array(physical), JavaType::Array(specialized)) =>
            JavaType::Array(Box::new(specialize_nominal_descriptor(nominal, physical, specialized))),
        (
            JavaType::Wildcard(Some(crate::java_ir::WildcardBound::Extends(nominal))),
            JavaType::Wildcard(Some(crate::java_ir::WildcardBound::Extends(physical))),
            JavaType::Wildcard(Some(crate::java_ir::WildcardBound::Extends(specialized))),
        ) => JavaType::Wildcard(Some(crate::java_ir::WildcardBound::Extends(Box::new(
            specialize_nominal_descriptor(nominal, physical, specialized),
        )))),
        (
            JavaType::Wildcard(Some(crate::java_ir::WildcardBound::Super(nominal))),
            JavaType::Wildcard(Some(crate::java_ir::WildcardBound::Super(physical))),
            JavaType::Wildcard(Some(crate::java_ir::WildcardBound::Super(specialized))),
        ) => JavaType::Wildcard(Some(crate::java_ir::WildcardBound::Super(Box::new(
            specialize_nominal_descriptor(nominal, physical, specialized),
        )))),
        (
            JavaType::Intersection(nominal),
            JavaType::Intersection(physical),
            JavaType::Intersection(specialized),
        ) if nominal.len() == physical.len() && physical.len() == specialized.len() => {
            JavaType::Intersection(nominal.iter().zip(physical).zip(specialized)
                .map(|((nominal, physical), specialized)|
                    specialize_nominal_descriptor(nominal, physical, specialized))
                .collect())
        }
        _ => nominal.clone(),
    }
}

/// Applies a resolver argument instantiation without undoing reified wildcard
/// witnesses. Ordinary binders beside those witnesses still specialize.
pub(crate) fn specialize_resolved_argument_preserving_source_wildcards(
    shape: &RustSlotShape,
    inferred: &JavaType,
) -> RustSlotShape {
    fn overlay(solved: &JavaType, inferred: &JavaType) -> JavaType {
        use crate::java_ir::WildcardBound;
        if let JavaType::Nullable(inner) = solved {
            return crate::types::nullable_java_type(overlay(
                inner, crate::types::without_nullable(inferred),
            ));
        }
        match (solved, inferred) {
            (JavaType::Named { name, args }, _)
                if args.is_empty()
                    && crate::inherited_members::is_synthesized_source_wildcard_type_param(
                        name,
                    ) =>
            {
                solved.clone()
            }
            (
                JavaType::Named { name, args },
                JavaType::Named {
                    args: inferred_args,
                    ..
                },
            ) if args.len() == inferred_args.len()
                && crate::slot_shape::java_types_have_same_erased_identity(solved, inferred) =>
            {
                JavaType::Named {
                    name: name.clone(),
                    args: args
                        .iter()
                        .zip(inferred_args)
                        .map(|(old, new)| overlay(old, new))
                        .collect(),
                }
            }
            (JavaType::Array(old), JavaType::Array(new)) => {
                JavaType::Array(Box::new(overlay(old, new)))
            }
            (JavaType::Intersection(old), JavaType::Intersection(new))
                if old.len() == new.len() =>
            {
                JavaType::Intersection(
                    old.iter()
                        .zip(new)
                        .map(|(old, new)| overlay(old, new))
                        .collect(),
                )
            }
            (
                JavaType::Wildcard(Some(WildcardBound::Extends(old))),
                JavaType::Wildcard(Some(WildcardBound::Extends(new))),
            ) => JavaType::Wildcard(Some(WildcardBound::Extends(Box::new(overlay(old, new))))),
            (
                JavaType::Wildcard(Some(WildcardBound::Super(old))),
                JavaType::Wildcard(Some(WildcardBound::Super(new))),
            ) => JavaType::Wildcard(Some(WildcardBound::Super(Box::new(overlay(old, new))))),
            _ if crate::inherited_members::java_type_contains_synthesized_source_wildcard(
                solved,
            ) =>
            {
                // Reification can replace an old resolver binder H with an
                // entire emitted carrier Model<W>. Do not undo that rewrite.
                solved.clone()
            }
            _ => inferred.clone(),
        }
    }
    // Preserve only the reified witnesses, not their ordinary sibling binders.
    // Reuse the canonical overlay for nullability and nested collection views.
    specialize_slot_shape_java_type(shape, &overlay(&shape.java_ty, inferred))
}

/// Specializes a solved source-method return at a resolved generic call site.
///
/// A declaration such as `Factory<D>::factor() -> D` necessarily has an
/// erased dispatch shape while its body is planned.  At a call through
/// `Factory<Product>`, however, the resolver has proved the return is the
/// product representation.  Keeping only the substituted Java type while
/// retaining `ErasedObject` dispatch invents an `Any -> dyn Product`
/// downcast that Java never performs.  Re-project the escaping representation
/// when generic substitution changed an erased declaration into a concrete
/// runtime type, while retaining solver-owned optionality recursively.
pub(crate) fn specialize_resolved_return_shape(
    representations: &RepresentationPlan,
    shape: &RustSlotShape,
    specialized: &JavaType,
) -> RustSlotShape {
    let specialized_shape = specialize_slot_shape_java_type(shape, specialized);
    reproject_resolved_return_shape(representations, shape, specialized_shape)
}

/// Specialize a resolver-selected Java result, whose Optional nodes are all
/// part of the original Java descriptor. Replay only the storage qualifiers
/// proven by the declaration's physical/nominal pair, without peeling any
/// Optional from the selected actual type. Physical-substitution callers must
/// continue using `specialize_resolved_return_shape` instead.
pub(crate) fn specialize_nominal_resolved_return_shape(
    representations: &RepresentationPlan,
    shape: &RustSlotShape,
    nominal_result: &JavaType,
) -> RustSlotShape {
    let specialized_shape = specialize_nominal_slot_shape_java_type(shape, nominal_result);
    reproject_resolved_return_shape(representations, shape, specialized_shape)
}

/// Specialize a selected Java result without replacing a proven emitted
/// source owner by its semantic alias. Both the current prepared-source lease
/// and the same facts must admit the physical owner projection. Missing or
/// overridden identities retain the existing strict specialization path.
///
/// Existing qualifier replay/reprojection still owns every physical axis and
/// generic substitution; the selected canonical Java descriptor stays nominal.
pub(crate) fn specialize_nominal_resolved_return_shape_with_facts(
    representations: &RepresentationPlan,
    facts: &FactSet,
    shape: &RustSlotShape,
    nominal_result: &JavaType,
) -> RustSlotShape {
    let physical_result = representations
        .current_source_java_type(nominal_result, facts)
        .unwrap_or_else(|| nominal_result.clone());
    let mut specialized = specialize_nominal_resolved_return_shape(
        representations, shape, &physical_result,
    );
    specialized.retain_nominal_java_type(nominal_result);
    specialized
}

/// Project a selected nominal Java type without representation context. The
/// physical carrier differences come only from the original declaration pair;
/// they must not consume a genuine Optional in the new Java descriptor.
pub(crate) fn specialize_nominal_slot_shape_java_type(
    shape: &RustSlotShape,
    nominal_result: &JavaType,
) -> RustSlotShape {
    let physical = replay_nominal_storage_qualifiers(
        shape.nominal_java_type(), &shape.java_ty, nominal_result,
    );
    let mut specialized_shape = specialize_slot_shape_java_type(shape, &physical);
    specialized_shape.java_ty = physical;
    specialized_shape.retain_nominal_java_type(nominal_result);
    specialized_shape
}

/// A known Java null branch adds result nullability even when the declared
/// result is itself java.util.Optional. Its empty value and a null Optional
/// reference require distinct physical layers.
pub(crate) fn nullable_callback_result_shape(shape: &RustSlotShape) -> RustSlotShape {
    let nominal = shape.nominal_java_type().clone();
    let mut nullable = shape.clone();
    if !has_synthetic_outer_optional(shape)
        && !matches!(shape.java_ty, JavaType::Primitive(_) | JavaType::Void)
    {
        nullable.java_ty = optional_java_type(shape.java_ty.clone());
    }
    nullable.retain_nominal_java_type(&nominal);
    nullable
}

/// Only an explicit physical nullability shell makes the outer reference nullable.
pub(crate) fn has_synthetic_outer_optional(shape: &RustSlotShape) -> bool {
    matches!(shape.java_ty, JavaType::Nullable(_))
}

/// The selected nominal subtree is never unwrapped to match a solved storage
/// wrapper: a genuine Optional actual can sit underneath a nullable T slot.
fn replay_nominal_storage_qualifiers(
    nominal: &JavaType,
    physical: &JavaType,
    selected: &JavaType,
) -> JavaType {
    // Selecting the exact same Java declaration is not a specialization.
    // Physical storage may have additional structure (an authenticated raw
    // collection schema or erased method-binder carrier). Preserve that whole
    // tree rather than rebuilding it from the unchanged nominal descriptor.
    if selected == nominal { return physical.clone(); }
    if let JavaType::Nullable(inner) = physical {
        return crate::types::nullable_java_type(replay_nominal_storage_qualifiers(
            crate::types::without_nullable(nominal), inner,
            crate::types::without_nullable(selected),
        ));
    }
    if nominal == physical {
        return selected.clone();
    }
    match (nominal, physical, selected) {
        (
            JavaType::Named { name: nominal_name, args: nominal },
            JavaType::Named { name: physical_name, args: physical },
            JavaType::Named { name, args: selected },
        ) if crate::facts::external_type_name_matches(nominal_name, physical_name)
            && crate::facts::external_type_name_matches(nominal_name, name)
            && nominal.len() == physical.len() && physical.len() == selected.len() => {
            JavaType::Named {
                name: name.clone(),
                args: nominal.iter().zip(physical).zip(selected)
                    .map(|((nominal, physical), selected)|
                        replay_nominal_storage_qualifiers(nominal, physical, selected))
                    .collect(),
            }
        }
        (JavaType::Array(nominal), JavaType::Array(physical), JavaType::Array(selected)) => {
            JavaType::Array(Box::new(replay_nominal_storage_qualifiers(
                nominal, physical, selected,
            )))
        }
        (
            JavaType::Wildcard(Some(crate::java_ir::WildcardBound::Extends(nominal))),
            JavaType::Wildcard(Some(crate::java_ir::WildcardBound::Extends(physical))),
            JavaType::Wildcard(Some(crate::java_ir::WildcardBound::Extends(selected))),
        ) => JavaType::Wildcard(Some(crate::java_ir::WildcardBound::Extends(Box::new(
            replay_nominal_storage_qualifiers(nominal, physical, selected),
        )))),
        (
            JavaType::Wildcard(Some(crate::java_ir::WildcardBound::Super(nominal))),
            JavaType::Wildcard(Some(crate::java_ir::WildcardBound::Super(physical))),
            JavaType::Wildcard(Some(crate::java_ir::WildcardBound::Super(selected))),
        ) => JavaType::Wildcard(Some(crate::java_ir::WildcardBound::Super(Box::new(
            replay_nominal_storage_qualifiers(nominal, physical, selected),
        )))),
        (
            JavaType::Intersection(nominal),
            JavaType::Intersection(physical),
            JavaType::Intersection(selected),
        ) if nominal.len() == physical.len() && physical.len() == selected.len() => {
            JavaType::Intersection(nominal.iter().zip(physical).zip(selected)
                .map(|((nominal, physical), selected)|
                    replay_nominal_storage_qualifiers(nominal, physical, selected))
                .collect())
        }
        _ => selected.clone(),
    }
}

fn reproject_resolved_return_shape(
    representations: &RepresentationPlan,
    shape: &RustSlotShape,
    specialized_shape: RustSlotShape,
) -> RustSlotShape {
    let preserve_allocation = |mut projected: RustSlotShape| {
        projected.retain_nominal_java_type(specialized_shape.nominal_java_type());
        projected.native_allocation = projected
            .native_allocation
            .join(specialized_shape.native_allocation);
        for (path, placement) in &specialized_shape.nested_native_allocations {
            projected.require_native_allocation_at(path, *placement);
        }
        representations
            .source_generic_allocations
            .project(&mut projected);
        projected
    };
    if let Some(projected) = return_shape_for_java_type(representations, &specialized_shape.java_ty)
        && projected.dispatch != specialized_shape.dispatch
        && matches!(
            projected.dispatch,
            DispatchShape::SourceClassView { .. } | DispatchShape::ClosedEnum { .. } | DispatchShape::BoxedDynTrait { .. }
        )
    {
        // The emitted source-method ABI is representation-aware even when
        // generic substitution leaves the Java spelling unchanged. A solved
        // `Concrete Hmm<O>` shape and the generated `HmmValue<O>` return are
        // not two values requiring a wrap; they are two descriptions of the
        // same carrier. Make the call-site shape agree with that ABI before
        // assignment coercion plans another carrier construction.
        return preserve_allocation(projected);
    }
    if shape.java_ty == specialized_shape.java_ty
        || !matches!(shape.dispatch, DispatchShape::ErasedObject)
        || java_type_is_erased_object_boundary(&specialized_shape.java_ty)
    {
        return specialized_shape;
    }

    return_shape_for_java_type(representations, &specialized_shape.java_ty)
        .map(preserve_allocation)
        .unwrap_or(specialized_shape)
}

fn specialize_java_type_preserving_optionality(
    solved: &JavaType,
    specialized: &JavaType,
) -> JavaType {
    if let JavaType::Nullable(inner) = solved {
        return crate::types::nullable_java_type(specialize_java_type_preserving_optionality(
            inner, crate::types::without_nullable(specialized),
        ));
    }
    match (solved, specialized) {
        (JavaType::Array(solved), JavaType::Array(specialized)) => JavaType::Array(Box::new(
            specialize_java_type_preserving_optionality(solved, specialized),
        )),
        (
            JavaType::Named {
                name: solved_name,
                args: solved_args,
            },
            JavaType::Named {
                name: specialized_name,
                args: specialized_args,
            },
        ) if crate::facts::external_type_name_matches(solved_name, specialized_name)
            && solved_args.len() == specialized_args.len() =>
        {
            JavaType::Named {
                name: specialized_name.clone(),
                args: solved_args
                    .iter()
                    .zip(specialized_args)
                    .map(|(solved, specialized)| {
                        specialize_java_type_preserving_optionality(solved, specialized)
                    })
                    .collect(),
            }
        }
        (
            JavaType::Wildcard(Some(crate::java_ir::WildcardBound::Extends(solved))),
            JavaType::Wildcard(Some(crate::java_ir::WildcardBound::Extends(specialized))),
        ) => JavaType::Wildcard(Some(crate::java_ir::WildcardBound::Extends(Box::new(
            specialize_java_type_preserving_optionality(solved, specialized),
        )))),
        (
            JavaType::Wildcard(Some(crate::java_ir::WildcardBound::Super(solved))),
            JavaType::Wildcard(Some(crate::java_ir::WildcardBound::Super(specialized))),
        ) => JavaType::Wildcard(Some(crate::java_ir::WildcardBound::Super(Box::new(
            specialize_java_type_preserving_optionality(solved, specialized),
        )))),
        (JavaType::Intersection(solved), JavaType::Intersection(specialized))
            if solved.len() == specialized.len() => JavaType::Intersection(
                solved.iter().zip(specialized)
                    .map(|(solved, specialized)|
                        specialize_java_type_preserving_optionality(solved, specialized))
                    .collect(),
            ),
        _ => specialized.clone(),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DispatchProjectionPolicy {
    dispatch: DispatchShape,
    ownership: Option<OwnershipShape>,
    view: Option<ViewShape>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexedElementProjectionPolicy {
    element_ty: JavaType,
    ownership: OwnershipShape,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SequenceElementProjectionPolicy {
    element_ty: Option<JavaType>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShapeProjectionCapabilityPolicy {
    value_semantics: bool,
    sequence_element: Option<JavaType>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EscapingRoleDispatchPolicy {
    projected_dispatch: DispatchShape,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DispatchRequirementProjectionRole {
    Param,
    Return,
    Storage,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DispatchRequirementProjectionPolicy {
    role: DispatchRequirementProjectionRole,
    requirement: DispatchRequirementKind,
    projected_dispatch: Option<DispatchShape>,
}

impl DispatchProjectionPolicy {
    pub(crate) fn new(
        dispatch: DispatchShape,
        ownership: Option<OwnershipShape>,
        view: Option<ViewShape>,
    ) -> Self {
        Self {
            dispatch,
            ownership,
            view,
        }
    }

    pub(crate) fn dispatch(&self) -> &DispatchShape {
        &self.dispatch
    }

    pub(crate) fn ownership(&self) -> Option<OwnershipShape> {
        self.ownership
    }

    pub(crate) fn view(&self) -> Option<&ViewShape> {
        self.view.as_ref()
    }
}

impl IndexedElementProjectionPolicy {
    pub fn new(element_ty: JavaType, ownership: OwnershipShape) -> Self {
        Self {
            element_ty,
            ownership,
        }
    }

    pub fn element_ty(&self) -> &JavaType {
        &self.element_ty
    }

    pub fn into_element_ty(self) -> JavaType {
        self.element_ty
    }

    pub fn ownership(&self) -> OwnershipShape {
        self.ownership
    }
}

impl SequenceElementProjectionPolicy {
    pub fn new(element_ty: Option<JavaType>) -> Self {
        Self { element_ty }
    }

    pub fn element_ty(&self) -> Option<&JavaType> {
        self.element_ty.as_ref()
    }

    pub fn into_element_ty(self) -> Option<JavaType> {
        self.element_ty
    }
}

impl ShapeProjectionCapabilityPolicy {
    pub fn new(value_semantics: bool, sequence_element: Option<JavaType>) -> Self {
        Self {
            value_semantics,
            sequence_element,
        }
    }

    pub fn value_semantics(&self) -> bool {
        self.value_semantics
    }

    pub fn sequence_element(&self) -> Option<&JavaType> {
        self.sequence_element.as_ref()
    }

    pub fn into_sequence_element(self) -> Option<JavaType> {
        self.sequence_element
    }
}

impl EscapingRoleDispatchPolicy {
    pub fn new(projected_dispatch: DispatchShape) -> Self {
        Self { projected_dispatch }
    }

    pub fn projected_dispatch(&self) -> &DispatchShape {
        &self.projected_dispatch
    }

    pub fn into_projected_dispatch(self) -> DispatchShape {
        self.projected_dispatch
    }
}

impl DispatchRequirementProjectionPolicy {
    pub fn new(
        role: DispatchRequirementProjectionRole,
        requirement: DispatchRequirementKind,
        projected_dispatch: Option<DispatchShape>,
    ) -> Self {
        Self {
            role,
            requirement,
            projected_dispatch,
        }
    }

    pub fn role(&self) -> DispatchRequirementProjectionRole {
        self.role
    }

    pub fn requirement(&self) -> DispatchRequirementKind {
        self.requirement
    }

    pub fn projected_dispatch(&self) -> Option<&DispatchShape> {
        self.projected_dispatch.as_ref()
    }

    pub fn into_projected_dispatch(self) -> Option<DispatchShape> {
        self.projected_dispatch
    }
}

pub fn shape_projection_capability_policy_with_effective_facts(
    java_ty: &JavaType,
    facts: &EffectiveFacts,
) -> ShapeProjectionCapabilityPolicy {
    ShapeProjectionCapabilityPolicy::new(
        facts.is_copy_type(java_ty),
        facts.sequence_element_type_for(java_ty),
    )
}

pub fn value_shape_for_java_type(
    representations: &RepresentationPlan,
    java_ty: JavaType,
) -> RustSlotShape {
    if representations.world_plan().is_jvm() && crate::execution_world::is_java_reference(&java_ty) { return representations.project_world_slot(&RustSlotShape::for_storage(java_ty.clone())); }

    let mut shape = RustSlotShape::conservative(java_ty.clone());
    let dispatch = if java_type_is_erased_object_boundary(&java_ty) {
        DispatchShape::ErasedObject
    } else {
        dispatch_for_java_type_or_optional_element(representations, &java_ty)
    };
    apply_dispatch_projection(&mut shape, dispatch);
    shape
}

pub fn project_java_value_shape(
    representations: Option<&RepresentationPlan>,
    java_ty: JavaType,
) -> RustSlotShape {
    if let Some(representations) = representations {
        return value_shape_for_java_type(representations, java_ty);
    }
    let mut shape = RustSlotShape::conservative(java_ty);
    if java_type_is_erased_object_boundary(&shape.java_ty)
        || (matches!(shape.java_ty, JavaType::Unknown(_) | JavaType::Wildcard(_))
            && !java_type_is_known_platform_facade(&shape.java_ty))
    {
        apply_dispatch_projection(&mut shape, DispatchShape::ErasedObject);
    }
    shape
}

/// Checked cursors transfer owned Java references, preserving the physical
/// child carrier of the source allocation rather than a nominal borrowed view.
pub(crate) fn retained_iteration_element_shape(
    parent: &RustSlotShape,
    facts: &FactSet,
    representations: Option<&RepresentationPlan>,
) -> Option<RustSlotShape> {
    let element = crate::call_plan::retained_native_iteration_element_type(parent, facts)?;
    // A cursor reads a covariant slot as its upper bound, not as an erased
    // existential. Keep solver-added nullability around that read domain.
    // Contravariant/unbounded wildcards remain governed by generic_read_type.
    let element = crate::types::generic_read_type_preserving_optional(&element);
    let mut shape = project_java_value_shape(representations, element);
    shape.ownership = if shape.capabilities().is_copy() {
        OwnershipShape::CopyValue
    } else {
        OwnershipShape::Owned
    };
    shape.inherit_native_collection_child(parent, 0);
    Some(shape)
}

pub(crate) fn java_type_is_erased_object_boundary(java_ty: &JavaType) -> bool {
    if let JavaType::Nullable(inner) = java_ty {
        return java_type_is_erased_object_boundary(inner);
    }
    matches!(
        java_ty,
        JavaType::Named { name, .. } | JavaType::Unknown(name)
            if matches!(crate::stdlib::canonical_external_receiver_type_key(name).as_str(),
                "Object" | "java.lang.Object")
    ) || matches!(java_ty, JavaType::Wildcard(_))
}

fn java_type_is_known_platform_facade(java_ty: &JavaType) -> bool {
    if let JavaType::Nullable(inner) = java_ty {
        return java_type_is_known_platform_facade(inner);
    }
    // Some Java interfaces are deliberately represented by concrete generic
    // Rust carriers (for example `Future<T>`).  Their representation-plan
    // entry may still describe the Java interface hierarchy as erased, but
    // that must not erase the selected facade ABI at value boundaries.
    if crate::javalibs::generic_facade_interface_erases_to_named_rust_type(java_ty) {
        return true;
    }
    match java_ty {
        JavaType::Named { name, .. } | JavaType::Unknown(name) => {
            crate::stdlib::is_java_platform_value_carrier_type_name(name)
        }
        _ => false,
    }
}

fn java_type_is_platform_facade_in_plan(
    java_ty: &JavaType,
    representations: &RepresentationPlan,
) -> bool {
    // Most named types here are ordinary source names or generic binders.
    // Only platform names can need the provenance exception; querying the
    // representation catalog first scans its aliases for every missing binder.
    if !java_type_is_known_platform_facade(java_ty) {
        return false;
    }
    let owner = match java_ty {
        JavaType::Named { name, .. } | JavaType::Unknown(name) => Some(name.as_str()),
        _ => None,
    };
    if owner
        .and_then(|name| representations.type_representation(name))
        .is_some_and(|entry| {
            matches!(
                entry.provenance(),
                crate::representation::RepresentationProvenance::ParsedSource
                    | crate::representation::RepresentationProvenance::UserOverride
            )
        })
    {
        return false;
    }
    true
}

pub fn borrowed_string_content_shape() -> RustSlotShape {
    let mut shape = RustSlotShape::conservative(JavaType::String);
    apply_borrowed_string_content_projection(&mut shape);
    shape
}

pub fn storage_shape(java_ty: JavaType) -> RustSlotShape {
    RustSlotShape::for_storage(java_ty)
}

pub fn storage_arg_shape_with_effective_facts(
    java_ty: JavaType,
    facts: &EffectiveFacts<'_>,
) -> RustSlotShape {
    let java_ty = crate::types::generic_read_type_preserving_optional(&java_ty);
    let mut shape = RustSlotShape::for_storage(java_ty.clone());
    if crate::javalibs::generic_facade_interface_erases_to_named_rust_type(&java_ty) {
        apply_required_dispatch(&mut shape, DispatchShape::Concrete);
        apply_required_view(&mut shape, ViewShape::Native);
        return shape;
    }
    if let Some(HierarchyStrategy::DynTrait { trait_name }) =
        facts.object_representation_override_strategy_for(&java_ty)
    {
        apply_required_dispatch(
            &mut shape,
            DispatchShape::BoxedDynTrait {
                trait_name: trait_name.clone(),
            },
        );
        return shape;
    }
    if let JavaType::Named { name, .. } = &java_ty
        && facts.object_safe_trait_fact_for_name(name) == Some(true)
    {
        apply_required_dispatch(
            &mut shape,
            DispatchShape::BoxedDynTrait {
                trait_name: name.clone(),
            },
        );
        return shape;
    }
    if matches!(
        facts.object_representation_override_strategy_for(&java_ty),
        Some(HierarchyStrategy::ErasedObject)
    ) && !facts.is_final_type(&java_ty)
        && !crate::javalibs::generic_facade_interface_erases_to_named_rust_type(&java_ty)
        || java_type_is_erased_object_storage(&java_ty) && !facts.is_final_type(&java_ty)
    {
        apply_required_dispatch(&mut shape, DispatchShape::ErasedObject);
    }
    shape
}

pub fn rust_slot_shape_from_facade_arg_slot(
    slot: &FacadeSlot,
    java_ty: JavaType,
    facts: &EffectiveFacts<'_>,
) -> RustSlotShape {
    match slot {
        FacadeSlot::Optional(inner) => {
            if let Some(element_ty) = optional_element_type(&java_ty) {
                let mut shape = rust_slot_shape_from_facade_arg_slot(inner, element_ty, facts);
                shape.java_ty = java_ty;
                return shape;
            }
            let mut shape = rust_slot_shape_from_facade_arg_slot(
                inner,
                optional_java_type(java_ty.clone()),
                facts,
            );
            shape.java_ty = optional_java_type(java_ty);
            shape
        }
        FacadeSlot::BorrowedCarrier => {
            // Only a provisional logical view: call argument lowering retains
            // the actual solved physical carrier before borrowing it.
            let mut shape = RustSlotShape::conservative(java_ty);
            shape.ownership = OwnershipShape::SharedBorrow;
            shape.borrow_target = crate::slot_shape::BorrowTarget::Carrier;
            shape
        }
        FacadeSlot::Borrowed => {
            let mut shape = RustSlotShape::conservative(java_ty.clone());
            if java_ty == JavaType::String {
                apply_borrowed_string_content_projection(&mut shape);
            } else if matches!(java_ty, JavaType::Array(_)) {
                apply_borrowed_sequence_content_projection(&mut shape);
            } else if !matches!(java_ty, JavaType::Primitive(_) | JavaType::Void) {
                shape.ownership = OwnershipShape::SharedBorrow;
            }
            shape
        }
        FacadeSlot::MutBorrowed => {
            let mut shape = RustSlotShape::conservative(java_ty);
            if !matches!(shape.java_ty, JavaType::Primitive(_) | JavaType::Void) {
                shape.ownership = OwnershipShape::MutableBorrow;
                shape.mutability = MutabilityShape::Mutable;
            }
            shape
        }
        FacadeSlot::Slice(inner) => {
            let shape_ty = optional_element_type(&java_ty).unwrap_or(java_ty);
            let mut shape = RustSlotShape::conservative(shape_ty);
            apply_borrowed_sequence_content_projection(&mut shape);
            if inner.contains_mut_borrow() {
                shape.ownership = OwnershipShape::MutableBorrow;
                shape.mutability = MutabilityShape::Mutable;
            }
            shape
        }
        FacadeSlot::Owned
        | FacadeSlot::Index
        | FacadeSlot::DynTrait(_)
        | FacadeSlot::CrateHandle(_) => storage_arg_shape_with_effective_facts(java_ty, facts),
    }
}

pub fn java_type_is_erased_object_storage(java_ty: &JavaType) -> bool {
    matches!(
        java_ty,
        JavaType::Named { name, args }
            if args.is_empty()
                && matches!(crate::stdlib::canonical_external_receiver_type_key(name).as_str(), "Object" | "java.lang.Object")
    )
}

pub fn value_shape(java_ty: JavaType) -> RustSlotShape {
    RustSlotShape::conservative(java_ty)
}

pub fn owned_string_value_shape() -> RustSlotShape {
    RustSlotShape::conservative(JavaType::String)
}

pub fn string_split_array_value_shape() -> RustSlotShape {
    // String.split returns a Java reference array, not a List.  Use the
    // storage shape so its already-nullable element carrier agrees with the
    // `java_string_split` runtime ABI (`Vec<Option<String>>`).  Describing the
    // result as `List<String>` makes destination-slot lowering widen every
    // element a second time into `Option<Option<String>>`.
    RustSlotShape::for_storage(JavaType::Array(Box::new(JavaType::String)))
}

pub(crate) fn apply_borrowed_string_content_projection(shape: &mut RustSlotShape) {
    apply_required_dispatch(shape, DispatchShape::Concrete);
    apply_required_ownership(shape, OwnershipShape::SharedBorrow);
    apply_required_view(shape, ViewShape::Str);
}

pub(crate) fn apply_borrowed_sequence_content_projection(shape: &mut RustSlotShape) {
    apply_required_ownership(shape, OwnershipShape::SharedBorrow);
    apply_required_view(shape, ViewShape::Slice);
}

pub fn borrowed_sequence_element_shape(element_ty: JavaType) -> RustSlotShape {
    let mut shape = RustSlotShape::conservative(element_ty);
    apply_borrowed_sequence_element_projection(&mut shape);
    if matches!(shape.java_ty, JavaType::Array(_)) {
        apply_required_view(&mut shape, ViewShape::Slice);
    }
    shape
}

pub fn shape_is_erased_object_boundary(shape: &RustSlotShape) -> bool {
    matches!(shape.dispatch, DispatchShape::ErasedObject)
        || matches!(shape.view, ViewShape::ErasedObjectView)
        || shape.optional_element_type().is_some_and(|element_ty| {
            matches!(element_ty, JavaType::Named { name, .. } | JavaType::Unknown(name)
                if name == "Object" || name == "java.lang.Object")
        })
}

pub fn shape_is_concrete_native(shape: &RustSlotShape) -> bool {
    matches!(shape.dispatch, DispatchShape::Concrete) && matches!(shape.view, ViewShape::Native)
}

pub fn shape_is_owned_non_erased(shape: &RustSlotShape) -> bool {
    shape.ownership == OwnershipShape::Owned && !shape_is_erased_object_boundary(shape)
}

pub fn shape_is_borrowed_string_content(shape: &RustSlotShape) -> bool {
    shape.java_ty == JavaType::String
        && shape.ownership == OwnershipShape::SharedBorrow
        && shape.view == ViewShape::Str
}

pub fn shape_is_owned(shape: &RustSlotShape) -> bool {
    shape.ownership == OwnershipShape::Owned
}

/// Recover an owned collection payload without discarding its equality ABI.
/// A semantic hash view is a physical carrier, not a borrowed projection.
pub(crate) fn apply_owned_collection_value_projection(shape: &mut RustSlotShape) {
    shape.ownership = OwnershipShape::Owned;
    if shape.view != ViewShape::JavaSemanticHash {
        shape.view = ViewShape::Native;
    }
}

pub(crate) fn apply_borrowed_sequence_element_projection(shape: &mut RustSlotShape) {
    apply_required_ownership(shape, OwnershipShape::SharedBorrow);
}

pub fn apply_required_ownership(shape: &mut RustSlotShape, ownership: OwnershipShape) {
    shape.ownership = ownership;
}

pub fn apply_required_view(shape: &mut RustSlotShape, view: ViewShape) {
    if let ViewShape::SourceSpliteratorWrite(witness)=&view {
        if let Some(physical)=crate::java_consumer_write::materialize_source_split_requirement(shape,witness){*shape=physical;return;}
    }
    if let ViewShape::NativeConsumerWrite(witness)=&view {
        if let Some(physical)=crate::java_consumer_write::materialize_requirement(shape,witness){*shape=physical;return;}
    }
    if matches!(view,ViewShape::ArrayRootQuery(_)) {
        shape.ownership=OwnershipShape::SharedBorrow;
        shape.borrow_target=crate::slot_shape::BorrowTarget::Carrier;
        shape.dispatch=DispatchShape::Concrete;
    }
    shape.view = view;
}

pub fn apply_required_dispatch(shape: &mut RustSlotShape, dispatch: DispatchShape) {
    apply_dispatch_projection(shape, dispatch);
}

fn apply_dispatch_projection(shape: &mut RustSlotShape, dispatch: DispatchShape) {
    if matches!(dispatch,DispatchShape::JvmReference) {
        shape.dispatch=dispatch;shape.ownership=OwnershipShape::Owned;shape.borrow_target=crate::slot_shape::BorrowTarget::Carrier;shape.view=ViewShape::Native;
        shape.native_allocation=Default::default();shape.nested_native_allocations.clear();shape.nested_collection_views.clear();shape.erased_reference_storage=Default::default();return;
    }

    // An existential view is a use-site slot, not a property of every
    // concrete instantiation of this class propagated by flow constraints.
    if matches!(dispatch,DispatchShape::SourceClassView{..})
        && crate::source_class_views::unbounded_owner(&shape.java_ty).is_none(){return;}
    let policy = dispatch_projection_policy(dispatch);
    shape.dispatch = policy.dispatch().clone();
    if let Some(ownership) = policy.ownership() {
        shape.ownership = ownership;
    }
    if let Some(view) = policy.view() {
        shape.view = view.clone();
    }
}

pub(crate) fn dispatch_projection_policy(dispatch: DispatchShape) -> DispatchProjectionPolicy {
    match dispatch {
        DispatchShape::JvmReference => DispatchProjectionPolicy::new(dispatch,Some(OwnershipShape::Owned),Some(ViewShape::Native)),
        DispatchShape::DynTrait { .. } => DispatchProjectionPolicy::new(
            dispatch,
            Some(OwnershipShape::SharedBorrow),
            Some(ViewShape::DynTraitView),
        ),
        DispatchShape::SourceClassView { .. } | DispatchShape::BoxedDynTrait { .. } | DispatchShape::ReferenceDynTrait { .. } => {
            DispatchProjectionPolicy::new(
                dispatch,
                Some(OwnershipShape::Owned),
                Some(ViewShape::DynTraitView),
            )
        }
        DispatchShape::ClosedEnum { .. } => {
            DispatchProjectionPolicy::new(dispatch, None, Some(ViewShape::EnumView))
        }
        DispatchShape::ErasedObject => DispatchProjectionPolicy::new(
            dispatch,
            Some(OwnershipShape::Owned),
            Some(ViewShape::ErasedObjectView),
        ),
        DispatchShape::Concrete => DispatchProjectionPolicy::new(dispatch, None, None),
    }
}

pub fn storage_shape_for_java_type(
    representations: &RepresentationPlan,
    java_ty: JavaType,
) -> RustSlotShape {
    if representations.world_plan().is_jvm() && crate::execution_world::is_java_reference(&java_ty) { return representations.project_world_slot(&RustSlotShape::for_storage(java_ty.clone())); }

    let mut shape = RustSlotShape::for_storage(java_ty.clone());
    let dispatch = if java_type_is_erased_object_boundary(&java_ty) {
        DispatchShape::ErasedObject
    } else {
        dispatch_for_java_type_or_optional_element(representations, &java_ty)
    };
    apply_dispatch_projection(
        &mut shape,
        escaping_role_dispatch_policy(dispatch).into_projected_dispatch(),
    );
    shape
}

pub fn param_shape_for_java_type(
    representations: &RepresentationPlan,
    java_ty: JavaType,
    is_varargs: bool,
) -> RustSlotShape {
    if representations.world_plan().is_jvm() && crate::execution_world::is_java_reference(&java_ty) { return representations.project_world_slot(&RustSlotShape::for_storage(java_ty.clone())); }

    let mut shape = value_shape_for_java_type(representations, java_ty);
    if is_varargs || matches!(shape.java_ty, JavaType::Array(_)) {
        shape.ownership = OwnershipShape::SharedBorrow;
        shape.view = ViewShape::Slice;
    }
    shape
}

pub fn return_shape_for_java_type(
    representations: &RepresentationPlan,
    java_ty: &JavaType,
) -> Option<RustSlotShape> {
    if representations.world_plan().is_jvm() && crate::execution_world::is_java_reference(java_ty) { return (!matches!(java_ty,JavaType::Void)).then(||representations.project_world_slot(&RustSlotShape::conservative(java_ty.clone()))); }

    if matches!(java_ty, JavaType::Void) {
        None
    } else {
        let mut shape = RustSlotShape::conservative(java_ty.clone());
        let dispatch = if java_type_is_erased_object_boundary(java_ty) {
            DispatchShape::ErasedObject
        } else {
            dispatch_for_java_type_or_optional_element(representations, java_ty)
        };
        apply_dispatch_projection(
            &mut shape,
            escaping_role_dispatch_policy(dispatch).into_projected_dispatch(),
        );
        Some(shape)
    }
}

/// Type-level SOURCE storage obligations, distinct from a native producer's
/// actual return layout. Do not descend into array rows: rectangular arrays
/// retain their separate matrix representation, and Class<T> is metadata.
pub(crate) fn canonical_source_primitive_array_storage_paths(
    java_ty: &JavaType, facts: &FactSet, representations: &RepresentationPlan,
) -> Vec<(Vec<usize>, crate::storage_strategy::StoragePlacement)> {
    fn visit(ty: &JavaType, path: &mut Vec<usize>, facts: &FactSet,
        representations: &RepresentationPlan,
        output: &mut Vec<(Vec<usize>, crate::storage_strategy::StoragePlacement)>)
    {
        if let Some(placement) = representations.canonical_native_primitive_array_allocation(ty) {
            output.push((path.clone(), placement));
            return;
        }
        let parent = crate::types::without_nullable(ty);
        let JavaType::Named { name, args } = parent else { return; };
        let effective = EffectiveFacts::new(facts);
        if effective.parsed_source_controls_native_carrier(parent)
            || !crate::native_operation_backend::default_owner(name, facts) { return; }
        let optional = crate::stdlib::canonical_native_optional_payload_type_with_effective_facts(parent, &effective).is_some();
        for index in 0..args.len() {
            let child = native_protocol_child_java_type(parent, index, &effective)
                .or_else(|| optional.then(|| RustSlotShape::native_child_type_at_path(parent, &[index])).flatten());
            if let Some(child) = child {
                path.push(index);
                visit(&child, path, facts, representations, output);
                path.pop();
            }
        }
    }
    let mut output = Vec::new();
    if !representations.world_plan().is_jvm() {
        visit(java_ty, &mut Vec::new(), facts, representations, &mut output);
    }
    output
}

/// Declare the SOURCE value's planned canonical storage, never attest that an
/// arbitrary native Vec producer already owns this header. READ/WRITE operation
/// carriers keep their selected protocol rather than acquiring payload views.
pub(crate) fn apply_source_primitive_array_storage_policy(
    shape: &mut RustSlotShape, facts: &FactSet, representations: &RepresentationPlan,
) {
    if matches!(shape.view, ViewShape::ReferenceArray | ViewShape::ArrayRootQuery(_)
        | ViewShape::NativeConsumerWrite(_) | ViewShape::SourceSpliteratorWrite(_)) { return; }
    for (path, placement) in canonical_source_primitive_array_storage_paths(&shape.java_ty, facts, representations) {
        shape.require_native_allocation_at(&path, placement);
        if path.is_empty() {
            if shape.view == ViewShape::Slice { shape.view = ViewShape::Native; }
            shape.borrow_target = crate::slot_shape::BorrowTarget::Carrier;
            if shape.ownership == OwnershipShape::MutableBorrow {
                shape.ownership = OwnershipShape::SharedBorrow;
            }
        }
    }
}

pub(crate) fn source_storage_shape_for_java_type(
    representations: &RepresentationPlan, java_ty: JavaType, facts: &FactSet,
) -> RustSlotShape {
    let mut shape = storage_shape_for_java_type(representations, java_ty);
    apply_source_primitive_array_storage_policy(&mut shape, facts, representations);
    shape
}

pub(crate) fn source_param_shape_for_java_type(
    representations: &RepresentationPlan, java_ty: JavaType, is_varargs: bool, facts: &FactSet,
) -> RustSlotShape {
    let canonical = representations.canonical_native_primitive_array_allocation(&java_ty).is_some();
    let mut shape = param_shape_for_java_type(representations, java_ty, is_varargs);
    if canonical { shape.ownership = OwnershipShape::SharedBorrow; }
    apply_source_primitive_array_storage_policy(&mut shape, facts, representations);
    shape
}

pub(crate) fn source_return_shape_for_java_type(
    representations: &RepresentationPlan, java_ty: &JavaType, facts: &FactSet,
) -> Option<RustSlotShape> {
    let mut shape = return_shape_for_java_type(representations, java_ty)?;
    apply_source_primitive_array_storage_policy(&mut shape, facts, representations);
    if representations.canonical_native_primitive_array_allocation(java_ty).is_some() {
        shape.ownership = OwnershipShape::Owned;
    }
    Some(shape)
}

pub(crate) fn dispatch_for_java_type_or_optional_element(
    representations: &RepresentationPlan,
    java_ty: &JavaType,
) -> DispatchShape {
    if representations.world_plan().is_jvm() && crate::execution_world::is_java_reference(java_ty) { return DispatchShape::JvmReference; }

    if let Some(element_ty) = optional_element_type(java_ty) {
        if java_type_is_erased_object_boundary(&element_ty) {
            DispatchShape::ErasedObject
        } else if java_type_is_platform_facade_in_plan(&element_ty, representations) {
            DispatchShape::Concrete
        } else {
            representations.dispatch_for(&element_ty)
        }
    } else if java_type_is_platform_facade_in_plan(java_ty, representations) {
        DispatchShape::Concrete
    } else {
        representations.dispatch_for(java_ty)
    }
}

pub fn escaping_role_dispatch_policy(dispatch: DispatchShape) -> EscapingRoleDispatchPolicy {
    let projected_dispatch = match &dispatch {
        DispatchShape::DynTrait { trait_name } => DispatchShape::BoxedDynTrait {
            trait_name: trait_name.clone(),
        },
        _ => dispatch.clone(),
    };
    EscapingRoleDispatchPolicy::new(projected_dispatch)
}

pub fn dispatch_requirement_projection_policy(
    role: DispatchRequirementProjectionRole,
    source_dispatch: DispatchShape,
    requirement: DispatchRequirementKind,
) -> DispatchRequirementProjectionPolicy {
    let projected_dispatch = match (requirement, role) {
        (
            DispatchRequirementKind::NeedsOwnedPolymorphicStorage,
            DispatchRequirementProjectionRole::Storage | DispatchRequirementProjectionRole::Return,
        ) => Some(escaping_role_dispatch_policy(source_dispatch.clone()).into_projected_dispatch()),
        (
            DispatchRequirementKind::NeedsBorrowedTraitView,
            DispatchRequirementProjectionRole::Param,
        ) => Some(source_dispatch.clone()),
        (DispatchRequirementKind::NeedsUnknownRuntimeObject, _) => {
            Some(DispatchShape::ErasedObject)
        }
        // Rejecting a *trait object* does not require erasing to `Box<dyn Any>`:
        // a concrete type is not a trait object to begin with. Erasing a
        // concrete receiver produced `Box<dyn Any>` bindings whose every method
        // call then failed to compile, which was the largest error class in the
        // corpora. Keep concrete receivers concrete and erase only genuinely
        // polymorphic ones.
        (DispatchRequirementKind::RejectTraitObject, _) => Some(match source_dispatch {
            DispatchShape::Concrete => DispatchShape::Concrete,
            _ => DispatchShape::ErasedObject,
        }),
        _ => None,
    };
    DispatchRequirementProjectionPolicy::new(role, requirement, projected_dispatch)
}

pub fn iteration_element_shape(element_ty: JavaType, facts: &FactSet) -> RustSlotShape {
    let effective_facts = EffectiveFacts::new(facts);
    iteration_element_shape_with_effective_facts(element_ty, &effective_facts)
}

pub fn iteration_element_shape_with_effective_facts(
    element_ty: JavaType,
    facts: &EffectiveFacts,
) -> RustSlotShape {
    let policy = iteration_element_projection_policy_with_effective_facts(element_ty, facts);
    let ownership = policy.ownership();
    let mut shape = RustSlotShape::conservative(policy.into_element_ty());
    shape.ownership = ownership;
    shape
}

pub fn indexed_read_shape_with_facts(
    array_shape: &RustSlotShape,
    facts: &FactSet,
) -> RustSlotShape {
    let effective_facts = EffectiveFacts::new(facts);
    indexed_read_shape_with_effective_facts(array_shape, &effective_facts)
}

pub(crate) fn indexed_read_shape_for_access_with_representations(
    array: &RustSlotShape,
    facts: &FactSet,
    representations: &RepresentationPlan,
) -> Option<RustSlotShape> {
    let mut shape = indexed_read_shape_for_access_with_facts(array, facts)?;
    apply_indexed_storage_dispatch(array, &mut shape, representations);
    Some(shape)
}

pub fn indexed_read_shape_for_access_with_facts(
    array_shape: &RustSlotShape,
    facts: &FactSet,
) -> Option<RustSlotShape> {
    let effective_facts = EffectiveFacts::new(facts);
    indexed_read_shape_for_access_with_effective_facts(array_shape, &effective_facts)
}

pub fn indexed_read_shape_for_access_with_effective_facts(
    array_shape: &RustSlotShape,
    facts: &EffectiveFacts,
) -> Option<RustSlotShape> {
    if sequence_element_projection_policy_with_effective_facts(&array_shape.java_ty, facts)
        .element_ty()
        .is_some()
    {
        return Some(indexed_read_shape_with_effective_facts(array_shape, facts));
    }

    let inner_ty = optional_element_type(&array_shape.java_ty)?;
    if sequence_element_projection_policy_with_effective_facts(&inner_ty, facts)
        .element_ty()
        .is_none()
    {
        return None;
    }
    let mut inner_shape = array_shape.clone();
    inner_shape.java_ty = inner_ty;
    Some(indexed_read_shape_with_effective_facts(&inner_shape, facts))
}

pub fn indexed_read_shape_with_effective_facts(
    array_shape: &RustSlotShape,
    facts: &EffectiveFacts,
) -> RustSlotShape {
    let element_ty =
        sequence_element_projection_policy_with_effective_facts(&array_shape.java_ty, facts)
            .into_element_ty()
            .unwrap_or_else(|| JavaType::Unknown("array_access".to_string()));
    let policy = indexed_element_projection_policy_with_effective_facts(
        element_ty,
        array_shape.ownership,
        &array_shape.view,
        facts,
    );
    let ownership = policy.ownership();
    let mut element_shape =
        indexed_storage_shape_with_effective_facts(policy.into_element_ty(), facts);
    element_shape.ownership = ownership;
    element_shape.inherit_native_collection_child(array_shape, 0);
    if element_shape.native_allocation.shared() {
        element_shape.view = ViewShape::Native;
    } else if matches!(element_shape.java_ty, JavaType::Array(_)) {
        apply_required_view(&mut element_shape, ViewShape::Slice);
    }
    // Reference-array storage is `Vec<Option<T>>`, including when the array
    // receiver itself is non-null. Keep that carrier in the read shape so
    // argument lowering can project `Option<&T>` rather than borrow an
    // `Option<T>` container as though it were a `T`.
    element_shape.java_ty =
        array_storage_element_java_type(&array_shape.java_ty, element_shape.java_ty);

    if array_shape.native_allocation.shared()
        && !matches!(ownership, OwnershipShape::CopyValue)
        && (element_shape.native_allocation.shared()
            || !matches!(
                optional_element_type(&element_shape.java_ty)
                    .unwrap_or_else(|| element_shape.java_ty.clone()),
                JavaType::Array(_)
            ))
    {
        // A reference into a Ref/MutexGuard cannot escape the checked-read
        // block. Java copies the stored reference value, not the array.
        element_shape.ownership = OwnershipShape::Owned;
    }

    element_shape
}

pub fn indexed_element_projection_policy_with_effective_facts(
    element_ty: JavaType,
    _container_ownership: OwnershipShape,
    _container_view: &ViewShape,
    facts: &EffectiveFacts,
) -> IndexedElementProjectionPolicy {
    let capability = shape_projection_capability_policy_with_effective_facts(&element_ty, facts);
    let projected_ownership = if capability.value_semantics() {
        OwnershipShape::CopyValue
    } else {
        OwnershipShape::SharedBorrow
    };
    IndexedElementProjectionPolicy::new(element_ty, projected_ownership)
}

pub fn iteration_element_projection_policy_with_effective_facts(
    element_ty: JavaType,
    facts: &EffectiveFacts,
) -> IndexedElementProjectionPolicy {
    let capability = shape_projection_capability_policy_with_effective_facts(&element_ty, facts);
    let projected_ownership = if capability.value_semantics() {
        RustSlotShape::conservative(element_ty.clone()).ownership
    } else {
        OwnershipShape::SharedBorrow
    };
    IndexedElementProjectionPolicy::new(element_ty, projected_ownership)
}

pub fn indexed_assignment_shape_with_facts(
    array_shape: &RustSlotShape,
    facts: &FactSet,
) -> Option<RustSlotShape> {
    let effective_facts = EffectiveFacts::new(facts);
    indexed_assignment_shape_with_effective_facts(array_shape, &effective_facts)
}

pub(crate) fn indexed_assignment_shape_with_representations(
    array:&RustSlotShape,facts:&FactSet,representations:&RepresentationPlan,
)->Option<RustSlotShape>{
    let mut child=indexed_assignment_shape_with_facts(array,facts)?;
    apply_indexed_storage_dispatch(array, &mut child, representations);
    Some(child)
}

fn apply_indexed_storage_dispatch(
    array: &RustSlotShape,
    element: &mut RustSlotShape,
    representations: &RepresentationPlan,
) {
    apply_source_interface_reference_dispatch(element, representations);
    if matches!(crate::types::without_nullable(&array.java_ty), JavaType::Array(_))
        && let dispatch @ DispatchShape::ClosedEnum { .. } =
            representations.dispatch_for(crate::types::without_nullable(&element.java_ty))
    {
        // Array storage already contains the owning hierarchy carrier. A read
        // copies that reference without projecting or rewrapping its payload.
        element.dispatch = dispatch;
        element.borrow_target = crate::slot_shape::BorrowTarget::Carrier;
    }
}

pub fn indexed_assignment_shape_with_effective_facts(
    array_shape: &RustSlotShape,
    facts: &EffectiveFacts,
) -> Option<RustSlotShape> {
    let container_ty =
        optional_element_type(&array_shape.java_ty).unwrap_or_else(|| array_shape.java_ty.clone());
    sequence_element_projection_policy_with_effective_facts(&container_ty, facts)
        .into_element_ty()
        .map(|element| {
            let mut shape = indexed_storage_shape_with_effective_facts(
                array_storage_element_java_type(&container_ty, element),
                facts,
            );
            shape.inherit_native_collection_child(array_shape, 0);
            shape
        })
}

/// Indexed slots must describe the carrier actually stored in the array.
/// In particular Object is already erased; Concrete would erase its Option
/// container again instead of copying the stored nullable object reference.
fn indexed_storage_shape_with_effective_facts(
    java_ty: JavaType,
    facts: &EffectiveFacts<'_>,
) -> RustSlotShape {
    let payload = optional_element_type(&java_ty).unwrap_or_else(|| java_ty.clone());
    let mut shape = RustSlotShape::for_storage(java_ty);
    if java_type_is_erased_object_storage(&payload)
        && !facts.parsed_source_controls_native_carrier(&payload)
    {
        let storage = storage_arg_shape_with_effective_facts(payload, facts);
        shape.dispatch = storage.dispatch;
        shape.view = storage.view;
    }
    shape
}

pub(crate) fn array_storage_element_java_type(
    container_ty: &JavaType,
    element_ty: JavaType,
) -> JavaType {
    let optional_container = optional_element_type(container_ty);
    let container_ty = optional_container.as_ref().unwrap_or(container_ty);
    if matches!(container_ty, JavaType::Array(_))
        && java_array_element_needs_nullable_storage(&element_ty)
    {
        optional_java_type(element_ty)
    } else {
        element_ty
    }
}

/// Java reference-array reads may produce null, including a partially
/// allocated row. This value-domain fact is separate from the selected Rust
/// backend's physical element storage policy below.
pub(crate) fn reference_array_read_may_be_null(array_ty: &JavaType) -> bool {
    let inner = optional_element_type(array_ty);
    let array_ty = inner.as_ref().unwrap_or(array_ty);
    matches!(array_ty, JavaType::Array(element) if !matches!(element.as_ref(), JavaType::Primitive(_) | JavaType::Void))
}

pub(crate) fn java_array_element_needs_nullable_storage(element_ty: &JavaType) -> bool {
    !matches!(
        element_ty,
        JavaType::Primitive(_) | JavaType::Void | JavaType::Array(_) | JavaType::Nullable(_)
    ) && optional_element_type(element_ty).is_none()
}

pub fn sequence_element_projection_policy_with_effective_facts(
    java_ty: &JavaType,
    facts: &EffectiveFacts,
) -> SequenceElementProjectionPolicy {
    let capability = shape_projection_capability_policy_with_effective_facts(java_ty, facts);
    SequenceElementProjectionPolicy::new(capability.into_sequence_element())
}

#[cfg(test)]
mod tests {
    // Test-only physical storage notation; Java source parsing has no Nullable alias.
    fn storage_type(text: &str) -> crate::java_ir::JavaType {
        fn project(ty: crate::java_ir::JavaType) -> crate::java_ir::JavaType {
            use crate::java_ir::{JavaType, WildcardBound};
            match ty {
                JavaType::Named { name, mut args } if name == "Nullable" && args.len() == 1 =>
                    crate::types::nullable_java_type(project(args.remove(0))),
                JavaType::Named { name, args } => JavaType::Named {
                    name, args: args.into_iter().map(project).collect(),
                },
                JavaType::Array(inner) => JavaType::Array(Box::new(project(*inner))),
                JavaType::Intersection(parts) => JavaType::Intersection(parts.into_iter().map(project).collect()),
                JavaType::Wildcard(Some(WildcardBound::Extends(inner))) =>
                    JavaType::Wildcard(Some(WildcardBound::Extends(Box::new(project(*inner))))),
                JavaType::Wildcard(Some(WildcardBound::Super(inner))) =>
                    JavaType::Wildcard(Some(WildcardBound::Super(Box::new(project(*inner))))),
                other => other,
            }
        }
        project(crate::parser::parse_hierarchy_type(text))
    }

    #[test]
    fn nullable_stage0_specialization_replays_null_shells_without_retagging_java_optional() {
        use super::*;
        let parse = storage_type;
        let nullable = crate::types::nullable_java_type;
        let nominal_child = parse("java.util.Optional<T>");
        let nominal = JavaType::Named { name: "Holder".into(), args: vec![nominal_child.clone()] };
        let physical = nullable(JavaType::Named {
            name: "Holder".into(), args: vec![nullable(nominal_child)],
        });
        let mut shape = RustSlotShape::for_storage(physical);
        shape.retain_nominal_java_type(&nominal);
        let placement = crate::storage_strategy::StoragePlacement::new(true, true, false);
        shape.require_native_allocation_at(&[0], placement);
        let selected = parse("Holder<java.util.Optional<Packet>>");
        let specialized = specialize_nominal_slot_shape_java_type(&shape, &selected);
        assert_eq!(specialized.java_ty, nullable(JavaType::Named {
            name: "Holder".into(), args: vec![nullable(parse("java.util.Optional<Packet>"))],
        }));
        assert_eq!(specialized.nominal_java_type(), &selected);
        assert_eq!(specialized.nested_native_allocations, shape.nested_native_allocations);
        assert!(has_synthetic_outer_optional(&specialized));
        assert_eq!(nullable_callback_result_shape(&specialized), specialized);
    }

    #[test]
    fn generic_stream_null_optional_result_retains_genuine_inner_optional() {
        use super::*;
        let parse = storage_type;
        let genuine = RustSlotShape::for_storage(parse("java.util.Optional<Value>"));
        let nullable = nullable_callback_result_shape(&genuine);
        assert_eq!(nullable.java_ty, parse("Nullable<java.util.Optional<Value>>"));
        assert_eq!(nullable.nominal_java_type(), genuine.nominal_java_type());
        assert_eq!(nullable_callback_result_shape(&nullable), nullable);
        let selected = specialize_nominal_slot_shape_java_type(&nullable, &parse("java.util.Optional<Other>"));
        assert_eq!(selected.java_ty, parse("Nullable<java.util.Optional<Other>>"));
        assert_eq!(selected.nominal_java_type(), &parse("java.util.Optional<Other>"));
        let mut nested = RustSlotShape::for_storage(parse("java.util.Optional<Supplier<Nullable<Value>>>"));
        nested.retain_nominal_java_type(&parse("java.util.Optional<Supplier<Value>>"));
        assert!(!has_synthetic_outer_optional(&nested), "a nullable nested result does not make the outer Optional reference null");
    }

    #[test]
    fn native_wildcard_reads_render_the_qualified_header_and_keep_source_authority() {
        use super::*;
        let facts = crate::stdlib::rust_stdlib_signature_facts();
        let effective = EffectiveFacts::new(&facts);
        for source in ["Iterable<?>", "Iterable<? super String>"] {
            let ty = crate::parser::parse_type(source);
            let child = native_protocol_child_java_type(&ty, 0, &effective).unwrap();
            assert_eq!(child, crate::parser::parse_type("java.lang.Object"));
            let mut slot = RustSlotShape::for_storage(ty);
            slot.require_native_allocation_at(&[0], crate::storage_strategy::StoragePlacement::new(true, false, true));
            let rendered = crate::slot_render::rust_type_for_slot_with_effective_facts(&slot, &effective);
            assert_eq!(crate::emit::emit_type(&rendered), "Iterable<JavaSyncErasedReference>");
        }
        let source = crate::parser::parse_type("SourceOwner<?>");
        assert!(native_protocol_child_java_type(&source, 0, &effective).is_none());
        let child = native_contract_path_java_type(&source, &[0], &effective).unwrap();
        assert!(matches!(child, JavaType::Wildcard(None)));
        assert!(!effective.native_shared_reference_carrier(&child));
        let parsed = crate::parser::parse_java_source("class Iterable<T> { T value; }");
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        let semantic = crate::semantic_analysis::analyze_program(&resolved.program, &resolved.facts, &facts);
        assert!(native_protocol_child_java_type(&crate::parser::parse_type("Iterable<?>"), 0,
            &EffectiveFacts::new(&semantic.facts)).is_none());
    }

    #[test]
    fn source_method_contract_specialization_keeps_binding_and_nested_view_evidence() {
        use crate::binding_id::{BindingId, BindingKind};
        use crate::java_ir::Member;
        use crate::signature::{LocalPlan, MethodSignaturePlan, ParamPlan, ReceiverPlan};
        let parse = storage_type;
        let parsed = crate::parser::parse_java_source(
            "class Frame<A> { A echo(A input) { List<Set<A>> local = null; return input; } }",
        );
        let Member::Method(method) = &parsed.program.types[0].members[0] else {
            panic!("method");
        };
        let value = super::RustSlotShape::for_storage(parse("Nullable<A>"));
        let mut nested = super::RustSlotShape::for_storage(parse("List<Nullable<Set<A>>>"));
        nested
            .nested_collection_views
            .push((parse("Set<A>"), super::ViewShape::JavaSemanticHash));
        let binding = BindingId::new(BindingKind::Local, "local", 9);
        let signature = MethodSignaturePlan::new(
            vec![ParamPlan::new(
                "input".into(),
                parse("A"),
                false,
                value.clone(),
                true,
            )],
            Some(value),
            vec![
                LocalPlan::new(
                    binding.clone(),
                    "local".into(),
                    parse("List<Set<A>>"),
                    nested,
                    true,
                )
                .with_proven_non_null(true),
            ],
            ReceiverPlan::Mutable,
        );
        let bindings = std::collections::HashMap::from([("A".into(), parse("String"))]);
        let actual = super::specialize_source_method_signature(
            &signature,
            method,
            &bindings,
            &super::RepresentationPlan::default(),
        );
        assert_eq!(actual.params()[0].java_ty(), &parse("String"));
        assert_eq!(
            actual.params()[0].shape().java_ty,
            parse("Nullable<String>")
        );
        assert!(actual.params()[0].binding_mutable());
        assert_eq!(
            actual.return_shape().unwrap().java_ty,
            parse("Nullable<String>")
        );
        let local = &actual.locals()[0];
        assert_eq!(local.binding(), &binding);
        assert!(local.proven_non_null() && local.binding_mutable());
        assert_eq!(local.java_ty(), &parse("List<Set<String>>"));
        assert_eq!(local.shape().java_ty, parse("List<Nullable<Set<String>>>"));
        assert_eq!(
            local.shape().nested_collection_views,
            vec![(parse("Set<String>"), super::ViewShape::JavaSemanticHash)]
        );
        assert_eq!(actual.receiver(), ReceiverPlan::Mutable);
        assert_eq!(
            signature.return_shape().unwrap().java_ty,
            parse("Nullable<A>")
        );
    }

    #[test]
    fn source_method_contract_specialization_respects_method_binder_shadowing() {
        use crate::java_ir::Member;
        use crate::signature::{MethodSignaturePlan, ParamPlan, ReceiverPlan};
        let parse = storage_type;
        let parsed = crate::parser::parse_java_source(
            "class Shadow<A> { <A> A same(A input) { return input; } }",
        );
        let Member::Method(method) = &parsed.program.types[0].members[0] else {
            panic!("method");
        };
        let value = super::RustSlotShape::for_storage(parse("A"));
        let signature = MethodSignaturePlan::new(
            vec![ParamPlan::new(
                "input".into(),
                parse("A"),
                false,
                value.clone(),
                false,
            )],
            Some(value),
            vec![],
            ReceiverPlan::Shared,
        );
        let actual = super::specialize_source_method_signature(
            &signature,
            method,
            &std::collections::HashMap::from([("A".into(), parse("String"))]),
            &super::RepresentationPlan::default(),
        );
        assert_eq!(actual, signature);
    }

    #[test]
    fn nullable_object_boundaries_keep_erased_dispatch() {
        use crate::slot_shape::DispatchShape;
        for name in ["Object", "java.lang.Object"] {
            let object = crate::parser::parse_hierarchy_type(name);
            for java_ty in [object.clone(), crate::types::optional_java_type(object)] {
                assert!(super::java_type_is_erased_object_boundary(&java_ty));
                let shape = super::project_java_value_shape(None, java_ty);
                assert_eq!(shape.dispatch, DispatchShape::ErasedObject);
            }
        }
        for name in ["String", "Future<String>", "List<Object>", "Object[]"] {
            let java_ty =
                crate::types::optional_java_type(crate::parser::parse_hierarchy_type(name));
            assert!(!super::java_type_is_erased_object_boundary(&java_ty));
        }
    }

    #[test]
    fn owned_collection_projection_keeps_semantic_equality_and_child_metadata() {
        use crate::slot_shape::{OwnershipShape, RustSlotShape, ViewShape};
        for view in [
            ViewShape::Native,
            ViewShape::Slice,
            ViewShape::JavaSemanticHash,
        ] {
            let mut shape =
                RustSlotShape::for_storage(crate::parser::parse_hierarchy_type("Set<T>"));
            shape.ownership = OwnershipShape::SharedBorrow;
            shape.view = view.clone();
            shape.nested_collection_views.push((
                crate::parser::parse_hierarchy_type("Set<T>"),
                ViewShape::JavaSemanticHash,
            ));
            let metadata = shape.nested_collection_views.clone();
            super::apply_owned_collection_value_projection(&mut shape);
            assert_eq!(shape.ownership, OwnershipShape::Owned);
            assert_eq!(
                shape.view,
                if view == ViewShape::JavaSemanticHash {
                    view
                } else {
                    ViewShape::Native
                }
            );
            assert_eq!(shape.nested_collection_views, metadata);
        }
    }

    #[test]
    fn retained_row_reads_describe_owned_handles_only_when_the_parent_is_guarded() {
        use crate::{
            facts::FactSet,
            java_ir::JavaType,
            slot_shape::{OwnershipShape, RustSlotShape, ViewShape},
            storage_strategy::StoragePlacement,
        };
        let placement = StoragePlacement::new(true, true, false);
        for guarded in [false, true] {
            for nullable in [false, true] {
                let row = JavaType::Array(Box::new(JavaType::String));
                let row = if nullable {
                    crate::types::optional_java_type(row)
                } else {
                    row
                };
                let mut array = RustSlotShape::for_storage(JavaType::Array(Box::new(row)));
                if guarded {
                    array.native_allocation = placement;
                }
                array.nested_native_allocations = vec![(vec![0], placement)];
                let read =
                    super::indexed_read_shape_for_access_with_facts(&array, &FactSet::default())
                        .unwrap();
                assert_eq!(
                    read.ownership,
                    if guarded {
                        OwnershipShape::Owned
                    } else {
                        OwnershipShape::SharedBorrow
                    }
                );
                assert_eq!(read.view, ViewShape::Native);
                assert_eq!(read.native_allocation, placement);
                assert_eq!(read.optional_element_type().is_some(), nullable);
            }
        }
    }

    #[test]
    fn collection_projection_non_platform_names_do_not_scan_the_representation_catalog() {
        let plan = super::RepresentationPlan::default();
        crate::representation::take_simple_name_catalog_scan_count();
        for name in ["T", "V", "E", "DomainNode"] {
            let ty = super::JavaType::Named {
                name: name.to_string(),
                args: Vec::new(),
            };
            assert!(!super::java_type_is_platform_facade_in_plan(&ty, &plan));
        }
        assert_eq!(
            crate::representation::take_simple_name_catalog_scan_count(),
            0
        );
        let native = super::JavaType::Named {
            name: "Reader".to_string(),
            args: Vec::new(),
        };
        assert!(super::java_type_is_platform_facade_in_plan(&native, &plan));
        assert_eq!(
            crate::representation::take_simple_name_catalog_scan_count(),
            1
        );
    }

    #[test]
    fn reference_cast_preserves_null_but_primitive_unboxing_does_not() {
        let actual =
            super::RustSlotShape::for_storage(super::optional_java_type(super::JavaType::Named {
                name: "Integer".to_string(),
                args: vec![],
            }));
        let mut reference = super::RustSlotShape::for_storage(super::JavaType::Named {
            name: "Object".to_string(),
            args: vec![],
        });
        super::preserve_reference_cast_nullability(&actual, &mut reference);
        assert!(reference.optional_element_type().is_some());
        let mut primitive = super::RustSlotShape::for_storage(super::JavaType::Primitive(
            crate::java_ir::PrimitiveType::Int,
        ));
        super::preserve_reference_cast_nullability(&actual, &mut primitive);
        assert!(primitive.optional_element_type().is_none());
        let null = super::RustSlotShape::for_storage(super::JavaType::Unknown("null".to_string()));
        let mut literal_target = super::RustSlotShape::for_storage(super::JavaType::String);
        super::preserve_reference_cast_nullability(&null, &mut literal_target);
        assert!(literal_target.optional_element_type().is_some());
    }

    use super::*;

    #[test]
    fn resolver_argument_specialization_protects_only_reified_witnesses() {
        let parse = storage_type;
        let mut solved =
            RustSlotShape::for_storage(parse("Nullable<Set<Pair<MethodItem, __JavaWildcard0>>>"));
        solved.ownership = OwnershipShape::MutableBorrow;
        solved.nested_collection_views.push((
            parse("Set<Pair<MethodItem, __JavaWildcard0>>"),
            ViewShape::JavaSemanticHash,
        ));
        let specialized = specialize_resolved_argument_preserving_source_wildcards(
            &solved,
            &parse("Set<Pair<String, ?>>"),
        );
        assert_eq!(
            specialized.java_ty,
            parse("Nullable<Set<Pair<String, __JavaWildcard0>>>")
        );
        assert_eq!(specialized.ownership, OwnershipShape::MutableBorrow);
        assert_eq!(
            specialized.nested_collection_views,
            vec![(
                parse("Set<Pair<String, __JavaWildcard0>>"),
                ViewShape::JavaSemanticHash
            )]
        );
        let array = RustSlotShape::for_storage(parse("Pair<MethodItem, __JavaWildcard0>[]"));
        assert_eq!(
            specialize_resolved_argument_preserving_source_wildcards(
                &array,
                &parse("Pair<String, ?>[]")
            )
            .java_ty,
            parse("Pair<String, __JavaWildcard0>[]")
        );
    }

    #[test]
    fn resolver_argument_specialization_does_not_restore_a_pre_reification_owner() {
        let parse = storage_type;
        let solved = RustSlotShape::for_storage(parse("Model<__JavaWildcard0>"));
        let specialized =
            specialize_resolved_argument_preserving_source_wildcards(&solved, &parse("H"));
        assert_eq!(specialized, solved);
    }

    #[test]
    fn collection_child_slots_inherit_only_relevant_carrier_decisions() {
        let parse = storage_type;
        let mut parent = RustSlotShape::for_storage(parse("List<List<Set<Item>>>"));
        parent
            .nested_collection_views
            .push((parse("Set<Item>"), ViewShape::JavaSemanticHash));
        let mut element = RustSlotShape::for_storage(parse("Set<Item>"));
        element.inherit_nested_collection_views(&parent);
        assert_eq!(element.view, ViewShape::JavaSemanticHash);
        assert!(element.nested_collection_views.is_empty());
        let mut row = RustSlotShape::for_storage(parse("List<Set<Item>>"));
        row.inherit_nested_collection_views(&parent);
        assert_eq!(row.nested_collection_views, parent.nested_collection_views);
        let mut index = RustSlotShape::for_storage(parse("int"));
        index.inherit_nested_collection_views(&parent);
        assert!(index.nested_collection_views.is_empty());
    }

    #[test]
    fn retained_iteration_projects_only_covariant_read_bounds() {
        let parse = storage_type;
        let facts = FactSet::default();
        for (source, expected) in [
            ("Set<? extends T>", "T"),
            ("Set<Nullable<? extends T>>", "Nullable<T>"),
            ("Set<? super T>", "? super T"),
            ("Set<?>", "?"),
        ] {
            let mut parent = RustSlotShape::for_storage(parse(source));
            parent.native_allocation =
                crate::storage_strategy::StoragePlacement::new(true, true, false);
            let element = retained_iteration_element_shape(&parent, &facts, None).unwrap();
            assert_eq!(element.java_ty, parse(expected), "{source}");
            if source.contains("extends") {
                assert_eq!(element.dispatch, DispatchShape::Concrete, "{source}");
            }
            assert_eq!(element.ownership, OwnershipShape::Owned, "{source}");
        }
    }

    #[test]
    fn nominal_sam_descriptor_specializes_without_storage_nullability() {
        let parse = storage_type;
        let mut shape = RustSlotShape::for_storage(parse(
            "ToIntBiFunction<Child<T>, Nullable<Integer>>",
        ));
        shape.retain_nominal_java_type(&parse("ToIntBiFunction<Child<T>, Integer>"));
        let specialized = specialize_slot_shape_java_type(
            &shape, &parse("ToIntBiFunction<Child<String>, Integer>"),
        );
        assert_eq!(specialized.java_ty,
            parse("ToIntBiFunction<Child<String>, Nullable<Integer>>"));
        assert_eq!(specialized.nominal_java_type(),
            &parse("ToIntBiFunction<Child<String>, Integer>"));
    }

    #[test]
    fn nominal_sam_descriptor_preserves_genuine_optional_arguments() {
        let parse = storage_type;
        let mut shape = RustSlotShape::for_storage(parse(
            "ToIntBiFunction<Nullable<Child<T>>, java.util.Optional<T>>",
        ));
        shape.retain_nominal_java_type(&parse("ToIntBiFunction<Child<T>, java.util.Optional<T>>"));
        let specialized = specialize_slot_shape_java_type(
            &shape, &parse("ToIntBiFunction<Child<String>, java.util.Optional<String>>"),
        );
        assert_eq!(specialized.java_ty,
            parse("ToIntBiFunction<Nullable<Child<String>>, java.util.Optional<String>>"));
        assert_eq!(specialized.nominal_java_type(),
            &parse("ToIntBiFunction<Child<String>, java.util.Optional<String>>"));
    }

    #[test]
    fn nominal_sam_resolved_return_retains_genuine_optional_actual_below_storage() {
        let parse = storage_type;
        let mut shape = RustSlotShape::for_storage(parse("Supplier<Nullable<T>>"));
        shape.retain_nominal_java_type(&parse("Supplier<T>"));
        let actual = specialize_nominal_resolved_return_shape(
            &RepresentationPlan::default(), &shape, &parse("Supplier<java.util.Optional<String>>"),
        );
        assert_eq!(actual.java_ty, parse("Supplier<Nullable<java.util.Optional<String>>>"));
        assert_eq!(actual.nominal_java_type(), &parse("Supplier<java.util.Optional<String>>"));
        let pure = specialize_nominal_slot_shape_java_type(
            &shape, &parse("Supplier<java.util.Optional<String>>"),
        );
        assert_eq!(pure.java_ty, actual.java_ty);
        assert_eq!(pure.nominal_java_type(), actual.nominal_java_type());
    }

    #[test]
    fn nominal_sam_resolved_return_retains_nullable_generic_wrapper_and_descriptor() {
        let parse = storage_type;
        let mut shape = RustSlotShape::for_storage(parse("Nullable<T>"));
        shape.retain_nominal_java_type(&parse("T"));
        shape.dispatch = DispatchShape::ErasedObject;
        let placement = crate::storage_strategy::StoragePlacement::new(true, true, false);
        shape.native_allocation = placement;
        let actual = specialize_nominal_resolved_return_shape(
            &RepresentationPlan::default(), &shape, &parse("Supplier<java.util.Optional<String>>"),
        );
        assert_eq!(actual.java_ty, parse("Nullable<Supplier<java.util.Optional<String>>>"));
        assert_eq!(actual.nominal_java_type(), &parse("Supplier<java.util.Optional<String>>"));
        assert_eq!(actual.native_allocation, placement);
    }

    #[test]
    fn nominal_sam_resolved_return_does_not_replay_unmapped_generic_owner_children() {
        let parse = storage_type;
        let mut shape = RustSlotShape::for_storage(parse("Parent<Nullable<T>>"));
        shape.retain_nominal_java_type(&parse("Parent<T>"));
        let actual = specialize_nominal_resolved_return_shape(
            &RepresentationPlan::default(), &shape, &parse("Child<String>"),
        );
        // Equal argument counts do not establish Parent<T> -> Child<T>.
        // In particular Child<U> can implement Parent<List<U>>.
        assert_eq!(actual.java_ty, parse("Child<String>"));
        assert_eq!(actual.nominal_java_type(), &parse("Child<String>"));
    }

    #[test]
    fn nominal_sam_descriptor_follows_direct_invocation_result_domain() {
        let parse = storage_type;
        let mut parent = RustSlotShape::for_storage(parse(
            "Supplier<ToIntBiFunction<Child, Nullable<Integer>>>",
        ));
        parent.retain_nominal_java_type(&parse("Supplier<ToIntBiFunction<Child, Integer>>"));
        let mut result = RustSlotShape::for_storage(parse(
            "ToIntBiFunction<Child, Nullable<Integer>>",
        ));
        let physical = result.java_ty.clone();
        inherit_native_functional_value_domain(
            &mut result, &parent, crate::stdlib::FunctionalTypeSource::TypeArgument(0),
        );
        assert_eq!(result.java_ty, physical);
        assert_eq!(result.nominal_java_type(), &parse("ToIntBiFunction<Child, Integer>"));
    }

    #[test]
    fn native_sam_projects_canonical_result_without_promoting_callback_allocation() {
        use crate::erased_reference_storage::ErasedReferenceLayout;
        let mut parent = RustSlotShape::for_storage(storage_type("Supplier<Object>"));
        parent.retain_nominal_java_type(&storage_type("Supplier<T>"));
        parent.erased_reference_storage.require_canonical_at(&[0]);
        parent.erased_reference_storage.require_canonical_at(&[1]);
        let mut result = RustSlotShape::for_storage(storage_type("Object"));
        let allocation = result.native_allocation;
        inherit_native_functional_value_domain(
            &mut result, &parent, crate::stdlib::FunctionalTypeSource::TypeArgument(0),
        );
        assert_eq!(result.erased_reference_storage.paths().collect::<Vec<_>>(), vec![&[] as &[usize]]);
        assert_eq!(result.erased_reference_storage.at(&[]), ErasedReferenceLayout::CanonicalHeader);
        assert_eq!(result.nominal_java_type(), &storage_type("T"));
        assert_eq!(result.native_allocation, allocation);
        assert_eq!(parent.native_allocation, allocation);

        let mut iterator = RustSlotShape::for_storage(storage_type("Iterator<Object>"));
        inherit_native_functional_value_domain(
            &mut iterator, &parent, crate::stdlib::FunctionalTypeSource::AppliedUnary {
                type_name: "Iterator", argument: 0,
            },
        );
        assert_eq!(iterator.erased_reference_storage.paths().collect::<Vec<_>>(), vec![&[0][..]]);
        assert_eq!(iterator.erased_reference_storage.at(&[]), ErasedReferenceLayout::LegacyOpaque);
    }

    #[test]
    fn nominal_sam_descriptor_keeps_applied_result_wrapper_above_child_domain() {
        let parse = storage_type;
        let mut parent = RustSlotShape::for_storage(parse(
            "Iterable<ToIntBiFunction<Child, Nullable<Integer>>>",
        ));
        parent.retain_nominal_java_type(&parse("Iterable<ToIntBiFunction<Child, Integer>>"));
        let child_placement =
            crate::storage_strategy::StoragePlacement::new(true, true, false);
        parent.require_native_allocation_at(&[0], child_placement);
        let mut result = RustSlotShape::for_storage(parse(
            "Iterator<ToIntBiFunction<Child, Nullable<Integer>>>",
        ));
        let physical = result.java_ty.clone();
        let owner_placement = result.native_allocation;
        inherit_native_functional_value_domain(
            &mut result, &parent, crate::stdlib::FunctionalTypeSource::AppliedUnary {
                type_name: "Iterator", argument: 0,
            },
        );
        assert_eq!(result.java_ty, physical);
        assert_eq!(result.nominal_java_type(),
            &parse("Iterator<ToIntBiFunction<Child, Integer>>"));
        assert_eq!(result.native_allocation, owner_placement);
        assert_eq!(result.nested_native_allocations, vec![(vec![0], child_placement)]);
    }

    #[test]
    fn nominal_sam_descriptor_uses_input_variance_and_keeps_shared_endpoint_ambiguity() {
        let parse = storage_type;
        let mut parent = RustSlotShape::for_storage(parse(
            "ToIntFunction<Nullable<? super Supplier<Nullable<Integer>>>>",
        ));
        parent.retain_nominal_java_type(&parse("ToIntFunction<? super Supplier<Integer>>"));
        let mut input = RustSlotShape::for_storage(parse("Nullable<Supplier<Nullable<Integer>>>"));
        inherit_native_functional_value_domain(
            &mut input, &parent, crate::stdlib::FunctionalTypeSource::TypeArgument(0),
        );
        assert_eq!(input.nominal_java_type(), &parse("Supplier<Integer>"));
        let mut shared = RustSlotShape::for_storage(parse(
            "UnaryOperator<Nullable<? super Supplier<Nullable<Integer>>>>",
        ));
        shared.retain_nominal_java_type(&parse("UnaryOperator<? super Supplier<Integer>>"));
        let mut value = RustSlotShape::for_storage(parse("Supplier<Nullable<Integer>>"));
        value.retain_nominal_java_type(&parse("Supplier<Integer>"));
        let original = value.clone();
        inherit_native_functional_value_domain(
            &mut value, &shared, crate::stdlib::FunctionalTypeSource::TypeArgument(0),
        );
        assert_eq!(value, original);
    }

    #[test]
    fn nominal_sam_descriptor_survives_native_stored_child_projection() {
        let parse = storage_type;
        let mut parent = RustSlotShape::for_storage(parse(
            "List<ToIntBiFunction<Child, Nullable<Integer>>>",
        ));
        parent.retain_nominal_java_type(&parse("List<ToIntBiFunction<Child, Integer>>"));
        let child = native_collection_stored_child_shape(
            &parent, 0, &FactSet::default(), &RepresentationPlan::default(),
        ).unwrap();
        assert_eq!(child.java_ty, parse("ToIntBiFunction<Child, Nullable<Integer>>"));
        assert_eq!(child.nominal_java_type(), &parse("ToIntBiFunction<Child, Integer>"));
    }

    #[test]
    fn nominal_sam_descriptor_follows_map_value_view_instead_of_key() {
        let parse = storage_type;
        let mut parent = RustSlotShape::for_storage(parse(
            "Map<String, ToIntBiFunction<Child, Nullable<Integer>>>",
        ));
        parent.retain_nominal_java_type(&parse(
            "Map<String, ToIntBiFunction<Child, Integer>>",
        ));
        parent.native_allocation =
            crate::storage_strategy::StoragePlacement::new(true, true, false);
        let values = retained_native_map_view_result_shape(
            &parent, crate::call_plan::NativeCollectionMethod::MapValues, &FactSet::default(),
        ).unwrap();
        assert_eq!(values.nominal_java_type(),
            &parse("java.util.Collection<ToIntBiFunction<Child, Integer>>"));
        let child = native_collection_stored_child_shape(
            &values, 0, &FactSet::default(), &RepresentationPlan::default(),
        ).unwrap();
        assert_eq!(child.nominal_java_type(), &parse("ToIntBiFunction<Child, Integer>"));
    }

    #[test]
    fn nominal_sam_descriptor_survives_native_storage_normalization() {
        let parse = storage_type;
        let mut value = RustSlotShape::for_storage(parse(
            "ToIntBiFunction<Child, Nullable<Integer>>",
        ));
        value.retain_nominal_java_type(&parse("ToIntBiFunction<Child, Integer>"));
        let normalized = native_collection_storage_value_shape(
            value, &FactSet::default(), &RepresentationPlan::default(),
        );
        assert_eq!(normalized.nominal_java_type(), &parse("ToIntBiFunction<Child, Integer>"));
    }

    #[test]
    fn nominal_sam_binding_substitution_preserves_genuine_optional_actual() {
        let parse = storage_type;
        let mut shape = RustSlotShape::for_storage(parse(
            "Function<Nullable<T>, Nullable<Integer>>",
        ));
        shape.retain_nominal_java_type(&parse("Function<T, Integer>"));
        let bindings = std::collections::HashMap::from([
            ("T".into(), parse("java.util.Optional<String>")),
        ]);
        let specialized = substitute_slot_shape_java_types(&shape, &bindings, &bindings);
        assert_eq!(specialized.java_ty,
            parse("Function<Nullable<java.util.Optional<String>>, Nullable<Integer>>"));
        assert_eq!(specialized.nominal_java_type(),
            &parse("Function<java.util.Optional<String>, Integer>"));
    }

    #[test]
    fn nominal_sam_binding_substitution_separates_physical_actual_qualifiers() {
        let parse = storage_type;
        let shape = RustSlotShape::for_storage(parse("Function<T, Integer>"));
        let specialized = substitute_slot_shape_java_types(
            &shape,
            &std::collections::HashMap::from([("T".into(), parse("Nullable<String>"))]),
            &std::collections::HashMap::from([("T".into(), parse("String"))]),
        );
        assert_eq!(specialized.java_ty, parse("Function<Nullable<String>, Integer>"));
        assert_eq!(specialized.nominal_java_type(), &parse("Function<String, Integer>"));
    }

    #[test]
    fn nominal_sam_descriptor_specializes_inside_both_wildcard_bounds() {
        let parse = storage_type;
        for bound in ["extends", "super"] {
            let mut shape = RustSlotShape::for_storage(parse(&format!(
                "Supplier<? {bound} Function<T, Nullable<Integer>>>",
            )));
            shape.retain_nominal_java_type(&parse(&format!(
                "Supplier<? {bound} Function<T, Integer>>",
            )));
            let specialized = specialize_slot_shape_java_type(&shape, &parse(&format!(
                "Supplier<? {bound} Function<String, Integer>>",
            )));
            assert_eq!(specialized.java_ty, parse(&format!(
                "Supplier<? {bound} Function<String, Nullable<Integer>>>",
            )));
            assert_eq!(specialized.nominal_java_type(), &parse(&format!(
                "Supplier<? {bound} Function<String, Integer>>",
            )));
        }
    }

    #[test]
    fn nominal_sam_descriptor_specializes_inside_intersection_bounds() {
        let parse = storage_type;
        let physical = JavaType::Intersection(vec![
            parse("Function<T, Nullable<Integer>>"), parse("Marker"),
        ]);
        let nominal = JavaType::Intersection(vec![
            parse("Function<T, Integer>"), parse("Marker"),
        ]);
        let mut shape = RustSlotShape::for_storage(physical);
        shape.retain_nominal_java_type(&nominal);
        let specialized = specialize_slot_shape_java_type(&shape, &JavaType::Intersection(vec![
            parse("Function<String, Integer>"), parse("Marker"),
        ]));
        assert_eq!(specialized.java_ty, JavaType::Intersection(vec![
            parse("Function<String, Nullable<Integer>>"), parse("Marker"),
        ]));
        assert_eq!(specialized.nominal_java_type(), &JavaType::Intersection(vec![
            parse("Function<String, Integer>"), parse("Marker"),
        ]));
    }

    #[test]
    fn nominal_sam_descriptor_survives_direct_source_contract_reprojection() {
        let parse = storage_type;
        let mut shape = RustSlotShape::for_storage(parse("Nullable<T>"));
        shape.retain_nominal_java_type(&parse("T"));
        let specialized = specialize_source_contract_shape(
            &shape,
            &std::collections::HashMap::from([("T".into(), parse("Function<String, Integer>"))]),
            &RepresentationPlan::default(),
        );
        assert_eq!(specialized.java_ty, parse("Nullable<Function<String, Integer>>"));
        assert_eq!(specialized.nominal_java_type(), &parse("Function<String, Integer>"));
    }

    #[test]
    fn slot_specialization_retains_nested_collection_carriers_and_nullability() {
        let parse = storage_type;
        let mut shape = RustSlotShape::for_storage(parse("List<Nullable<Set<Item>>>"));
        shape
            .nested_collection_views
            .push((parse("Set<Item>"), ViewShape::JavaSemanticHash));
        let specialized = specialize_slot_shape_java_type(&shape, &parse("List<Set<String>>"));
        assert_eq!(specialized.java_ty, parse("List<Nullable<Set<String>>>"));
        assert_eq!(
            specialized.nested_collection_views,
            vec![(parse("Set<String>"), ViewShape::JavaSemanticHash)]
        );
        let rendered = crate::slot_render::rust_type_for_slot_with_facts_and_representations(
            &specialized,
            &FactSet::default(),
            &RepresentationPlan::default(),
        );
        assert_eq!(
            crate::emit::emit_type(&rendered),
            "Vec<Option<JavaSemanticHashSet<String>>>"
        );
    }

    #[test]
    fn slot_specialization_preserves_nested_sequence_optionality() {
        let type_param = JavaType::Named {
            name: "O".to_string(),
            args: Vec::new(),
        };
        let concrete = JavaType::Named {
            name: "ConcreteObservation".to_string(),
            args: Vec::new(),
        };
        let solved = RustSlotShape::for_storage(JavaType::Named {
            name: "List".to_string(),
            args: vec![optional_java_type(JavaType::Named {
                name: "List".to_string(),
                args: vec![type_param],
            })],
        });
        let specialized = JavaType::Named {
            name: "List".to_string(),
            args: vec![JavaType::Named {
                name: "List".to_string(),
                args: vec![concrete.clone()],
            }],
        };

        assert_eq!(
            specialize_slot_shape_java_type(&solved, &specialized).java_ty,
            JavaType::Named {
                name: "List".to_string(),
                args: vec![optional_java_type(JavaType::Named {
                    name: "List".to_string(),
                    args: vec![concrete],
                })],
            }
        );
    }

    #[test]
    fn indexed_read_preserves_nullable_elements_of_nullable_reference_array() {
        let array = RustSlotShape::conservative(optional_java_type(JavaType::Array(Box::new(
            JavaType::String,
        ))));

        let indexed = indexed_read_shape_for_access_with_facts(&array, &FactSet::default())
            .expect("nullable Java array remains indexable");

        assert_eq!(indexed.optional_element_type(), Some(JavaType::String));
        assert_eq!(indexed.ownership, OwnershipShape::SharedBorrow);
    }

    #[test]
    fn shape_projection_policy_owns_dispatch_axis_effects() {
        assert_eq!(
            dispatch_projection_policy(DispatchShape::Concrete),
            DispatchProjectionPolicy::new(DispatchShape::Concrete, None, None)
        );
        assert_eq!(
            dispatch_projection_policy(DispatchShape::DynTrait {
                trait_name: "Animal".to_string(),
            }),
            DispatchProjectionPolicy::new(
                DispatchShape::DynTrait {
                    trait_name: "Animal".to_string(),
                },
                Some(OwnershipShape::SharedBorrow),
                Some(ViewShape::DynTraitView),
            )
        );
        assert_eq!(
            dispatch_projection_policy(DispatchShape::BoxedDynTrait {
                trait_name: "Animal".to_string(),
            }),
            DispatchProjectionPolicy::new(
                DispatchShape::BoxedDynTrait {
                    trait_name: "Animal".to_string(),
                },
                Some(OwnershipShape::Owned),
                Some(ViewShape::DynTraitView),
            )
        );
        assert_eq!(
            dispatch_projection_policy(DispatchShape::ClosedEnum {
                enum_name: "AnimalValue".to_string(),
            }),
            DispatchProjectionPolicy::new(
                DispatchShape::ClosedEnum {
                    enum_name: "AnimalValue".to_string(),
                },
                None,
                Some(ViewShape::EnumView),
            )
        );
        assert_eq!(
            dispatch_projection_policy(DispatchShape::ErasedObject),
            DispatchProjectionPolicy::new(
                DispatchShape::ErasedObject,
                Some(OwnershipShape::Owned),
                Some(ViewShape::ErasedObjectView),
            )
        );
    }
}

/// A checked native sequence view reads the original Object's capability
/// domain. This does not impose the sequence's payload layout on Object.
pub(crate) fn preserve_erased_sequence_cast_domain(actual: &RustSlotShape, target: &mut RustSlotShape, facts: &FactSet) {
    let effective = crate::effective_facts::EffectiveFacts::new(facts);
    if effective.native_erased_object_carrier(&actual.java_ty)
        && effective.native_sequence_reference_carrier(&target.java_ty)
    { target.native_allocation = crate::storage_strategy::StoragePlacement::new(true, false, actual.native_allocation.sync()); }
}

#[cfg(test)]
mod retained_native_sam_input_contract_tests {
    use super::*;
    use crate::java_ir::{PrimitiveType,WildcardBound};
    fn named(name:&str,args:Vec<JavaType>)->JavaType { JavaType::Named{name:name.into(),args} }
    fn consumer(child:JavaType)->RustSlotShape {
        RustSlotShape::for_storage(named("java.util.function.Consumer",vec![child]))
    }
    fn rendered_input_matches_parent(parent:&RustSlotShape,facts:&FactSet,reps:&RepresentationPlan) {
        let inputs=retained_native_functional_input_shapes(parent,facts,reps).unwrap();
        let mut root=parent.clone();root.ownership=OwnershipShape::Owned;
        let rendered=crate::slot_render::rust_type_for_slot_with_facts_and_representations(&root,facts,reps);
        let rendered=if let crate::rust_ir::RustType::Option(inner)=rendered {*inner} else {rendered};
        let crate::rust_ir::RustType::Generic{args,..}=rendered else {panic!("retained native facade has generic ABI: {root:?}")};
        for (input,arg) in inputs.iter().zip(args) {
            assert_eq!(crate::slot_render::rust_type_for_slot_with_facts_and_representations(input,facts,reps),arg,"physical input must exactly equal retained I: {parent:?}, {input:?}");
        }
    }
    #[test]
    fn retained_native_sam_input_contract_super_reads_object_and_keeps_null_shell() {
        let facts=FactSet::default();let reps=RepresentationPlan::default();
        for nullable in [false,true] {
            let child=JavaType::Wildcard(Some(WildcardBound::Super(Box::new(named("Provider",vec![])))));
            let child=if nullable {crate::types::nullable_java_type(child)} else {child};
            let parent=consumer(child);
            let input=retained_native_functional_input_shapes(&parent,&facts,&reps).unwrap().remove(0);
            let expected=named("java.lang.Object",vec![]);
            assert_eq!(input.java_ty,if nullable {crate::types::nullable_java_type(expected)} else {expected});
            assert_eq!(input.ownership,OwnershipShape::Owned);
            assert_eq!(input.borrow_target,crate::slot_shape::BorrowTarget::Carrier);
            rendered_input_matches_parent(&parent,&facts,&reps);
        }
    }
    #[test]
    fn retained_native_sam_input_contract_preserves_primitive_and_raw_boundary() {
        let facts=FactSet::default();let reps=RepresentationPlan::default();
        let parent=RustSlotShape::for_storage(named("java.util.function.IntConsumer",vec![]));
        let input=retained_native_functional_input_shapes(&parent,&facts,&reps).unwrap().remove(0);
        assert_eq!(input.java_ty,JavaType::Primitive(PrimitiveType::Int));
        assert_eq!(input.ownership,OwnershipShape::CopyValue);
        let raw=RustSlotShape::for_storage(named("java.util.function.Consumer",vec![]));
        assert!(retained_native_functional_input_shapes(&raw,&facts,&reps).is_none());
    }
    #[test]
    fn retained_native_sam_input_contract_uses_real_representations_and_nested_domains() {
        let parsed=crate::parser::parse_java_source("interface SourceView { int one(); int two(); } class SourceValue implements SourceView { public int one(){return 1;} public int two(){return 2;} } class Use { java.util.function.Consumer<SourceView> action; }");
        let resolved=crate::resolve::resolve_program(&parsed.program,parsed.diagnostics);
        let semantic=crate::semantic_analysis::analyze_program(&resolved.program,&resolved.facts,&FactSet::default());
        let mut settled=semantic.facts;
        settled.storage_strategies=crate::storage_strategy::plan_storage_strategies_from_facts(&resolved.program,&semantic.usage,&settled);
        let facts=&settled;let reps=crate::representation::plan_representations(&resolved.program,facts);
        let source=named("SourceView",vec![]);
        assert!(matches!(reps.dispatch_for(&source),DispatchShape::ReferenceDynTrait{..}),"fixture must exercise actual canonical source-interface reference representation");
        for child in [
            JavaType::String,
            source.clone(),
            named("java.util.Optional",vec![source.clone()]),
            crate::types::nullable_java_type(named("java.util.Optional",vec![source])),
            named("java.util.List",vec![named("java.util.function.Supplier",vec![JavaType::String])]),
        ] {
            let mut parent=consumer(child);
            // Root Sync does not imply a Sync argument. Nested requirements
            // are the only source of the child's selected allocation domain.
            parent.native_allocation=crate::storage_strategy::StoragePlacement::new(true,true,true);
            rendered_input_matches_parent(&parent,facts,&reps);
            let first=retained_native_functional_input_shapes(&parent,facts,&reps).unwrap().remove(0);
            assert!(!first.native_allocation.sync());
            parent.require_native_allocation_at(&[0],crate::storage_strategy::StoragePlacement::new(true,true,false));
            let has_nested=RustSlotShape::native_child_type_at_path(&parent.java_ty,&[0,0]).is_some();
            if has_nested { parent.require_native_allocation_at(&[0,0],crate::storage_strategy::StoragePlacement::new(true,true,true)); }
            rendered_input_matches_parent(&parent,facts,&reps);
            let first=retained_native_functional_input_shapes(&parent,facts,&reps).unwrap().remove(0);
            assert_eq!(first.native_allocation,crate::storage_strategy::StoragePlacement::new(true,true,false));
            if has_nested { assert!(first.nested_native_allocations.contains(&(vec![0],crate::storage_strategy::StoragePlacement::new(true,true,true)))); }
        }
    }
    #[test]
    fn retained_native_sam_input_contract_rebases_synchronized_object_domain() {
        let facts=FactSet::default();let reps=RepresentationPlan::default();
        let mut parent=consumer(crate::types::nullable_java_type(named("java.lang.Object",vec![])));
        let domain=crate::storage_strategy::StoragePlacement::new(true,true,true);
        parent.require_native_allocation_at(&[0],domain);
        let input=retained_native_functional_input_shapes(&parent,&facts,&reps).unwrap().remove(0);
        assert_eq!(input.native_allocation,domain);
        rendered_input_matches_parent(&parent,&facts,&reps);
    }
    #[test]
    fn retained_native_sam_input_contract_source_owner_shadows_native() {
        let parsed=crate::parser::parse_java_source("interface Consumer<T> { void accept(T value); }");
        let resolved=crate::resolve::resolve_program(&parsed.program,parsed.diagnostics);
        let reps=crate::representation::plan_representations(&resolved.program,&resolved.facts);
        let source=RustSlotShape::for_storage(named("Consumer",vec![JavaType::String]));
        assert!(retained_native_functional_input_shapes(&source,&resolved.facts,&reps).is_none());
        assert!(retained_native_functional_input_shapes(&consumer(JavaType::String),&resolved.facts,&reps).is_some());
    }
}

#[cfg(test)]
mod retained_native_sam_input_independent_edge_tests {
    use super::*;
    use crate::java_ir::PrimitiveType;
    fn named(name:&str,args:Vec<JavaType>)->JavaType {JavaType::Named{name:name.into(),args}}
    fn rendered(shape:&RustSlotShape,facts:&FactSet,reps:&RepresentationPlan)->crate::rust_ir::RustType {
        crate::slot_render::rust_type_for_slot_with_facts_and_representations(shape,facts,reps)
    }
    fn args(parent:&RustSlotShape,facts:&FactSet,reps:&RepresentationPlan)->Vec<crate::rust_ir::RustType> {
        match rendered(parent,facts,reps) {crate::rust_ir::RustType::Generic{args,..}=>args,other=>panic!("expected native generic carrier: {other:?}")}
    }
    #[test]
    fn retained_native_sam_input_contract_biconsumer_keeps_equal_child_domains_distinct() {
        let facts=FactSet::default();let reps=RepresentationPlan::default();
        let object=crate::types::nullable_java_type(named("java.lang.Object",vec![]));
        let mut parent=RustSlotShape::for_storage(named("java.util.function.BiConsumer",vec![object.clone(),object]));
        let synchronized=crate::storage_strategy::StoragePlacement::new(true,true,true);
        parent.require_native_allocation_at(&[1],synchronized);
        let inputs=retained_native_functional_input_shapes(&parent,&facts,&reps).unwrap();
        assert_eq!(inputs.len(),2);
        assert!(!inputs[0].native_allocation.sync());
        assert_eq!(inputs[1].native_allocation,synchronized);
        let expected=args(&parent,&facts,&reps);
        assert_eq!(expected.len(),2);
        for i in 0..2 {assert_eq!(rendered(&inputs[i],&facts,&reps),expected[i],"endpoint {i}");}
    }
    #[test]
    fn retained_native_sam_input_contract_objint_preserves_scalar_and_string_identity_modes() {
        for identity in [false,true] {
            let mut facts=FactSet::default();facts.java_string_identity_representation=identity;
            let reps=RepresentationPlan::default();
            let parent=RustSlotShape::for_storage(named("java.util.function.ObjIntConsumer",vec![JavaType::String]));
            let inputs=retained_native_functional_input_shapes(&parent,&facts,&reps).unwrap();
            assert_eq!(inputs.len(),2);
            let expected=args(&parent,&facts,&reps);
            assert_eq!(expected.len(),1);
            assert_eq!(rendered(&inputs[0],&facts,&reps),expected[0]);
            assert_eq!(inputs[0].java_ty,JavaType::String,"do not introduce a new nullable input policy");
            assert_eq!(inputs[1].java_ty,JavaType::Primitive(PrimitiveType::Int));
            assert_eq!(inputs[1].ownership,OwnershipShape::CopyValue);
            assert_eq!(rendered(&inputs[1],&facts,&reps),rendered(&RustSlotShape::for_storage(JavaType::Primitive(PrimitiveType::Int)),&facts,&reps));
        }
    }
}

#[cfg(test)]
mod retained_native_sam_input_numeric_array_map_tests {
    use super::*;
    use crate::java_ir::PrimitiveType;
    fn named(name:&str,args:Vec<JavaType>)->JavaType {JavaType::Named{name:name.into(),args}}
    fn parity(child:JavaType,identity:bool,domain:Option<crate::storage_strategy::StoragePlacement>) {
        let mut facts=FactSet::default();facts.java_string_identity_representation=identity;
        let reps=RepresentationPlan::default();
        let mut parent=RustSlotShape::for_storage(named("java.util.function.Consumer",vec![child]));
        if let Some(domain)=domain {parent.require_native_allocation_at(&[0],domain);}
        let inputs=retained_native_functional_input_shapes(&parent,&facts,&reps).unwrap();
        assert_eq!(inputs.len(),1);
        let rendered=crate::slot_render::rust_type_for_slot_with_facts_and_representations(&parent,&facts,&reps);
        let crate::rust_ir::RustType::Generic{args,..}=rendered else {panic!("generic parent: {parent:?}")};
        assert_eq!(args.len(),1);
        assert_eq!(crate::slot_render::rust_type_for_slot_with_facts_and_representations(&inputs[0],&facts,&reps),args[0],"full retained input parity: parent={parent:?}, input={:?}, identity={identity}",inputs[0]);
    }
    #[test]
    fn retained_native_sam_input_contract_boxed_numeric_matches_generic_carrier() {
        for identity in [false,true] {
            for child in [named("java.lang.Integer",vec![]),crate::types::nullable_java_type(named("java.lang.Integer",vec![])),named("java.lang.Double",vec![])] {
                parity(child,identity,None);
            }
        }
    }
    #[test]
    fn retained_native_sam_input_contract_arrays_and_map_match_generic_carrier() {
        for identity in [false,true] {
            for child in [
                JavaType::Array(Box::new(JavaType::Primitive(PrimitiveType::Int))),
                JavaType::Array(Box::new(JavaType::String)),
                named("java.util.Map",vec![JavaType::String,named("java.lang.Integer",vec![])]),
            ] {
                for domain in [None,Some(crate::storage_strategy::StoragePlacement::new(true,true,false)),Some(crate::storage_strategy::StoragePlacement::new(true,true,true))] {
                    parity(child.clone(),identity,domain);
                }
            }
        }
    }
}

#[cfg(test)]
mod canonical_map_view_child_contracts {
    use super::*;
    use crate::erased_reference_storage::ErasedReferenceLayout;
    #[test]
    fn selected_map_views_rebase_only_the_selected_canonical_child() {
        let facts=crate::stdlib::rust_stdlib_signature_facts();
        for canonical in [0,1] {
            let mut map=RustSlotShape::for_storage(crate::parser::parse_hierarchy_type("java.util.Map<java.lang.Object, java.lang.Object>"));
            map.native_allocation=crate::storage_strategy::StoragePlacement::new(true,true,false);
            map.erased_reference_storage.require_canonical_at(&[canonical]);
            for (method,child) in [(crate::call_plan::NativeCollectionMethod::MapKeys,0),(crate::call_plan::NativeCollectionMethod::MapValues,1)] {
                let view=retained_native_map_view_result_shape(&map,method,&facts).unwrap();
                assert_eq!(view.erased_reference_storage.at(&[0]), if child==canonical {ErasedReferenceLayout::CanonicalHeader}else{ErasedReferenceLayout::LegacyOpaque});
                assert_eq!(view.erased_reference_storage.at(&[1]),ErasedReferenceLayout::LegacyOpaque);
                assert_eq!(view.native_allocation,map.native_allocation);
            }
        }
    }
    #[test]
    fn synchronized_value_view_keeps_the_same_complete_stored_header_domain() {
        let facts=crate::stdlib::rust_stdlib_signature_facts();
        let mut map=RustSlotShape::for_storage(crate::parser::parse_hierarchy_type("java.util.Map<String, java.lang.Object>"));
        map.native_allocation=crate::storage_strategy::StoragePlacement::new(true,true,true);
        map.require_native_allocation_at(&[1],crate::storage_strategy::StoragePlacement::new(true,false,true));
        map.erased_reference_storage.require_canonical_at(&[1]);
        let view=retained_native_map_view_result_shape(&map,crate::call_plan::NativeCollectionMethod::MapValues,&facts).unwrap();
        let child=native_collection_stored_child_shape(&view,0,&facts,&crate::representation::RepresentationPlan::default()).unwrap();
        assert_eq!(child.erased_reference_storage.at(&[]),ErasedReferenceLayout::CanonicalHeader);
        assert!(child.native_allocation.sync());
        let rendered=crate::emit::emit_type(&crate::slot_render::rust_type_for_slot_with_facts_and_representations(&child,&facts,&crate::representation::RepresentationPlan::default()));
        assert_eq!(rendered,"JavaSyncErasedReference");
    }
}

#[cfg(test)]
mod inline_collection_cursor_shape_contracts {
 use super::*;
 use crate::call_plan::NativeCollectionMethod as Method;
 use crate::erased_reference_storage::ErasedReferenceLayout;
 use crate::storage_strategy::StoragePlacement;
 fn object()->JavaType{JavaType::Named{name:"java.lang.Object".into(),args:vec![]}}
 fn collection(owner:&str)->RustSlotShape{
  let mut value=RustSlotShape::for_storage(JavaType::Named{name:owner.into(),args:vec![optional_java_type(object())]});
  value.native_allocation=StoragePlacement::new(true,true,false);
  value.erased_reference_storage.require_canonical_at(&[0]);value
 }
 #[test]fn inline_collection_cursor_shape_rebases_nullable_canonical_child_without_backing_owner(){
  let facts=FactSet::default();let reps=RepresentationPlan::default();let mut parent=collection("java.util.Collection");
  parent.java_ty=optional_java_type(parent.java_ty);parent.erased_reference_storage.require_canonical_at(&[]);
  let result=retained_native_collection_cursor_shape(&parent,Method::Iterator,&facts,&reps).unwrap();
  assert!(!result.native_allocation.shared());assert!(result.optional_element_type().is_none());
  assert_eq!(result.erased_reference_storage.at(&[]),ErasedReferenceLayout::LegacyOpaque);
  let child=native_collection_stored_child_shape(&result,0,&facts,&reps).unwrap();
  assert_eq!(child.java_ty,optional_java_type(object()));assert_eq!(child.erased_reference_storage.at(&[]),ErasedReferenceLayout::CanonicalHeader);
  assert_eq!(crate::slot_render::rust_type_for_slot_with_facts_and_representations(&child,&facts,&reps),crate::rust_ir::RustType::Option(Box::new(crate::rust_ir::RustType::Named("JavaErasedValue".into()))));
 }
 #[test]fn inline_collection_cursor_shape_keeps_selected_child_domain_separate_from_cursor_state(){
  let facts=FactSet::default();let reps=RepresentationPlan::default();
  for sync in [false,true]{
   let mut parent=collection("java.util.List");let domain=StoragePlacement::new(true,false,sync);parent.require_native_allocation_at(&[0],domain);
   let result=retained_native_collection_cursor_shape(&parent,Method::Iterator,&facts,&reps).unwrap();
   assert!(!result.native_allocation.shared());let child=native_collection_stored_child_shape(&result,0,&facts,&reps).unwrap();
   assert_eq!(child.native_allocation,domain);
   if sync{assert!(crate::emit::emit_type(&crate::slot_render::rust_type_for_slot_with_facts_and_representations(&child,&facts,&reps)).contains("JavaSyncErasedReference"));}
  }
 }
 #[test]fn inline_collection_cursor_shape_preserves_genuine_optional_and_nested_array_view(){
  let facts=FactSet::default();let reps=RepresentationPlan::default();let array=JavaType::Array(Box::new(object()));
  let element=optional_java_type(JavaType::Named{name:"java.util.Optional".into(),args:vec![array.clone()]});
  let mut parent=RustSlotShape::for_storage(JavaType::Named{name:"java.util.ArrayList".into(),args:vec![element.clone()]});
  parent.native_allocation=StoragePlacement::new(true,true,false);parent.require_native_allocation_at(&[0,0],StoragePlacement::new(true,true,true));
  parent.erased_reference_storage.require_canonical_at(&[0,0,0]);parent.nested_collection_views.push((array,ViewShape::ReferenceArray));
  let before=native_collection_stored_child_shape(&parent,0,&facts,&reps).unwrap();let cursor=retained_native_collection_cursor_shape(&parent,Method::Iterator,&facts,&reps).unwrap();
  let after=native_collection_stored_child_shape(&cursor,0,&facts,&reps).unwrap();
  assert_eq!(before.java_ty,after.java_ty);assert_eq!(before.native_allocation,after.native_allocation);assert_eq!(before.nested_native_allocations,after.nested_native_allocations);
  assert_eq!(before.nested_collection_views,after.nested_collection_views);assert_eq!(before.erased_reference_storage,after.erased_reference_storage);
 }
 #[test]fn inline_collection_cursor_shape_keeps_list_operation_and_owner_authority(){
  let facts=FactSet::default();let reps=RepresentationPlan::default();let list=collection("java.util.List");
  assert!(retained_native_collection_cursor_shape(&list,Method::ListIterator,&facts,&reps).is_some());
  assert!(retained_native_collection_cursor_shape(&collection("java.util.Set"),Method::ListIterator,&facts,&reps).is_none());
  assert!(retained_native_collection_cursor_shape(&collection("foreign.Collection"),Method::Iterator,&facts,&reps).is_none());
  let mut sync=list.clone();sync.native_allocation=StoragePlacement::new(true,true,true);
  assert!(retained_native_collection_cursor_shape(&sync,Method::ListIterator,&facts,&reps).is_none(),"Sync ListIterator runtime is not admitted here");
  let mut source=facts.clone();source.type_capability_overrides.push(crate::facts::TypeCapabilityOverride{type_name:"java.util.List".into(),copy:None,clone:None,string_like:None,sequence_like:None,implements:vec![],extends:None,final_type:None,object_safe_trait:None,provenance:crate::facts::FactProvenance::ParsedSource});
  assert!(retained_native_collection_cursor_shape(&list,Method::Iterator,&source,&reps).is_none());
  let wrapped=RustSlotShape::for_storage(JavaType::Named{name:"java.util.Optional".into(),args:vec![list.java_ty.clone()]});
  assert!(retained_native_collection_cursor_shape(&wrapped,Method::Iterator,&facts,&reps).is_none());
 }
}

#[cfg(test)]
mod inline_native_sam_input_contracts {
    use super::*;
    use crate::java_ir::{PrimitiveType, WildcardBound};

    fn named(name: &str, args: Vec<JavaType>) -> JavaType {
        JavaType::Named { name: name.into(), args }
    }
    fn consumer(child: JavaType) -> RustSlotShape {
        RustSlotShape::for_storage(named("java.util.function.Consumer", vec![child]))
    }

    #[test]
    fn inline_native_inputs_preserve_selected_null_domains_primitives_and_variance() {
        let facts = FactSet::default();
        let reps = RepresentationPlan::default();
        let cell = named("SourceCell", vec![]);
        let nullable_cell = crate::types::nullable_java_type(cell.clone());
        let required = consumer(cell.clone());
        let mut parent = consumer(nullable_cell.clone());
        parent.native_allocation = crate::storage_strategy::StoragePlacement::new(true, true, true);
        let required_input = inline_native_functional_input_shapes(&required, &facts, &reps).unwrap().remove(0);
        let mut input = inline_native_functional_input_shapes(&parent, &facts, &reps).unwrap().remove(0);
        assert_eq!(required_input.java_ty, cell);
        assert_eq!(input.java_ty, nullable_cell);
        assert!(!input.native_allocation.sync(), "callback allocation is not input allocation authority");
        let input_domain = crate::storage_strategy::StoragePlacement::new(true, false, false);
        parent.require_native_allocation_at(&[0], input_domain);
        input = inline_native_functional_input_shapes(&parent, &facts, &reps).unwrap().remove(0);
        assert_eq!(input.native_allocation, input_domain);
        let mut nullable_parent = parent.clone();
        nullable_parent.java_ty = crate::types::nullable_java_type(parent.java_ty.clone());
        assert_eq!(inline_native_functional_input_shapes(&nullable_parent, &facts, &reps), Some(vec![input]));

        let mixed = RustSlotShape::for_storage(named("java.util.function.ObjIntConsumer", vec![nullable_cell]));
        let inputs = inline_native_functional_input_shapes(&mixed, &facts, &reps).unwrap();
        assert_eq!(inputs.len(), 2);
        assert!(matches!(inputs[0].java_ty, JavaType::Nullable(_)));
        assert_eq!(inputs[1].java_ty, JavaType::Primitive(PrimitiveType::Int));
        assert_eq!(inputs[1].ownership, OwnershipShape::CopyValue);
        let supplier = RustSlotShape::for_storage(named("java.util.function.IntSupplier", vec![]));
        assert!(inline_native_functional_input_shapes(&supplier, &facts, &reps).unwrap().is_empty());

        let super_cell = JavaType::Wildcard(Some(WildcardBound::Super(Box::new(cell.clone()))));
        for child in [super_cell.clone(), crate::types::nullable_java_type(super_cell)] {
            let parent = consumer(child);
            let inline = inline_native_functional_input_shapes(&parent, &facts, &reps).unwrap().remove(0);
            let retained = retained_native_functional_input_shapes(&parent, &facts, &reps).unwrap().remove(0);
            let nullable = matches!(parent.java_ty, JavaType::Named { ref args, .. } if matches!(args[0], JavaType::Nullable(_)));
            assert_eq!(inline.java_ty, if nullable { crate::types::nullable_java_type(cell.clone()) } else { cell.clone() });
            let object = named("java.lang.Object", vec![]);
            assert_eq!(retained.java_ty, if nullable { crate::types::nullable_java_type(object) } else { object });
            assert_ne!(inline.java_ty, retained.java_ty, "inline input and retained physical read stay distinct");
        }
    }

    #[test]
    fn inline_native_inputs_keep_current_source_backend_and_raw_boundaries() {
        let reps = RepresentationPlan::default();
        let default = FactSet::default();
        for owner in ["Consumer", "java.util.function.Consumer"] {
            let parent = RustSlotShape::for_storage(named(owner, vec![JavaType::String]));
            assert!(inline_native_functional_input_shapes(&parent, &default, &reps).is_some());
            let mut custom = default.clone();
            custom.hierarchy_overrides.push(crate::facts::HierarchyOverride {
                type_name: owner.into(),
                strategy: crate::facts::HierarchyStrategy::ErasedObject,
                provenance: crate::facts::FactProvenance::UserOverride,
            });
            assert!(inline_native_functional_input_shapes(&parent, &custom, &reps).is_none());
        }
        for source in [
            "interface Consumer<T> { void accept(T value); }",
            "package foreign; interface Function<T,R> { R apply(T value); }",
        ] {
            let parsed = crate::parser::parse_java_source(source);
            assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
            let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
            assert!(!resolved.diagnostics.has_errors(), "{:?}", resolved.diagnostics);
            let owner = &resolved.program.types[0];
            let owner_name = owner.name.as_str();
            let canonical = &owner.source_names.as_ref().expect("retained original source identity").canonical;
            assert_eq!(canonical, if resolved.program.package.as_deref() == Some("foreign") { "foreign.Function" } else { "Consumer" }, "canonical metadata remains distinct from the published current capability key");
            let args = vec![JavaType::String; owner.type_params.len()];
            let source_parent = RustSlotShape::for_storage(named(owner_name, args));
            assert!(EffectiveFacts::new(&resolved.facts).native_functional_carrier(&source_parent.java_ty).is_none(), "actual source owner premise");
            assert!(inline_native_functional_input_shapes(&source_parent, &resolved.facts, &reps).is_none());
        }
        let raw = RustSlotShape::for_storage(named("java.util.function.Consumer", vec![]));
        assert!(inline_native_functional_input_shapes(&raw, &default, &reps).is_none());
        let optional = RustSlotShape::for_storage(named("java.util.Optional", vec![raw.java_ty]));
        assert!(inline_native_functional_input_shapes(&optional, &default, &reps).is_none());
        let scalar = RustSlotShape::for_storage(JavaType::Primitive(PrimitiveType::Int));
        assert!(inline_native_functional_input_shapes(&scalar, &default, &reps).is_none());
    }
}

#[cfg(test)]
mod unchanged_nominal_storage_contracts {
    use super::*;
    #[test]
    fn unchanged_scalar_nominal_keeps_projected_header_but_changed_nominal_still_specializes() {
        let nominal = JavaType::Named { name: "T".into(), args: vec![] };
        let mut actual = RustSlotShape::for_storage(crate::types::nullable_java_type(
            JavaType::Named { name: "java.lang.Object".into(), args: vec![] },
        ));
        actual.retain_nominal_java_type(&nominal);
        actual.erased_reference_storage.require_canonical_at(&[]);
        actual.native_allocation = crate::storage_strategy::StoragePlacement::new(true, false, true);
        actual.ownership = crate::slot_shape::OwnershipShape::SharedBorrow;
        actual.borrow_target = crate::slot_shape::BorrowTarget::Carrier;
        assert_eq!(specialize_nominal_slot_shape_java_type(&actual, &nominal), actual);
        let selected = JavaType::Named { name: "Concrete".into(), args: vec![] };
        let specialized = specialize_nominal_slot_shape_java_type(&actual, &selected);
        assert_eq!(specialized.java_ty, crate::types::nullable_java_type(selected.clone()));
        assert_eq!(specialized.nominal_java_type(), &selected);
        assert_ne!(specialized.java_ty, actual.java_ty, "changed nominal still selects its actual concrete type");
    }
}
