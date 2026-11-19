//! A destination plan for a reference-valued aggregate, not an existing header.
//! Leaves must independently prove selected native Class/default Object ABI.
use crate::{
    effective_facts::EffectiveFacts,
    facts::FactSet,
    java_ir::{Expr, JavaType, Literal},
    representation::RepresentationPlan,
    rust_ir::RustType,
    slot_shape::{BorrowTarget, OwnershipShape, RustSlotShape, ViewShape},
    types::TypeEnv,
};
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Family {
    NativeClass,
    DefaultObject,
}
#[derive(Debug, Clone)]
pub(crate) struct PlannedJoin {
    pub(crate) family: Family,
    pub(crate) owning_shape: RustSlotShape,
    pub(crate) nullable: bool,
}
fn object_owner(ty: &JavaType, env: &TypeEnv, facts: &FactSet) -> bool {
    let JavaType::Named { name, args } = crate::types::without_nullable(ty) else {
        return false;
    };
    if !args.is_empty() || !matches!(name.as_str(), "Object" | "java.lang.Object") {
        return false;
    }
    let prefix = name.split('.').next().unwrap();
    if env.is_type_parameter_name(name)
        || env.is_type_parameter_name(prefix)
        || env.local_type_prefix_blocks(prefix)
        || crate::call_plan::java_type_owner_is_parsed_source(name, env, facts)
        || env
            .static_type_alias(name)
            .is_some_and(|owner| !matches!(owner, "Object" | "java.lang.Object"))
    {
        return false;
    }
    if let Some(scope) = env.scoped_type_prefix_bindings() {
        if name.contains('.') && scope.get(prefix).is_some() {
            return false;
        }
        if scope.get(name).is_some_and(|selected| {
            selected.is_none_or(|owner| !matches!(owner, "Object" | "java.lang.Object"))
        }) {
            return false;
        }
    }
    let effective = EffectiveFacts::new(facts);
    effective.native_erased_object_carrier(ty)
        && [name.as_str(), "java.lang.Object"]
            .into_iter()
            .all(|owner| !crate::native_jdk_string::replacement_backend_selected(owner, &effective))
}
fn owned_nonnull(mut shape: RustSlotShape) -> RustSlotShape {
    shape.java_ty = crate::types::without_nullable(&shape.java_ty).clone();
    shape.ownership = OwnershipShape::Owned;
    shape.borrow_target = BorrowTarget::Carrier;
    shape
}
fn object_mode(
    shape: &RustSlotShape,
    facts: &FactSet,
    reps: &RepresentationPlan,
) -> Option<RustType> {
    let mode =
        crate::slot_render::rust_type_for_slot_with_facts_and_representations(shape, facts, reps);
    match &mode {
        RustType::Named(name)
            if matches!(name.as_str(), "JavaErasedValue" | "JavaSyncErasedReference") =>
        {
            Some(mode)
        }
        RustType::Generic { base, args }
            if base == "Box"
                && matches!(args.as_slice(),[RustType::DynTrait(name)]if name=="std::any::Any") =>
        {
            Some(mode)
        }
        _ => None,
    }
}
fn object_geometry(
    shape: &RustSlotShape,
    mode: &RustType,
    facts: &FactSet,
    reps: &RepresentationPlan,
) -> bool {
    if matches!(mode, RustType::Named(_))
        && !crate::erased_reference_storage::canonical_header_slot(shape, facts)
    {
        return false;
    }
    let actual =
        crate::slot_render::rust_type_for_slot_with_facts_and_representations(shape, facts, reps);
    fn option(inner: RustType) -> RustType {
        RustType::Option(Box::new(inner))
    }
    let nullable = shape.optional_element_type().is_some();
    let owned = if nullable {
        option(mode.clone())
    } else {
        mode.clone()
    };
    match shape.ownership {
        OwnershipShape::Owned => actual == owned,
        OwnershipShape::SharedBorrow | OwnershipShape::MutableBorrow => {
            if shape.borrow_target != BorrowTarget::Carrier {
                return false;
            }
            let ref_to = |inner: &RustType| matches!(&actual,RustType::Ref{inner:actual,..}if actual.as_ref()==inner);
            ref_to(&owned)
                || (nullable
                    && matches!(&actual,RustType::Option(element) if matches!(element.as_ref(),RustType::Ref{inner,..}if inner.as_ref()==mode)))
        }
        _ => false,
    }
}
pub(crate) fn plan(
    expr: &Expr,
    env: &TypeEnv,
    facts: &FactSet,
    reps: &RepresentationPlan,
    mut leaf: impl FnMut(&Expr) -> Option<RustSlotShape>,
) -> Option<PlannedJoin> {
    if !matches!(expr, Expr::Ternary { .. } | Expr::Switch { .. }) {
        return None;
    }
    fn collect<'a>(expr: &'a Expr, out: &mut Vec<&'a Expr>) {
        match expr {
            Expr::Ternary {
                then_expr,
                else_expr,
                ..
            } => {
                collect(then_expr, out);
                collect(else_expr, out);
            }
            Expr::Switch { cases, .. } => {
                for case in cases {
                    collect(&case.value, out);
                }
            }
            _ => out.push(expr),
        }
    }
    let mut leaves = Vec::new();
    collect(expr, &mut leaves);
    if leaves.is_empty() {
        return None;
    }
    let mut class = None;
    let mut object = None;
    let mut mode = None;
    let mut nullable = false;
    for expr in leaves {
        if matches!(expr, Expr::Literal(Literal::Null)) {
            nullable = true;
            continue;
        }
        let shape = leaf(expr)?;
        nullable |= shape.optional_element_type().is_some();
        if crate::native_class_header::physical_in_env(&shape, env, facts, reps).is_some() {
            if class.is_none() {
                class = Some(owned_nonnull(shape));
            }
        } else if object_owner(&shape.java_ty, env, facts) {
            if !matches!(shape.view, ViewShape::Native | ViewShape::ErasedObjectView)
                || !shape.nested_native_allocations.is_empty()
                || !shape.nested_collection_views.is_empty()
                || shape.erased_reference_storage.has_nested()
            {
                return None;
            }
            let current = owned_nonnull(shape.clone());
            let current_mode = object_mode(&current, facts, reps)?;
            if !object_geometry(&shape, &current_mode, facts, reps) {
                return None;
            }
            if mode.as_ref().is_some_and(|mode| mode != &current_mode) {
                return None;
            }
            mode = Some(current_mode);
            if object.is_none() {
                object = Some(current);
            }
        } else {
            return None;
        }
    }
    // No general Unknown/common-type upgrade and no Object/Object framework.
    let mut class = class?;
    let (family, mut owning_shape) = if let Some(object) = object {
        (Family::DefaultObject, object)
    } else {
        let JavaType::Named { args, .. } = &mut class.java_ty else {
            return None;
        };
        *args = vec![JavaType::Wildcard(None)];
        class.nominal_java_ty = None;
        (Family::NativeClass, class)
    };
    if nullable {
        owning_shape.java_ty = crate::types::nullable_java_type(owning_shape.java_ty);
    }
    Some(PlannedJoin {
        family,
        owning_shape,
        nullable,
    })
}

#[cfg(test)]
#[path = "reference_aggregate_join_tests.rs"]
mod tests;
