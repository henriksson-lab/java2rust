//! Shared physical native-Spliterator view schema. Classification is separate
//! from native owner admission: callers must retain source-shadow authority.
use crate::facts::FactSet;
use crate::java_ir::{JavaType, PrimitiveType, WildcardBound};
use crate::representation::RepresentationPlan;
use crate::slot_shape::{BorrowTarget, OwnershipShape, RustSlotShape, ViewShape};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum NativeSpliteratorKind {
    Object,
    Int,
    Long,
    Double,
}
impl NativeSpliteratorKind {
    /// Finite type classification only, never original-owner binding evidence.
    pub(crate) fn for_java_type(ty: &JavaType) -> Option<Self> {
        let JavaType::Named { name, args } = crate::types::without_nullable(ty) else {
            return None;
        };
        Some(match name.as_str() {
            "Spliterator" | "java.util.Spliterator" | "JavaUtilSpliterator" if args.len() == 1 => {
                Self::Object
            }
            "Spliterator.OfInt" | "java.util.Spliterator.OfInt" if args.is_empty() => Self::Int,
            "Spliterator.OfLong" | "java.util.Spliterator.OfLong" if args.is_empty() => Self::Long,
            "Spliterator.OfDouble" | "java.util.Spliterator.OfDouble" if args.is_empty() => {
                Self::Double
            }
            _ => return None,
        })
    }
    fn primitive(self) -> Option<PrimitiveType> {
        match self {
            Self::Object => None,
            Self::Int => Some(PrimitiveType::Int),
            Self::Long => Some(PrimitiveType::Long),
            Self::Double => Some(PrimitiveType::Double),
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct NativeSpliteratorProtocolShapes {
    pub item: RustSlotShape,
    pub action: RustSlotShape,
    pub comparator: RustSlotShape,
}
fn wildcard_read_argument(item: &JavaType) -> JavaType {
    // Nullable is an enclosing storage qualifier, not part of Java's wildcard
    // bound. Leave deeper null shells and genuine Optional objects in place.
    match item {
        JavaType::Nullable(inner) => crate::types::nullable_java_type(JavaType::Wildcard(Some(
            WildcardBound::Super(inner.clone()),
        ))),
        _ => JavaType::Wildcard(Some(WildcardBound::Super(Box::new(item.clone())))),
    }
}
fn facade(owner: &str, argument: Option<&RustSlotShape>) -> RustSlotShape {
    let mut result = RustSlotShape::for_storage(JavaType::Named {
        name: format!("java.util.function.{owner}"),
        args: argument
            .map(|item| wildcard_read_argument(&item.java_ty))
            .into_iter()
            .collect(),
    });
    // Comparator lives in java.util, unlike callback facades.
    if owner == "Comparator" {
        if let JavaType::Named { name, .. } = &mut result.java_ty {
            *name = "java.util.Comparator".into();
        }
    }
    result.ownership = OwnershipShape::Owned;
    result.borrow_target = BorrowTarget::Carrier;
    result.view = ViewShape::Native;
    if let Some(item) = argument {
        result.retain_nominal_java_type(&JavaType::Named {
            name: if owner == "Comparator" {
                "java.util.Comparator".into()
            } else {
                format!("java.util.function.{owner}")
            },
            args: vec![JavaType::Wildcard(Some(WildcardBound::Super(Box::new(
                crate::types::without_nullable(item.nominal_java_type()).clone(),
            ))))],
        });
        if item.native_allocation != Default::default() {
            result.require_native_allocation_at(&[0], item.native_allocation);
        }
        for (path, placement) in &item.nested_native_allocations {
            let mut nested = vec![0];
            nested.extend(path);
            result.require_native_allocation_at(&nested, *placement);
        }
        result.nested_collection_views = item.nested_collection_views.clone();
        if item.view != ViewShape::Native
            && !result
                .nested_collection_views
                .iter()
                .any(|(ty, _)| ty == &item.java_ty)
        {
            result
                .nested_collection_views
                .push((item.java_ty.clone(), item.view.clone()));
        }
    }
    result
}
/// Pure schema construction; does not render, rediscover representations or
/// promote a root domain into an element domain. Item is the solved full slot.
pub(crate) fn native_view_protocol_shapes_unprojected(
    kind: NativeSpliteratorKind,
    item: &RustSlotShape,
) -> Option<NativeSpliteratorProtocolShapes> {
    let (action, comparator) = if let Some(primitive) = kind.primitive() {
        if item.java_ty != JavaType::Primitive(primitive) {
            return None;
        }
        let (action, boxed) = match primitive {
            PrimitiveType::Int => ("IntConsumer", "java.lang.Integer"),
            PrimitiveType::Long => ("LongConsumer", "java.lang.Long"),
            PrimitiveType::Double => ("DoubleConsumer", "java.lang.Double"),
            _ => return None,
        };
        let boxed = RustSlotShape::for_storage(JavaType::Named {
            name: boxed.into(),
            args: vec![],
        });
        (facade(action, None), facade("Comparator", Some(&boxed)))
    } else {
        if matches!(
            crate::types::without_nullable(&item.java_ty),
            JavaType::Void | JavaType::Primitive(_)
        ) {
            return None;
        }
        (
            facade("Consumer", Some(item)),
            facade("Comparator", Some(item)),
        )
    };
    Some(NativeSpliteratorProtocolShapes {
        item: item.clone(),
        action,
        comparator,
    })
}
/// Representation-aware callers already supplied a solved Item slot; no
/// context-free reconstruction may discard its qualifiers. Validate the two
/// canonical native facade owners before exposing them to source emission.
pub(crate) fn native_view_protocol_shapes(
    kind: NativeSpliteratorKind,
    item: &RustSlotShape,
    facts: &FactSet,
    _representations: &RepresentationPlan,
) -> Option<NativeSpliteratorProtocolShapes> {
    let shapes = native_view_protocol_shapes_unprojected(kind, item)?;
    let effective = crate::effective_facts::EffectiveFacts::new(facts);
    effective.native_functional_carrier(&shapes.action.java_ty)?;
    effective.native_functional_carrier(&shapes.comparator.java_ty)?;
    Some(shapes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::effective_facts::EffectiveFacts;
    use crate::storage_strategy::StoragePlacement;
    fn named(name: &str, args: Vec<JavaType>) -> JavaType {
        JavaType::Named {
            name: name.into(),
            args,
        }
    }
    fn physical_input(shape: &RustSlotShape, facts: &FactSet) -> JavaType {
        crate::shape_projection::native_protocol_child_java_type(
            &shape.java_ty,
            0,
            &EffectiveFacts::new(facts),
        )
        .unwrap()
    }
    #[test]
    fn native_spliterator_shape_object_read_matches_retained_callback_projection() {
        let facts = FactSet::default();
        let reps = RepresentationPlan::default();
        let item = RustSlotShape::for_storage(named("Provider", vec![]));
        let shapes =
            native_view_protocol_shapes(NativeSpliteratorKind::Object, &item, &facts, &reps)
                .unwrap();
        assert_eq!(shapes.item, item);
        for facade in [&shapes.action, &shapes.comparator] {
            assert_eq!(
                physical_input(facade, &facts),
                named("java.lang.Object", vec![])
            );
            assert_eq!(facade.ownership, OwnershipShape::Owned);
            assert_eq!(facade.borrow_target, BorrowTarget::Carrier);
            let inputs = crate::shape_projection::retained_native_functional_input_shapes(
                facade, &facts, &reps,
            )
            .unwrap();
            assert!(
                inputs
                    .iter()
                    .all(|slot| slot.java_ty == physical_input(facade, &facts))
            );
        }
    }
    #[test]
    fn native_spliterator_shape_nullable_shell_and_genuine_optional_stay_distinct() {
        let optional = named("java.util.Optional", vec![named("Provider", vec![])]);
        let mut item =
            RustSlotShape::for_storage(crate::types::nullable_java_type(optional.clone()));
        item.retain_nominal_java_type(&optional);
        let shapes =
            native_view_protocol_shapes_unprojected(NativeSpliteratorKind::Object, &item).unwrap();
        for facade in [&shapes.action, &shapes.comparator] {
            assert_eq!(
                physical_input(facade, &FactSet::default()),
                crate::types::nullable_java_type(named("java.lang.Object", vec![]))
            );
            let JavaType::Named { args, .. } = facade.nominal_java_type() else {
                panic!("facade descriptor");
            };
            assert_eq!(
                args,
                &vec![JavaType::Wildcard(Some(WildcardBound::Super(Box::new(
                    optional.clone()
                ))))]
            );
        }
        let plain = RustSlotShape::for_storage(optional);
        let plain =
            native_view_protocol_shapes_unprojected(NativeSpliteratorKind::Object, &plain).unwrap();
        assert_eq!(
            physical_input(&plain.action, &FactSet::default()),
            named("java.lang.Object", vec![])
        );
    }
    #[test]
    fn native_spliterator_shape_preserves_nested_domain_without_parent_domain_promotion() {
        let mut item = RustSlotShape::for_storage(named(
            "java.util.List",
            vec![named("java.util.Set", vec![JavaType::String])],
        ));
        let shared = StoragePlacement::new(true, false, false);
        let sync = StoragePlacement::new(true, false, true);
        item.require_native_allocation_at(&[], shared);
        item.require_native_allocation_at(&[0], sync);
        item.view = ViewShape::ListInterface;
        item.nested_collection_views.push((
            named("java.util.Set", vec![JavaType::String]),
            ViewShape::JavaSemanticHash,
        ));
        let shapes =
            native_view_protocol_shapes_unprojected(NativeSpliteratorKind::Object, &item).unwrap();
        assert_eq!(shapes.item, item);
        for facade in [&shapes.action, &shapes.comparator] {
            assert_eq!(facade.native_allocation, StoragePlacement::default());
            assert!(
                facade
                    .nested_native_allocations
                    .contains(&(vec![0], shared))
            );
            assert!(
                facade
                    .nested_native_allocations
                    .contains(&(vec![0, 0], sync))
            );
            assert!(
                facade
                    .nested_collection_views
                    .contains(&(item.java_ty.clone(), ViewShape::ListInterface))
            );
        }
    }
    #[test]
    fn native_spliterator_shape_primitive_actions_and_boxed_comparators_are_distinct() {
        for (kind, primitive, action, boxed) in [
            (
                NativeSpliteratorKind::Int,
                PrimitiveType::Int,
                "IntConsumer",
                "Integer",
            ),
            (
                NativeSpliteratorKind::Long,
                PrimitiveType::Long,
                "LongConsumer",
                "Long",
            ),
            (
                NativeSpliteratorKind::Double,
                PrimitiveType::Double,
                "DoubleConsumer",
                "Double",
            ),
        ] {
            let item = RustSlotShape::conservative(JavaType::Primitive(primitive));
            let shapes = native_view_protocol_shapes_unprojected(kind, &item).unwrap();
            assert_eq!(shapes.item, item);
            assert_eq!(
                shapes.action.java_ty,
                named(&format!("java.util.function.{action}"), vec![])
            );
            assert_eq!(
                shapes.comparator.java_ty,
                named(
                    "java.util.Comparator",
                    vec![JavaType::Wildcard(Some(WildcardBound::Super(Box::new(
                        named(&format!("java.lang.{boxed}"), vec![])
                    ))))]
                )
            );
        }
        assert!(
            native_view_protocol_shapes_unprojected(
                NativeSpliteratorKind::Int,
                &RustSlotShape::conservative(JavaType::Primitive(PrimitiveType::Long))
            )
            .is_none()
        );
    }
    #[test]
    fn native_spliterator_shape_facade_source_shadow_keeps_authority() {
        // This API consumes settled capability facts, not parser SourceNames.
        // Resolver's engine leaf name alone is not the canonical owner proof.
        let mut facts = FactSet::default();
        facts
            .type_capability_overrides
            .push(crate::facts::TypeCapabilityOverride {
                type_name: "java.util.function.Consumer".into(),
                copy: None,
                clone: None,
                string_like: None,
                sequence_like: None,
                implements: vec![],
                extends: None,
                final_type: None,
                object_safe_trait: None,
                provenance: crate::facts::FactProvenance::ParsedSource,
            });
        let item = RustSlotShape::for_storage(JavaType::String);
        assert!(
            native_view_protocol_shapes(
                NativeSpliteratorKind::Object,
                &item,
                &facts,
                &RepresentationPlan::default()
            )
            .is_none(),
            "an exact parsed-source owner cannot acquire native callback authority"
        );
        facts.type_capability_overrides[0].type_name = "Consumer".into();
        assert!(
            native_view_protocol_shapes(
                NativeSpliteratorKind::Object,
                &item,
                &facts,
                &RepresentationPlan::default()
            )
            .is_some(),
            "unrelated default-package Consumer must not hide explicitly canonical native owner"
        );
    }
}
