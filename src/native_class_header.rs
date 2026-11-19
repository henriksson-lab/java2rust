//! The selected Class value IS an immutable original reference environment.
//! Allocation qualifiers on it retain that environment; they never request an
//! outer Rc/Arc/Mutex or turn its phantom marker into stored Java payload.
use crate::{
    effective_facts::EffectiveFacts,
    facts::{FactProvenance, FactSet},
    java_ir::JavaType,
    representation::RepresentationPlan,
    rust_ir::RustType,
    slot_shape::{DispatchShape, OwnershipShape, RustSlotShape, ViewShape},
    types::TypeEnv,
};

#[derive(Debug, Clone, Copy)]
pub(crate) struct Owner {
    _private: (),
}
#[derive(Debug, Clone)]
pub(crate) struct Header {
    pub(crate) owning_shape: RustSlotShape,
    pub(crate) physical_type: RustType,
    pub(crate) marker: RustType,
}

pub(crate) fn owner(ty: &JavaType, facts: &EffectiveFacts<'_>) -> Option<Owner> {
    let JavaType::Named { name, args } = crate::types::without_nullable(ty) else {
        return None;
    };
    if !matches!(name.as_str(), "Class" | "java.lang.Class")
        || args.len() > 1
        || facts.parsed_source_controls_native_carrier(ty)
        || !crate::slot_render::native_class_token_backend_available(facts)
    {
        return None;
    }
    for name in [name.as_str(), "java.lang.Class"] {
        if crate::native_jdk_string::replacement_backend_selected(name, facts)
            || facts.base_facts().hierarchy_overrides.iter().any(|row| {
                row.type_name == name && row.provenance != FactProvenance::BuiltinExternalModel
            })
        {
            return None;
        }
    }
    Some(Owner { _private: () })
}

pub(crate) fn selected_in_env(ty: &JavaType, env: &TypeEnv, facts: &FactSet) -> Option<Owner> {
    let JavaType::Named { name, .. } = crate::types::without_nullable(ty) else {
        return None;
    };
    let prefix = name.split('.').next()?;
    if env.is_type_parameter_name(name)
        || env.is_type_parameter_name(prefix)
        || env.local_type_prefix_blocks(prefix)
        || crate::call_plan::java_type_owner_is_parsed_source(name, env, facts)
        || env
            .static_type_alias(name)
            .is_some_and(|alias| !matches!(alias, "Class" | "java.lang.Class"))
    {
        return None;
    }
    if let Some(scope) = env.scoped_type_prefix_bindings() {
        if name.contains('.') && scope.get(prefix).is_some() {
            return None;
        }
        if scope.get(name).is_some_and(|selected| {
            selected.is_none_or(|owner| !matches!(owner, "Class" | "java.lang.Class"))
        }) {
            return None;
        }
    }
    owner(ty, &EffectiveFacts::new(facts))
}

fn physical_impl(
    shape: &RustSlotShape,
    env: Option<&TypeEnv>,
    facts: &FactSet,
    reps: &RepresentationPlan,
) -> Option<Header> {
    match env {
        Some(env) => {
            selected_in_env(&shape.java_ty, env, facts)?;
        }
        None => {
            owner(&shape.java_ty, &EffectiveFacts::new(facts))?;
        }
    }
    if shape.view != ViewShape::Native
        || shape.dispatch != DispatchShape::Concrete
        || !shape.nested_native_allocations.is_empty()
        || !shape.nested_collection_views.is_empty()
        || shape.erased_reference_storage.has_nested()
    {
        return None;
    }
    if let Some(nominal) = &shape.nominal_java_ty {
        let binder=env.is_some_and(|env|matches!(crate::types::without_nullable(nominal),JavaType::Named{name,..}if env.is_type_parameter_name(name)));
        if matches!(
            crate::types::without_nullable(nominal),
            JavaType::Named { .. }
        ) && !binder
            && !EffectiveFacts::new(facts).native_erased_object_carrier(nominal)
        {
            match env {
                Some(env) => {
                    selected_in_env(nominal, env, facts)?;
                }
                None => {
                    owner(nominal, &EffectiveFacts::new(facts))?;
                }
            }
        }
    }
    let mut owning_shape = crate::shape_projection::storage_shape_for_java_type(
        reps,
        crate::types::without_nullable(&shape.java_ty).clone(),
    );
    owning_shape.ownership = OwnershipShape::Owned;
    owning_shape.borrow_target = crate::slot_shape::BorrowTarget::Carrier;
    let physical_type = crate::slot_render::rust_type_for_slot_with_facts_and_representations(
        &owning_shape,
        facts,
        reps,
    );
    let RustType::Generic { base, args } = &physical_type else {
        return None;
    };
    if base != "JavaClass" || args.len() != 1 {
        return None;
    }
    let marker = args[0].clone();
    let mut payload = shape.clone();
    payload.java_ty = crate::types::without_nullable(&payload.java_ty).clone();
    let actual = crate::slot_render::rust_type_for_slot_with_facts_and_representations(
        &payload, facts, reps,
    );
    match shape.ownership {
        OwnershipShape::Owned if actual == physical_type => {}
        OwnershipShape::SharedBorrow | OwnershipShape::MutableBorrow if matches!(&actual,RustType::Ref{inner,..}if inner.as_ref()==&physical_type) =>
            {}
        _ => return None,
    }
    Some(Header {
        owning_shape,
        physical_type,
        marker,
    })
}
pub(crate) fn physical(
    shape: &RustSlotShape,
    facts: &FactSet,
    reps: &RepresentationPlan,
) -> Option<Header> {
    physical_impl(shape, None, facts, reps)
}
pub(crate) fn physical_in_env(
    shape: &RustSlotShape,
    env: &TypeEnv,
    facts: &FactSet,
    reps: &RepresentationPlan,
) -> Option<Header> {
    physical_impl(shape, Some(env), facts, reps)
}

/// A Class argument denotes its represented type, not runtime child storage.
pub(crate) fn crosses_phantom_marker(root: &JavaType, path: &[usize], facts: &FactSet) -> bool {
    let effective = EffectiveFacts::new(facts);
    let mut child = root.clone();
    for index in path {
        if owner(&child, &effective).is_some() {
            return true;
        }
        let Some(next) = RustSlotShape::native_child_type_at_path(&child, &[*index]) else {
            return false;
        };
        child = next;
    }
    false
}

/// The renderer's collection classifier also accepts foreign same-leaf
/// spellings. A retained child proof requires an actual default native owner.
fn selected_container(ty: &JavaType, facts: &EffectiveFacts<'_>) -> bool {
    let JavaType::Named { name, .. } = crate::types::without_nullable(ty) else {
        return false;
    };
    let short = name.rsplit('.').next().unwrap();
    let package = match short {
        "Collection"
        | "List"
        | "ArrayList"
        | "LinkedList"
        | "Vector"
        | "Stack"
        | "Set"
        | "HashSet"
        | "TreeSet"
        | "LinkedHashSet"
        | "SortedSet"
        | "NavigableSet"
        | "EnumSet"
        | "Map"
        | "HashMap"
        | "TreeMap"
        | "LinkedHashMap"
        | "SortedMap"
        | "NavigableMap"
        | "WeakHashMap"
        | "IdentityHashMap"
        | "Hashtable"
        | "AbstractMap"
        | "AbstractCollection"
        | "AbstractList"
        | "AbstractSequentialList"
        | "AbstractSet"
        | "Queue"
        | "Deque"
        | "ArrayDeque"
        | "PriorityQueue" => "java.util",
        "ConcurrentHashMap"
        | "ConcurrentMap"
        | "ConcurrentNavigableMap"
        | "ConcurrentSkipListMap"
        | "CopyOnWriteArrayList"
        | "CopyOnWriteArraySet" => "java.util.concurrent",
        _ => return false,
    };
    let qualified = format!("{package}.{short}");
    if name != short && name != &qualified {
        return false;
    }
    !facts.parsed_source_controls_native_carrier(ty)
        && [name.as_str(), qualified.as_str()]
            .into_iter()
            .all(|owner| {
                facts.allows_platform_hierarchy_fallback(owner)
                    && !crate::native_jdk_string::replacement_backend_selected(owner, facts)
            })
}

/// Descend only actual array/collection storage, never Class<T>'s phantom T.
pub(crate) fn at_path(
    shape: &RustSlotShape,
    path: &[usize],
    facts: &FactSet,
    reps: &RepresentationPlan,
) -> Option<Header> {
    let effective = EffectiveFacts::new(facts);
    let mut child = shape.clone();
    for index in path {
        if owner(&child.java_ty, &effective).is_some() {
            return None;
        }
        if !crate::slot_render::native_allocation_has_outer_carrier(&child.java_ty, &effective) {
            return None;
        }
        if !matches!(
            crate::types::without_nullable(&child.java_ty),
            JavaType::Array(_)
        ) && !selected_container(&child.java_ty, &effective)
        {
            return None;
        }
        if let JavaType::Named { name, .. } = crate::types::without_nullable(&child.java_ty) {
            if crate::native_jdk_string::replacement_backend_selected(name, &effective) {
                return None;
            }
        }
        child = crate::shape_projection::native_collection_stored_child_shape(
            &child, *index, facts, reps,
        )?;
    }
    physical(&child, facts, reps)
}

#[cfg(test)]
#[path = "native_class_header_tests.rs"]
mod tests;
