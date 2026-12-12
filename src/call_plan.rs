use std::collections::BTreeSet;

#[cfg(test)]
#[path = "call_plan_character_identifier_tests.rs"]
mod character_identifier_contracts;

#[cfg(test)]
#[path = "call_plan_character_digit_tests.rs"]
mod character_digit_contracts;

#[cfg(test)]
#[path = "call_plan_native_string_factory_tests.rs"]
mod native_string_factory_contracts;

pub(crate) fn native_map_entry_accessor_index(name: &str) -> Option<usize> {
    match name {
        "getKey" | "get_key" => Some(0),
        "getValue" | "get_value" => Some(1),
        _ => None,
    }
}

use crate::coercion::OptionalReceiverProjection;

/// The Java operations implicitly performed by enhanced-for. Resolution and
/// lowering share this selected call instead of separately guessing a source
/// iterator method or treating an Iterable as contiguous storage.
pub(crate) struct EnhancedForIteratorPlan {
    pub call: Expr,
    pub element_type: JavaType,
}

/// A checked native iterator reads Java references from one retained allocation.
/// Arrays have Java's indexed enhanced-for semantics and are not collections.
pub(crate) fn retained_native_iteration_element_type(
    shape: &RustSlotShape,
    facts: &FactSet,
) -> Option<JavaType> {
    if !shape.native_allocation.shared()
        && shape.view != crate::slot_shape::ViewShape::CheckedTreeCollection
    {
        return None;
    }
    EffectiveFacts::new(facts).retained_native_collection_kind(&shape.java_ty)?;
    RustSlotShape::native_child_type_at_path(&shape.java_ty, &[0])
}

pub(crate) fn plan_enhanced_for_iterator(
    iterable: &Expr,
    types: &TypeEnv,
    current_type: &str,
    symbols: &crate::resolve::SourceSymbols,
    facts: &FactSet,
) -> Option<EnhancedForIteratorPlan> {
    let ty = crate::types::infer_expr_type(iterable, types);
    let native_element = EffectiveFacts::new(facts).native_iterable_element_type(&ty);
    let resolved = if native_element.is_some() {
        None
    } else {
        Some(crate::resolve::resolve_source_call_with_types(
            Some(iterable),
            "iterator",
            &[],
            current_type,
            symbols,
            types,
            facts,
        )?)
    };
    let element_type = if let Some(element) = native_element {
        element
    } else {
        let call = resolved.as_ref()?;
        let JavaType::Named { name, args } = &call.return_type else {
            return None;
        };
        if !matches!(
            crate::stdlib::canonical_external_receiver_type_key(name)
                .rsplit('.')
                .next(),
            Some("Iterator" | "CloseableIterator" | "ListIterator")
        ) || args.len() != 1
            || java_type_owner_is_parsed_source(name, types, facts)
        {
            return None;
        }
        crate::types::generic_read_type(&args[0])
    };
    Some(EnhancedForIteratorPlan {
        call: Expr::Call { origin: Default::default(),
            type_args: Vec::new(),
            receiver: Some(Box::new(iterable.clone())),
            name: "iterator".to_string(),
            args: Vec::new(),
            resolved,
        },
        element_type,
    })
}
use crate::conversion_plan::{
    LoweredSlotExprConversionPlan, LoweredType, Slot, argument_slot, index_slot,
    plan_lowered_slot_conversion, receiver_method_autoref_satisfies_optional_slot,
};
use crate::effective_facts::EffectiveFacts;
use crate::facts::{
    AccessorInlinePolicy, CallableKey, ExternalApiArgumentEffectFact, ExternalApiRole,
    ExternalArgumentAliasPolicy, ExternalFactLookupIndex, ExternalLibraryMode, FacadeAbiFact,
    FacadeSlot, FactProvenance, FactSet, HierarchyStrategy, NullabilityState, ReceiverAbi,
    ReceiverMutabilityFact, ResultAbi, Staticness, TrivialAccessorKind, TypePattern,
    external_parameter_nullability_policy,
};
use crate::java_ir::{
    CallKind, Expr, JavaType, LambdaBody, PrimitiveType, ResolvedCall, ResolvedConstructor,
};
use crate::representation::RepresentationPlan;
use crate::shape_projection::{
    apply_borrowed_sequence_content_projection, apply_borrowed_string_content_projection,
    apply_required_dispatch, borrowed_sequence_element_shape, java_type_is_erased_object_storage,
    rust_slot_shape_from_facade_arg_slot, storage_arg_shape_with_effective_facts,
    value_shape_for_java_type,
};
use crate::signature::SignaturePlan;
use crate::slot_shape::{
    DispatchShape, MutabilityShape, OwnershipShape, RustSlotShape, ViewShape,
    java_types_have_same_erased_identity,
};
use crate::types::{TypeEnv, infer_expr_type};

#[derive(Debug, Clone, PartialEq)]
pub enum CallTargetPlan<'a> {
    StaticSelf {
        rust_name: &'a str,
    },
    StaticOwner {
        owner: String,
        rust_name: String,
    },
    InstanceReceiver {
        receiver: &'a Expr,
        rust_name: &'a str,
    },
    InstanceSelf {
        rust_name: &'a str,
    },
    FallbackSelf {
        rust_name: String,
    },
    FallbackReceiver {
        receiver: &'a Expr,
        rust_name: String,
    },
    FallbackFree {
        rust_name: String,
    },
    JavaClassStatic {
        rust_name: String,
    },
    NativeCollectionMethod {
        receiver: &'a Expr,
        receiver_ty: Option<JavaType>,
        method: NativeCollectionMethod,
    },
    NativeCollectionStatic {
        method: NativeCollectionStaticMethod,
    },
    NativeJavaInstance {
        receiver: &'a Expr,
        method: NativeJavaInstanceMethod,
    },
    NativeJavaStatic {
        method: NativeJavaStaticMethod,
    },
    ExternalCrateReceiver {
        receiver: &'a Expr,
        receiver_type: String,
        method_name: String,
        crate_name: String,
        rust_name: String,
        mutates_receiver: bool,
    },
    ExternalFacadeReceiver {
        receiver: &'a Expr,
        rust_path: String,
        receiver_abi: ReceiverAbi,
        /// Physical result transport from the same selected provider ABI.
        result_abi: crate::facts::ResultAbi,
        mutates_receiver: bool,
        noop_facade_method_call: bool,
        receiver_type: String,
        method_name: String,
        arg_count: usize,
    },
    SuperBoundary {
        declaring_type: String,
        rust_name: String,
        return_type: JavaType,
    },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum CallTargetSignatureOwner<'receiver, 'target> {
    CurrentType,
    StaticOwner(&'target str),
    Receiver(&'receiver Expr),
    CallReceiver,
}

impl<'a> CallTargetPlan<'a> {
    pub fn receiver_expr(&self) -> Option<&'a Expr> {
        match self {
            CallTargetPlan::InstanceReceiver { receiver, .. }
            | CallTargetPlan::FallbackReceiver { receiver, .. }
            | CallTargetPlan::ExternalCrateReceiver { receiver, .. }
            | CallTargetPlan::NativeCollectionMethod { receiver, .. }
            | CallTargetPlan::NativeJavaInstance { receiver, .. } => Some(receiver),
            CallTargetPlan::ExternalFacadeReceiver {
                receiver,
                receiver_abi,
                ..
            } if *receiver_abi != ReceiverAbi::AssociatedFunction => Some(receiver),
            CallTargetPlan::StaticSelf { .. }
            | CallTargetPlan::StaticOwner { .. }
            | CallTargetPlan::InstanceSelf { .. }
            | CallTargetPlan::FallbackSelf { .. }
            | CallTargetPlan::FallbackFree { .. }
            | CallTargetPlan::JavaClassStatic { .. }
            | CallTargetPlan::ExternalFacadeReceiver { .. }
            | CallTargetPlan::NativeCollectionStatic { .. }
            | CallTargetPlan::NativeJavaStatic { .. }
            | CallTargetPlan::SuperBoundary { .. } => None,
        }
    }

    pub fn adapts_optional_instance_receiver(&self) -> bool {
        matches!(
            self,
            CallTargetPlan::InstanceReceiver { .. }
                | CallTargetPlan::FallbackReceiver { .. }
                | CallTargetPlan::ExternalCrateReceiver { .. }
                | CallTargetPlan::NativeJavaInstance { .. }
                | CallTargetPlan::ExternalFacadeReceiver {
                    receiver_abi: ReceiverAbi::BorrowedSelf
                        | ReceiverAbi::MutBorrowedSelf
                        | ReceiverAbi::OwnedSelf
                        | ReceiverAbi::FreeFunction,
                    ..
                }
        ) && !matches!(
            self,
            CallTargetPlan::NativeJavaInstance {
                method: NativeJavaInstanceMethod::OptionalIsPresent
                    | NativeJavaInstanceMethod::OptionalGet
                    | NativeJavaInstanceMethod::OptionalOrElse,
                ..
            }
        )
    }

    pub fn mutates_receiver(&self) -> bool {
        match self {
            CallTargetPlan::ExternalCrateReceiver {
                mutates_receiver, ..
            }
            | CallTargetPlan::ExternalFacadeReceiver {
                mutates_receiver, ..
            } => *mutates_receiver,
            _ => false,
        }
    }

    /// A checked identity returns an argument with its reference identity
    /// intact, while adding a non-null postcondition to the result.
    pub(crate) fn checked_identity_argument_index(&self) -> Option<usize> {
        matches!(
            self,
            CallTargetPlan::NativeJavaStatic {
                method: NativeJavaStaticMethod::ObjectsRequireNonNull,
            }
        )
        .then_some(0)
    }

    pub(crate) fn rust_method_name(&self) -> Option<&str> {
        match self {
            CallTargetPlan::InstanceReceiver { rust_name, .. }
            | CallTargetPlan::InstanceSelf { rust_name }
            | CallTargetPlan::StaticSelf { rust_name } => Some(*rust_name),
            CallTargetPlan::FallbackReceiver { rust_name, .. }
            | CallTargetPlan::FallbackSelf { rust_name }
            | CallTargetPlan::FallbackFree { rust_name }
            | CallTargetPlan::StaticOwner { rust_name, .. }
            | CallTargetPlan::SuperBoundary { rust_name, .. } => Some(rust_name.as_str()),
            CallTargetPlan::ExternalFacadeReceiver { rust_path, .. } => {
                Some(rust_path.rsplit("::").next().unwrap_or(rust_path))
            }
            CallTargetPlan::ExternalCrateReceiver { rust_name, .. } => Some(rust_name.as_str()),
            CallTargetPlan::JavaClassStatic { rust_name } => Some(rust_name.as_str()),
            CallTargetPlan::NativeCollectionMethod { .. }
            | CallTargetPlan::NativeCollectionStatic { .. }
            | CallTargetPlan::NativeJavaInstance { .. }
            | CallTargetPlan::NativeJavaStatic { .. } => None,
        }
    }

    pub(crate) fn is_fallback_receiver_method(&self, method: &str) -> bool {
        matches!(
            self,
            CallTargetPlan::FallbackReceiver { rust_name, .. } if rust_name == method
        )
    }

    pub(crate) fn uses_receiver_argument_lowering(&self) -> bool {
        matches!(
            self,
            CallTargetPlan::FallbackReceiver { .. }
                | CallTargetPlan::ExternalCrateReceiver { .. }
                | CallTargetPlan::NativeCollectionMethod { .. }
                | CallTargetPlan::ExternalFacadeReceiver {
                    receiver_abi: ReceiverAbi::BorrowedSelf
                        | ReceiverAbi::MutBorrowedSelf
                        | ReceiverAbi::OwnedSelf
                        | ReceiverAbi::FreeFunction,
                    ..
                }
        )
    }

    pub(crate) fn signature_owner_source(&self) -> Option<CallTargetSignatureOwner<'a, '_>> {
        match self {
            CallTargetPlan::StaticOwner { owner, .. } if owner == "Self" => {
                Some(CallTargetSignatureOwner::CurrentType)
            }
            CallTargetPlan::StaticOwner { owner, .. } => {
                Some(CallTargetSignatureOwner::StaticOwner(owner.as_str()))
            }
            CallTargetPlan::StaticSelf { .. }
            | CallTargetPlan::FallbackSelf { .. }
            | CallTargetPlan::FallbackFree { .. }
            | CallTargetPlan::InstanceSelf { .. } => Some(CallTargetSignatureOwner::CurrentType),
            CallTargetPlan::InstanceReceiver { receiver, .. }
            | CallTargetPlan::FallbackReceiver { receiver, .. }
            | CallTargetPlan::ExternalCrateReceiver { receiver, .. } => {
                Some(CallTargetSignatureOwner::Receiver(receiver))
            }
            CallTargetPlan::ExternalFacadeReceiver { .. } => {
                Some(CallTargetSignatureOwner::CallReceiver)
            }
            _ => None,
        }
    }

    pub(crate) fn receiver_overload_current_name(&self) -> Option<&str> {
        match self {
            CallTargetPlan::FallbackReceiver { rust_name, .. } => Some(rust_name.as_str()),
            CallTargetPlan::InstanceReceiver { rust_name, .. } => Some(*rust_name),
            _ => None,
        }
    }

    pub(crate) fn into_fallback_receiver_with_rust_name(self, rust_name: String) -> Self {
        match self {
            CallTargetPlan::FallbackReceiver { receiver, .. }
            | CallTargetPlan::InstanceReceiver { receiver, .. } => {
                CallTargetPlan::FallbackReceiver {
                    receiver,
                    rust_name,
                }
            }
            other => other,
        }
    }
}

pub(crate) fn non_self_trivial_accessor_target<'a>(
    receiver: Option<&'a Expr>,
    rust_name: &'a str,
) -> Option<CallTargetPlan<'a>> {
    receiver.map(|receiver| CallTargetPlan::InstanceReceiver {
        receiver,
        rust_name,
    })
}

pub(crate) fn retarget_static_call_to_receiver_if<'a>(
    target: CallTargetPlan<'a>,
    receiver: Option<&'a Expr>,
    should_retarget: bool,
) -> CallTargetPlan<'a> {
    if !should_retarget {
        return target;
    }
    let Some(receiver) = receiver else {
        return target;
    };
    match target {
        CallTargetPlan::StaticOwner { rust_name, .. } => CallTargetPlan::FallbackReceiver {
            receiver,
            rust_name,
        },
        CallTargetPlan::ExternalFacadeReceiver {
            rust_path,
            receiver_abi: ReceiverAbi::AssociatedFunction,
            ..
        } => CallTargetPlan::FallbackReceiver {
            receiver,
            rust_name: rust_path
                .rsplit("::")
                .next()
                .unwrap_or(&rust_path)
                .to_string(),
        },
        other => other,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ReceiverSlotPlan {
    receiver_abi: ReceiverAbi,
    slot: Option<Slot>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct OptionalReceiverSlotPlan {
    receiver_abi: ReceiverAbi,
    slot: Slot,
    projection: OptionalReceiverProjection,
    element_ownership: OwnershipShape,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct OptionalReceiverSlotProjectionPlan {
    element_shape: Option<RustSlotShape>,
    conversion: Option<LoweredSlotExprConversionPlan>,
}

impl ReceiverSlotPlan {
    fn new(receiver_abi: ReceiverAbi, slot: Option<Slot>) -> Self {
        Self { receiver_abi, slot }
    }

    #[cfg(test)]
    pub(crate) fn receiver_abi(&self) -> ReceiverAbi {
        self.receiver_abi
    }

    #[cfg(test)]
    pub(crate) fn slot(&self) -> Option<&Slot> {
        self.slot.as_ref()
    }

    pub(crate) fn into_slot(self) -> Option<Slot> {
        self.slot
    }
}

impl OptionalReceiverSlotPlan {
    fn new(
        receiver_abi: ReceiverAbi,
        slot: Slot,
        projection: OptionalReceiverProjection,
        element_ownership: OwnershipShape,
    ) -> Self {
        Self {
            receiver_abi,
            slot,
            projection,
            element_ownership,
        }
    }

    #[cfg(test)]
    pub(crate) fn receiver_abi(&self) -> ReceiverAbi {
        self.receiver_abi
    }

    #[cfg(test)]
    pub(crate) fn slot(&self) -> &Slot {
        &self.slot
    }

    pub(crate) fn projection(&self) -> OptionalReceiverProjection {
        self.projection
    }

    #[cfg(test)]
    pub(crate) fn element_ownership(&self) -> OwnershipShape {
        self.element_ownership
    }

    pub(crate) fn projection_plan_for_option_shape(
        &self,
        option_shape: RustSlotShape,
        facts: &FactSet,
    ) -> OptionalReceiverSlotProjectionPlan {
        let target_shape = match &self.slot {
            Slot::Assignment(shape) | Slot::Return(shape) | Slot::Argument(shape) => shape,
            _ => {
                return OptionalReceiverSlotProjectionPlan::none();
            }
        };
        let Some(actual) = LoweredType::optional_element_borrow_from_option_shape(
            option_shape,
            target_shape.java_ty.clone(),
            Some(self.element_ownership),
            facts,
        ) else {
            return OptionalReceiverSlotProjectionPlan::none();
        };
        let LoweredType::OptionalElementBorrow { element_shape, .. } = &actual else {
            return OptionalReceiverSlotProjectionPlan::none();
        };
        let element_shape = (**element_shape).clone();
        let conversion = plan_lowered_slot_conversion(&actual, self.slot.clone(), facts);
        let conversion = if receiver_method_autoref_satisfies_optional_slot(&conversion) {
            None
        } else {
            Some(conversion)
        };
        OptionalReceiverSlotProjectionPlan {
            element_shape: Some(element_shape),
            conversion,
        }
    }
}

impl OptionalReceiverSlotProjectionPlan {
    fn none() -> Self {
        Self {
            element_shape: None,
            conversion: None,
        }
    }

    pub(crate) fn element_shape(&self) -> Option<&RustSlotShape> {
        self.element_shape.as_ref()
    }

    pub(crate) fn conversion(&self) -> Option<&LoweredSlotExprConversionPlan> {
        self.conversion.as_ref()
    }
}

pub(crate) fn facade_receiver_slot_plan(
    receiver_abi: ReceiverAbi,
    java_ty: JavaType,
    facts: &FactSet,
) -> ReceiverSlotPlan {
    let effective_facts = EffectiveFacts::new(facts);
    let slot = match receiver_abi {
        ReceiverAbi::BorrowedSelf => Some(argument_slot(rust_slot_shape_from_facade_arg_slot(
            &FacadeSlot::Borrowed,
            java_ty,
            &effective_facts,
        ))),
        ReceiverAbi::MutBorrowedSelf => Some(argument_slot(rust_slot_shape_from_facade_arg_slot(
            &FacadeSlot::MutBorrowed,
            java_ty,
            &effective_facts,
        ))),
        ReceiverAbi::OwnedSelf | ReceiverAbi::FreeFunction => Some(argument_slot(
            rust_slot_shape_from_facade_arg_slot(&FacadeSlot::Owned, java_ty, &effective_facts),
        )),
        ReceiverAbi::AssociatedFunction => None,
    };
    ReceiverSlotPlan::new(receiver_abi, slot)
}

pub(crate) fn optional_receiver_slot_plan(
    java_ty: JavaType,
    mutable: bool,
    legacy_unchecked: bool,
    facts: &FactSet,
) -> OptionalReceiverSlotPlan {
    let receiver_abi = if mutable {
        ReceiverAbi::MutBorrowedSelf
    } else {
        ReceiverAbi::BorrowedSelf
    };
    let slot = facade_receiver_slot_plan(receiver_abi, java_ty, facts)
        .into_slot()
        .expect("borrowed receiver ABI has a receiver slot");
    let projection = match (mutable, legacy_unchecked) {
        (false, false) => OptionalReceiverProjection::Shared,
        (true, false) => OptionalReceiverProjection::Mutable,
        (false, true) => OptionalReceiverProjection::SharedUnchecked,
        (true, true) => OptionalReceiverProjection::MutableUnchecked,
    };
    let element_ownership = if mutable {
        OwnershipShape::MutableBorrow
    } else {
        OwnershipShape::SharedBorrow
    };
    OptionalReceiverSlotPlan::new(receiver_abi, slot, projection, element_ownership)
}

pub(crate) fn optional_borrowed_receiver_slot_plan(
    java_ty: JavaType,
    mutable: bool,
    facts: &FactSet,
) -> OptionalReceiverSlotPlan {
    let receiver_abi = if mutable {
        ReceiverAbi::MutBorrowedSelf
    } else {
        ReceiverAbi::BorrowedSelf
    };
    let slot = facade_receiver_slot_plan(receiver_abi, java_ty, facts)
        .into_slot()
        .expect("borrowed receiver ABI has a receiver slot");
    let element_ownership = if mutable {
        OwnershipShape::MutableBorrow
    } else {
        OwnershipShape::SharedBorrow
    };
    OptionalReceiverSlotPlan::new(
        receiver_abi,
        slot,
        OptionalReceiverProjection::Borrowed,
        element_ownership,
    )
}

/// Java List.remove overload selection depends on the logical invocation
/// argument, independently of storage, boxing adapters and result use.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NativeListRemoveArgument { Index, Object, Unproven }
impl NativeListRemoveArgument {
    pub(crate) fn for_receiver_and_java_type(receiver: &JavaType, argument: &JavaType) -> Self {
        match crate::stdlib::native_collection_remove_has_indexed_overload(receiver) {
            Some(true) => Self::for_java_type(argument),
            Some(false) => match Self::for_java_type(argument) {
                Self::Index | Self::Object => Self::Object,
                Self::Unproven => Self::Unproven,
            },
            None => Self::Unproven,
        }
    }
    pub(crate) fn for_java_type(ty: &JavaType) -> Self {
        match ty {
            JavaType::Primitive(PrimitiveType::Byte | PrimitiveType::Short | PrimitiveType::Char | PrimitiveType::Int) => Self::Index,
            JavaType::Primitive(PrimitiveType::Long | PrimitiveType::Float | PrimitiveType::Double | PrimitiveType::Boolean)
                | JavaType::Named { .. } | JavaType::String | JavaType::Array(_) => Self::Object,
            JavaType::Unknown(kind) if kind == "null" => Self::Object,
            JavaType::Nullable(inner) if !matches!(inner.as_ref(), JavaType::Primitive(_))
                && Self::for_java_type(inner) == Self::Object => Self::Object,
            JavaType::Intersection(parts) if !parts.is_empty() && parts.iter().all(|part|
                !matches!(part, JavaType::Primitive(_) | JavaType::Unknown(_)) && Self::for_java_type(part) == Self::Object) => Self::Object,
            _ => Self::Unproven,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NativeCollectionMethod {
    Len,
    ToString,
    IsEmpty,
    Clear,
    ListHashCode,
    ListAdd,
    PriorityQueueAdd,
    ArrayBlockingQueueAdd,
    ArrayBlockingQueueOffer,
    ArrayBlockingQueueTimedOffer,
    ArrayBlockingQueuePut,
    ArrayBlockingQueueTake,
    ArrayBlockingQueueTimedPoll,
    ArrayBlockingQueueRemainingCapacity,
    ListInsert,
    ListGet,
    ListSubList,
    ListIndexOf,
    ListSet,
    ListRemoveIndex,
    ListRemoveObject,
    QueueElement,
    QueueLastElement,
    QueuePeek,
    QueuePoll,
    QueueRemove,
    QueueLastRemove,
    QueueInsert { front: bool, returns_bool: bool },
    Contains,
    SetHashCode,
    SetInsert,
    SetRemove,
    AddAll,
    RemoveAll,
    ContainsAll,
    RetainAll,
    Extend,
    MapHashCode,
    MapInsert,
    MapPutIfAbsent,
    MapGet,
    MapGetOrDefault,
    MapRemove,
    MapContainsKey,
    MapContainsValue,
    MapKeys,
    MapValues,
    MapIter,
    MapFirstKey,
    MapLastKey,
    MapLowerKey,
    MapFloorKey,
    MapCeilingKey,
    MapHigherKey,
    Iterator,
    ListIterator,
    ToArray { has_destination: bool },
}

pub(crate) fn nullable_collection_element_argument_index(
    kind: crate::stdlib::JavaCollectionKind,
    method_name: &str,
    arg_count: usize,
) -> Option<usize> {
    use crate::stdlib::JavaCollectionKind;

    match kind {
        JavaCollectionKind::Map
        | JavaCollectionKind::SortedMap
        | JavaCollectionKind::InsertionOrderedMap => match (method_name, arg_count) {
            ("put" | "putIfAbsent" | "put_if_absent", 2) => Some(1),
            _ => None,
        },
        // Natural-order sorted collections generally cannot compare null. Supporting a
        // comparator which explicitly accepts null requires preserving comparator semantics.
        JavaCollectionKind::SortedSet => None,
        JavaCollectionKind::List => match (method_name, arg_count) {
            ("add", 1) | ("offer", 1) | ("put", 1) | ("push", 1) | ("insert", 1) => Some(0),
            ("add", 2) | ("set", 2) | ("insert", 2) => Some(1),
            _ => None,
        },
        JavaCollectionKind::Set | JavaCollectionKind::InsertionOrderedSet => {
            matches!((method_name, arg_count), ("add" | "insert", 1)).then_some(0)
        }
    }
}

impl NativeCollectionMethod {
    pub(crate) fn is_queue_endpoint(self) -> bool {
        matches!(
            self,
            Self::QueueElement
                | Self::QueueLastElement
                | Self::QueuePeek
                | Self::QueuePoll
                | Self::QueueRemove
                | Self::QueueLastRemove
        )
    }

    pub(crate) fn queue_endpoint_can_be_empty(self) -> bool {
        matches!(self, Self::QueuePeek | Self::QueuePoll)
    }
    /// Read-only probes use the stored child's physical carrier too, but do
    /// not retain the argument or transfer its value domain into the receiver.
    pub(crate) fn queried_argument_children(self) -> &'static [(usize, usize)] {
        match self {
            Self::MapGet | Self::MapRemove | Self::MapContainsKey => &[(0, 0)],
            Self::MapContainsValue => &[(0, 1)],
            Self::MapGetOrDefault => &[(0, 0), (1, 1)],
            Self::Contains | Self::ListIndexOf | Self::ListRemoveObject | Self::SetRemove => {
                &[(0, 0)]
            }
            _ => &[],
        }
    }

    pub(crate) fn argument_children(self) -> &'static [(usize, usize)] {
        let stored = self.stored_argument_children();
        if stored.is_empty() {
            self.queried_argument_children()
        } else {
            stored
        }
    }

    /// (Java call argument, receiver generic child). This is physical storage,
    /// not overload selection: callers use the already selected native method.
    pub(crate) fn stored_argument_children(self) -> &'static [(usize, usize)] {
        match self {
            Self::MapInsert | Self::MapPutIfAbsent => &[(0, 0), (1, 1)],
            Self::ListInsert | Self::ListSet => &[(1, 0)],
            Self::ListAdd
            | Self::QueueInsert { .. }
            | Self::SetInsert
            | Self::PriorityQueueAdd
            | Self::ArrayBlockingQueueAdd
            | Self::ArrayBlockingQueueOffer
            | Self::ArrayBlockingQueueTimedOffer
            | Self::ArrayBlockingQueuePut => &[(0, 0)],
            _ => &[],
        }
    }

    pub(crate) fn result_child(self) -> Option<usize> {
        match self {
            Self::MapGet
            | Self::MapGetOrDefault
            | Self::MapRemove
            | Self::MapInsert
            | Self::MapPutIfAbsent => Some(1),
            Self::ListGet
            | Self::ListSet
            | Self::ListRemoveIndex
            | Self::QueueElement
            | Self::QueueLastElement
            | Self::QueuePeek
            | Self::QueuePoll
            | Self::QueueRemove
            | Self::QueueLastRemove
            | Self::ArrayBlockingQueueTake
            | Self::ArrayBlockingQueueTimedPoll => Some(0),
            _ => None,
        }
    }

    pub(crate) fn for_bulk_collection_name(name: &str) -> Option<Self> {
        Some(match name {
            "addAll" => Self::AddAll,
            "removeAll" | "remove_all" => Self::RemoveAll,
            "containsAll" | "contains_all" => Self::ContainsAll,
            "retainAll" | "retain_all" => Self::RetainAll,
            _ => return None,
        })
    }

    pub(crate) fn is_bulk_collection_operation(self) -> bool {
        matches!(
            self,
            Self::AddAll | Self::RemoveAll | Self::ContainsAll | Self::RetainAll
        )
    }

    pub(crate) fn is_membership_bulk_operation(self) -> bool {
        matches!(self, Self::RemoveAll | Self::ContainsAll | Self::RetainAll)
    }

    pub(crate) fn mutates_receiver(self) -> bool {
        match self {
            NativeCollectionMethod::ListAdd
            | NativeCollectionMethod::QueueInsert { .. }
            | NativeCollectionMethod::Clear
            | NativeCollectionMethod::PriorityQueueAdd
            | NativeCollectionMethod::ArrayBlockingQueueAdd
            | NativeCollectionMethod::ArrayBlockingQueueOffer
            | NativeCollectionMethod::ArrayBlockingQueueTimedOffer
            | NativeCollectionMethod::ArrayBlockingQueuePut
            | NativeCollectionMethod::ArrayBlockingQueueTake
            | NativeCollectionMethod::ArrayBlockingQueueTimedPoll
            | NativeCollectionMethod::ListInsert
            | NativeCollectionMethod::ListSet
            | NativeCollectionMethod::ListRemoveIndex
            | NativeCollectionMethod::ListRemoveObject
            | NativeCollectionMethod::QueuePoll
            | NativeCollectionMethod::QueueRemove
            | NativeCollectionMethod::QueueLastRemove
            | NativeCollectionMethod::SetInsert
            | NativeCollectionMethod::SetRemove
            | NativeCollectionMethod::AddAll
            | NativeCollectionMethod::RemoveAll
            | NativeCollectionMethod::RetainAll
            | NativeCollectionMethod::Extend
            | NativeCollectionMethod::MapInsert
            | NativeCollectionMethod::MapPutIfAbsent
            | NativeCollectionMethod::MapRemove => true,
            NativeCollectionMethod::Len
            | NativeCollectionMethod::ToString
            | NativeCollectionMethod::IsEmpty
            | NativeCollectionMethod::ListHashCode
            | NativeCollectionMethod::ListGet
            | NativeCollectionMethod::ListSubList
            | NativeCollectionMethod::ListIndexOf
            | NativeCollectionMethod::QueueElement
            | NativeCollectionMethod::QueueLastElement
            | NativeCollectionMethod::QueuePeek
            | NativeCollectionMethod::ArrayBlockingQueueRemainingCapacity
            | NativeCollectionMethod::Contains
            | NativeCollectionMethod::ContainsAll
            | NativeCollectionMethod::SetHashCode
            | NativeCollectionMethod::MapHashCode
            | NativeCollectionMethod::MapGet
            | NativeCollectionMethod::MapGetOrDefault
            | NativeCollectionMethod::MapContainsKey
            | NativeCollectionMethod::MapContainsValue
            | NativeCollectionMethod::MapKeys
            | NativeCollectionMethod::MapValues
            | NativeCollectionMethod::MapIter
            | NativeCollectionMethod::MapFirstKey
            | NativeCollectionMethod::MapLastKey
            | NativeCollectionMethod::MapLowerKey
            | NativeCollectionMethod::MapFloorKey
            | NativeCollectionMethod::MapCeilingKey
            | NativeCollectionMethod::MapHigherKey
            | NativeCollectionMethod::Iterator
            | NativeCollectionMethod::ListIterator
            | NativeCollectionMethod::ToArray { .. } => false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum NativeCollectionExtendArgPlan {
    OwnedSource { slot_shape: RustSlotShape },
    BorrowedSequenceSource { element_shape: RustSlotShape },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrimitiveStreamKind {
    Int,
    Long,
    Double,
}

impl PrimitiveStreamKind {
    pub(crate) fn for_owner(owner: &str) -> Option<Self> {
        match crate::stdlib::canonical_external_receiver_type_key(owner).as_str() {
            "IntStream" => Some(Self::Int),
            "LongStream" => Some(Self::Long),
            "DoubleStream" => Some(Self::Double),
            _ => None,
        }
    }

    pub(crate) fn java_name(self) -> &'static str {
        match self {
            Self::Int => "IntStream",
            Self::Long => "LongStream",
            Self::Double => "DoubleStream",
        }
    }

    pub(crate) fn primitive(self) -> PrimitiveType {
        match self {
            Self::Int => PrimitiveType::Int,
            Self::Long => PrimitiveType::Long,
            Self::Double => PrimitiveType::Double,
        }
    }

    pub(crate) fn supplier_name(self) -> &'static str {
        match self {
            Self::Int => "IntSupplier",
            Self::Long => "LongSupplier",
            Self::Double => "DoubleSupplier",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NativeCollectionStaticMethod {
    StreamGenerate,
    PrimitiveStreamGenerate { kind: PrimitiveStreamKind },
    SpliteratorUnknownSize,
    StreamFromSpliterator,
    ArraysAsList,
    ArraysEquals,
    ArraysDeepEquals,
    ArraysBinarySearch,
    ArraysCompare,
    ArraysMismatch,
    ArraysHashCode,
    ArraysDeepHashCode,
    ArraysCopyOf,
    ArraysCopyOfRange,
    ArraysToString,
    ArraysDeepToString,
    CollectionsEmptyList,
    CollectionsEmptySet,
    CollectionsEmptyMap,
    CollectionsEmptySortedSet,
    CollectionsUnmodifiableCollection,
    CollectionsUnmodifiableList,
    CollectionsUnmodifiableSet,
    CollectionsUnmodifiableMap,
    CollectionsSingleton,
    CollectionsSingletonList,
    CollectionsSingletonMap,
    CollectionsNCopies,
    EnumSetOf,
    EnumSetAllOf,
    EnumSetComplementOf,
}

impl NativeCollectionStaticMethod {
    /// Operand null checks implemented by native factory lowering. Keep the
    /// exception solver and argument lowering on the same Java contract.
    pub(crate) fn requires_nonnull_argument(
        self,
        index: usize,
        args: &[Expr],
        types: &TypeEnv,
    ) -> bool {
        match self {
            Self::StreamGenerate | Self::PrimitiveStreamGenerate { .. }
            | Self::SpliteratorUnknownSize | Self::StreamFromSpliterator => index == 0,
            Self::EnumSetOf => index < args.len(),
            Self::EnumSetAllOf => index == 0,
            Self::ArraysAsList if index == 0 && args.len() == 1 => {
                // A single untyped null selects the varargs reference-array
                // formal, not one nullable Integer/Object element. Cast null
                // elements retain their own descriptor and are handled below.
                if matches!(&args[0], Expr::Literal(crate::java_ir::Literal::Null)) { return true; }
                let ty = infer_expr_type(&args[0], types);
                matches!(crate::types::optional_element_type(&ty).unwrap_or(ty),
                    JavaType::Array(element) if !matches!(element.as_ref(), JavaType::Primitive(_)))
            }
            _ => false,
        }
    }

    /// Selected factory operands that become owned elements of its result.
    /// Unlike a content query, this boundary cannot borrow a generic payload.
    pub(crate) fn stored_argument_children(self) -> &'static [(usize, usize)] {
        match self {
            Self::CollectionsSingleton | Self::CollectionsSingletonList => &[(0, 0)],
            Self::CollectionsSingletonMap => &[(0, 0), (1, 1)],
            Self::CollectionsNCopies => &[(1, 0)],
            _ => &[],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NativeJavaInstanceMethod {
    StreamIterator,
    IteratorHasNext,
    IteratorNext,
    StreamLimit,
    StreamSequential,
    StreamClose,
    ReferenceStreamClose,
    ReferenceStreamOnClose,
    EnumName,
    StringLen,
    StringIsEmpty,
    StringTrim,
    StringToLowercase,
    StringToUppercase,
    StringToString,
    ObjectToString,
    /// Open dispatch on an unbounded Java type parameter; unlike the known
    /// native implementation, this method may return null or throw.
    VirtualObjectToString,
    /// Open dispatch through the erased java.lang.Object carrier.
    VirtualObjectEquals,
    SourceObjectToString,
    SourceHashCode,
    StringContains,
    StringStartsWith,
    StringEndsWith,
    BitSetGet,
    FileExists,
    ReaderReady,
    ReaderReadLine,
    UnsupportedBufferOperation,
    StringReplace,
    StringReplaceFirst,
    StringReplaceAll,
    StringMatches,
    StringSplit,
    /// A nonempty, non-surrogate literal pattern proven by source constant
    /// analysis. Only lowering with that proof may select this fast path.
    StringSplitLiteral,
    StringSubstring,
    StringToCharArray,
    StringHashCode,
    StringGetBytes,
    StringGetBytesWithCharset,
    StringIndexOf,
    StringLastIndexOf,
    StringCharAt,
    StringCompareTo,
    StringCompareToIgnoreCase,
    StringEqualsIgnoreCase,
    OptionalIsPresent,
    OptionalGet,
    OptionalOrElse,
    PrintStreamFormat,
    CharacterCharValue,
    PrimitiveNumberValue {
        source: Option<PrimitiveType>,
        target: PrimitiveType,
    },
    PrimitiveHashCode {
        source: PrimitiveType,
    },
    PrimitiveCompareTo {
        source: PrimitiveType,
    },
    BoxedPrimitiveCompareTo {
        source: PrimitiveType,
    },
    DecimalFormatFormat,
    MessageFormatFormat,
    Equals,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NativeJavaStaticMethod {
    /// Positively selected compiled-source registry lookup; never metadata-only Class loading.
    ClassForName,
    MathRandom,
    MathMax {
        primitive: PrimitiveType,
    },
    MathMin {
        primitive: PrimitiveType,
    },
    MathLog,
    MathLog10,
    MathExp,
    MathSqrt,
    MathPow,
    MathCeil,
    MathFloor,
    MathUnaryF64 {
        java_name: &'static str,
        rust_method: &'static str,
    },
    MathBinaryF64 {
        java_name: &'static str,
        rust_method: &'static str,
    },
    MathRound {
        source: PrimitiveType,
    },
    MathAbs {
        source: PrimitiveType,
    },
    MathToIntExact,
    MathMultiplyExact {
        primitive: PrimitiveType,
    },
    MathAddExact {
        primitive: PrimitiveType,
    },
    MathSubtractExact {
        primitive: PrimitiveType,
    },
    MathGetExponent {
        source: PrimitiveType,
    },
    MathScalb {
        primitive: PrimitiveType,
    },
    MathNextDown {
        primitive: PrimitiveType,
    },
    MathCopySign {
        primitive: PrimitiveType,
        magnitude: PrimitiveType,
        sign: PrimitiveType,
    },
    IntegralUnsignedDivision {
        primitive: PrimitiveType,
        remainder: bool,
    },
    IntegralCompare {
        primitive: PrimitiveType,
        unsigned: bool,
    },
    IntegralSignum {
        primitive: PrimitiveType,
    },
    IntegerToUnsignedLong,
    IntegralFormat {
        primitive: PrimitiveType,
        radix: u32,
    },
    IntegralToString {
        primitive: PrimitiveType,
    },
    MathFloorDiv {
        primitive: PrimitiveType,
    },
    MathFloorMod {
        primitive: PrimitiveType,
        return_primitive: PrimitiveType,
    },
    ByteParseByte,
    ShortParseShort,
    BooleanParseBoolean,
    IntegerParseInt,
    IntegerDecode,
    IntegerValueOfString,
    IntegralBitCount {
        primitive: PrimitiveType,
    },
    IntegralZeroCount {
        primitive: PrimitiveType,
        leading: bool,
    },
    IntegralRotate {
        primitive: PrimitiveType,
        left: bool,
    },
    LongParseLong,
    FloatParseFloat,
    DoubleParseDouble,
    FloatingToString {
        source: PrimitiveType,
    },
    FloatingIsNaN,
    FloatingClassification {
        predicate: &'static str,
        primitive: PrimitiveType,
    },
    FloatingCompare {
        primitive: PrimitiveType,
    },
    CharacterValueOf,
    CharacterScalarValueOf,
    BoxedPrimitiveValueOf {
        primitive: PrimitiveType,
    },
    BoxedNumericTextFactory { primitive: PrimitiveType, decode: bool },
    CharacterToChars,
    CharacterToString,
    CharacterIsWhitespace,
    CharacterIsJavaIdentifierPartChar,
    CharacterDigitChar,
    CharacterPredicate {
        java_name: &'static str,
        primitive: PrimitiveType,
    },
    CharacterTransform {
        primitive: PrimitiveType,
        upper: bool,
    },
    SystemCurrentTimeMillis,
    SystemGc,
    SystemIdentityHashCode,
    SystemExit,
    ThreadSleep,
    StringFormat,
    StringJoin,
    StringValueOf,
    StringValueOfCharRange,
    OptionalEmpty,
    OptionalOf,
    OptionalOfNullable,
    ObjectsEquals,
    ObjectsToString,
    ObjectsRequireNonNull,
    ObjectsNonNull,
    ObjectsIsNull,
}

/// The physical set carrier, not the Java spelling alone, determines whether
/// a checked JavaMapKey operation is available. Shared allocations are handled
/// by their separate guard-free runtime protocol before this ordinary path.
pub(crate) fn native_set_uses_checked_key_operation(
    method: NativeCollectionMethod,
    receiver_ty: &JavaType,
    representations: &crate::representation::RepresentationPlan,
) -> bool {
    let receiver_ty = effective_native_collection_receiver_type(receiver_ty);
    matches!(
        method,
        NativeCollectionMethod::SetInsert
            | NativeCollectionMethod::SetRemove
            | NativeCollectionMethod::Contains
    ) && matches!(
        crate::stdlib::java_collection_kind_for_type(&receiver_ty),
        Some(
            crate::stdlib::JavaCollectionKind::Set
                | crate::stdlib::JavaCollectionKind::InsertionOrderedSet
        )
    ) && crate::slot_render::java_set_uses_semantic_equality_carrier_with_representations(
        &receiver_ty,
        representations,
    )
}

// Global receiver=None facts participate in the same selected method/arity
// queries as receiver-specific facts. A builtin certificate may not skip them.
fn global_native_member_override(facts:&FactSet, name:&str, arity:usize)->bool {
    let snake=crate::parser::to_snake_case(name);
    [name,snake.as_str()].into_iter().any(|member| {
        facts.external_api_effect_for_receiver_with_arity(None,member,Some(arity))
            .is_some_and(|f|f.receiver_type.is_none()&&f.provenance==FactProvenance::UserOverride)
        ||facts.external_rust_result_for_receiver(None,member,Some(arity))
            .is_some_and(|f|f.receiver_type.is_none()&&f.provenance==FactProvenance::UserOverride)
        ||facts.external_rust_return_type_for_receiver(None,member,Some(arity))
            .is_some_and(|f|f.receiver_type.is_none()&&f.provenance==FactProvenance::UserOverride)
    })
}

/// Physical result ABI for the bounded constructor-operation consumer. The
/// caller must supply its ACTUAL solved receiver slot and representation plan;
/// a declared Java type or a default slot is not an allocation/carrier proof.
pub(crate) fn construction_native_operation_result_abi(
    target:&CallTargetPlan<'_>,actual:&RustSlotShape,facts:&FactSet,
    representations:&crate::representation::RepresentationPlan,
)->Option<ResultAbi> {
    let CallTargetPlan::NativeCollectionMethod{method,receiver_ty:Some(receiver_ty),..}=target else{return None;};
    if actual.ownership!=crate::slot_shape::OwnershipShape::Owned
        ||actual.optional_element_type().is_some()||actual.native_allocation.shared()
        ||!matches!(actual.view,crate::slot_shape::ViewShape::Native|crate::slot_shape::ViewShape::JavaSemanticHash)
    {return None;}
    let ty=effective_native_collection_receiver_type(receiver_ty);
    if actual.java_ty!=ty{return None;}
    // Only these existing Java member recipes are admitted by this bounded
    // consumer. Unrelated global methods do not replace their physical ABI.
    let(member,arity)=match method {
        NativeCollectionMethod::Len=>("size",0),
        NativeCollectionMethod::SetInsert=>("add",1),
        NativeCollectionMethod::SetRemove=>("remove",1),
        NativeCollectionMethod::Contains=>("contains",1),
        _=>return None,
    };
    if global_native_member_override(facts,member,arity){return None;}
    let effective=crate::effective_facts::EffectiveFacts::new(facts);
    let kind=effective.retained_native_collection_kind(&ty)?;
    let JavaType::Named{name,args}= &ty else{return None;};
    if !effective.allows_platform_hierarchy_fallback(name)
        ||effective.external_crate_rust_type_name_for(name).is_some()
        ||effective.external_rust_crate_mapping_pack_for_type(name).is_some(){return None;}
    // A provider model for this owner needs its own selected physical ABI.
    // This constructor certificate does not reinterpret it as the builtin model.
    let controls=|owner:Option<&str>|owner.is_some_and(|owner|crate::facts::external_type_name_matches(owner,name));
    if facts.external_api_effect_facts.iter().any(|f|f.provenance==FactProvenance::UserOverride&&controls(f.receiver_type.as_deref()))
        ||facts.external_crate_api_mapping_facts.iter().any(|f|controls(Some(&f.receiver_type)))
        ||facts.facade_abi_facts.iter().any(|f|f.provenance!=FactProvenance::BuiltinExternalModel&&controls(Some(f.key.owner_type())))
        ||facts.external_rust_result_facts.iter().any(|f|f.provenance==FactProvenance::UserOverride&&controls(f.receiver_type.as_deref()))
        ||facts.external_rust_return_type_facts.iter().any(|f|f.provenance==FactProvenance::UserOverride&&controls(f.receiver_type.as_deref())){return None;}
    match method {
        NativeCollectionMethod::Len=>Some(ResultAbi::Plain),
        NativeCollectionMethod::SetInsert|NativeCollectionMethod::SetRemove|NativeCollectionMethod::Contains
            if matches!(kind,crate::stdlib::JavaCollectionKind::Set|crate::stdlib::JavaCollectionKind::InsertionOrderedSet)=>{
                if native_set_uses_checked_key_operation(*method,&ty,representations){return Some(ResultAbi::ResultWrapped);}
                let [key]=args.as_slice()else{return None;};
                let key=crate::types::optional_element_type(key).unwrap_or_else(||key.clone());
                // This existing native-key capability selects the ordinary
                // Eq/Hash String carrier. An unknown/source/custom key does
                // not inherit Plain merely because the checked query was false.
                crate::native_jdk_string::owner(&key,&effective)?;
                Some(ResultAbi::Plain)
            }
        _=>None,
    }
}

pub fn native_collection_lowered_type(
    receiver: &Expr,
    method: NativeCollectionMethod,
    types: &TypeEnv,
) -> Option<LoweredType> {
    let receiver_ty = infer_expr_type(receiver, types);
    let receiver_ty = effective_native_collection_receiver_type(&receiver_ty);
    match method {
        NativeCollectionMethod::ToString => Some(LoweredType::from_java(JavaType::String)),
        NativeCollectionMethod::Len => Some(LoweredType::from_java(JavaType::Primitive(
            PrimitiveType::Int,
        ))),
        NativeCollectionMethod::IsEmpty => Some(LoweredType::from_java(JavaType::Primitive(
            PrimitiveType::Boolean,
        ))),
        NativeCollectionMethod::Clear => Some(LoweredType::from_java(JavaType::Void)),
        NativeCollectionMethod::ListGet => {
            let element_ty = crate::types::sequence_element_type(&receiver_ty)?;
            Some(LoweredType::optional_element_borrow_shape(
                borrowed_sequence_element_shape(element_ty.clone()),
            ))
        }
        NativeCollectionMethod::ListSubList => Some(LoweredType::from_java(receiver_ty.clone())),
        NativeCollectionMethod::ListIndexOf => Some(LoweredType::from_java(JavaType::Primitive(
            PrimitiveType::Int,
        ))),
        NativeCollectionMethod::ListAdd
        | NativeCollectionMethod::PriorityQueueAdd
        | NativeCollectionMethod::ArrayBlockingQueueAdd
        | NativeCollectionMethod::ArrayBlockingQueueOffer
        | NativeCollectionMethod::ArrayBlockingQueueTimedOffer => Some(LoweredType::from_java(
            JavaType::Primitive(PrimitiveType::Boolean),
        )),
        NativeCollectionMethod::ArrayBlockingQueuePut => {
            Some(LoweredType::from_java(JavaType::Void))
        }
        NativeCollectionMethod::QueueInsert { returns_bool, .. } => {
            Some(LoweredType::from_java(if returns_bool {
                JavaType::Primitive(PrimitiveType::Boolean)
            } else {
                JavaType::Void
            }))
        }
        NativeCollectionMethod::AddAll
        | NativeCollectionMethod::RemoveAll
        | NativeCollectionMethod::ContainsAll
        | NativeCollectionMethod::RetainAll => Some(LoweredType::from_java(JavaType::Primitive(
            PrimitiveType::Boolean,
        ))),
        NativeCollectionMethod::ListSet => {
            let element_ty = crate::types::sequence_element_type(&receiver_ty)?;
            Some(LoweredType::from_java(element_ty.clone()))
        }
        NativeCollectionMethod::ListRemoveIndex => {
            let element_ty = crate::types::sequence_element_type(&receiver_ty)?;
            Some(LoweredType::from_java(element_ty.clone()))
        }
        NativeCollectionMethod::QueueRemove => {
            let element_ty = crate::types::sequence_element_type(&receiver_ty)?;
            Some(LoweredType::from_java(element_ty.clone()))
        }
        NativeCollectionMethod::QueueLastRemove => {
            let element_ty = crate::types::sequence_element_type(&receiver_ty)?;
            Some(LoweredType::from_java(element_ty.clone()))
        }
        NativeCollectionMethod::QueueElement => {
            let element_ty = crate::types::sequence_element_type(&receiver_ty)?;
            Some(LoweredType::from_java(element_ty.clone()))
        }
        NativeCollectionMethod::QueueLastElement => {
            let element_ty = crate::types::sequence_element_type(&receiver_ty)?;
            Some(LoweredType::from_java(element_ty.clone()))
        }
        NativeCollectionMethod::QueuePeek | NativeCollectionMethod::QueuePoll => {
            let element_ty = crate::types::sequence_element_type(&receiver_ty)?;
            // Peek clones a stored carrier; poll removes it. Neither returns
            // a reference into the collection's backing storage.
            Some(LoweredType::from_java(crate::types::optional_java_type(
                element_ty.clone(),
            )))
        }
        NativeCollectionMethod::ArrayBlockingQueueTake => {
            let element_ty = crate::types::sequence_element_type(&receiver_ty)?;
            Some(LoweredType::from_java(element_ty.clone()))
        }
        NativeCollectionMethod::ArrayBlockingQueueTimedPoll => {
            let element_ty = crate::types::sequence_element_type(&receiver_ty)?;
            Some(LoweredType::from_java(crate::types::optional_java_type(
                element_ty.clone(),
            )))
        }
        NativeCollectionMethod::ArrayBlockingQueueRemainingCapacity => Some(
            LoweredType::from_java(JavaType::Primitive(PrimitiveType::Int)),
        ),
        NativeCollectionMethod::ListRemoveObject => Some(LoweredType::from_java(
            JavaType::Primitive(PrimitiveType::Boolean),
        )),
        NativeCollectionMethod::Contains => Some(LoweredType::from_java(JavaType::Primitive(
            PrimitiveType::Boolean,
        ))),
        NativeCollectionMethod::MapGet => {
            let (_, value_ty) = crate::stdlib::java_map_type_args(&receiver_ty)?;
            Some(LoweredType::optional_element_borrow_shape(
                borrowed_sequence_element_shape(value_ty.clone()),
            ))
        }
        NativeCollectionMethod::MapGetOrDefault => {
            let (_, value_ty) = crate::stdlib::java_map_type_args(&receiver_ty)?;
            Some(LoweredType::from_java(value_ty.clone()))
        }
        NativeCollectionMethod::MapFirstKey | NativeCollectionMethod::MapLastKey => {
            let (key_ty, _) = crate::stdlib::java_map_type_args(&receiver_ty)?;
            Some(LoweredType::from_java(key_ty.clone()))
        }
        NativeCollectionMethod::MapLowerKey
        | NativeCollectionMethod::MapFloorKey
        | NativeCollectionMethod::MapCeilingKey
        | NativeCollectionMethod::MapHigherKey => {
            let (key_ty, _) = crate::stdlib::java_map_type_args(&receiver_ty)?;
            Some(LoweredType::from_java(crate::types::optional_java_type(
                key_ty.clone(),
            )))
        }
        NativeCollectionMethod::MapValues => {
            let (_, value_ty) = crate::stdlib::java_map_type_args(&receiver_ty)?;
            Some(LoweredType::from_java(JavaType::Array(Box::new(
                value_ty.clone(),
            ))))
        }
        NativeCollectionMethod::MapInsert => {
            let (_, value_ty) = crate::stdlib::java_map_type_args(&receiver_ty)?;
            Some(LoweredType::from_java(crate::types::optional_java_type(
                value_ty.clone(),
            )))
        }
        NativeCollectionMethod::MapPutIfAbsent => {
            let (_, value_ty) = crate::stdlib::java_map_type_args(&receiver_ty)?;
            Some(LoweredType::from_java(crate::types::optional_java_type(
                value_ty.clone(),
            )))
        }
        NativeCollectionMethod::MapRemove => {
            let (_, value_ty) = crate::stdlib::java_map_type_args(&receiver_ty)?;
            Some(LoweredType::from_java(crate::types::optional_java_type(
                value_ty.clone(),
            )))
        }
        NativeCollectionMethod::MapContainsValue => Some(LoweredType::from_java(
            JavaType::Primitive(PrimitiveType::Boolean),
        )),
        NativeCollectionMethod::SetRemove => Some(LoweredType::from_java(JavaType::Primitive(
            PrimitiveType::Boolean,
        ))),
        NativeCollectionMethod::ListHashCode
        | NativeCollectionMethod::SetHashCode
        | NativeCollectionMethod::MapHashCode => Some(LoweredType::from_java(JavaType::Primitive(
            PrimitiveType::Int,
        ))),
        NativeCollectionMethod::ToArray { .. } => {
            let element_ty = crate::types::sequence_element_type(&receiver_ty)?;
            Some(LoweredType::from_java(JavaType::Array(Box::new(
                element_ty.clone(),
            ))))
        }
        NativeCollectionMethod::Iterator => {
            let element_ty = crate::types::sequence_element_type(&receiver_ty)?;
            Some(LoweredType::from_java(JavaType::Named {
                name: "Iterator".to_string(),
                args: vec![element_ty.clone()],
            }))
        }
        NativeCollectionMethod::ListIterator => {
            let element_ty = crate::types::sequence_element_type(&receiver_ty)?;
            Some(LoweredType::from_java(JavaType::Named {
                name: "ListIterator".to_string(),
                args: vec![element_ty.clone()],
            }))
        }
        _ => None,
    }
}

/// The Rust carrier of the selected object-string implementation, independent
/// of conservative Java effects attached to its spelling or declaring owner.
pub(crate) fn intrinsic_call_result_abi(target: &CallTargetPlan<'_>) -> Option<ResultAbi> {
    match target {
        CallTargetPlan::NativeJavaStatic {
            method: NativeJavaStaticMethod::SystemCurrentTimeMillis | NativeJavaStaticMethod::MathRandom,
        } => Some(ResultAbi::Plain),
        CallTargetPlan::NativeJavaStatic { method: NativeJavaStaticMethod::ClassForName | NativeJavaStaticMethod::BoxedNumericTextFactory { .. } } => Some(ResultAbi::ResultWrapped),

        CallTargetPlan::NativeCollectionStatic {
            method:
                NativeCollectionStaticMethod::SpliteratorUnknownSize
                | NativeCollectionStaticMethod::StreamFromSpliterator
                | NativeCollectionStaticMethod::StreamGenerate
                | NativeCollectionStaticMethod::PrimitiveStreamGenerate { .. },
        } => Some(ResultAbi::ResultWrapped),
        CallTargetPlan::NativeJavaInstance {
            method:
                NativeJavaInstanceMethod::VirtualObjectToString
                | NativeJavaInstanceMethod::VirtualObjectEquals
                | NativeJavaInstanceMethod::StreamLimit
                | NativeJavaInstanceMethod::StreamIterator
                | NativeJavaInstanceMethod::ReferenceStreamClose
                | NativeJavaInstanceMethod::ReferenceStreamOnClose
                | NativeJavaInstanceMethod::IteratorHasNext
                | NativeJavaInstanceMethod::IteratorNext,
            ..
        } => Some(ResultAbi::ResultWrapped),
        CallTargetPlan::NativeJavaInstance {
            method:
                NativeJavaInstanceMethod::ObjectToString
                | NativeJavaInstanceMethod::SourceObjectToString
                | NativeJavaInstanceMethod::EnumName
                | NativeJavaInstanceMethod::StringToString
                | NativeJavaInstanceMethod::StreamSequential
                | NativeJavaInstanceMethod::StreamClose,
            ..
        } => Some(ResultAbi::Plain),
        CallTargetPlan::NativeJavaInstance {
            method: NativeJavaInstanceMethod::StringGetBytes,
            ..
        } => Some(ResultAbi::Plain),
        CallTargetPlan::NativeJavaInstance {
            method: NativeJavaInstanceMethod::StringGetBytesWithCharset,
            ..
        } => Some(ResultAbi::ResultWrapped),
        _ => None,
    }
}

pub fn native_java_call_lowered_type(target: &CallTargetPlan<'_>) -> Option<LoweredType> {
    if matches!(target, CallTargetPlan::NativeJavaInstance {
        method: NativeJavaInstanceMethod::StringGetBytes
            | NativeJavaInstanceMethod::StringGetBytesWithCharset, ..
    }) {
        // Both selected native encoders already return the owning byte-array
        // header. This physical ABI does not depend on a later Object cast.
        let mut shape = RustSlotShape::for_storage(JavaType::Array(Box::new(
            JavaType::Primitive(PrimitiveType::Byte),
        )));
        shape.native_allocation = crate::storage_strategy::StoragePlacement::new(true, true, true);
        return Some(LoweredType::Slot(Box::new(shape)));
    }
    if matches!(target,CallTargetPlan::NativeJavaStatic {method:NativeJavaStaticMethod::SystemCurrentTimeMillis}) {
        return Some(LoweredType::from_java(JavaType::Primitive(PrimitiveType::Long)));
    }
    if matches!(target,CallTargetPlan::NativeJavaStatic {method:NativeJavaStaticMethod::ClassForName}) {
        return Some(LoweredType::from_java(crate::parser::parse_hierarchy_type("java.lang.Class<?>")));
    }
    if matches!(target, CallTargetPlan::NativeJavaStatic { method: NativeJavaStaticMethod::CharacterScalarValueOf }) {
        return Some(LoweredType::rust_scalar_return(crate::java_character_reference_plan::java_type(), "JavaCodeUnit".into()));
    }
    if matches!(target, CallTargetPlan::NativeJavaStatic { method: NativeJavaStaticMethod::CharacterValueOf }) {
        return Some(LoweredType::from_java(crate::java_character_reference_plan::java_type()));
    }
    if matches!(target, CallTargetPlan::NativeJavaInstance { method: NativeJavaInstanceMethod::CharacterCharValue, .. }) {
        return Some(LoweredType::from_java(JavaType::Primitive(PrimitiveType::Char)));
    }
    if let CallTargetPlan::NativeJavaStatic {
        method: NativeJavaStaticMethod::CharacterTransform { primitive, .. },
    } = target {
        return Some(LoweredType::from_java(JavaType::Primitive(*primitive)));
    }
    if let CallTargetPlan::NativeJavaStatic { method: NativeJavaStaticMethod::BoxedNumericTextFactory { primitive, .. } } = target {
        return Some(LoweredType::from_java(crate::java_number_plan::numeric_wrapper_java_type(*primitive).unwrap()));
    }
    if let CallTargetPlan::NativeJavaStatic {
        method: NativeJavaStaticMethod::BoxedPrimitiveValueOf { primitive },
    } = target
    {
        return Some(LoweredType::from_java(
            crate::java_number_plan::numeric_wrapper_java_type(*primitive)
                .unwrap_or(JavaType::Primitive(*primitive)),
        ));
    }
    if matches!(
        target,
        CallTargetPlan::NativeJavaInstance {
            method: NativeJavaInstanceMethod::PrintStreamFormat,
            ..
        }
    ) {
        return Some(LoweredType::from_java(JavaType::Named {
            name: "PrintStream".to_string(),
            args: Vec::new(),
        }));
    }
    match target {
        CallTargetPlan::NativeJavaStatic {
            method:
                NativeJavaStaticMethod::IntegerParseInt
                | NativeJavaStaticMethod::CharacterDigitChar
                | NativeJavaStaticMethod::FloatingCompare { .. }
                | NativeJavaStaticMethod::IntegralCompare { .. }
                | NativeJavaStaticMethod::IntegralSignum { .. }
                | NativeJavaStaticMethod::IntegralBitCount { .. }
                | NativeJavaStaticMethod::IntegralZeroCount { .. }
                | NativeJavaStaticMethod::MathRound {
                    source: PrimitiveType::Float,
                }
                | NativeJavaStaticMethod::MathToIntExact
                | NativeJavaStaticMethod::MathGetExponent { .. }
                | NativeJavaStaticMethod::MathFloorDiv {
                    primitive: PrimitiveType::Int,
                }
                | NativeJavaStaticMethod::MathFloorMod {
                    return_primitive: PrimitiveType::Int,
                    ..
                },
        }
        | CallTargetPlan::NativeJavaInstance {
            method:
                NativeJavaInstanceMethod::StringLen
                | NativeJavaInstanceMethod::SourceHashCode
                | NativeJavaInstanceMethod::StringIndexOf
                | NativeJavaInstanceMethod::StringLastIndexOf
                | NativeJavaInstanceMethod::StringHashCode
                | NativeJavaInstanceMethod::PrimitiveHashCode { .. },
            ..
        }
        | CallTargetPlan::NativeCollectionStatic {
            method: NativeCollectionStaticMethod::ArraysHashCode,
        } => Some(LoweredType::from_java(JavaType::Primitive(
            PrimitiveType::Int,
        ))),
        CallTargetPlan::NativeJavaStatic {
            method: NativeJavaStaticMethod::MathRound { .. },
        } => Some(LoweredType::from_java(JavaType::Primitive(
            PrimitiveType::Long,
        ))),
        CallTargetPlan::NativeJavaStatic {
            method:
                NativeJavaStaticMethod::MathFloorDiv {
                    primitive: PrimitiveType::Long,
                },
        } => Some(LoweredType::from_java(JavaType::Primitive(
            PrimitiveType::Long,
        ))),
        CallTargetPlan::NativeJavaStatic {
            method:
                NativeJavaStaticMethod::MathFloorMod {
                    return_primitive: PrimitiveType::Long,
                    ..
                },
        } => Some(LoweredType::from_java(JavaType::Primitive(
            PrimitiveType::Long,
        ))),
        CallTargetPlan::NativeJavaStatic {
            method:
                NativeJavaStaticMethod::MathMax { primitive }
                | NativeJavaStaticMethod::MathMin { primitive }
                | NativeJavaStaticMethod::MathAbs { source: primitive }
                | NativeJavaStaticMethod::MathMultiplyExact { primitive }
                | NativeJavaStaticMethod::MathAddExact { primitive }
                | NativeJavaStaticMethod::MathSubtractExact { primitive }
                | NativeJavaStaticMethod::MathScalb { primitive }
                | NativeJavaStaticMethod::MathNextDown { primitive }
                | NativeJavaStaticMethod::IntegralUnsignedDivision { primitive, .. }
                | NativeJavaStaticMethod::IntegralRotate { primitive, .. }
                | NativeJavaStaticMethod::MathCopySign { primitive, .. },
        } => Some(LoweredType::from_java(JavaType::Primitive(*primitive))),
        CallTargetPlan::NativeJavaStatic {
            method: NativeJavaStaticMethod::IntegerToUnsignedLong,
        } => Some(LoweredType::from_java(JavaType::Primitive(
            PrimitiveType::Long,
        ))),
        CallTargetPlan::NativeJavaStatic {
            method: NativeJavaStaticMethod::FloatParseFloat,
        } => Some(LoweredType::from_java(JavaType::Primitive(
            PrimitiveType::Float,
        ))),
        CallTargetPlan::NativeJavaStatic {
            method: NativeJavaStaticMethod::ByteParseByte,
        } => Some(LoweredType::from_java(JavaType::Primitive(
            PrimitiveType::Byte,
        ))),
        CallTargetPlan::NativeJavaStatic {
            method: NativeJavaStaticMethod::ShortParseShort,
        } => Some(LoweredType::from_java(JavaType::Primitive(
            PrimitiveType::Short,
        ))),
        CallTargetPlan::NativeJavaStatic {
            method: NativeJavaStaticMethod::LongParseLong,
        } => Some(LoweredType::from_java(JavaType::Primitive(
            PrimitiveType::Long,
        ))),
        // `Integer.parseInt` and `Float.parseFloat` were both here and
        // `Double.parseDouble` was not, behind a `_ => None` that made the
        // omission invisible — `parse<T>` returns `T` is the rule, and only
        // some instances were listed.
        CallTargetPlan::NativeJavaStatic {
            method: NativeJavaStaticMethod::DoubleParseDouble,
        } => Some(LoweredType::from_java(JavaType::Primitive(
            PrimitiveType::Double,
        ))),
        CallTargetPlan::NativeJavaStatic {
            method:
                NativeJavaStaticMethod::MathRandom
                | NativeJavaStaticMethod::MathLog
                | NativeJavaStaticMethod::MathLog10
                | NativeJavaStaticMethod::MathExp
                | NativeJavaStaticMethod::MathSqrt
                | NativeJavaStaticMethod::MathPow
                | NativeJavaStaticMethod::MathCeil
                | NativeJavaStaticMethod::MathFloor
                | NativeJavaStaticMethod::MathUnaryF64 { .. }
                | NativeJavaStaticMethod::MathBinaryF64 { .. },
        } => Some(LoweredType::from_java(JavaType::Primitive(
            PrimitiveType::Double,
        ))),
        CallTargetPlan::NativeJavaStatic {
            method:
                NativeJavaStaticMethod::BooleanParseBoolean
                | NativeJavaStaticMethod::FloatingIsNaN
                | NativeJavaStaticMethod::FloatingClassification { .. }
                | NativeJavaStaticMethod::CharacterPredicate { .. }
                | NativeJavaStaticMethod::CharacterIsWhitespace
                | NativeJavaStaticMethod::CharacterIsJavaIdentifierPartChar
                | NativeJavaStaticMethod::ObjectsEquals
                | NativeJavaStaticMethod::ObjectsNonNull
                | NativeJavaStaticMethod::ObjectsIsNull,
        }
        | CallTargetPlan::NativeJavaInstance {
            method:
                NativeJavaInstanceMethod::StringIsEmpty
                | NativeJavaInstanceMethod::StringContains
                | NativeJavaInstanceMethod::StringStartsWith
                | NativeJavaInstanceMethod::StringEndsWith
                | NativeJavaInstanceMethod::StringMatches
                | NativeJavaInstanceMethod::StringEqualsIgnoreCase
                | NativeJavaInstanceMethod::Equals
                | NativeJavaInstanceMethod::VirtualObjectEquals
                | NativeJavaInstanceMethod::BitSetGet
                | NativeJavaInstanceMethod::FileExists
                | NativeJavaInstanceMethod::ReaderReady
                | NativeJavaInstanceMethod::OptionalIsPresent,
            ..
        } => Some(LoweredType::from_java(JavaType::Primitive(
            PrimitiveType::Boolean,
        ))),
        CallTargetPlan::NativeJavaInstance {
            method:
                NativeJavaInstanceMethod::ReaderReadLine
                | NativeJavaInstanceMethod::VirtualObjectToString,
            ..
        } => Some(LoweredType::from_java(crate::types::optional_java_type(
            JavaType::String,
        ))),
        CallTargetPlan::NativeJavaInstance {
            method:
                NativeJavaInstanceMethod::StringTrim
                | NativeJavaInstanceMethod::EnumName
                | NativeJavaInstanceMethod::StringToLowercase
                | NativeJavaInstanceMethod::StringToUppercase
                | NativeJavaInstanceMethod::StringToString
                | NativeJavaInstanceMethod::ObjectToString
                | NativeJavaInstanceMethod::SourceObjectToString
                | NativeJavaInstanceMethod::StringReplace
                | NativeJavaInstanceMethod::StringReplaceFirst
                | NativeJavaInstanceMethod::StringReplaceAll
                | NativeJavaInstanceMethod::DecimalFormatFormat
                | NativeJavaInstanceMethod::MessageFormatFormat,
            ..
        }
        | CallTargetPlan::NativeJavaStatic {
            method:
                NativeJavaStaticMethod::StringFormat
                | NativeJavaStaticMethod::StringJoin
                | NativeJavaStaticMethod::StringValueOf
                | NativeJavaStaticMethod::StringValueOfCharRange
                | NativeJavaStaticMethod::ObjectsToString
                | NativeJavaStaticMethod::IntegralFormat { .. }
                | NativeJavaStaticMethod::IntegralToString { .. }
                | NativeJavaStaticMethod::FloatingToString { .. }
                | NativeJavaStaticMethod::CharacterToString,
        }
        | CallTargetPlan::NativeCollectionStatic {
            method:
                NativeCollectionStaticMethod::ArraysToString
                | NativeCollectionStaticMethod::ArraysDeepToString,
        } => Some(LoweredType::Slot(Box::new(
            crate::shape_projection::owned_string_value_shape(),
        ))),
        CallTargetPlan::NativeJavaStatic {
            method: NativeJavaStaticMethod::CharacterToChars,
        } => Some(LoweredType::from_java(JavaType::Array(Box::new(
            JavaType::Primitive(PrimitiveType::Char),
        )))),
        CallTargetPlan::NativeJavaInstance {
            method:
                NativeJavaInstanceMethod::StringSplit | NativeJavaInstanceMethod::StringSplitLiteral,
            ..
        } => Some(LoweredType::Slot(Box::new(
            crate::shape_projection::string_split_array_value_shape(),
        ))),
        CallTargetPlan::NativeJavaInstance {
            method: NativeJavaInstanceMethod::StringToCharArray,
            ..
        } => Some(LoweredType::from_java(JavaType::Array(Box::new(
            JavaType::Primitive(PrimitiveType::Char),
        )))),
        CallTargetPlan::NativeJavaInstance {
            method: NativeJavaInstanceMethod::StringCharAt,
            ..
        } => Some(LoweredType::from_java(JavaType::Primitive(
            PrimitiveType::Char,
        ))),
        CallTargetPlan::NativeJavaInstance {
            method:
                NativeJavaInstanceMethod::StringCompareTo
                | NativeJavaInstanceMethod::StringCompareToIgnoreCase,
            ..
        } => Some(LoweredType::from_java(JavaType::Primitive(
            PrimitiveType::Int,
        ))),
        CallTargetPlan::NativeJavaInstance {
            method: NativeJavaInstanceMethod::PrimitiveCompareTo { .. } | NativeJavaInstanceMethod::BoxedPrimitiveCompareTo { .. },
            ..
        } => Some(LoweredType::from_java(JavaType::Primitive(
            PrimitiveType::Int,
        ))),
        _ => None,
    }
}

pub fn external_call_lowered_type(
    receiver: Option<&Expr>,
    name: &str,
    arg_count: usize,
    facts: &FactSet,
    types: &TypeEnv,
    current_type: Option<&str>,
) -> Option<LoweredType> {
    let external_index = facts.external_lookup_index();
    external_call_lowered_type_with_external_index(
        receiver,
        name,
        arg_count,
        facts,
        &external_index,
        types,
        current_type,
    )
}

pub(crate) fn external_receiver_overload_is_modeled(
    external_index: &ExternalFactLookupIndex<'_>,
    receiver_key: &str,
    name: &str,
    arg_count: usize,
) -> bool {
    external_index
        .external_api_effect_for_receiver_with_arity(Some(receiver_key), name, Some(arg_count))
        .is_some()
        || (!external_index.facts().disable_builtin_external_packs
            && crate::external_packs::external_api_effect_for_receiver_with_arity(
                Some(receiver_key),
                name,
                Some(arg_count),
            )
            .is_some())
}

pub(crate) fn external_constructor_is_modeled(
    facts: &FactSet,
    type_name: &str,
    arg_count: usize,
) -> bool {
    let arg_types = vec![JavaType::Unknown("_".to_string()); arg_count];
    facts
        .external_constructor_for(type_name, &arg_types)
        .is_some()
        || (!facts.disable_builtin_external_packs
            && crate::external_packs::external_constructor_for(type_name, &arg_types).is_some())
}

/// Logical return typing when the actual operands are available. An arity
/// overlay cannot distinguish get(int) from get(byte[]), or any other pair
/// of overloads with different primitive/reference results. This selects the
/// existing effective typed effect; it grants no invocation/backend ABI.
pub(crate) fn external_call_java_return_type_with_args(
    receiver: Option<&Expr>, name: &str, args: &[Expr], facts: &FactSet,
    external_index: &ExternalFactLookupIndex<'_>, types: &TypeEnv,
    current_type: Option<&str>, resolved: Option<&ResolvedCall>,
) -> Option<JavaType> {
    let receiver_ty=receiver.map(|receiver|infer_expr_type(receiver,types));
    let owner=external_call_receiver_type_key_with_index(
        receiver,name,args.len(),facts,external_index,types,current_type,
    )?;
    let actual_arguments=inferred_argument_java_types_with_facts(args,facts,external_index,types,current_type)?;
    let arguments=if let Some(call)=resolved {
        if !call.invocation_is_consistent() || call.arg_target_types.len()!=args.len()
            || !matches!(call.kind,CallKind::Instance|CallKind::Static)
            || owner.as_deref().is_none_or(|owner|
                crate::stdlib::canonical_external_receiver_type_key(owner)
                    !=crate::stdlib::canonical_external_receiver_type_key(&call.declaring_type))
        {return None;}
        if call.arg_target_types!=actual_arguments {
            // Use selected formals only when the current physical recipe
            // independently proves the strict primitive Java adaptation.
            let abi=facts.facade_abi_for_external_call(owner.as_deref()?,name,args.len(),&actual_arguments)?;
            let declared=abi.key.params().iter().map(|pattern|match pattern {
                TypePattern::Exact(key)=>Some(crate::parser::parse_hierarchy_type(key.as_str())),_=>None,
            }).collect::<Option<Vec<_>>>()?;
            if declared!=call.arg_target_types || !actual_arguments.iter().zip(&declared).all(|(a,b)|match(a,b){
                (JavaType::Primitive(a),JavaType::Primitive(b))=>a==b||crate::types::primitive_widens_to(*a,*b),_=>false,
            }){return None;}
        }
        call.arg_target_types.clone()
    }else{actual_arguments};
    let effect=external_index.external_api_effect_for_call(owner.as_deref(),name,&arguments)?;
    if effect.provenance==FactProvenance::BuiltinExternalModel {
        // A builtin result type belongs to its selected owner, just like its
        // executable facade. Broad external leaf aliases are not proof for a
        // foreign/SOURCE class or a lexical type parameter.
        let declared=effect.receiver_type.as_deref()?;
        let selected=owner.as_deref()?;
        if crate::stdlib::canonical_external_receiver_type_key(declared)
            != crate::stdlib::canonical_external_receiver_type_key(selected)
            || java_type_owner_is_parsed_source(selected,types,facts)
            || receiver_ty.as_ref().and_then(|ty|java_type_name(crate::types::without_nullable(ty))).is_some_and(|name|
                types.is_type_parameter_name(name)
                    || types.is_type_parameter_name(name.split('.').next().unwrap_or(name))
                    || types.local_type_prefix_blocks(name.split('.').next().unwrap_or(name))
                    || java_type_owner_is_parsed_source(name,types,facts))
        {return None;}
        if let Some(call)=resolved {
            let abi=facts.facade_abi_for_external_call(selected,name,args.len(),&arguments)?;
            if abi.provenance!=effect.provenance
                || java_type_owner_is_parsed_source(&call.declaring_type,types,facts)
                || !(call.rust_name==crate::parser::to_snake_case(name)
                    || abi.rust_path.rsplit("::").next()==Some(call.rust_name.as_str()))
                || (call.kind==CallKind::Static)!=(abi.receiver==ReceiverAbi::AssociatedFunction)
            {return None;}
        }
    }
    Some(crate::types::receiver_generic_return_type(receiver_ty.as_ref(),effect.return_type.clone()?))
}

pub(crate) fn external_call_lowered_type_with_external_index(
    receiver: Option<&Expr>,
    name: &str,
    arg_count: usize,
    facts: &FactSet,
    external_index: &ExternalFactLookupIndex<'_>,
    types: &TypeEnv,
    current_type: Option<&str>,
) -> Option<LoweredType> {
    let receiver_ty = receiver.map(|receiver| infer_expr_type(receiver, types));
    let receiver_key = external_call_receiver_type_key_with_index(
        receiver,
        name,
        arg_count,
        facts,
        external_index,
        types,
        current_type,
    )?;
    let rust_method = receiver_key
        .as_deref()
        .map(|receiver_key| external_method_rust_name_with_external_index(receiver_key, name, arg_count, external_index))
        .unwrap_or_else(|| crate::parser::to_snake_case(name));
    let Some(effect) = external_index
        .external_api_effect_for_receiver_with_arity(receiver_key.as_deref(), name, Some(arg_count))
        .cloned()
        .or_else(|| {
            crate::external_packs::external_api_effect_for_receiver_with_arity(
                receiver_key.as_deref(),
                name,
                Some(arg_count),
            )
        })
    else {
        if receiver_key
            .as_deref()
            .is_some_and(external_receiver_key_is_object_erasure)
            && let Some(lowered) =
                erased_object_facade_method_return_lowered_type(name, arg_count, facts)
        {
            return Some(lowered);
        }
        if let Some(receiver_key) = receiver_key.as_deref()
            && let Some((return_ty, return_rust)) =
                crate::stdlib::inferred_external_builder_facade_return_type(
                    receiver_key,
                    &rust_method,
                    arg_count,
                )
        {
            return Some(LoweredType::rust_owned_return(return_ty, return_rust));
        }
        let snake_name = crate::parser::to_snake_case(name);
        let (method_name, return_ty) =
            [name, snake_name.as_str()]
                .into_iter()
                .find_map(|method_name| {
                    crate::stdlib::known_external_method_return_type(
                        receiver_key.as_deref(),
                        method_name,
                        arg_count,
                    )
                    .map(|return_ty| (method_name, return_ty))
                })?;
        let return_ty = crate::types::receiver_generic_return_type(receiver_ty.as_ref(), return_ty);
        return Some(known_external_call_lowered_type(
            receiver_key.as_deref(),
            method_name,
            arg_count,
            return_ty,
        ));
    };
    if effect.return_type.is_none()
        && let Some(receiver_key) = receiver_key.as_deref()
        && let Some((return_ty, return_rust)) =
            crate::stdlib::inferred_external_builder_facade_return_type(
                receiver_key,
                &rust_method,
                arg_count,
            )
    {
        let returns_optional = matches!(
            effect.return_nullability,
            NullabilityState::MaybeNull | NullabilityState::DefinitelyNull
        );
        return Some(if returns_optional {
            LoweredType::optional_rust_owned_return(return_ty, return_rust)
        } else {
            LoweredType::rust_owned_return(return_ty, return_rust)
        });
    }
    let return_ty = crate::types::receiver_generic_return_type(
        receiver_ty.as_ref(),
        effect.return_type.clone().or_else(|| {
            crate::stdlib::inferred_external_method_return_type(
                receiver_key.as_deref(),
                name,
                &rust_method,
                arg_count,
            )
            .filter(|return_type| {
                crate::stdlib::inferred_external_effect_return_type_can_replace_opaque(
                    name,
                    return_type,
                )
            })
        })?,
    );
    if let Some(facade_lowered) = facade_abi_external_call_lowered_type(
        receiver_key.as_deref(),
        name,
        arg_count,
        facts,
        &return_ty,
    ) {
        if let Some(contract) = receiver_key
            .as_deref()
            .and_then(|owner| facts.native_return_allocation_for(owner, name, arg_count))
        {
            let mut shape = crate::slot_shape::RustSlotShape::for_storage(return_ty.clone());
            if matches!(
                effect.return_nullability,
                NullabilityState::MaybeNull | NullabilityState::DefinitelyNull
            ) {
                shape.java_ty = crate::types::optional_java_type(shape.java_ty);
            }
            for (path, placement) in &contract.allocations {
                shape.require_native_allocation_at(path, *placement);
            }
            return Some(LoweredType::Slot(Box::new(shape)));
        }
        return Some(facade_lowered);
    }
    let rust_return_type = facts.external_rust_return_type_for_receiver(
        receiver_key.as_deref(),
        name,
        Some(arg_count),
    );
    let rust_return_is_shared_borrow =
        rust_return_type.is_some_and(|fact| fact.return_slot.contains_shared_borrow());

    if rust_return_is_shared_borrow
        && matches!(
            effect.return_nullability,
            NullabilityState::MaybeNull | NullabilityState::DefinitelyNull
        )
        && !matches!(return_ty, JavaType::Primitive(_) | JavaType::Void)
    {
        return Some(LoweredType::optional_rust_borrowed_return(
            return_ty,
            rust_return_type.and_then(|fact| fact.borrowed_return_recovery.map(Into::into)),
        ));
    }
    if rust_return_type.is_some_and(|fact| optional_owned_facade_slot(&fact.return_slot))
        && matches!(
            effect.return_nullability,
            NullabilityState::MaybeNull | NullabilityState::DefinitelyNull
        )
        && !matches!(return_ty, JavaType::Primitive(_) | JavaType::Void)
    {
        return Some(LoweredType::optional_rust_owned_return(
            return_ty,
            rust_return_type
                .map(|fact| fact.rust_type_name.clone())
                .unwrap_or_default(),
        ));
    }

    let returns_optional = matches!(
        effect.return_nullability,
        NullabilityState::MaybeNull | NullabilityState::DefinitelyNull
    );
    if !returns_optional
        && external_return_type_is_typed_erased_facade(&return_ty, facts)
        && !matches!(return_ty, JavaType::Primitive(_) | JavaType::Void)
    {
        if let Some(rust_return_type) = rust_return_type
            && rust_return_is_shared_borrow
        {
            return Some(LoweredType::rust_borrowed_return(
                return_ty,
                rust_return_type.rust_type_name.clone(),
                rust_return_type.borrowed_return_recovery.map(Into::into),
            ));
        }
        return Some(LoweredType::rust_owned_return(
            return_ty,
            rust_return_type
                .map(|fact| fact.rust_type_name.clone())
                .unwrap_or_default(),
        ));
    }
    if java_type_is_erased_object_storage(&return_ty) {
        let semantic_ty = if returns_optional {
            crate::types::optional_java_type(return_ty)
        } else {
            return_ty
        };
        return Some(LoweredType::Slot(Box::new(
            crate::shape_projection::project_java_value_shape(None, semantic_ty),
        )));
    }
    if java_type_is_byte_array(&return_ty)
        && rust_return_type
            .is_none_or(|fact| rust_return_type_is_unsigned_byte_array(&fact.rust_type_name))
        && receiver_key.as_deref().is_some_and(|receiver_key| {
            external_index
                .external_library_pack_for_type(receiver_key)
                .is_some_and(|pack| pack.mode == ExternalLibraryMode::RustCrateMapping)
                || crate::external_packs::external_library_pack_for_type(receiver_key)
                    .is_some_and(|pack| pack.mode == ExternalLibraryMode::RustCrateMapping)
        })
    {
        let semantic_ty = if returns_optional {
            crate::types::optional_java_type(return_ty)
        } else {
            return_ty
        };
        return Some(LoweredType::rust_unsigned_byte_array_return(
            semantic_ty,
            returns_optional,
        ));
    }

    let lowered = match effect.return_nullability {
        NullabilityState::MaybeNull
            if external_return_borrows_receiver(effect.role, &return_ty)
                && rust_return_type.is_none_or(|_| rust_return_is_shared_borrow) =>
        {
            Some(LoweredType::optional_element_borrow_shape(
                borrowed_sequence_element_shape(return_ty),
            ))
        }
        NullabilityState::MaybeNull | NullabilityState::DefinitelyNull => Some(
            LoweredType::from_java(crate::types::optional_java_type(return_ty)),
        ),
        NullabilityState::DefinitelyNonNull | NullabilityState::Unknown => {
            Some(LoweredType::from_java(return_ty))
        }
    }?;

    if let Some(rust_return_type) = rust_return_type
        && let Some(java_ty) = lowered.java_ty()
    {
        if rust_return_type.return_slot.contains_shared_borrow()
            && !matches!(java_ty, JavaType::Primitive(_) | JavaType::Void)
        {
            return Some(LoweredType::rust_borrowed_return(
                java_ty.clone(),
                rust_return_type.rust_type_name.clone(),
                rust_return_type.borrowed_return_recovery.map(Into::into),
            ));
        }
        if matches!(java_ty, JavaType::Primitive(_)) {
            return Some(LoweredType::rust_scalar_return(
                java_ty.clone(),
                rust_return_type.rust_type_name.clone(),
            ));
        }
    }

    Some(lowered)
}

fn optional_owned_facade_slot(slot: &FacadeSlot) -> bool {
    matches!(slot, FacadeSlot::Optional(inner) if matches!(inner.as_ref(), FacadeSlot::Owned))
}

pub(crate) fn external_call_lowered_type_from_static_owner_plan_with_external_index(
    receiver: Option<&Expr>,
    name: &str,
    args: &[Expr],
    resolved: Option<&ResolvedCall>,
    facts: &FactSet,
    external_index: &ExternalFactLookupIndex<'_>,
    types: &TypeEnv,
) -> Option<LoweredType> {
    // A computed Java receiver cannot spell a static type owner. Preserve
    // resolved static expressions and pack metadata that corrects an
    // instance-shaped resolution before taking the static-only shortcut.
    if matches!(receiver, Some(Expr::Call { .. }))
        && let Some(call) = resolved
        && call.kind == CallKind::Instance
        && call.invocation_is_consistent()
        && !external_declares_static_method(&call.declaring_type, name, args.len())
    {
        return None;
    }
    let plan = plan_call_expr_with_external_index(
        receiver,
        name,
        args,
        resolved,
        facts,
        external_index,
        types,
    );
    let CallExprPlan::Target(CallTargetPlan::StaticOwner {
        owner,
        rust_name: target_rust_name,
    }) = plan
    else {
        return None;
    };
    static_owner_result_type_candidates(receiver, &owner, types)
        .into_iter()
        .find_map(|owner| {
            let arg_types = args
                .iter()
                .map(|arg| infer_expr_type(arg, types))
                .collect::<Vec<_>>();
            external_index
                .external_api_effect_for_call(Some(&owner), name, &arg_types)
                .cloned()
                .or_else(|| {
                    crate::external_packs::external_api_effect_for_call(
                        Some(&owner),
                        name,
                        &arg_types,
                    )
                })
                .and_then(|effect| {
                    external_effect_lowered_type(effect).or_else(|| {
                        inferred_static_owner_new_builder_lowered_type(
                            &owner,
                            &target_rust_name,
                            args.len(),
                            facts,
                        )
                    })
                })
                .or_else(|| {
                    let receiver_ty = JavaType::Named {
                        name: owner.clone(),
                        args: Vec::new(),
                    };
                    let arg_types = args
                        .iter()
                        .map(|arg| infer_expr_type(arg, types))
                        .collect::<Vec<_>>();
                    crate::stdlib::known_external_method_return_type_for_call(
                        Some(&receiver_ty),
                        name,
                        &arg_types,
                    )
                    .or_else(|| {
                        crate::stdlib::known_external_method_return_type(
                            Some(&owner),
                            name,
                            args.len(),
                        )
                    })
                    .map(|return_ty| {
                        known_external_call_lowered_type(Some(&owner), name, args.len(), return_ty)
                    })
                })
                .or_else(|| {
                    inferred_static_owner_new_builder_lowered_type(
                        &owner,
                        &target_rust_name,
                        args.len(),
                        facts,
                    )
                })
        })
}

fn inferred_static_owner_new_builder_lowered_type(
    owner: &str,
    rust_name: &str,
    arg_count: usize,
    facts: &FactSet,
) -> Option<LoweredType> {
    if rust_name != "new_builder" || arg_count != 0 {
        return None;
    }
    let owner_rust = rust_static_owner_type_name_with_facts(owner, facts);
    let return_rust = format!("{owner_rust}Builder");
    Some(LoweredType::rust_owned_return(
        JavaType::Named {
            name: return_rust.clone(),
            args: Vec::new(),
        },
        return_rust,
    ))
}

pub(crate) fn external_receiver_call_return_type_with_external_index(
    receiver: &Expr,
    external_index: &ExternalFactLookupIndex<'_>,
    types: &TypeEnv,
) -> Option<JavaType> {
    let Expr::Call {
        receiver: call_receiver,
        name,
        args,
        resolved,
        ..
    } = receiver
    else {
        return None;
    };
    let resolved = resolved.as_ref()?;
    let arity = Some(args.len());
    for method_name in [name.as_str(), resolved.rust_name.as_str()] {
        if let Some(return_type) = external_index
            .external_api_effect_for_receiver_with_arity(
                Some(&resolved.declaring_type),
                method_name,
                arity,
            )
            .cloned()
            .or_else(|| {
                crate::external_packs::external_api_effect_for_receiver_with_arity(
                    Some(&resolved.declaring_type),
                    method_name,
                    arity,
                )
            })
            .and_then(|effect| effect.return_type)
        {
            let receiver_type = call_receiver
                .as_deref()
                .map(|receiver| infer_expr_type(receiver, types));
            return Some(crate::types::receiver_generic_return_type(
                receiver_type.as_ref(),
                return_type,
            ));
        }
    }
    None
}

pub(crate) fn resource_close_declares_result_with_external_index(
    resource_ty: &JavaType,
    external_index: &ExternalFactLookupIndex<'_>,
) -> bool {
    resource_type_names_for_close_lookup(resource_ty)
        .into_iter()
        .any(|receiver_type| {
            external_index
                .external_api_effect_for_receiver_with_arity(Some(receiver_type), "close", Some(0))
                .is_some_and(|effect| !effect.thrown.is_empty())
                || crate::external_packs::external_api_effect_for_receiver_with_arity(
                    Some(receiver_type),
                    "close",
                    Some(0),
                )
                .is_some_and(|effect| !effect.thrown.is_empty())
        })
}

fn external_effect_lowered_type(
    effect: crate::facts::ExternalApiEffectFact,
) -> Option<LoweredType> {
    let return_ty = effect.return_type?;
    match effect.return_nullability {
        NullabilityState::MaybeNull | NullabilityState::DefinitelyNull
            if !matches!(return_ty, JavaType::Primitive(_) | JavaType::Void) =>
        {
            Some(LoweredType::from_java(crate::types::optional_java_type(
                return_ty,
            )))
        }
        _ => Some(LoweredType::from_java(return_ty)),
    }
}

fn static_owner_result_type_candidates(
    receiver: Option<&Expr>,
    planned_owner: &str,
    types: &TypeEnv,
) -> Vec<String> {
    let mut owners = Vec::new();
    // Field-access syntax retains the Java-qualified owner even when the
    // target plan renders only a linked runtime alias.
    if let Some(owner) =
        receiver.and_then(|receiver| static_owner_expr_java_type_name(receiver, types))
    {
        owners.push(owner);
    }

    if let Some(Expr::Var(receiver_name, _)) = receiver {
        if let Some(alias) = types.static_type_alias(receiver_name) {
            owners.push(alias.to_string());
            owners.push(crate::stdlib::canonical_external_receiver_type_key(alias));
        }
        owners.push(receiver_name.clone());
        owners.push(crate::stdlib::canonical_external_receiver_type_key(
            receiver_name,
        ));
    }
    owners.push(planned_owner.to_string());
    owners.push(crate::stdlib::canonical_external_receiver_type_key(
        planned_owner,
    ));
    owners.dedup();
    owners
}

fn resource_type_names_for_close_lookup(ty: &JavaType) -> Vec<&str> {
    match ty {
        JavaType::Nullable(inner) => resource_type_names_for_close_lookup(inner),
        JavaType::Named { name, .. } | JavaType::Unknown(name) => {
            vec![name.as_str(), name.rsplit('.').next().unwrap_or(name)]
        }
        _ => Vec::new(),
    }
}

pub(crate) fn known_external_call_lowered_type(
    receiver_key: Option<&str>,
    name: &str,
    arg_count: usize,
    return_ty: JavaType,
) -> LoweredType {
    match crate::stdlib::external_api_return_nullability(
        receiver_key,
        name,
        arg_count,
        ExternalApiRole::Getter,
    ) {
        NullabilityState::MaybeNull | NullabilityState::DefinitelyNull
            if !matches!(return_ty, JavaType::Primitive(_) | JavaType::Void) =>
        {
            LoweredType::from_java(crate::types::optional_java_type(return_ty))
        }
        _ => LoweredType::from_java(return_ty),
    }
}

fn facade_abi_external_call_lowered_type(
    receiver_key: Option<&str>,
    name: &str,
    arg_count: usize,
    facts: &FactSet,
    return_ty: &JavaType,
) -> Option<LoweredType> {
    let receiver_key = receiver_key?;
    let abi = facts.facade_abi_for_external_method(receiver_key, name, arg_count)?;
    lowered_type_for_facade_abi(abi, return_ty)
}

pub(crate) fn lowered_type_for_facade_abi(abi: &FacadeAbiFact, return_ty: &JavaType) -> Option<LoweredType> {
    if matches!(return_ty, JavaType::Void) {
        return Some(LoweredType::from_java(return_ty.clone()));
    }

    let unwrapped_slot = match &abi.return_slot {
        FacadeSlot::Optional(slot) => slot.as_ref(),
        slot => slot,
    };
    let returns_optional = matches!(abi.result, ResultAbi::OptionWrapped)
        || matches!(abi.return_slot, FacadeSlot::Optional(_));

    if returns_optional && matches!(unwrapped_slot, FacadeSlot::Borrowed) {
        return Some(LoweredType::optional_rust_borrowed_return(
            return_ty.clone(),
            abi.borrowed_return_recovery.map(Into::into),
        ));
    }
    if java_type_is_byte_array(return_ty)
        && matches!(unwrapped_slot, FacadeSlot::Owned | FacadeSlot::Slice(_))
    {
        let semantic_ty = if returns_optional {
            crate::types::optional_java_type(return_ty.clone())
        } else {
            return_ty.clone()
        };
        return Some(LoweredType::rust_unsigned_byte_array_return(
            semantic_ty,
            returns_optional,
        ));
    }
    if returns_optional
        && matches!(unwrapped_slot, FacadeSlot::Owned)
        && !matches!(return_ty, JavaType::Primitive(_) | JavaType::Void)
    {
        return Some(LoweredType::optional_rust_owned_return(
            return_ty.clone(),
            abi.rust_path.clone(),
        ));
    }

    match unwrapped_slot {
        FacadeSlot::Borrowed if !matches!(return_ty, JavaType::Primitive(_) | JavaType::Void) => {
            Some(LoweredType::rust_borrowed_return(
                return_ty.clone(),
                abi.rust_path.clone(),
                abi.borrowed_return_recovery.map(Into::into),
            ))
        }
        FacadeSlot::Owned
        | FacadeSlot::Index
        | FacadeSlot::Borrowed
        | FacadeSlot::MutBorrowed
        | FacadeSlot::Slice(_) => {
            let semantic_ty = if returns_optional {
                crate::types::optional_java_type(return_ty.clone())
            } else {
                return_ty.clone()
            };
            Some(LoweredType::from_java(semantic_ty))
        }
        FacadeSlot::CrateHandle(rust_type) => {
            Some(if returns_optional {
                LoweredType::optional_rust_owned_return(return_ty.clone(), rust_type.clone())
            } else {
                LoweredType::rust_owned_return(return_ty.clone(), rust_type.clone())
            })
        }
        FacadeSlot::DynTrait(_) => {
            Some(LoweredType::from_java(if returns_optional {
                crate::types::optional_java_type(return_ty.clone())
            } else {
                return_ty.clone()
            }))
        }
        FacadeSlot::BorrowedCarrier | FacadeSlot::Optional(_) => None,
    }
}

fn rust_return_type_is_unsigned_byte_array(rust_type_name: &str) -> bool {
    let compact = rust_type_name.replace(' ', "");
    compact == "Vec<u8>" || compact == "Option<Vec<u8>>"
}

fn external_return_type_is_typed_erased_facade(java_type: &JavaType, facts: &FactSet) -> bool {
    let name = match java_type {
        JavaType::Named { name, args } if args.is_empty() => name.as_str(),
        JavaType::Unknown(name) => name.as_str(),
        _ => return false,
    };
    if matches!(name, "Object" | "java.lang.Object") {
        return false;
    }
    let canonical = crate::stdlib::canonical_external_receiver_type_key(name);
    let exact = JavaType::Named {
        name: canonical.clone(),
        args: Vec::new(),
    };
    let effective_facts = EffectiveFacts::new(facts);
    if matches!(
        effective_facts.object_representation_override_strategy_for(&exact),
        Some(HierarchyStrategy::ErasedObject)
    ) {
        return true;
    }
    let suffix = format!(".{canonical}");
    facts.hierarchy_overrides.iter().any(|override_| {
        if override_.strategy != HierarchyStrategy::ErasedObject {
            return false;
        }
        let candidate = crate::stdlib::canonical_external_receiver_type_key(&override_.type_name);
        if candidate == canonical || !candidate.ends_with(&suffix) {
            return false;
        }
        let candidate_ty = JavaType::Named {
            name: candidate,
            args: Vec::new(),
        };
        matches!(
            effective_facts.object_representation_override_strategy_for(&candidate_ty),
            Some(HierarchyStrategy::ErasedObject)
        )
    })
}

pub(crate) fn erased_object_facade_method_return_lowered_type(
    name: &str,
    arg_count: usize,
    facts: &FactSet,
) -> Option<LoweredType> {
    let rust_name = crate::parser::to_snake_case(name);
    let mut unique: Option<(JavaType, bool)> = None;
    for effect in facts
        .external_api_effect_facts
        .iter()
        .filter(|effect| effect.arg_count.is_none_or(|count| count == arg_count))
        .filter(|effect| crate::parser::to_snake_case(&effect.method_name) == rust_name)
    {
        let Some(return_ty) = effect.return_type.clone() else {
            continue;
        };
        if !external_return_type_is_typed_erased_facade(&return_ty, facts) {
            continue;
        }
        let returns_optional = matches!(
            effect.return_nullability,
            NullabilityState::MaybeNull | NullabilityState::DefinitelyNull
        );
        let candidate = (return_ty, returns_optional);
        match &unique {
            None => unique = Some(candidate),
            Some(existing) if existing == &candidate => {}
            Some(_) => return None,
        }
    }
    match unique {
        Some((return_ty, true)) => Some(LoweredType::optional_rust_owned_return(
            return_ty.clone(),
            String::new(),
        )),
        Some((return_ty, false)) => Some(LoweredType::rust_owned_return(
            return_ty.clone(),
            String::new(),
        )),
        None => None,
    }
}

fn external_receiver_key_is_object_erasure(receiver_key: &str) -> bool {
    matches!(
        crate::stdlib::canonical_external_receiver_type_key(receiver_key).as_str(),
        "Object" | "java.lang.Object"
    )
}

fn java_type_is_byte_array(java_ty: &JavaType) -> bool {
    matches!(
        java_ty,
        JavaType::Array(element)
            if matches!(element.as_ref(), JavaType::Primitive(PrimitiveType::Byte))
    )
}

#[allow(dead_code)]
pub(crate) fn external_call_returns_rust_result(
    receiver: Option<&Expr>,
    name: &str,
    arg_count: usize,
    facts: &FactSet,
    types: &TypeEnv,
    current_type: Option<&str>,
) -> bool {
    let external_index = facts.external_lookup_index();
    external_call_returns_rust_result_with_external_index(
        receiver,
        name,
        arg_count,
        facts,
        &external_index,
        types,
        current_type,
    )
}

pub(crate) fn external_call_returns_rust_result_with_external_index(
    receiver: Option<&Expr>,
    name: &str,
    arg_count: usize,
    facts: &FactSet,
    external_index: &ExternalFactLookupIndex<'_>,
    types: &TypeEnv,
    current_type: Option<&str>,
) -> bool {
    let Some(receiver_key) = external_call_receiver_type_key_with_index(
        receiver,
        name,
        arg_count,
        facts,
        external_index,
        types,
        current_type,
    ) else {
        return false;
    };
    external_receiver_hierarchy_keys(external_index, receiver_key.as_deref())
        .into_iter()
        .any(|receiver_key| {
            if let Some(receiver_key) = receiver_key.as_deref()
                && let Some(abi) =
                    facts.facade_abi_for_external_method(receiver_key, name, arg_count)
            {
                return matches!(abi.result, ResultAbi::ResultWrapped);
            }
            if let Some(fallibility) = facts.external_rust_result_for_receiver(
                receiver_key.as_deref(),
                name,
                Some(arg_count),
            ) {
                return fallibility.returns_result;
            }
            external_index
                .external_api_effect_for_receiver_with_arity(
                    receiver_key.as_deref(),
                    name,
                    Some(arg_count),
                )
                .cloned()
                .or_else(|| {
                    (!facts.disable_builtin_external_packs).then(|| {
                        crate::external_packs::external_api_effect_for_receiver_with_arity(
                            receiver_key.as_deref(),
                            name,
                            Some(arg_count),
                        )
                    })?
                })
                .is_some_and(|effect| facts.thrown_types_include_checked_exception(&effect.thrown))
        })
}

/// The receiver's declared source type and every modeled supertype are valid
/// owners for an inherited external method contract. A source subclass does
/// not redeclare the JDK/external ABI merely because the Java resolver records
/// the subclass as the call's declaring type.
fn external_receiver_hierarchy_keys(
    external_index: &ExternalFactLookupIndex<'_>,
    receiver_key: Option<&str>,
) -> Vec<Option<String>> {
    let mut keys = vec![receiver_key.map(str::to_string)];
    let Some(receiver_key) = receiver_key else {
        return keys;
    };
    keys.extend(
        external_index
            .reachable_receiver_hierarchy(&JavaType::Named {
                name: receiver_key.to_string(),
                args: Vec::new(),
            })
            .into_iter()
            .map(|edge| Some(edge.super_name)),
    );
    keys.sort();
    keys.dedup();
    // Keep the exact declared receiver first; user overrides on the subclass
    // must dominate inherited defaults.
    if let Some(index) = keys
        .iter()
        .position(|key| key.as_deref() == Some(receiver_key))
    {
        keys.swap(0, index);
    }
    keys
}

pub(crate) fn external_call_returns_rust_result_for_receiver(
    facts: &FactSet,
    receiver_key: &str,
    name: &str,
    arg_count: usize,
) -> bool {
    if let Some(abi) = facts.facade_abi_for_external_method(receiver_key, name, arg_count) {
        return matches!(abi.result, ResultAbi::ResultWrapped);
    }
    if let Some(fallibility) =
        facts.external_rust_result_for_receiver(Some(receiver_key), name, Some(arg_count))
    {
        return fallibility.returns_result;
    }
    external_call_has_thrown_effect_for_receiver(facts, receiver_key, name, arg_count)
}

pub(crate) fn external_call_has_thrown_effect_for_receiver(
    facts: &FactSet,
    receiver_name: &str,
    name: &str,
    arg_count: usize,
) -> bool {
    let external_index = facts.external_lookup_index();
    external_index
        .external_api_effect_for_receiver_with_arity(Some(receiver_name), name, Some(arg_count))
        .cloned()
        .or_else(|| {
            (!facts.disable_builtin_external_packs).then(|| {
                crate::external_packs::external_api_effect_for_receiver_with_arity(
                    Some(receiver_name),
                    name,
                    Some(arg_count),
                )
            })?
        })
        .is_some_and(|effect| facts.thrown_types_include_checked_exception(&effect.thrown))
}

pub(crate) fn external_constructor_returns_rust_result(
    ty: &JavaType,
    arg_count: usize,
    facts: &FactSet,
) -> bool {
    let Some(type_name) = java_type_name(ty) else {
        return false;
    };
    facts
        .external_constructor_rust_result_for(type_name, arg_count)
        .is_some_and(|fact| fact.returns_result)
}

fn external_return_borrows_receiver(role: ExternalApiRole, return_ty: &JavaType) -> bool {
    matches!(role, ExternalApiRole::IndexedGetter)
        && !matches!(return_ty, JavaType::Primitive(_) | JavaType::Void)
}

#[derive(Debug, Clone, PartialEq)]
pub enum NewConstructionKind {
    /// Type/argument-only APIs do not establish whether a body exists.
    Unknown,
    Plain,
    Anonymous(Option<crate::original_java_authority::OriginalAnonymousClassId>),
    /// Minted only by complete-current-body anonymous lifting.
    Lifted { owner: String },
}
impl NewConstructionKind {
    pub fn for_expression(expr:&Expr)->Self{match expr{
        Expr::New{origin,..}if origin.ready_lifted(expr).is_some()=>Self::Lifted{owner:origin.ready_lifted(expr).unwrap().wire_owner().into()},
        Expr::New{origin,..}if origin.anonymous_class().is_some()=>Self::Anonymous(origin.anonymous_class().cloned()),
        Expr::New{body:None,..}=>Self::Plain,
        Expr::New{body:Some(_),..}=>Self::Anonymous(None),
        _=>Self::Unknown,
    }}
}
pub(crate) fn new_expression_is_plain(expr:&Expr)->bool{matches!(NewConstructionKind::for_expression(expr),NewConstructionKind::Plain)}
pub(crate) fn new_expression_has_source_constructor_proof(expr:&Expr)->bool{matches!(NewConstructionKind::for_expression(expr),NewConstructionKind::Plain|NewConstructionKind::Lifted{..})}

/// Birth permission for the existing, body-free native Object allocation.
/// This proves the producer, never an arbitrary value whose Java type is Object.
pub(crate) fn native_plain_object_birth(
    expr:&Expr, types:&TypeEnv, facts:&FactSet, representations:&RepresentationPlan,
)->bool {
    let Expr::New{ty,args,resolved,body:None,qualifier:None,..}=expr else{return false;};
    if !args.is_empty() || !new_expression_is_plain(expr) {return false;}
    let owner=resolved.as_ref().map(|r|&r.constructed_type).unwrap_or(ty);
    let effective=crate::effective_facts::EffectiveFacts::new(facts);
    if !effective.native_erased_object_carrier(owner)
        || !effective.native_shared_reference_carrier(owner)
        || java_type_name(owner).is_some_and(|name|types.type_parameter_names().iter().any(|bound|bound==name)) {
        return false;
    }
    let authoritative=|provenance|provenance!=FactProvenance::BuiltinExternalModel
        && crate::effective_facts::fact_precedence_key(provenance)>=crate::effective_facts::fact_precedence_key(FactProvenance::BuiltinExternalModel);
    for name in ["Object","java.lang.Object"] {
        if java_type_owner_is_parsed_source(name,types,facts)
            || effective.external_rust_crate_mapping_pack_for_type(name).is_some()
            || effective.external_crate_rust_type_name_for(name).is_some()
            || facts.external_crate_type_mapping_for(name).is_some_and(|row|authoritative(row.provenance))
            || facts.external_constructor_for(name,&[]).is_some_and(|row|authoritative(row.provenance))
            || facts.external_constructor_rust_result_for(name,0).is_some_and(|row|authoritative(row.provenance))
            || facts.facade_abi_for_call(&crate::facts::CallableKey::constructor(name,vec![]),&[]).is_some_and(|row|authoritative(row.provenance))
            || facts.facade_abi_for_external_call(name,"new",0,&[]).is_some_and(|row|authoritative(row.provenance))
            || facts.external_rust_result_for_receiver(Some(name),"new",Some(0)).is_some_and(|row|authoritative(row.provenance))
            || facts.external_rust_return_type_for_receiver(Some(name),"new",Some(0)).is_some_and(|row|authoritative(row.provenance))
            || facts.external_crate_api_mapping_for_receiver(name,"new",Some(0)).is_some_and(|row|authoritative(row.provenance)) {return false;}
    }
    let target=plan_new_target_for_args_with_facts(ty,resolved.as_ref(),representations,facts,args,types);
    target.rust_name()=="new" && target.external_crate().is_none()
        && effective.native_erased_object_carrier(&target.owner_shape().java_ty)
}


#[derive(Debug, Clone, PartialEq)]
pub struct NewTargetPlan {
    construction: NewConstructionKind,
    owner_shape: RustSlotShape,
    rust_name: String,
    external_crate: Option<ExternalCrateNewTarget>,
    native_collection: Option<NativeCollectionNewTarget>,
    native_string: Option<NativeStringNewTarget>,
}

impl NewTargetPlan {
    pub fn new(
        owner_shape: RustSlotShape,
        rust_name: String,
        external_crate: Option<ExternalCrateNewTarget>,
        native_collection: Option<NativeCollectionNewTarget>,
        native_string: Option<NativeStringNewTarget>,
    ) -> Self {
        Self {
            construction: NewConstructionKind::Unknown,
            owner_shape,
            rust_name,
            external_crate,
            native_collection,
            native_string,
        }
    }

    pub fn construction_kind(&self)->&NewConstructionKind{&self.construction}
    pub fn record_construction(&mut self,expr:&Expr){
        self.construction=NewConstructionKind::for_expression(expr);
    }

    pub fn owner_shape(&self) -> &RustSlotShape {
        &self.owner_shape
    }

    pub fn rust_name(&self) -> &str {
        &self.rust_name
    }

    pub fn external_crate(&self) -> Option<&ExternalCrateNewTarget> {
        self.external_crate.as_ref()
    }

    pub fn native_collection(&self) -> Option<NativeCollectionNewTarget> {
        self.native_collection
    }

    pub fn native_string(&self) -> Option<NativeStringNewTarget> {
        self.native_string
    }

    pub(crate) fn rename_constructor(&mut self, rust_name: String) {
        self.rust_name = rust_name;
    }

    pub(crate) fn replace_owner_java_type(&mut self, java_ty: JavaType) {
        self.owner_shape.java_ty = java_ty;
    }

    pub(crate) fn set_native_collection(
        &mut self,
        native_collection: Option<NativeCollectionNewTarget>,
    ) {
        self.native_collection = native_collection;
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExternalCrateNewTarget {
    crate_name: String,
    type_name: String,
    rust_name: String,
}

impl ExternalCrateNewTarget {
    pub fn new(crate_name: String, type_name: String, rust_name: String) -> Self {
        Self {
            crate_name,
            type_name,
            rust_name,
        }
    }

    pub fn crate_name(&self) -> &str {
        &self.crate_name
    }

    pub fn type_name(&self) -> &str {
        &self.type_name
    }

    pub fn rust_name(&self) -> &str {
        &self.rust_name
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NativeCollectionNewTarget {
    Empty {
        kind: crate::stdlib::JavaCollectionKind,
    },
    WithCapacity {
        kind: crate::stdlib::JavaCollectionKind,
    },
    FromSource {
        kind: crate::stdlib::JavaCollectionKind,
        source_kind: crate::stdlib::JavaCollectionKind,
    },
    FromSingleArg {
        kind: crate::stdlib::JavaCollectionKind,
    },
    CaseInsensitiveStringMap {
        kind: crate::stdlib::JavaCollectionKind,
    },
    PriorityQueueComparatorUnsupported {
        kind: crate::stdlib::JavaCollectionKind,
    },
    PriorityQueueComparatorCallback {
        kind: crate::stdlib::JavaCollectionKind,
    },
    PriorityQueueComparatorFacade {
        kind: crate::stdlib::JavaCollectionKind,
    },
    PriorityQueueComparator {
        kind: crate::stdlib::JavaCollectionKind,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NativeStringNewTarget {
    FromString,
    FromBytes,
    FromByteRange,
    FromBytesWithCharset,
    FromByteRangeWithCharset,
    FromBytesWithName,
    FromByteRangeWithName,
    FromBytesWithHighByte,
    FromByteRangeWithHighByte,
    FromChars,
    FromCharRange,
    FromCodePointRange,
}

impl NativeStringNewTarget {
    pub(crate) fn array_runtime_function(self) -> Option<&'static str> {
        Some(match self {
            Self::FromString => return None,
            Self::FromBytes => "java_string_from_byte_array_result",
            Self::FromByteRange => "java_string_from_byte_array_range_result",
            Self::FromBytesWithCharset | Self::FromBytesWithName => {
                "java_string_from_byte_array_with_charset_result"
            }
            Self::FromByteRangeWithCharset | Self::FromByteRangeWithName => {
                "java_string_from_byte_array_range_with_charset_result"
            }
            Self::FromBytesWithHighByte => "java_string_from_high_byte_array_result",
            Self::FromByteRangeWithHighByte => "java_string_from_high_byte_array_range_result",
            Self::FromChars => "java_string_from_char_array_result",
            Self::FromCharRange => "java_string_from_char_array_range_result",
            Self::FromCodePointRange => "java_string_from_code_point_range_result",
        })
    }

    pub(crate) fn charset_argument_index(self) -> Option<usize> {
        match self {
            Self::FromBytesWithCharset | Self::FromBytesWithName => Some(1),
            Self::FromByteRangeWithCharset | Self::FromByteRangeWithName => Some(3),
            _ => None,
        }
    }

    pub(crate) fn integer_array_argument(self, index: usize) -> bool {
        match self {
            Self::FromBytesWithHighByte => index == 1,
            Self::FromByteRangeWithHighByte => matches!(index, 1..=3),
            Self::FromByteRange
            | Self::FromByteRangeWithCharset
            | Self::FromByteRangeWithName
            | Self::FromCharRange
            | Self::FromCodePointRange => matches!(index, 1 | 2),
            _ => false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArgumentLoweringPlan {
    Shaped(Vec<RustSlotShape>),
    Slotted(Vec<Slot>),
    Unshaped { arg_count: usize },
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum TrivialAccessorCallPlan<'a> {
    Getter {
        receiver: Option<&'a Expr>,
        field_owner: String,
        field_name: String,
    },
    Setter {
        receiver: Option<&'a Expr>,
        field_name: String,
        value: &'a Expr,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub enum CallExprPlan<'a> {
    TrivialAccessorGetter {
        receiver: Option<&'a Expr>,
        field_owner: String,
        field_name: String,
    },
    Target(CallTargetPlan<'a>),
}

#[derive(Debug, Clone, PartialEq)]
pub enum CallStatementPlan<'a> {
    TrivialAccessorSetter {
        receiver: Option<&'a Expr>,
        field_name: String,
        value: &'a Expr,
    },
    IterableForEach {
        receiver: &'a Expr,
        param_names: Vec<String>,
        param_source_names: Vec<String>,
        body: &'a LambdaBody,
    },
    NativeArraysSort {
        target: &'a Expr,
        from: Option<&'a Expr>,
        to: Option<&'a Expr>,
    },
    NativeCollectionsSort {
        target: &'a Expr,
        comparator: Option<&'a Expr>,
    },
    NativeCollectionsReverse {
        target: &'a Expr,
    },
    NativeArraysFill {
        target: &'a Expr,
        from: Option<&'a Expr>,
        to: Option<&'a Expr>,
        value: &'a Expr,
    },
    NativeArraysSetAll {
        target: &'a Expr,
        generator: &'a Expr,
    },
    NativeSystemPrintStream {
        stream: NativeSystemStream,
        method: NativePrintStreamMethod,
        arg: Option<&'a Expr>,
    },
    NativeJavaExceptionPrintStackTrace,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CallExceptionPropagationPlan {
    PropagateResult,
    NoPropagation,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NativeSystemStream {
    Out,
    Err,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NativePrintStreamMethod {
    Print,
    Println,
}

pub(crate) fn plan_trivial_accessor_call<'a>(
    receiver: Option<&'a Expr>,
    name: &str,
    args: &'a [Expr],
    resolved: Option<&ResolvedCall>,
    facts: &FactSet,
) -> Option<TrivialAccessorCallPlan<'a>> {
    // `super` denotes a lexical implementation, not a Rust receiver value.
    // Preserve its boundary and implementation ABI even for a trivial getter.
    if matches!(receiver, Some(Expr::Super)) {
        return None;
    }
    let resolved = resolved?;
    if resolved.kind != CallKind::Instance {
        return None;
    }
    // Source-summary stubs exist so external declarations participate in
    // resolution, but their synthetic bodies are not source implementations
    // that may be inlined.  Let the external facade planner retain ownership
    // of its ABI (notably checked exceptions) whenever a pack models the call.
    if facts
        .external_api_effect_for_receiver_with_arity(
            Some(&resolved.declaring_type),
            name,
            Some(args.len()),
        )
        .is_some()
        || crate::external_packs::builtin_external_pack_models_api(&resolved.declaring_type, name)
    {
        return None;
    }
    let accessor = facts.trivial_accessor_for(&resolved.declaring_type, name)?;
    if accessor.inline_policy != AccessorInlinePolicy::InlineCandidate {
        return None;
    }
    match &accessor.kind {
        TrivialAccessorKind::Getter { field } if args.is_empty() => {
            Some(TrivialAccessorCallPlan::Getter {
                receiver,
                field_owner: field.type_name().to_string(),
                field_name: field.field_name().to_string(),
            })
        }
        TrivialAccessorKind::Setter { field, .. } if args.len() == 1 => {
            Some(TrivialAccessorCallPlan::Setter {
                receiver,
                field_name: field.field_name().to_string(),
                value: &args[0],
            })
        }
        _ => None,
    }
}

pub fn plan_call_exception_propagation(
    receiver: Option<&Expr>,
    name: &str,
    args: &[Expr],
    resolved: Option<&ResolvedCall>,
    facts: &FactSet,
    types: &TypeEnv,
    current_type: Option<&str>,
) -> CallExceptionPropagationPlan {
    let external_index = facts.external_lookup_index();
    plan_call_exception_propagation_with_external_index(
        receiver,
        name,
        args,
        resolved,
        facts,
        &external_index,
        types,
        current_type,
    )
}

/// Whether a call propagates an exception, for a caller that has **no solved
/// fallibility plan**.
///
/// The source-method probes below re-derive fallibility from the fact set. That
/// is the third decision point
/// [0010](../claude_audits/0010-fallibility-is-decided-three-times-and-disagrees.md)
/// is named for, and it is why lowering must not call this: lowering has a
/// solved plan and reaches
/// [`plan_external_call_exception_propagation`] instead, so a probe cannot
/// contradict the plan. Measured over 100 corpus files, the probes fired **0**
/// times once the plan was consulted first; splitting the function makes that
/// unreachability structural rather than incidental.
pub(crate) fn plan_call_exception_propagation_with_external_index(
    receiver: Option<&Expr>,
    name: &str,
    args: &[Expr],
    resolved: Option<&ResolvedCall>,
    facts: &FactSet,
    external_index: &ExternalFactLookupIndex<'_>,
    types: &TypeEnv,
    current_type: Option<&str>,
) -> CallExceptionPropagationPlan {
    if let Some(resolved) = resolved
        && facts.method_has_thrown_exceptions(&resolved.declaring_type, &resolved.rust_name)
    {
        return CallExceptionPropagationPlan::PropagateResult;
    }
    if receiver.is_none()
        && let Some(current_type) = current_type
        && facts.method_has_thrown_exceptions(current_type, name)
    {
        return CallExceptionPropagationPlan::PropagateResult;
    }
    if matches!(receiver, Some(Expr::This))
        && let Some(current_type) = current_type
        && facts.method_has_thrown_exceptions(current_type, name)
    {
        return CallExceptionPropagationPlan::PropagateResult;
    }
    if let Some(receiver_type) =
        receiver.and_then(|receiver| receiver_source_type_name(receiver, types))
        && facts.method_has_thrown_exceptions(receiver_type, name)
    {
        return CallExceptionPropagationPlan::PropagateResult;
    }

    plan_external_call_exception_propagation(
        receiver,
        name,
        args,
        facts,
        external_index,
        types,
        current_type,
    )
}

/// Whether an **external** call propagates a checked exception.
///
/// Contains no source-method probe, so a caller that has already asked the
/// solved fallibility plan about source callables cannot have that answer
/// second-guessed here. This is the entry point lowering uses.
pub(crate) fn plan_external_call_exception_propagation(
    receiver: Option<&Expr>,
    name: &str,
    args: &[Expr],
    facts: &FactSet,
    external_index: &ExternalFactLookupIndex<'_>,
    types: &TypeEnv,
    current_type: Option<&str>,
) -> CallExceptionPropagationPlan {
    if external_call_returns_rust_result_with_external_index(
        receiver,
        name,
        args.len(),
        facts,
        external_index,
        types,
        current_type,
    ) {
        return CallExceptionPropagationPlan::PropagateResult;
    }
    if let Some(effect) = external_call_effect_with_external_index(
        receiver,
        name,
        args,
        facts,
        external_index,
        types,
        current_type,
    ) && facts.thrown_types_include_checked_exception(&effect.thrown)
    {
        return CallExceptionPropagationPlan::PropagateResult;
    }

    CallExceptionPropagationPlan::NoPropagation
}

fn receiver_source_type_name<'a>(receiver: &'a Expr, types: &'a TypeEnv) -> Option<&'a str> {
    match receiver {
        Expr::Var(name, _) => {
            if let Some(local_type) = types.local_type(name) {
                return java_type_name(local_type);
            }
            if types.field_type(name).is_some() {
                return None;
            }
            types.static_type_alias(name).or(Some(name.as_str()))
        }
        // Unqualified field bindings belong to the lexical `this` owner. A
        // foreign/static receiver can share the same leaf name while having a
        // different semantic type (including nullable enum publication slots).
        // Its owner-aware inferred type is the caller's authority instead.
        Expr::FieldAccess(owner, field, _)
            if matches!(owner.as_ref(), Expr::This)
                || matches!(owner.as_ref(), Expr::Var(name, _) if matches!(name.as_str(), "this" | "self" | "__java_self")) =>
        {
            java_type_name(types.field_type(field)?)
        }
        _ => None,
    }
}

pub fn plan_call_expr<'a>(
    receiver: Option<&'a Expr>,
    name: &'a str,
    args: &'a [Expr],
    resolved: Option<&'a ResolvedCall>,
    facts: &FactSet,
    types: &TypeEnv,
) -> CallExprPlan<'a> {
    let external_index = facts.external_lookup_index();
    plan_call_expr_with_external_index(
        receiver,
        name,
        args,
        resolved,
        facts,
        &external_index,
        types,
    )
}

pub fn plan_call_expr_with_external_index<'a>(
    receiver: Option<&'a Expr>,
    name: &'a str,
    args: &'a [Expr],
    resolved: Option<&'a ResolvedCall>,
    facts: &FactSet,
    external_index: &ExternalFactLookupIndex<'_>,
    types: &TypeEnv,
) -> CallExprPlan<'a> {
    plan_call_expr_with_accessor_policy(
        receiver,
        name,
        args,
        resolved,
        facts,
        external_index,
        types,
        true,
    )
}

pub(crate) fn plan_call_expr_with_accessor_policy<'a>(
    receiver: Option<&'a Expr>,
    name: &'a str,
    args: &'a [Expr],
    resolved: Option<&'a ResolvedCall>,
    facts: &FactSet,
    external_index: &ExternalFactLookupIndex<'_>,
    types: &TypeEnv,
    inline_accessor: bool,
) -> CallExprPlan<'a> {
    if inline_accessor
        && let Some(TrivialAccessorCallPlan::Getter {
            receiver,
            field_owner,
            field_name,
        }) = plan_trivial_accessor_call(receiver, name, args, resolved, facts)
    {
        return CallExprPlan::TrivialAccessorGetter {
            receiver,
            field_owner,
            field_name,
        };
    }

    let target = plan_call_target_with_external_index_and_args(
        receiver,
        name,
        args,
        resolved,
        facts,
        external_index,
        types,
    );
    CallExprPlan::Target(retarget_call_target_with_facade_abi_args(
        target,
        receiver,
        name,
        args,
        facts,
        external_index,
        types,
    ))
}

fn retarget_call_target_with_facade_abi_args<'a>(
    target: CallTargetPlan<'a>,
    receiver: Option<&'a Expr>,
    name: &str,
    args: &[Expr],
    facts: &FactSet,
    external_index: &ExternalFactLookupIndex<'_>,
    types: &TypeEnv,
) -> CallTargetPlan<'a> {
    if matches!(target,CallTargetPlan::NativeJavaInstance {
        method: NativeJavaInstanceMethod::UnsupportedBufferOperation, ..
    }) { return target; }
    if !matches!(
        target,
        CallTargetPlan::FallbackReceiver { .. } | CallTargetPlan::ExternalFacadeReceiver { .. }
            | CallTargetPlan::StaticOwner { .. } | CallTargetPlan::NativeJavaInstance { .. }
    ) {
        return target;
    }
    let Some(receiver) = receiver else {
        return target;
    };
    let Some(abi) =
        facade_abi_for_receiver_call(receiver, name, args, facts, external_index, types)
    else {
        return target;
    };
    // Arity-only lookup cannot identify a typed instance ABI. Once arguments
    // have selected an explicit provider, preserve that provider even when a
    // native scalar recipe was the provisional target.
    if matches!(target, CallTargetPlan::NativeJavaInstance { .. })
        && !matches!(abi.provenance, FactProvenance::UserOverride | FactProvenance::ExternalLibraryPack)
    {
        return target;
    }
    if matches!(target, CallTargetPlan::StaticOwner { .. })
        && (abi.receiver != ReceiverAbi::AssociatedFunction
            || (abi.provenance == FactProvenance::BuiltinExternalModel
                && java_type_owner_is_parsed_source(abi.key.owner_type(), types, facts)))
    {
        return target;
    }
    facade_target_from_abi(receiver, abi, facts)
}

fn facade_target_from_abi<'a>(
    receiver: &'a Expr,
    abi: &FacadeAbiFact,
    facts: &FactSet,
) -> CallTargetPlan<'a> {
    CallTargetPlan::ExternalFacadeReceiver {
        receiver,
        rust_path: abi.rust_path.clone(),
        receiver_abi: abi.receiver,
        result_abi: abi.result,
        mutates_receiver: matches!(abi.receiver, ReceiverAbi::MutBorrowedSelf),
        noop_facade_method_call: crate::stdlib::external_facade_receiver_call_is_noop_method(
            facts,
            abi.key.owner_type(),
            abi.key.member_name(),
            abi.key.arity(),
        ),
        receiver_type: abi.key.owner_type().to_string(),
        method_name: abi.key.member_name().to_string(),
        arg_count: abi.key.arity(),
    }
}

pub(crate) fn apply_fallback_receiver_rust_name<'a>(
    plan: CallExprPlan<'a>,
    fallback_rust_name: Option<String>,
) -> CallExprPlan<'a> {
    match (plan, fallback_rust_name) {
        (
            CallExprPlan::Target(CallTargetPlan::FallbackReceiver {
                receiver,
                rust_name: planned_name,
            }),
            Some(rust_name),
        ) if !method_name_has_arity_suffix(&planned_name) => {
            CallExprPlan::Target(CallTargetPlan::FallbackReceiver {
                receiver,
                rust_name,
            })
        }
        (plan, _) => plan,
    }
}

fn method_name_has_arity_suffix(name: &str) -> bool {
    name.rsplit_once('_').is_some_and(|(_, suffix)| {
        !suffix.is_empty() && suffix.bytes().all(|byte| byte.is_ascii_digit())
    })
}

pub(crate) fn apply_fallback_self_rust_name<'a>(
    plan: CallExprPlan<'a>,
    fallback_rust_name: Option<String>,
) -> CallExprPlan<'a> {
    match (plan, fallback_rust_name) {
        (CallExprPlan::Target(CallTargetPlan::InstanceSelf { .. }), Some(rust_name)) => {
            CallExprPlan::Target(CallTargetPlan::FallbackSelf { rust_name })
        }
        (CallExprPlan::Target(CallTargetPlan::StaticSelf { .. }), Some(rust_name)) => {
            CallExprPlan::Target(CallTargetPlan::StaticOwner {
                owner: "Self".to_string(),
                rust_name,
            })
        }
        (CallExprPlan::Target(CallTargetPlan::FallbackFree { .. }), Some(rust_name)) => {
            CallExprPlan::Target(CallTargetPlan::FallbackSelf { rust_name })
        }
        (plan, _) => plan,
    }
}

pub(crate) fn apply_fallback_static_owner_rust_name<'a>(
    plan: CallExprPlan<'a>,
    fallback_rust_name: Option<String>,
) -> CallExprPlan<'a> {
    match (plan, fallback_rust_name) {
        (
            CallExprPlan::Target(CallTargetPlan::StaticOwner {
                owner,
                rust_name: current,
            }),
            Some(rust_name),
        ) if rust_name == current
            || rust_name
                .strip_prefix(&current)
                .is_some_and(|suffix| suffix.starts_with('_')) =>
        {
            CallExprPlan::Target(CallTargetPlan::StaticOwner { owner, rust_name })
        }
        (
            CallExprPlan::Target(CallTargetPlan::StaticOwner {
                owner,
                rust_name: current,
            }),
            Some(rust_name),
        ) if current.rsplit_once('_').is_some_and(|(base, suffix)| {
            !base.is_empty()
                && !suffix.is_empty()
                && suffix.bytes().all(|byte| byte.is_ascii_digit())
                && rust_name
                    .strip_prefix(base)
                    .is_some_and(|suffix| suffix.starts_with('_'))
        }) =>
        {
            CallExprPlan::Target(CallTargetPlan::StaticOwner { owner, rust_name })
        }
        (plan, _) => plan,
    }
}

fn external_call_effect_with_external_index<'a>(
    receiver: Option<&Expr>,
    name: &str,
    args: &[Expr],
    facts: &'a FactSet,
    external_index: &ExternalFactLookupIndex<'a>,
    types: &TypeEnv,
    current_type: Option<&str>,
) -> Option<&'a crate::facts::ExternalApiEffectFact> {
    let receiver_key = external_call_receiver_type_key_with_index(
        receiver,
        name,
        args.len(),
        facts,
        external_index,
        types,
        current_type,
    )?;
    external_index.external_api_effect_for_receiver_with_arity(
        receiver_key.as_deref(),
        name,
        Some(args.len()),
    )
}

pub(crate) fn external_call_receiver_type_key(
    receiver: Option<&Expr>,
    name: &str,
    arg_count: usize,
    facts: &FactSet,
    types: &TypeEnv,
    current_type: Option<&str>,
) -> Option<Option<String>> {
    let external_index = facts.external_lookup_index();
    external_call_receiver_type_key_with_index(
        receiver,
        name,
        arg_count,
        facts,
        &external_index,
        types,
        current_type,
    )
}

fn external_call_receiver_type_key_with_index(
    receiver: Option<&Expr>,
    name: &str,
    arg_count: usize,
    facts: &FactSet,
    external_index: &ExternalFactLookupIndex<'_>,
    types: &TypeEnv,
    current_type: Option<&str>,
) -> Option<Option<String>> {
    match receiver {
        None if crate::stdlib::is_known_receiverless_static_utility_method(name, arg_count) => {
            Some(None)
        }
        None => current_type.map(|type_name| Some(type_name.to_string())),
        Some(Expr::This | Expr::Super) => current_type.map(|type_name| Some(type_name.to_string())),
        Some(receiver) => imported_static_owner_for_call(receiver, types)
            // Preserve Java identity until provider/source precedence has
            // selected an ABI; shortening here can pick a source lookalike.
            .map(str::to_string)
            .or_else(|| {
                external_receiver_expr_type_key_with_index(
                    receiver,
                    name,
                    facts,
                    external_index,
                    types,
                    current_type,
                )
            })
            .map(Some),
    }
}

#[derive(Debug, Clone)]
pub(crate) struct ExternalReceiverQueryMemo {
    environment: *const TypeEnv,
    facts: *const FactSet,
    chain: Vec<*const Expr>,
    values: std::collections::HashMap<ExternalReceiverQueryKey, Option<String>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct ExternalReceiverQueryKey {
    receiver: *const Expr,
    method: String,
    current_type: Option<String>,
}

struct EndExternalReceiverQuery<'a>(&'a std::cell::RefCell<Option<ExternalReceiverQueryMemo>>);
impl Drop for EndExternalReceiverQuery<'_> {
    fn drop(&mut self) {
        self.0.borrow_mut().take();
    }
}

fn external_receiver_expr_type_key_with_index(
    receiver: &Expr,
    method_name: &str,
    facts: &FactSet,
    external_index: &ExternalFactLookupIndex<'_>,
    types: &TypeEnv,
    current_type: Option<&str>,
) -> Option<String> {
    let queries = &external_index.receiver_queries;
    // The outermost receiver owns every cached AST node for the life of
    // this query. Ignore other subexpressions, TypeEnvs and fact snapshots.
    let start_scope = queries.borrow().is_none();
    let _scope = if start_scope {
        let mut chain = Vec::new();
        let mut next = receiver;
        while let Expr::Call { receiver: Some(inner), .. } = next {
            chain.push(std::ptr::from_ref(next));
            next = inner;
        }
        if chain.is_empty() {
            None
        } else {
            *queries.borrow_mut() = Some(ExternalReceiverQueryMemo {
                environment: std::ptr::from_ref(types),
                facts: std::ptr::from_ref(facts),
                chain,
                values: Default::default(),
            });
            Some(EndExternalReceiverQuery(queries))
        }
    } else {
        None
    };
    let key = {
        let receiver = std::ptr::from_ref(receiver);
        let scope = queries.borrow();
        scope.as_ref()
            .filter(|scope| std::ptr::eq(scope.environment, types)
                && std::ptr::eq(scope.facts, facts)
                && scope.chain.contains(&receiver))
            .map(|scope| {
                let key = ExternalReceiverQueryKey {
                    receiver,
                    method: method_name.to_owned(),
                    current_type: current_type.map(str::to_owned),
                };
                (scope.values.get(&key).cloned(), key)
            })
    };
    if let Some((Some(cached), _)) = key.as_ref() {
        return cached.clone();
    }
    let value = compute_external_receiver_expr_type_key(
        receiver, method_name, facts, external_index, types, current_type,
    );
    if let Some((None, key)) = key {
        queries.borrow_mut().as_mut().expect("active receiver scope")
            .values.insert(key, value.clone());
    }
    value
}

fn compute_external_receiver_expr_type_key(
    receiver: &Expr,
    method_name: &str,
    facts: &FactSet,
    external_index: &ExternalFactLookupIndex<'_>,
    types: &TypeEnv,
    current_type: Option<&str>,
) -> Option<String> {
    // Keep an explicitly imported owner qualified when selecting its API
    // contract. Otherwise a simple-name built-in fallback can outrank the
    // imported pack's precise return, exception and receiver ABI.
    let qualify = |key: String| types.static_type_alias(&key).unwrap_or(&key).to_string();
    let owner_key = |ty: &JavaType| {
        let key = crate::stdlib::external_api_method_receiver_owner_key(ty, types, method_name)?;
        let ty = crate::types::optional_element_type(ty).unwrap_or_else(|| ty.clone());
        if let JavaType::Named { name, .. } | JavaType::Unknown(name) = &ty
            && name.contains('.')
            && facts.model_fact_applies_to_owner(
                name,
                crate::facts::FactProvenance::BuiltinExternalModel,
            )
            && !facts.model_fact_applies_to_owner(
                &key,
                crate::facts::FactProvenance::BuiltinExternalModel,
            )
        {
            return Some(name.clone());
        }
        Some(key)
    };
    if let Expr::Call {
        receiver: inner_receiver,
        name,
        args,
        resolved,
        ..
    } = receiver
        && let Some(lowered) = external_call_lowered_type_with_external_index(
            inner_receiver.as_deref(),
            name,
            args.len(),
            facts,
            external_index,
            types,
            current_type,
        )
        .or_else(|| {
            external_call_lowered_type_from_static_owner_plan_with_external_index(
                inner_receiver.as_deref(),
                name,
                args,
                resolved.as_ref(),
                facts,
                external_index,
                types,
            )
        })
        && let Some(java_ty) = lowered.java_ty()
        && let Some(key) = owner_key(java_ty)
    {
        return Some(qualify(key));
    }
    let inferred = infer_expr_type(receiver, types);
    if weak_unknown_field_access_receiver(receiver, &inferred) {
        return infer_external_field_access_type_with_index(receiver, facts, external_index, types)
            .and_then(|external_field_ty| owner_key(&external_field_ty))
            .map(qualify);
    }
    owner_key(&inferred).map(qualify)
}

fn infer_external_field_access_type_with_index(
    expr: &Expr,
    facts: &FactSet,
    external_index: &ExternalFactLookupIndex<'_>,
    types: &TypeEnv,
) -> Option<JavaType> {
    let Expr::FieldAccess(receiver, field, _) = expr else {
        return None;
    };
    let receiver_ty =
        infer_external_field_access_type_with_index(receiver, facts, external_index, types)
            .unwrap_or_else(|| infer_expr_type(receiver, types));
    external_pack_or_fact_field_type_with_index(&receiver_ty, field, external_index)
}

fn external_pack_or_fact_field_type_with_index(
    receiver_ty: &JavaType,
    field: &str,
    external_index: &ExternalFactLookupIndex<'_>,
) -> Option<JavaType> {
    let receiver_name = crate::stdlib::external_named_receiver_owner_key(receiver_ty)?;
    if let Some(field_fact) = external_index.external_field_for(&receiver_name, field)
        && let Some(field_type) = &field_fact.field_type
    {
        return Some(field_type.clone());
    }
    if !external_index.facts().disable_builtin_external_packs
        && let Some(field_fact) = crate::external_packs::external_field_for(&receiver_name, field)
        && let Some(field_type) = field_fact.field_type
    {
        return Some(field_type);
    }
    crate::stdlib::known_external_field_type_for_receiver(receiver_ty, field)
}

fn weak_unknown_field_access_receiver(receiver: &Expr, inferred: &JavaType) -> bool {
    match (receiver, inferred) {
        (Expr::FieldAccess(_, field, _), JavaType::Unknown(name)) => {
            name == field
                || crate::parser::to_snake_case(name) == crate::parser::to_snake_case(field)
        }
        _ => false,
    }
}

/// Platform Iterable.forEach consumes one Consumer. Source lookalikes and
/// Map's separate BiConsumer contract do not describe this value transfer.
pub(crate) fn native_iterable_for_each<'a>(
    expr: &'a Expr,
    types: &TypeEnv,
    facts: &FactSet,
) -> Option<(&'a Expr, &'a Expr)> {
    let Expr::Call {
        receiver: Some(receiver),
        name,
        args,
        ..
    } = expr
    else {
        return None;
    };
    if name != "forEach" || args.len() != 1 {
        return None;
    }
    let ty = infer_expr_type(receiver, types);
    let ty = crate::types::optional_element_type(&ty).unwrap_or(ty);
    if let JavaType::Named { name, .. } = &ty
        && java_type_owner_is_parsed_source(name, types, facts)
    {
        return None;
    }
    let collection =
        crate::stdlib::java_collection_kind_for_type(&ty).is_some_and(|kind| !kind.is_map_like());
    (collection
        || EffectiveFacts::new(facts)
            .native_iterable_element_type(&ty)
            .is_some())
    .then_some((receiver.as_ref(), &args[0]))
}

pub fn plan_call_statement<'a>(
    expr: &'a Expr,
    facts: &FactSet,
    types: &TypeEnv,
) -> Option<CallStatementPlan<'a>> {
    let Expr::Call {
        receiver,
        name,
        args,
        resolved,
        ..
    } = expr
    else {
        return None;
    };
    if let Some(plan) = plan_iterable_for_each_statement(receiver.as_deref(), name, args) {
        return Some(plan);
    }
    if let Some(plan) = plan_native_arrays_statement(
        receiver.as_deref(),
        name,
        args,
        resolved.as_ref(),
        types,
        facts,
    ) {
        return Some(plan);
    }
    if name == "sort"
        && let [comparator] = args.as_slice()
        && let Some(target) = receiver.as_deref()
    {
        let ty = infer_expr_type(target, types);
        let ty = crate::types::optional_element_type(&ty).unwrap_or(ty);
        if crate::stdlib::java_collection_kind_for_type(&ty)
            == Some(crate::stdlib::JavaCollectionKind::List)
            && !matches!(&ty, JavaType::Named { name, .. } if java_type_owner_is_parsed_source(name, types, facts))
        {
            return Some(CallStatementPlan::NativeCollectionsSort {
                target,
                comparator: Some(comparator),
            });
        }
    }
    if let Some(plan) = plan_native_collections_statement(
        receiver.as_deref(),
        name,
        args,
        resolved.as_ref(),
        types,
        facts,
    ) {
        return Some(plan);
    }
    if let Some(plan) = plan_native_system_print_stream_statement(
        receiver.as_deref(),
        name,
        args,
        resolved.as_ref(),
        types,
        facts,
    ) {
        return Some(plan);
    }
    if plan_java_exception_print_stack_trace_statement(receiver.as_deref(), name, args).is_some() {
        return Some(CallStatementPlan::NativeJavaExceptionPrintStackTrace);
    }
    match plan_trivial_accessor_call(receiver.as_deref(), name, args, resolved.as_ref(), facts) {
        Some(TrivialAccessorCallPlan::Setter {
            receiver,
            field_name,
            value,
        }) => Some(CallStatementPlan::TrivialAccessorSetter {
            receiver,
            field_name,
            value,
        }),
        Some(TrivialAccessorCallPlan::Getter { .. }) | None => None,
    }
}

fn plan_java_exception_print_stack_trace_statement<'a>(
    receiver: Option<&'a Expr>,
    name: &str,
    args: &'a [Expr],
) -> Option<()> {
    receiver?;
    if !matches!(name, "printStackTrace" | "print_stack_trace") || !matches!(args.len(), 0 | 1) {
        return None;
    }
    Some(())
}

/// A selected platform FIELD value, not a type/owner spelling shortcut.
/// The TYPE prefix must survive ordinary value/source/backend shadow checks.
fn native_system_stream_logical_field(receiver:&Expr,field:&str,types:&TypeEnv,facts:&FactSet)->Option<NativeSystemStream>{
    let stream=match field {"out"|"OUT"=>NativeSystemStream::Out,"err"|"ERR"=>NativeSystemStream::Err,_=>return None};
    native_utility_static_owner(Some(receiver),None,types,facts,"System")?;
    Some(stream)
}

/// Java FIELD type knowledge is distinct from permission to emit our runtime
/// carrier. An explicit field model wins; changing only a Rust backend does
/// not change the Java PrintStream declaration.
pub(crate) fn native_system_stream_field_type(receiver:&Expr,field:&str,types:&TypeEnv,facts:&FactSet)->Option<JavaType>{
    native_system_stream_logical_field(receiver,field,types,facts)?;
    if let Some(ty)=facts.external_field_for("java.lang.System",field).and_then(|fact|fact.field_type.clone()) {return Some(ty);}
    Some(JavaType::Named{name:"java.io.PrintStream".into(),args:vec![]})
}

pub(crate) fn native_system_stream_field(receiver:&Expr,field:&str,types:&TypeEnv,facts:&FactSet)->Option<NativeSystemStream>{
    let stream=native_system_stream_logical_field(receiver,field,types,facts)?;
    native_system_stream_backend_allowed(field,facts).then_some(stream)
}
pub(crate) fn native_system_stream_backend_allowed(field:&str,facts:&FactSet)->bool{
    if !matches!(field,"out"|"OUT"|"err"|"ERR"){return false;}
    let effective=crate::effective_facts::EffectiveFacts::new(facts);
    if !effective.allows_platform_hierarchy_fallback("java.lang.System"){return false;}
    let names=["System","java.lang.System"];
    // Both the declaring owner and the actual value carrier must retain the
    // current runtime ABI. Java NAME/type knowledge survives this refusal.
    let carriers=["System","java.lang.System","PrintStream","java.io.PrintStream"];
    if !effective.allows_platform_hierarchy_fallback("java.io.PrintStream")
        || carriers.iter().any(|owner|effective.external_crate_rust_type_name_for(owner).is_some()||effective.external_rust_crate_mapping_pack_for_type(owner).is_some()){return false;}
    let member=|key:&crate::facts::FieldKey|names.contains(&key.type_name())&&key.field_name().eq_ignore_ascii_case(field);
    !facts.external_field_facts.iter().any(|f|f.provenance==crate::facts::FactProvenance::UserOverride&&member(&f.field))
        && !facts.external_field_value_facts.iter().any(|f|f.provenance==crate::facts::FactProvenance::UserOverride&&member(&f.field))
        && !facts.unsupported_external_field_facts.iter().any(|f|member(&f.field))
}

fn plan_native_system_print_stream_statement<'a>(
    receiver: Option<&'a Expr>,
    name: &str,
    args: &'a [Expr],
    resolved: Option<&ResolvedCall>,
    types: &TypeEnv,
    facts: &FactSet,
) -> Option<CallStatementPlan<'a>> {
    if !resolved_call_can_use_native_system_print_stream(resolved) {
        return None;
    }
    let Expr::FieldAccess(owner,field, _)=receiver? else{return None;};
    let stream=native_system_stream_field(owner,field,types,facts)?;
    let method = match (name, args.len()) {
        ("print", 1) => NativePrintStreamMethod::Print,
        ("println", 0 | 1) => NativePrintStreamMethod::Println,
        _ => return None,
    };
    Some(CallStatementPlan::NativeSystemPrintStream {
        stream,
        method,
        arg: args.first(),
    })
}

fn resolved_call_can_use_native_system_print_stream(resolved: Option<&ResolvedCall>) -> bool {
    let Some(resolved) = resolved else {
        return true;
    };
    resolved.kind == CallKind::Instance
        && crate::stdlib::canonical_external_receiver_type_key(&resolved.declaring_type)
            == "PrintStream"
}

fn source_system_print_stream_field_shadows_native_receiver(
    receiver: &Expr,
    types: &TypeEnv,
) -> bool {
    let Expr::FieldAccess(owner, field, _) = receiver else {
        return false;
    };
    let Expr::Var(owner_name, _) = owner.as_ref() else {
        return false;
    };
    if crate::stdlib::canonical_external_receiver_type_key(owner_name) != "System" {
        return false;
    }
    if !matches!(field.as_str(), "out" | "err" | "OUT" | "ERR") {
        return false;
    }
    let field_ty = types.type_field_type(owner_name, field).or_else(|| {
        types
            .static_type_alias(owner_name)
            .and_then(|alias| types.type_field_type(alias, field))
    });
    field_ty.is_some_and(|field_ty| {
        let (JavaType::Named { name, .. } | JavaType::Unknown(name)) = field_ty else {
            return true;
        };
        crate::stdlib::canonical_external_receiver_type_key(name) != "PrintStream"
    })
}

fn system_print_stream_receiver(receiver: &Expr) -> Option<NativeSystemStream> {
    let Expr::FieldAccess(owner, field, _) = receiver else {
        return None;
    };
    let Expr::Var(owner_name, _) = owner.as_ref() else {
        return None;
    };
    if crate::stdlib::canonical_external_receiver_type_key(owner_name) != "System" {
        return None;
    }
    match field.as_str() {
        "out" | "OUT" => Some(NativeSystemStream::Out),
        "err" | "ERR" => Some(NativeSystemStream::Err),
        _ => None,
    }
}

fn plan_native_arrays_statement<'a>(
    receiver: Option<&'a Expr>,
    name: &str,
    args: &'a [Expr],
    resolved: Option<&ResolvedCall>,
    types: &TypeEnv,
    facts: &FactSet,
) -> Option<CallStatementPlan<'a>> {
    native_utility_static_owner(receiver, resolved, types, facts, "Arrays")?;
    match (name, args) {
        ("sort" | "parallelSort" | "parallel_sort", [target, comparator]) => {
            Some(CallStatementPlan::NativeCollectionsSort {
                target,
                comparator: Some(comparator),
            })
        }
        ("sort" | "parallelSort" | "parallel_sort", [target]) => {
            Some(CallStatementPlan::NativeArraysSort {
                target,
                from: None,
                to: None,
            })
        }
        ("sort" | "parallelSort" | "parallel_sort", [target, from, to]) => {
            Some(CallStatementPlan::NativeArraysSort {
                target,
                from: Some(from),
                to: Some(to),
            })
        }
        ("fill", [target, value]) => Some(CallStatementPlan::NativeArraysFill {
            target,
            from: None,
            to: None,
            value,
        }),
        ("fill", [target, from, to, value]) => Some(CallStatementPlan::NativeArraysFill {
            target,
            from: Some(from),
            to: Some(to),
            value,
        }),
        ("setAll" | "set_all", [target, generator]) => {
            Some(CallStatementPlan::NativeArraysSetAll { target, generator })
        }
        _ => None,
    }
}

fn native_collections_static_owner(
    receiver: Option<&Expr>,
    resolved: Option<&ResolvedCall>,
    types: &TypeEnv,
    facts: &FactSet,
) -> Option<()> {
    native_utility_static_owner(receiver, resolved, types, facts, "Collections")
}

pub(crate) fn native_comparator_static_owner(
    receiver: &Expr,
    resolved: Option<&ResolvedCall>,
    operation: crate::stdlib::NativeComparatorOperation,
    types: &TypeEnv,
    facts: &FactSet,
) -> bool {
    operation.static_owners().iter().any(|owner| {
        native_utility_static_owner(Some(receiver), resolved, types, facts, owner).is_some()
    })
}

#[cfg(test)]
pub(crate) fn native_utility_owner_for_scope_test(receiver:&Expr,types:&TypeEnv,facts:&FactSet)->bool{
    native_utility_static_owner(Some(receiver),None,types,facts,"System").is_some()
}

/// Shared namespace proof for FIELD, direct CALL, and refinement/support paths.
/// This decides Java TYPE selection only; each caller still checks its backend.
fn native_static_namespace_owner<'a>(written:&'a str,types:&'a TypeEnv,native_owner:&str)->Option<&'a str>{
    let root=written.split('.').next()?;
    if types.local_type(root).is_some() || types.field_type_exact(root).is_some()
        || types.is_type_parameter_name(root) || types.local_type_prefix_blocks(root){return None;}
    if let Some(scope)=types.scoped_type_prefix_bindings(){
        if scope.is_value_prefix(root){return None;}
        let selected=scope.get(root);
        if written.contains('.') && selected.is_some(){return None;}
        return match selected{
            Some(Some(owner))=>if scope.is_source_owner(owner){None}else{Some(owner)},
            Some(None)=>None,
            None if written==native_owner=>Some(native_static_owner_qualified_names(native_owner).first().copied().unwrap_or(written)),
            None=>Some(written),
        };
    }
    if written.contains('.') && (types.is_emitted_source_owner(root)||types.static_type_alias(root).is_some()){return None;}
    Some(types.static_type_alias(written).unwrap_or(written))
}

fn native_utility_static_owner(
    receiver: Option<&Expr>,
    resolved: Option<&ResolvedCall>,
    types: &TypeEnv,
    facts: &FactSet,
    native_owner: &str,
) -> Option<()> {
    let written_owner = match receiver? {
        Expr::Var(owner, _) => owner.clone(),
        receiver => crate::stdlib::qualified_static_owner_java_name(receiver)?,
    };
    let owner=native_static_namespace_owner(&written_owner,types,native_owner)?;
    (native_static_owner_matches(owner,native_owner)
        && !java_type_owner_is_parsed_source(owner,types,facts)
        && !resolved_static_owner_shadows_native_owner(resolved,owner,native_owner,types,facts)
        && (types.scoped_type_prefix_bindings().is_some() || !static_type_alias_shadows_native_owner(&written_owner,native_owner,types))).then_some(())
}

pub(crate) fn selected_calendar_field_constant(
    receiver: &Expr,
    field: &str,
    types: &TypeEnv,
    facts: &FactSet,
) -> Option<&'static str> {
    let value = crate::stdlib::calendar_field_constant(field)?;
    let qualified;
    let written = match receiver {
        Expr::Var(name, _) => name.as_str(),
        receiver => {
            qualified = crate::stdlib::qualified_static_owner_java_name(receiver)?;
            qualified.as_str()
        }
    };
    let owner = "java.util.Calendar";
    (native_static_namespace_owner(written, types, owner) == Some(owner)
        && !java_type_owner_is_parsed_source(owner, types, facts))
        .then_some(value)
}

/// Method-provider selection is independent of the wrapper TYPE/backend.
/// Language boxing and written factories share the same typed member winner.
pub(crate) fn native_boxed_numeric_operation_backend(
    primitive: PrimitiveType, method: &str, arg_types: &[JavaType], facts: &FactSet,
) -> bool {
    let Some(JavaType::Named { name: owner, .. }) =
        crate::java_number_plan::numeric_wrapper_java_type(primitive) else { return false; };
    let authority = |p| p != crate::facts::FactProvenance::BuiltinExternalModel
        && crate::effective_facts::fact_precedence_key(p)
            >= crate::effective_facts::fact_precedence_key(crate::facts::FactProvenance::BuiltinExternalModel);
    let names = if matches!(method, "valueOf" | "value_of") {
        vec!["valueOf", "value_of"]
    } else { vec![method] };
    for name in names {
        let arity = arg_types.len();
        let effect_candidate = facts.external_api_effect_facts.iter().any(|row|
            authority(row.provenance) && row.method_name == name
                && row.arg_count.is_none_or(|n| n == arity)
                && row.receiver_type.as_deref().is_none_or(|candidate|
                    crate::facts::external_type_name_matches(candidate, &owner)));
        if facts.facade_abi_for_external_call(&owner, name, arity, arg_types)
                .is_some_and(|row| authority(row.provenance))
            || facts.external_rust_result_for_receiver(Some(&owner), name, Some(arity))
                .is_some_and(|row| authority(row.provenance))
            || facts.external_rust_return_type_for_receiver(Some(&owner), name, Some(arity))
                .is_some_and(|row| authority(row.provenance))
            || facts.external_crate_api_mapping_for_receiver(&owner, name, Some(arity))
                .is_some_and(|row| authority(row.provenance))
            || (effect_candidate && facts.external_api_effect_for_call(Some(&owner), name, arg_types)
                .is_some_and(|row| authority(row.provenance)))
        { return false; }
    }
    true
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct NativeBoxedNumericTextFactory {
    primitive: PrimitiveType,
    decode: bool,
}
impl NativeBoxedNumericTextFactory {
    pub(crate) fn primitive(self) -> PrimitiveType { self.primitive }
    pub(crate) fn method(self) -> NativeJavaStaticMethod {
        NativeJavaStaticMethod::BoxedNumericTextFactory { primitive: self.primitive, decode: self.decode }
    }
}

fn native_boxed_numeric_text_operation(
    primitive: PrimitiveType, name: &str, args: &[Expr], types: &TypeEnv, facts: &FactSet,
) -> Option<NativeBoxedNumericTextFactory> {
    let owner = crate::java_number_plan::numeric_wrapper_java_type(primitive)?;
    if crate::conversion_plan::native_boxed_numeric_default_owner(&owner, facts) != Some(primitive) {
        return None;
    }
    let decode = name == "decode";
    let integral = !matches!(primitive, PrimitiveType::Float | PrimitiveType::Double);
    if !((matches!(name, "valueOf" | "value_of") && (args.len() == 1 || integral && args.len() == 2))
        || decode && integral && args.len() == 1) { return None; }
    let text = args.first()?;
    let text_ty = infer_expr_type(text, types);
    let required_text = crate::types::without_nullable(&text_ty);
    if !matches!(text, Expr::Literal(crate::java_ir::Literal::Null))
        && EffectiveFacts::new(facts).native_jdk_string_owner(required_text).is_none()
    { return None; }
    let mut selected_arguments = vec![JavaType::String];
    if args.len() == 2 {
        if !matches!(infer_expr_type(&args[1], types), JavaType::Primitive(
            PrimitiveType::Byte | PrimitiveType::Short | PrimitiveType::Char | PrimitiveType::Int))
        { return None; }
        selected_arguments.push(JavaType::Primitive(PrimitiveType::Int));
    }
    native_boxed_numeric_operation_backend(primitive, name, &selected_arguments, facts)
        .then_some(NativeBoxedNumericTextFactory { primitive, decode })
}

/// Preserve the actual written/current TYPE selection before the text parser
/// can manufacture a wrapper result shape. A same leaf or Rust header is not
/// a selected native factory. Instance/value receivers retain ordinary plans.
pub(crate) fn selected_native_boxed_numeric_text_factory(
    receiver: &Expr, name: &str, args: &[Expr], resolved: Option<&ResolvedCall>,
    types: &TypeEnv, facts: &FactSet,
    initializer: Option<&crate::original_java_authority::CurrentInitializerTypeScope<'_>>,
) -> Option<NativeBoxedNumericTextFactory> {
    if resolved.is_some_and(|call| call.kind != CallKind::Static
        || !call.invocation_is_consistent()
        || types.scoped_type_prefix_bindings().is_some_and(|scope| scope.committed_source_static_call(call)))
    { return None; }
    for primitive in [PrimitiveType::Byte, PrimitiveType::Short, PrimitiveType::Int,
        PrimitiveType::Long, PrimitiveType::Float, PrimitiveType::Double] {
        let JavaType::Named { name: owner, .. } =
            crate::java_number_plan::numeric_wrapper_java_type(primitive)? else { return None; };
        let simple = owner.rsplit('.').next()?;
        let selected = if let Some(proof) = initializer {
            proof.selected_owner(receiver).is_some_and(|selected| selected == owner
                && !java_type_owner_is_parsed_source(&selected, types, facts))
        } else {
            native_utility_static_owner(Some(receiver), resolved, types, facts, simple).is_some()
        };
        if !selected { continue; }
        if resolved.is_some_and(|call| !native_static_owner_matches(&call.declaring_type, simple)
            || java_type_owner_is_parsed_source(&call.declaring_type, types, facts)
            || call.invocation.as_ref().is_some_and(|receipt|
                !native_static_owner_matches(&receipt.declaration.declaring_type, simple)
                    || java_type_owner_is_parsed_source(&receipt.declaration.declaring_type, types, facts)))
        { return None; }
        return native_boxed_numeric_text_operation(primitive, name, args, types, facts);
    }
    None
}

/// The selected array argument is the source cut of an Arrays.stream factory.
/// Keep namespace and SOURCE ownership selection shared with other utilities;
/// this witness alone does not choose an element representation or backend.
pub(crate) fn native_arrays_stream_factory_source<'a>(
    expr: &'a Expr,
    types: &TypeEnv,
    facts: &FactSet,
) -> Option<&'a Expr> {
    let Expr::Call { receiver, name, args, resolved, .. } = expr else { return None; };
    if name != "stream" || !matches!(args.len(), 1 | 3) { return None; }
    native_utility_static_owner(receiver.as_deref(), resolved.as_ref(), types, facts, "Arrays")?;
    args.first()
}

/// Default reference-stream runtime authority, shared by shape, retained
/// result storage and the generator terminal. Explicit provider contracts do
/// not acquire the built-in implementation merely from a Java owner spelling.
pub(crate) fn native_reference_stream_default_backend(facts:&FactSet)->bool {
    let effective=EffectiveFacts::new(facts);
    ["Stream","java.util.stream.Stream"].into_iter().all(|owner|
        effective.allows_platform_hierarchy_fallback(owner)
        && effective.external_rust_crate_mapping_pack_for_type(owner).is_none()
        && effective.external_crate_rust_type_name_for(owner).is_none()
        && facts.external_crate_type_mapping_for(owner).is_none_or(|row|
            row.provenance==crate::facts::FactProvenance::BuiltinExternalModel))
        && !facts.hierarchy_overrides.iter().any(|row|
            row.provenance!=crate::facts::FactProvenance::BuiltinExternalModel
            && native_static_owner_matches(&row.type_name,"Stream"))
}

/// A method-level provider is independent of the class-wide crate/header.
/// Poly arguments use the standard operation's actual contextual SAM; other
/// arguments retain their current type. Only the selected typed winner vetoes
/// the built-in recipe, with the shared fact precedence respected.
pub(crate) fn native_reference_stream_argument_types(method:&str,args:&[Expr],types:&TypeEnv)->Vec<JavaType>{
    args.iter().map(|arg|{
        // These are the real standard operation's contextual SAM descriptors,
        // used only for typed provider selection. Component/header admission
        // remains the separate array/callback proof and physical slot plan.
        if matches!(arg,Expr::Lambda{..}|Expr::MethodReference{..}|Expr::Literal(crate::java_ir::Literal::Null)){
            let formal=match method{"toArray"|"to_array"=>Some("java.util.function.IntFunction"),
                "onClose"|"on_close"=>Some("java.lang.Runnable"),
                "map"=>Some("java.util.function.Function"),"filter"=>Some("java.util.function.Predicate"),
                "max"|"min"=>Some("java.util.Comparator"),_=>None};
            if let Some(name)=formal{return JavaType::Named{name:name.into(),args:vec![]};}
        }
        crate::types::infer_expr_type(arg,types)
    }).collect()
}

pub(crate) fn native_reference_stream_operation_backend(method:&str,arg_types:&[JavaType],facts:&FactSet)->bool {
    if !native_reference_stream_default_backend(facts){return false;}
    let authority=|provenance|provenance!=crate::facts::FactProvenance::BuiltinExternalModel
        && crate::effective_facts::fact_precedence_key(provenance)>=crate::effective_facts::fact_precedence_key(crate::facts::FactProvenance::BuiltinExternalModel);
    let arity=arg_types.len();
    for name in if method=="to_array"{vec![method,"toArray"]}else if method=="toArray"{vec![method,"to_array"]}else{vec![method]} {
        let owner="java.util.stream.Stream";
        // Query the same typed winner as ordinary call planning, rather than
        // letting an unrelated overload or weak inferred summary veto a call.
        // Only build a typed effect index if an authoritative candidate exists;
        // ordinary inferred summaries must not trigger whole-model replanning.
        let effect_candidate=facts.external_api_effect_facts.iter().any(|row|
            authority(row.provenance)&&row.method_name==name&&row.arg_count.is_none_or(|n|n==arity)
            && row.receiver_type.as_deref().is_none_or(|candidate|native_static_owner_matches(candidate,"Stream")));
        if facts.facade_abi_for_external_call(owner,name,arity,arg_types).is_some_and(|row|authority(row.provenance))
            || facts.external_rust_result_for_receiver(Some(owner),name,Some(arity)).is_some_and(|row|authority(row.provenance))
            || facts.external_rust_return_type_for_receiver(Some(owner),name,Some(arity)).is_some_and(|row|authority(row.provenance))
            || facts.external_crate_api_mapping_for_receiver(owner,name,Some(arity)).is_some_and(|row|authority(row.provenance))
            || (effect_candidate&&facts.external_api_effect_for_call(Some(owner),name,arg_types).is_some_and(|row|authority(row.provenance))) {return false;}
    }
    true
}

/// A native Stream expression retains its own Java operation identity even
/// when context-free generic result inference cannot recover its element.
/// This classifies the operation only; callers still solve actual item slots.
pub(crate) fn native_reference_stream_expression(expr:&Expr,types:&TypeEnv,facts:&FactSet)->bool {
    if !native_reference_stream_default_backend(facts){return false;}
    // A selected of/map/filter provider is checked before a compatibility
    // return type can make its result look like the built-in carrier.
    if let Expr::Call{name,args,..}=expr
        && matches!(name.as_str(),"of"|"map"|"filter")
        && !native_reference_stream_operation_backend(name,&native_reference_stream_argument_types(name,args,types),facts){return false;}
    let ty=crate::types::infer_expr_type(expr,types);
    if matches!(crate::types::without_nullable(&ty),JavaType::Named{name,..}
        if native_static_owner_matches(name,"Stream")&&!java_type_owner_is_parsed_source(name,types,facts)) {return true;}
    let Expr::Call{receiver:Some(receiver),name,args,resolved,..}=expr else{return false;};
    if resolved.as_ref().is_some_and(|call|java_type_owner_is_parsed_source(&call.declaring_type,types,facts)){return false;}
    if name=="of" && !args.is_empty(){
        return native_reference_stream_operation_backend(name,&native_reference_stream_argument_types(name,args,types),facts)
            && native_utility_static_owner(Some(receiver),resolved.as_ref(),types,facts,"Stream").is_some();
    }
    matches!(name.as_str(),"map"|"filter")&&args.len()==1
        && native_reference_stream_operation_backend(name,&native_reference_stream_argument_types(name,args,types),facts)
        && resolved.as_ref().is_none_or(|call|call.kind==CallKind::Instance&&native_static_owner_matches(&call.declaring_type,"Stream"))
        && native_reference_stream_expression(receiver,types,facts)
}

pub(crate) fn native_reference_stream_array_generator(expr:&Expr,types:&TypeEnv,facts:&FactSet)->bool {
    let Expr::Call{receiver:Some(receiver),name,args,resolved,..}=expr else{return false;};
    if !matches!(name.as_str(),"toArray"|"to_array")||args.len()!=1
        || !native_reference_stream_expression(receiver,types,facts){return false;}
    if resolved.as_ref().is_some_and(|call|call.kind!=CallKind::Instance
        || !native_static_owner_matches(&call.declaring_type,"Stream")
        || java_type_owner_is_parsed_source(&call.declaring_type,types,facts)){return false;}
    native_reference_stream_operation_backend(name,&native_reference_stream_argument_types(name,args,types),facts)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NativeOrderingOperation {
    Sort,
    Min,
    Max,
}

/// The comparator is invoked by this operation, not retained by it. Share the
/// selected native boundary between lowering and callable-effect analysis.
pub(crate) fn native_ordering_consumer<'a>(
    expr: &'a Expr,
    facts: &FactSet,
    types: &TypeEnv,
) -> Option<(NativeOrderingOperation, &'a Expr, &'a Expr)> {
    let Expr::Call {
        receiver,
        name,
        args,
        resolved,
        ..
    } = expr
    else {
        return None;
    };
    let operation = match name.as_str() {
        "sort" | "parallelSort" | "parallel_sort" => {
            return match plan_call_statement(expr, facts, types)? {
                CallStatementPlan::NativeCollectionsSort {
                    target,
                    comparator: Some(comparator),
                } => Some((NativeOrderingOperation::Sort, target, comparator)),
                _ => None,
            };
        }
        "min" => NativeOrderingOperation::Min,
        "max" => NativeOrderingOperation::Max,
        _ => return None,
    };
    let [target, comparator] = args.as_slice() else {
        return None;
    };
    native_collections_static_owner(receiver.as_deref(), resolved.as_ref(), types, facts)?;
    Some((operation, target, comparator))
}

fn plan_native_collections_statement<'a>(
    receiver: Option<&'a Expr>,
    name: &str,
    args: &'a [Expr],
    resolved: Option<&ResolvedCall>,
    types: &TypeEnv,
    facts: &FactSet,
) -> Option<CallStatementPlan<'a>> {
    native_collections_static_owner(receiver, resolved, types, facts)?;
    match (name, args) {
        ("sort", [target]) => Some(CallStatementPlan::NativeCollectionsSort {
            target,
            comparator: None,
        }),
        ("sort", [target, comparator]) => Some(CallStatementPlan::NativeCollectionsSort {
            target,
            comparator: Some(comparator),
        }),
        ("reverse", [target]) => Some(CallStatementPlan::NativeCollectionsReverse { target }),
        _ => None,
    }
}

fn plan_iterable_for_each_statement<'a>(
    receiver: Option<&'a Expr>,
    name: &str,
    args: &'a [Expr],
) -> Option<CallStatementPlan<'a>> {
    if name != "forEach" || args.len() != 1 {
        return None;
    }
    let receiver = receiver?;
    let Expr::Lambda { params, body , ..} = &args[0] else {
        return None;
    };
    let param_names = params
        .iter()
        .map(|param| param.name.clone())
        .collect::<Vec<_>>();
    let param_source_names = params
        .iter()
        .map(|param| param.source_name.clone())
        .collect::<Vec<_>>();
    if param_names.is_empty() {
        return None;
    }
    Some(CallStatementPlan::IterableForEach {
        receiver,
        param_names,
        param_source_names,
        body,
    })
}

pub fn plan_call_target_with_facts<'a>(
    receiver: Option<&'a Expr>,
    name: &'a str,
    resolved: Option<&'a ResolvedCall>,
    facts: &FactSet,
    types: &TypeEnv,
) -> CallTargetPlan<'a> {
    plan_call_target_with_facts_and_arity(receiver, name, 0, resolved, facts, types)
}

pub fn plan_call_target_with_facts_and_arity<'a>(
    receiver: Option<&'a Expr>,
    name: &'a str,
    arg_count: usize,
    resolved: Option<&'a ResolvedCall>,
    facts: &FactSet,
    types: &TypeEnv,
) -> CallTargetPlan<'a> {
    let external_index = facts.external_lookup_index();
    plan_call_target_with_external_index_and_arity(
        receiver,
        name,
        arg_count,
        resolved,
        facts,
        &external_index,
        types,
    )
}

pub fn plan_call_target_with_external_index_and_arity<'a>(
    receiver: Option<&'a Expr>,
    name: &'a str,
    arg_count: usize,
    resolved: Option<&'a ResolvedCall>,
    facts: &FactSet,
    external_index: &ExternalFactLookupIndex<'_>,
    types: &TypeEnv,
) -> CallTargetPlan<'a> {
    plan_call_target_with_external_index_impl(
        receiver,
        name,
        arg_count,
        None,
        resolved,
        facts,
        external_index,
        types,
    )
}

pub fn plan_call_target_with_external_index_and_args<'a>(
    receiver: Option<&'a Expr>,
    name: &'a str,
    args: &'a [Expr],
    resolved: Option<&'a ResolvedCall>,
    facts: &FactSet,
    external_index: &ExternalFactLookupIndex<'_>,
    types: &TypeEnv,
) -> CallTargetPlan<'a> {
    plan_call_target_with_external_index_impl(
        receiver,
        name,
        args.len(),
        Some(args),
        resolved,
        facts,
        external_index,
        types,
    )
}

fn plan_call_target_with_external_index_impl<'a>(
    receiver: Option<&'a Expr>,
    name: &'a str,
    arg_count: usize,
    args: Option<&'a [Expr]>,
    resolved: Option<&'a ResolvedCall>,
    facts: &FactSet,
    external_index: &ExternalFactLookupIndex<'_>,
    types: &TypeEnv,
) -> CallTargetPlan<'a> {
    if let Some(receiver) = receiver
        && let Some(refusal) = native_buffer_operation_plan_with_index(receiver,name,arg_count,args,resolved,facts,external_index,types)
    { return refusal; }

    if matches!(receiver, Some(Expr::Super))
        && let Some(call) = resolved
        && matches!(call.kind, CallKind::Instance)
    {
        return CallTargetPlan::SuperBoundary {
            declaring_type: call.declaring_type.clone(),
            rust_name: call.rust_name.clone(),
            return_type: call.return_type.clone(),
        };
    }

    if name == "equals"
        && arg_count == 1
        && let Some(receiver) = receiver
        && source_interface_object_equals_receiver(receiver, facts, types)
        && resolved.is_none_or(|call| {
            call.kind == CallKind::Instance
                && call.arg_target_types.first().is_some_and(|ty| {
                    crate::shape_projection::java_type_is_erased_object_storage(ty)
                        && !EffectiveFacts::new(facts).parsed_source_controls_native_carrier(ty)
                })
        })
    {
        return CallTargetPlan::NativeJavaInstance {
            receiver,
            method: NativeJavaInstanceMethod::VirtualObjectEquals,
        };
    }

    if let Some(receiver) = receiver
        && let Some(target) = plan_java_logging_facade_call(receiver, name)
    {
        return target;
    }

    if let Some(target) = plan_native_collection_static_call(receiver, name, resolved, types, facts)
    {
        return target;
    }

    if let Some(receiver) = receiver
        && let Some(target) =
            plan_native_print_stream_format_call(receiver, name, arg_count, resolved, facts, types)
    {
        return target;
    }

    if let Some(target) =
        plan_native_java_static_call(receiver, name, arg_count, args, facts, types, resolved)
    {
        return target;
    }

    if let Some(receiver) = receiver
        && let Some(target) =
            plan_external_crate_static_call(receiver, name, arg_count, facts, external_index, types)
    {
        return target;
    }

    if let Some(target) = plan_declared_external_static_call(
        receiver,
        name,
        arg_count,
        resolved,
        facts,
        external_index,
        types,
    ) {
        return target;
    }

    if receiver.is_none()
        && let Some(owner) = static_member_import_owner_for_call(name, types)
    {
        // A selected static import carries a declaration owner; a local VALUE
        // named java cannot rebind the import's package qualifier.
        if owner=="java.lang.System"
            && args.is_some_and(|args|args.is_empty())
            && matches!(name,"currentTimeMillis"|"current_time_millis")
            && resolved.is_none_or(|call|call.kind==CallKind::Static&&call.invocation_is_consistent()&&matches!(call.declaring_type.as_str(),"System"|"java.lang.System")&&!java_type_owner_is_parsed_source(&call.declaring_type,types,facts))
            && crate::native_process_clock::selected(owner,name,arg_count,facts)
        {return CallTargetPlan::NativeJavaStatic {method:NativeJavaStaticMethod::SystemCurrentTimeMillis};}
        if owner=="java.lang.Class"
            && let Some(args)=args
            && let Some(target)=native_class_for_name_operation(owner,name,args,resolved,types,facts)
        {return target;}
        if owner == "java.lang.Character"
            && let Some(target @ CallTargetPlan::NativeJavaStatic {
                method: NativeJavaStaticMethod::CharacterPredicate { java_name, primitive },
            }) = native_static_method_for_selected_owner("Character", name, args, types)
            && !java_type_owner_is_parsed_source(owner, types, facts)
            && character_predicate_member_backend(java_name, primitive, facts)
            && character_intrinsic_call_agrees(&target, resolved)
        {
            return target;
        }
        if let Some(target)=plan_native_java_static_owner_call_with_facts(owner,name,args,types,facts) {
            if character_intrinsic_call_agrees(&target, resolved)
                && math_random_call_agrees(&target, resolved, types, facts)
                && floating_classification_call_agrees(&target, resolved, types, facts)
            {
                return target;
            }
        }
    }

    // A value receiver with a declared collection type outranks a colliding
    // imported or nested type alias. Java permits a field such as
    // `Map<K,V> standards` alongside a nested `Standards` type; after Rust
    // name normalization both spellings can share the same identifier. The
    // receiver's value type is authoritative for instance dispatch.
    if let Some(receiver) = receiver
        && let Some(target) = plan_native_collection_receiver_call(receiver, name, args, types)
        && !matches!(&target,
            CallTargetPlan::NativeCollectionMethod { receiver_ty: Some(ty), .. }
                if EffectiveFacts::new(facts).parsed_source_controls_native_carrier(ty))
    {
        return target;
    }

    // Syntactic type owners and declared static facade metadata outrank a
    // conservative external-instance resolution. This matters when Java's
    // case-sensitive `TypeName.method()` receiver normalizes near a local
    // named `typeName`.
    if let Some(receiver) = receiver
        && let Some(target) = static_utility_owner_call_target(
            receiver,
            name,
            arg_count,
            args,
            resolved,
            facts,
            external_index,
            types,
        )
    {
        return target;
    }

    if let Some(call) = resolved
        && let (CallKind::Instance, Some(receiver)) = (&call.kind, receiver)
        && let Some(external_rust_name) =
            resolved_external_instance_call_rust_name_with_external_index(call, name, arg_count, facts, external_index)
    {
        return CallTargetPlan::FallbackReceiver {
            receiver,
            rust_name: external_rust_name,
        };
    }

    // Java keeps imported type names case-sensitive. Rust-name normalization
    // can otherwise make `Logger.getLogger(...)` look like an instance call on
    // a source field named `logger`, even though the imported type alias is the
    // syntactic receiver. Locals still shadow imports; a normalized field name
    // does not shadow the exact imported type spelling.
    if let Some(Expr::Var(receiver_name, _)) = receiver
        && types.local_type(receiver_name).is_none()
        && receiver_name
            .chars()
            .next()
            .is_some_and(|ch| ch.is_ascii_uppercase())
        && let Some(owner) = types.static_type_alias(receiver_name)
    {
        return CallTargetPlan::StaticOwner {
            owner: rust_static_owner_type_name_with_facts(owner, facts),
            rust_name: external_method_rust_name_with_external_index(owner, name, arg_count, external_index),
        };
    }

    if let Some(receiver) = receiver
        && let Some(target) = plan_external_facade_receiver_call(
            receiver,
            name,
            arg_count,
            resolved,
            facts,
            external_index,
            types,
        )
    {
        return target;
    }

    if let Some(receiver) = receiver
        && let Some(target) = plan_external_crate_receiver_call(
            receiver,
            name,
            arg_count,
            facts,
            external_index,
            types,
        )
    {
        return target;
    }

    if let Some(call) = resolved
        && let (CallKind::Instance, None) = (&call.kind, receiver)
        && let Some(external_rust_name) =
            resolved_external_instance_call_rust_name_with_external_index(call, name, arg_count, facts, external_index)
    {
        return CallTargetPlan::FallbackSelf {
            rust_name: external_rust_name,
        };
    }

    if name != "equals"
        && let Some(receiver) = receiver
        && let Some(target) =
            plan_native_java_receiver_call(receiver, name, arg_count, resolved, types, facts)
    {
        return target;
    }

    if name != "equals"
        && let Some(receiver) = receiver
        && let Some(target) = plan_resolved_native_java_receiver_call(
            receiver, name, arg_count, resolved, types, facts,
        )
    {
        return target;
    }

    if let Some(call) = resolved
        && let (CallKind::Instance, Some(receiver)) = (&call.kind, receiver)
        && let Some(target) = plan_resolved_java_object_to_string_fallback(
            receiver, name, arg_count, call, facts, types,
        )
    {
        return target;
    }

    if let Some(receiver) = receiver
        && let Some(target) =
            plan_native_java_receiver_call(receiver, name, arg_count, resolved, types, facts)
    {
        return target;
    }

    if let Some(target) = plan_java_class_static_call(receiver, name) {
        return target;
    }

    if let Some(target) = plan_resolved_static_call(receiver, name, arg_count, resolved, facts) {
        return target;
    }

    if let Some(call) = resolved
        && let (CallKind::Instance, Some(receiver)) = (&call.kind, receiver)
        && let Some(target) = plan_resolved_java_source_hash_code_fallback(
            receiver, name, arg_count, call, facts, types,
        )
    {
        return target;
    }

    if let Some(call) = resolved
        && let (CallKind::Instance, Some(receiver)) = (&call.kind, receiver)
    {
        return CallTargetPlan::InstanceReceiver {
            receiver,
            rust_name: &call.rust_name,
        };
    }

    if let Some(call) = resolved {
        if let Some(external_rust_name) =
            resolved_external_instance_call_rust_name_with_external_index(call, name, arg_count, facts, external_index)
        {
            return match (&call.kind, receiver) {
                (CallKind::Instance, Some(receiver)) => CallTargetPlan::FallbackReceiver {
                    receiver,
                    rust_name: external_rust_name,
                },
                (CallKind::Instance, None) => CallTargetPlan::FallbackSelf {
                    rust_name: external_rust_name,
                },
                (CallKind::Static, Some(_)) | (CallKind::Static, None) => unreachable!(),
            };
        }
        return match (&call.kind, receiver) {
            (CallKind::Instance, Some(receiver)) => CallTargetPlan::InstanceReceiver {
                receiver,
                rust_name: &call.rust_name,
            },
            (CallKind::Instance, None) => CallTargetPlan::InstanceSelf {
                rust_name: &call.rust_name,
            },
            (CallKind::Static, Some(_)) | (CallKind::Static, None) => unreachable!(),
        };
    }

    if let Some(receiver) = receiver
        && let Some(target) =
            plan_java_object_to_string_fallback(receiver, name, arg_count, facts, types)
    {
        return target;
    }

    if let Some(receiver) = receiver
        && let Some(target) =
            plan_java_source_hash_code_fallback(receiver, name, arg_count, facts, types)
    {
        return target;
    }

    if let Some(receiver) = receiver {
        if let Some(owner) =
            qualified_static_owner_expr_type_name(receiver, name, arg_count, types, facts)
        {
            return CallTargetPlan::StaticOwner {
                owner,
                rust_name: crate::parser::to_snake_case(name),
            };
        }
        CallTargetPlan::FallbackReceiver {
            receiver,
            rust_name: external_method_rust_name_for_receiver(
                receiver,
                name,
                arg_count,
                facts,
                external_index,
                types,
            )
            .unwrap_or_else(|| crate::parser::to_snake_case(name)),
        }
    } else {
        if let Some(owner) = types.static_member_import_owner(name) {
            return CallTargetPlan::StaticOwner {
                owner: rust_static_owner_type_name_with_facts(owner, facts),
                rust_name: external_method_rust_name_with_external_index(owner, name, arg_count, external_index),
            };
        }
        let rust_name = crate::parser::to_snake_case(name);
        if let Some(owner) = types.static_member_import_owner(&rust_name) {
            return CallTargetPlan::StaticOwner {
                owner: rust_static_owner_type_name_with_facts(owner, facts),
                rust_name: external_method_rust_name_with_external_index(owner, name, arg_count, external_index),
            };
        }
        CallTargetPlan::FallbackFree {
            rust_name: crate::parser::to_snake_case(name),
        }
    }
}

pub(crate) fn resolved_external_instance_call_rust_name(
    call: &ResolvedCall,
    java_name: &str,
    arg_count: usize,
    facts: &FactSet,
) -> Option<String> {
    let external_index = facts.external_lookup_index();
    resolved_external_instance_call_rust_name_with_external_index(
        call, java_name, arg_count, facts, &external_index,
    )
}

pub(crate) fn resolved_external_instance_call_rust_name_with_external_index(
    call: &ResolvedCall,
    java_name: &str,
    arg_count: usize,
    facts: &FactSet,
    external_index: &ExternalFactLookupIndex<'_>,
) -> Option<String> {
    if call.kind != CallKind::Instance {
        return None;
    }
    for owner in external_receiver_hierarchy_keys(external_index, Some(&call.declaring_type))
        .into_iter()
        .flatten()
    {
        let external_name = external_method_rust_name_with_external_index(&owner, java_name, arg_count, external_index);
        if external_name != call.rust_name
            && crate::stdlib::canonical_external_receiver_type_key(&owner) == "PrintStream"
            && matches!(
                external_method_base_rust_name(java_name).as_str(),
                "print" | "println"
            )
        {
            return Some(external_name);
        }
        let effect = external_index
            .external_api_effect_for_receiver_with_arity(Some(&owner), java_name, Some(arg_count))
            .cloned()
            .or_else(|| {
                crate::external_packs::external_api_effect_for_receiver_with_arity(
                    Some(&owner),
                    java_name,
                    Some(arg_count),
                )
            })
            .or_else(|| {
                crate::external_packs::java_platform_api_effect_for_receiver_with_arity(
                    &owner,
                    java_name,
                    Some(arg_count),
                )
            });
        let Some(effect) = effect else {
            continue;
        };
        if matches!(
            effect.provenance,
            FactProvenance::BuiltinExternalModel
                | FactProvenance::ExternalLibraryPack
                | FactProvenance::UserOverride
        ) && external_name != call.rust_name
        {
            return Some(external_name);
        }
    }
    None
}

pub(crate) fn source_interface_object_equals_receiver(
    receiver: &Expr,
    facts: &FactSet,
    types: &TypeEnv,
) -> bool {
    let ty = infer_expr_type(receiver, types);
    let ty = crate::types::optional_element_type(&ty).unwrap_or(ty);
    let Some(name) = java_type_name(&ty) else {
        return false;
    };
    facts.object_safe_trait_fact_for_name(name) == Some(true)
        && java_type_owner_is_parsed_source(name, types, facts)
        // A source overload is not the native Object protocol. The resolved
        // declaration proof at the caller handles its exact parameter ABI.
        && (facts.method_effect_for(name, "equals").is_none()
            || facts.source_equals_override_for(name).is_some())
}

fn plan_java_object_to_string_fallback<'a>(
    receiver: &'a Expr,
    name: &str,
    arg_count: usize,
    facts: &FactSet,
    types: &TypeEnv,
) -> Option<CallTargetPlan<'a>> {
    if matches!(name, "toString" | "to_string")
        && arg_count == 0
        && (types.is_unbounded_object_type_parameter(&infer_expr_type(receiver, types))
            || type_parameter_uses_java_enum_protocol(
                &infer_expr_type(receiver, types),
                types,
                facts,
            ))
    {
        return Some(CallTargetPlan::NativeJavaInstance {
            receiver,
            method: NativeJavaInstanceMethod::VirtualObjectToString,
        });
    }
    if matches!(name, "toString" | "to_string")
        && arg_count == 0
        && let Some(owner) = receiver_declared_source_object_type(receiver, facts, types)
    {
        Some(CallTargetPlan::NativeJavaInstance {
            receiver,
            method: source_object_string_dispatch_method(owner, facts),
        })
    } else {
        None
    }
}

/// Reuse native bound projection at calls whose nominal receiver is a binder.
/// Source types that shadow platform names retain their own declarations.
pub(crate) fn type_parameter_uses_java_enum_protocol(
    ty: &JavaType,
    types: &TypeEnv,
    facts: &FactSet,
) -> bool {
    fn has_enum(bound: &JavaType, types: &TypeEnv, facts: &FactSet) -> bool {
        match bound {
            JavaType::Nullable(inner) => has_enum(inner, types, facts),
            JavaType::Intersection(bounds) => {
                bounds.iter().any(|bound| has_enum(bound, types, facts))
            }
            JavaType::Named { name, args } => {
                !java_type_owner_is_parsed_source(name, types, facts)
                    && crate::item_assembly::jdk_type_param_bound_rust_bounds(name, args)
                        .iter()
                        .any(|bound| bound == "JavaEnum")
            }
            _ => false,
        }
    }
    types
        .type_parameter_receiver_bound(ty)
        .is_some_and(|bound| has_enum(&bound, types, facts))
}

fn plan_java_source_hash_code_fallback<'a>(
    receiver: &'a Expr,
    name: &str,
    arg_count: usize,
    facts: &FactSet,
    types: &TypeEnv,
) -> Option<CallTargetPlan<'a>> {
    if crate::java_hash_plan::is_java_hash_code_member(name, None)
        && arg_count == 0
        && receiver_declared_source_hash_code_type(receiver, facts, types).is_some()
    {
        Some(CallTargetPlan::NativeJavaInstance {
            receiver,
            method: NativeJavaInstanceMethod::SourceHashCode,
        })
    } else {
        None
    }
}

fn plan_resolved_java_object_to_string_fallback<'a>(
    receiver: &'a Expr,
    name: &str,
    arg_count: usize,
    call: &ResolvedCall,
    facts: &FactSet,
    types: &TypeEnv,
) -> Option<CallTargetPlan<'a>> {
    if !matches!(name, "toString" | "to_string")
        || arg_count != 0
        || call.rust_name != "to_string"
        || call.return_type != JavaType::String
    {
        return None;
    }
    // An inherited SOURCE override remains a source call even when the
    // receiver has no override of its own. Preserve its selected member ABI
    // instead of relabeling it as the native default Object text operation.
    if call.invocation_is_consistent()
        && call.invocation.as_ref().is_some_and(|invocation| {
            invocation.declaration.java_name == "toString"
        })
        && EffectiveFacts::new(facts)
            .has_parsed_source_type_capability_for_name(&call.declaring_type)
    {
        return None;
    }
    if type_parameter_uses_java_enum_protocol(&infer_expr_type(receiver, types), types, facts) {
        return Some(CallTargetPlan::NativeJavaInstance {
            receiver,
            method: NativeJavaInstanceMethod::VirtualObjectToString,
        });
    }
    let receiver_name = receiver_declared_source_object_type(receiver, facts, types)?;
    if facts.method_effect_for(receiver_name, "toString").is_some()
        || facts
            .method_effect_for(receiver_name, "to_string")
            .is_some()
    {
        return None;
    }
    Some(CallTargetPlan::NativeJavaInstance {
        receiver,
        method: source_object_string_dispatch_method(receiver_name, facts),
    })
}

fn source_object_string_dispatch_method(owner: &str, facts: &FactSet) -> NativeJavaInstanceMethod {
    if facts.object_safe_trait_fact_for_name(owner) == Some(true) {
        NativeJavaInstanceMethod::VirtualObjectToString
    } else {
        NativeJavaInstanceMethod::SourceObjectToString
    }
}

fn plan_resolved_java_source_hash_code_fallback<'a>(
    receiver: &'a Expr,
    name: &str,
    arg_count: usize,
    call: &ResolvedCall,
    facts: &FactSet,
    types: &TypeEnv,
) -> Option<CallTargetPlan<'a>> {
    if !crate::java_hash_plan::is_java_hash_code_member(name, Some(call))
        || arg_count != 0
        || call.rust_name != "hash_code"
        || call.return_type != JavaType::Primitive(PrimitiveType::Int)
    {
        return None;
    }
    receiver_declared_source_hash_code_type(receiver, facts, types)?;
    Some(CallTargetPlan::NativeJavaInstance {
        receiver,
        method: NativeJavaInstanceMethod::SourceHashCode,
    })
}

fn receiver_declared_source_object_type<'a>(
    receiver: &'a Expr,
    facts: &FactSet,
    types: &'a TypeEnv,
) -> Option<&'a str> {
    let receiver_ty = match receiver {
        Expr::Var(name, _) => types.local_type(name).or_else(|| types.field_type(name))?,
        Expr::FieldAccess(_, field, _) => types.field_type(field)?,
        Expr::This => return None,
        _ => return None,
    };
    let receiver_name = java_type_name(receiver_ty)?;
    if !java_object_to_string_source_fallback_receiver(receiver_name, facts) {
        return None;
    }
    Some(receiver_name)
}

fn receiver_declared_source_hash_code_type<'a>(
    receiver: &'a Expr,
    facts: &FactSet,
    types: &'a TypeEnv,
) -> Option<&'a str> {
    let receiver_ty = match receiver {
        Expr::Var(name, _) => types.local_type(name).or_else(|| types.field_type(name))?,
        Expr::FieldAccess(_, field, _) => types.field_type(field)?,
        Expr::This => return None,
        _ => return None,
    };
    let receiver_name = java_type_name(receiver_ty)?;
    if !java_source_hash_code_fallback_receiver(receiver_name, facts) {
        return None;
    }
    Some(receiver_name)
}

fn java_object_to_string_source_fallback_receiver(receiver_name: &str, facts: &FactSet) -> bool {
    java_source_object_fallback_receiver(receiver_name, facts, "toString")
}

fn java_source_hash_code_fallback_receiver(receiver_name: &str, facts: &FactSet) -> bool {
    java_source_object_fallback_receiver(receiver_name, facts, "hashCode")
}

fn java_source_object_fallback_receiver(
    receiver_name: &str,
    facts: &FactSet,
    method_name: &str,
) -> bool {
    let receiver_key = crate::stdlib::canonical_external_receiver_type_key(receiver_name);
    let receiver_simple = receiver_key.rsplit('.').next().unwrap_or(&receiver_key);
    if matches!(
        receiver_simple,
        "String"
            | "Object"
            | "StringBuilder"
            | "StringBuffer"
            | "CharSequence"
            | "Appendable"
            | "Class"
            | "Path"
            | "File"
            | "URI"
    ) {
        return false;
    }
    if crate::stdlib::java_collection_kind_for_type(&JavaType::Named {
        name: receiver_key.clone(),
        args: Vec::new(),
    })
    .is_some()
    {
        return false;
    }
    if facts
        .external_library_pack_for_type(&receiver_key)
        .is_some()
        || crate::external_packs::external_library_pack_for_type(&receiver_key).is_some()
        || facts
            .external_crate_rust_type_name_for(&receiver_key)
            .is_some()
    {
        return false;
    }
    facts
        .facade_abi_for_external_method(&receiver_key, method_name, 0)
        .is_none()
}

fn plan_resolved_static_call<'a>(
    receiver: Option<&'a Expr>,
    name: &str,
    arg_count: usize,
    resolved: Option<&'a ResolvedCall>,
    facts: &FactSet,
) -> Option<CallTargetPlan<'a>> {
    let call = resolved?;
    if call.kind != CallKind::Static {
        return None;
    }
    Some(match receiver {
        Some(_) => CallTargetPlan::StaticOwner {
            owner: resolved_static_owner_type_name(&call.declaring_type, name, arg_count, facts),
            rust_name: call.rust_name.clone(),
        },
        None => CallTargetPlan::StaticSelf {
            rust_name: &call.rust_name,
        },
    })
}

/// Recover static dispatch from the external contract when identifier
/// normalization made an imported type owner collide with a local variable.
///
/// Java identifiers are case-sensitive, so `Allele.method(...)` remains a
/// type-qualified call even inside a method with a local named `allele`.
/// Resolution can conservatively classify that normalized receiver as an
/// instance; declared pack staticness is the stronger ABI fact.
fn external_declares_static_method(owner: &str, name: &str, arity: usize) -> bool {
    crate::javalibs::is_static_facade_method(owner, name, arity)
        || crate::external_packs::external_pack_api_is_static(owner, name, arity)
}

fn plan_declared_external_static_call<'a>(
    receiver: Option<&Expr>,
    name: &str,
    arg_count: usize,
    resolved: Option<&ResolvedCall>,
    facts: &FactSet,
    external_index: &ExternalFactLookupIndex<'_>,
    types: &TypeEnv,
) -> Option<CallTargetPlan<'a>> {
    let receiver = receiver?;
    let call = resolved?;
    if types.scoped_type_prefix_bindings().is_some_and(|scope|scope.committed_source_static_call(call)){return None;}
    let imported_owner = match receiver {
        Expr::Var(receiver_name, _) => types.static_type_alias(receiver_name),
        _ => None,
    }
    .filter(|owner| crate::external_packs::external_pack_api_is_static(owner, name, arg_count));
    let declared_owner = imported_owner.unwrap_or(&call.declaring_type);
    if !external_declares_static_method(declared_owner, name, arg_count) {
        return None;
    }
    let effect = if imported_owner.is_some() {
        // The exact imported Java owner is stronger than a conservative
        // resolved placeholder created after identifier normalization. Ask
        // the declaring external pack first so a synthesized lookup entry for
        // that placeholder cannot redirect a static call to the wrong facade.
        crate::external_packs::external_api_effect_for_receiver_with_arity(
            Some(declared_owner),
            name,
            Some(arg_count),
        )
        .or_else(|| {
            external_index
                .external_api_effect_for_receiver_with_arity(
                    Some(declared_owner),
                    name,
                    Some(arg_count),
                )
                .cloned()
        })
    } else {
        external_index
            .external_api_effect_for_receiver_with_arity(
                Some(declared_owner),
                name,
                Some(arg_count),
            )
            .cloned()
            .or_else(|| {
                crate::external_packs::external_api_effect_for_receiver_with_arity(
                    Some(declared_owner),
                    name,
                    Some(arg_count),
                )
            })
    }?;
    if effect.provenance != FactProvenance::ExternalLibraryPack {
        return None;
    }
    let owner_key = effect.receiver_type.as_deref().unwrap_or(declared_owner);
    let owner_key = crate::javalibs::preferred_static_owner_alias(owner_key, name, arg_count)
        .unwrap_or(owner_key);
    let owner_key =
        shared_external_pack_static_facade_owner(owner_key, name, arg_count).unwrap_or(owner_key);
    Some(CallTargetPlan::StaticOwner {
        owner: rust_static_owner_type_name_with_facts(owner_key, facts),
        rust_name: external_method_rust_name_with_external_index(owner_key, name, arg_count, external_index),
    })
}

fn resolved_static_owner_type_name(
    owner: &str,
    method: &str,
    arg_count: usize,
    facts: &FactSet,
) -> String {
    if let Some(alias) = crate::javalibs::preferred_static_owner_alias(owner, method, arg_count) {
        return rust_static_owner_type_name_with_facts(alias, facts);
    }
    let rendered = rust_static_owner_type_name_with_facts(owner, facts);
    if owner.contains('.') || rendered != owner {
        return rendered;
    }
    upper_camel_from_snake_or_preserved(owner)
}

fn plan_external_facade_receiver_call<'a>(
    receiver: &'a Expr,
    name: &str,
    arg_count: usize,
    resolved: Option<&ResolvedCall>,
    facts: &FactSet,
    external_index: &ExternalFactLookupIndex<'_>,
    types: &TypeEnv,
) -> Option<CallTargetPlan<'a>> {
    let receiver_ty = infer_expr_type(receiver, types);
    let receiver_ty = crate::types::optional_element_type(&receiver_ty).unwrap_or(receiver_ty);
    let owner = resolved
        .map(|call| call.declaring_type.as_str())
        .or_else(|| java_type_name(&receiver_ty));
    if let Some(owner) = owner
        && java_type_owner_is_parsed_source(owner, types, facts)
        && facts
            .facade_abi_for_external_method(owner, name, arg_count)
            .is_none()
    {
        return None;
    }
    // An explicitly selected provider owns its receiver and Result ABI.
    // Built-in or inferred facade metadata still yields to the native recipe.
    let explicit_provider = owner
        .and_then(|owner| facts.facade_abi_for_external_method(owner, name, arg_count))
        .is_some_and(|abi| matches!(abi.provenance,
            FactProvenance::UserOverride | FactProvenance::ExternalLibraryPack));
    if !explicit_provider
        && plan_native_java_receiver_call(receiver, name, arg_count, resolved, types, facts).is_some()
    {
        return None;
    }
    if let Expr::Var(receiver_name, _) = receiver
        && types.local_type(receiver_name).is_none()
        && types.field_type(receiver_name).is_none()
    {
        if types.static_type_alias(receiver_name).is_some() {
            return None;
        }
        let owner = types
            .static_type_alias(receiver_name)
            .map(crate::stdlib::canonical_external_receiver_type_key)
            .unwrap_or_else(|| crate::stdlib::canonical_external_receiver_type_key(receiver_name));
        if crate::stdlib::external_api_method_role(Some(&owner), name, arg_count)
            != ExternalApiRole::Unknown
        {
            return None;
        }
    }
    let receiver_name = external_receiver_expr_type_key_with_index(
        receiver,
        name,
        facts,
        external_index,
        types,
        None,
    )?;
    if !explicit_provider
        && matches!(name, "toString" | "to_string")
        && arg_count == 0
        && platform_type_has_direct_object_to_string(&receiver_name)
    {
        return Some(CallTargetPlan::NativeJavaInstance {
            receiver,
            method: NativeJavaInstanceMethod::ObjectToString,
        });
    }
    let abi = facts.facade_abi_for_external_method(&receiver_name, name, arg_count)?;
    Some(CallTargetPlan::ExternalFacadeReceiver {
        receiver,
        rust_path: abi.rust_path.clone(),
        receiver_abi: abi.receiver,
        result_abi: abi.result,
        mutates_receiver: matches!(abi.receiver, ReceiverAbi::MutBorrowedSelf),
        noop_facade_method_call: crate::stdlib::external_facade_receiver_call_is_noop_method(
            facts,
            &receiver_name,
            name,
            arg_count,
        ),
        receiver_type: receiver_name,
        method_name: name.to_string(),
        arg_count,
    })
}

fn plan_java_logging_facade_call<'a>(receiver: &'a Expr, name: &str) -> Option<CallTargetPlan<'a>> {
    let receiver_name = java_logging_receiver_name(receiver)?;
    if !matches!(
        crate::stdlib::canonical_external_receiver_type_key(receiver_name).as_str(),
        "logger" | "Logger"
    ) {
        return None;
    }
    if !matches!(name, "info" | "warn" | "debug" | "error" | "trace") {
        return None;
    }
    Some(CallTargetPlan::StaticOwner {
        owner: "logger".to_string(),
        rust_name: crate::parser::to_snake_case(name),
    })
}

fn java_logging_receiver_name(receiver: &Expr) -> Option<&str> {
    match receiver {
        Expr::Var(receiver_name, _) => Some(receiver_name),
        Expr::FieldAccess(_, field, _) => Some(field),
        _ => None,
    }
}

fn static_utility_owner_call_target<'a>(
    receiver: &'a Expr,
    name: &str,
    arg_count: usize,
    args: Option<&'a [Expr]>,
    resolved: Option<&ResolvedCall>,
    facts: &FactSet,
    external_index: &ExternalFactLookupIndex<'_>,
    types: &TypeEnv,
) -> Option<CallTargetPlan<'a>> {
    let Expr::Var(receiver_name, _) = receiver else {
        return None;
    };
    // This utility shortcut runs before the ordinary native-call planner.
    // It must obey the same lexical source-owner proof as that planner;
    // otherwise a nested source Math/Objects/etc. is replaced by an intrinsic.
    if java_type_owner_is_parsed_source(receiver_name, types, facts) {
        return None;
    }
    let imported_static_owner = types.static_type_alias(receiver_name);
    let declared_static_alias = imported_static_owner.is_some_and(|owner| {
        crate::javalibs::is_static_facade_method(owner, name, arg_count)
            || crate::external_packs::external_pack_api_is_static(owner, name, arg_count)
    });
    if (types.local_type(receiver_name).is_some() && !declared_static_alias)
        || (imported_static_owner.is_none() && types.field_type(receiver_name).is_some())
    {
        return None;
    }
    if crate::stdlib::is_known_object_inherited_method(name, arg_count) {
        return None;
    }
    if arg_count == 1
        && let Some(abi) = crate::java_number_plan::native_floating_bits_member_with_env(
            receiver_name, name, types, facts,
        )
        && !resolved_static_owner_shadows_native_owner(
            resolved, receiver_name, abi.rust_owner, types, facts,
        )
    {
        return Some(CallTargetPlan::StaticOwner {
            owner: rust_static_owner_type_name_with_facts(abi.rust_owner, facts),
            rust_name: abi.rust_name.to_string(),
        });
    }
    let receiver_key = crate::stdlib::canonical_external_receiver_type_key(receiver_name);
    if let Some(CallTargetPlan::NativeJavaStatic { method: method @ NativeJavaStaticMethod::BoxedNumericTextFactory { .. } }) =
        plan_native_java_static_owner_call_with_facts(receiver_name, name, args, types, facts)
    { return Some(CallTargetPlan::NativeJavaStatic { method }); }

    if matches!(name, "newBuilder" | "new_builder") && arg_count == 0 {
        let owner_key = upper_camel_from_snake_or_preserved(&receiver_key);
        return Some(CallTargetPlan::StaticOwner {
            owner: rust_static_owner_type_name_with_facts(&owner_key, facts),
            rust_name: "new_builder".to_string(),
        });
    }
    let native_receiver_key =
        crate::javalibs::native_java_static_owner_alias(&receiver_key).unwrap_or(&receiver_key);
    if crate::javalibs::native_java_static_owner_alias(&receiver_key).is_some()
        && let Some(target) = plan_native_java_static_owner_call_with_facts(receiver_name, name, args, types, facts)
    {
        return Some(target);
    }
    if implicit_java_lang_static_owner_is_unshadowed(receiver_name, native_receiver_key, types)
        && crate::stdlib::external_api_method_role(Some(native_receiver_key), name, arg_count)
            != ExternalApiRole::Unknown
    {
        return Some(CallTargetPlan::StaticOwner {
            owner: rust_static_owner_type_name_with_facts(native_receiver_key, facts),
            rust_name: external_method_rust_name_with_external_index(native_receiver_key, name, arg_count, external_index),
        });
    }
    if !unqualified_lowercase_native_static_owner_alias(receiver_name, native_receiver_key)
        && !resolved_static_owner_shadows_native_owner(
            resolved,
            receiver_name,
            native_receiver_key
                .rsplit('.')
                .next()
                .unwrap_or(native_receiver_key),
            types, facts,
        )
        && let Some(target) = plan_native_java_static_owner_call_with_facts(receiver_name, name, args, types, facts)
    {
        return Some(target);
    }
    // An exact Java import is stronger owner evidence than a synthesized
    // external fact keyed by the parser-normalized receiver identifier.  In
    // particular, `SomeType.method()` is represented as `some_type` in the
    // expression IR; allowing a fallback fact for `some_type` to win here
    // emits a Rust module path instead of the imported facade type.
    if let Some(owner) = imported_static_owner {
        // Query the pack with the exact imported owner first. A pack may map
        // that Java class onto a deliberately shared facade owner (or an
        // external crate path), which is stronger ABI evidence than spelling
        // the imported type directly. If no such contract exists, the import
        // itself remains the authoritative fallback below.
        if crate::external_packs::external_pack_api_is_static(owner, name, arg_count)
            && let Some((owner_key, owner)) =
                external_fact_proven_static_owner(owner, name, arg_count, facts, external_index)
        {
            return Some(CallTargetPlan::StaticOwner {
                rust_name: external_method_rust_name_with_external_index(&owner_key, name, arg_count, external_index),
                owner,
            });
        }
        let owner =
            crate::javalibs::preferred_static_owner_alias(owner, name, arg_count).unwrap_or(owner);
        return Some(CallTargetPlan::StaticOwner {
            owner: rust_static_owner_type_name_with_facts(owner, facts),
            rust_name: external_method_rust_name_with_external_index(owner, name, arg_count, external_index),
        });
    }
    if let Some((owner_key, owner)) =
        external_fact_proven_static_owner(receiver_name, name, arg_count, facts, external_index)
    {
        return Some(CallTargetPlan::StaticOwner {
            owner,
            rust_name: external_method_rust_name_with_external_index(&owner_key, name, arg_count, external_index),
        });
    }
    let query_owner = receiver_key;
    if crate::stdlib::external_api_method_role(Some(&query_owner), name, arg_count)
        != ExternalApiRole::Unknown
        && (unproven_simple_receiver_can_be_static_owner(receiver_name)
            || query_owner != receiver_name.as_str())
    {
        let owner_key = if unproven_simple_receiver_can_be_static_owner(receiver_name)
            && query_owner == receiver_name.as_str()
        {
            upper_camel_from_snake_or_preserved(receiver_name)
        } else {
            query_owner.clone()
        };
        Some(CallTargetPlan::StaticOwner {
            owner: rust_static_owner_type_name_with_facts(&owner_key, facts),
            rust_name: external_method_rust_name_with_external_index(&query_owner, name, arg_count, external_index),
        })
    } else if unproven_simple_receiver_can_be_static_owner(receiver_name) {
        let owner_key = upper_camel_from_snake_or_preserved(receiver_name);
        Some(CallTargetPlan::StaticOwner {
            owner: rust_static_owner_type_name_with_facts(&owner_key, facts),
            rust_name: external_method_rust_name_with_external_index(&owner_key, name, arg_count, external_index),
        })
    } else {
        let owner_key = upper_camel_from_snake_or_preserved(receiver_name);
        if owner_key != receiver_name.as_str()
            && (crate::stdlib::external_api_method_role(Some(&owner_key), name, arg_count)
                != ExternalApiRole::Unknown
                || matches!((name, arg_count), ("valueOf" | "value_of", 1)))
        {
            let owner = if matches!((name, arg_count), ("valueOf" | "value_of", 1)) {
                owner_key.clone()
            } else {
                rust_static_owner_type_name_with_facts(&owner_key, facts)
            };
            Some(CallTargetPlan::StaticOwner {
                owner,
                rust_name: external_method_rust_name_with_external_index(&owner_key, name, arg_count, external_index),
            })
        } else {
            None
        }
    }
}

fn external_fact_proven_static_owner(
    receiver_name: &str,
    name: &str,
    arg_count: usize,
    facts: &FactSet,
    external_index: &ExternalFactLookupIndex<'_>,
) -> Option<(String, String)> {
    let mut query_owners = vec![crate::stdlib::canonical_external_receiver_type_key(
        receiver_name,
    )];
    let upper_camel = upper_camel_from_snake_or_preserved(receiver_name);
    let upper_camel = crate::stdlib::canonical_external_receiver_type_key(&upper_camel);
    if !query_owners.iter().any(|owner| owner == &upper_camel) {
        query_owners.push(upper_camel);
    }

    for query_owner in query_owners {
        if !crate::javalibs::is_static_facade_method(&query_owner, name, arg_count) {
            continue;
        }
        let effect = external_index
            .external_api_effect_for_receiver_with_arity(Some(&query_owner), name, Some(arg_count))
            .cloned()
            .or_else(|| {
                crate::external_packs::external_api_effect_for_receiver_with_arity(
                    Some(&query_owner),
                    name,
                    Some(arg_count),
                )
            })
            .or_else(|| {
                external_index
                    .external_api_effect_for_receiver(Some(&query_owner), name)
                    .cloned()
            })
            .or_else(|| {
                crate::external_packs::external_api_effect_for_receiver(Some(&query_owner), name)
            });
        if let Some(effect) = effect {
            let owner = effect.receiver_type.as_deref().unwrap_or(&query_owner);
            if let Some(alias) =
                crate::javalibs::preferred_static_owner_alias(owner, name, arg_count)
            {
                return Some((
                    alias.to_string(),
                    rust_static_owner_type_name_with_facts(alias, facts),
                ));
            }
            if effect.provenance == FactProvenance::ExternalLibraryPack
                && let Some(simple_owner) =
                    shared_external_pack_static_facade_owner(owner, name, arg_count)
            {
                return Some((
                    simple_owner.to_string(),
                    rust_static_owner_type_name_with_facts(simple_owner, facts),
                ));
            }
            return Some((
                owner.to_string(),
                rust_static_owner_type_name_with_facts(owner, facts),
            ));
        }
    }

    None
}

/// Built-in packs sometimes publish both a qualified Java owner and a simple
/// facade alias. Calls and crate assembly must choose the same Rust owner; the
/// simple entry is an explicit pack declaration that those surfaces are one
/// facade, not a heuristic based on the class spelling.
fn shared_external_pack_static_facade_owner<'a>(
    owner: &'a str,
    method: &str,
    arg_count: usize,
) -> Option<&'a str> {
    let canonical = crate::stdlib::canonical_external_receiver_type_key(owner);
    let simple = owner
        .split('.')
        .filter(|segment| !segment.is_empty())
        .next_back()?;
    (simple != canonical
        && crate::external_packs::external_pack_api_is_static(simple, method, arg_count)
        && crate::external_packs::external_api_effect_for_receiver_with_arity(
            Some(simple),
            method,
            Some(arg_count),
        )
        .is_some())
    .then_some(simple)
}

fn unproven_simple_receiver_can_be_static_owner(receiver_name: &str) -> bool {
    receiver_name
        .chars()
        .next()
        .is_some_and(|ch| ch.is_ascii_uppercase())
        || receiver_name.ends_with("_util")
        || receiver_name.ends_with("_utils")
}

pub(crate) fn rust_static_owner_type_name(owner: &str) -> String {
    rust_static_owner_type_name_with_facts(owner, &FactSet::default())
}

pub(crate) fn rust_static_owner_type_name_with_facts(owner: &str, facts: &FactSet) -> String {
    let canonical_owner = crate::stdlib::canonical_external_receiver_type_key(owner);
    match canonical_owner.as_str() {
        "arg_utils" => {
            return "ArgUtils".to_string();
        }
        "OrgDisqBioDisqTabixIndexWriteOption" => {
            return "TabixIndexWriteOption".to_string();
        }
        "OrgBroadinstituteHellbenderUtilsReadReadUtils" => {
            return "ReadUtils".to_string();
        }
        "OrgBroadinstituteHellbenderUtilsReadSAMRecordToGATKReadAdapter" => {
            return "SAMRecordToGATKReadAdapter".to_string();
        }
        "OrgBroadinstituteHellbenderUtilsVariantVariantContextVariantAdapter" => {
            return "VariantContextVariantAdapter".to_string();
        }
        "OrgBroadinstituteHellbenderUtilsSparkSparkUtils" => {
            return "SparkUtils".to_string();
        }
        _ => {}
    }
    if let Some(mapped_owner) = external_crate_static_owner_type_name(owner, facts) {
        return mapped_owner;
    }
    crate::java_naming::rust_name_for_java_named_type(&canonical_owner)
}

fn external_crate_static_owner_type_name(owner: &str, facts: &FactSet) -> Option<String> {
    if let Some(pack) = facts.external_library_pack_for_type(owner) {
        let owner = external_crate_static_owner_source_name(owner, pack);
        return external_crate_static_owner_type_name_from_pack(
            owner,
            pack.mode,
            pack.rust_target.as_deref(),
        );
    }
    let pack = crate::external_packs::external_library_pack_for_type(owner)?;
    let owner = external_crate_static_owner_source_name(owner, &pack);
    external_crate_static_owner_type_name_from_pack(owner, pack.mode, pack.rust_target.as_deref())
}

fn external_crate_static_owner_source_name<'a>(
    owner: &'a str,
    pack: &'a crate::facts::ExternalLibraryPackFact,
) -> &'a str {
    if crate::facts::external_type_name_matches(&pack.package_prefix, owner) {
        &pack.package_prefix
    } else {
        owner
    }
}

fn external_crate_static_owner_type_name_from_pack(
    owner: &str,
    mode: ExternalLibraryMode,
    rust_target: Option<&str>,
) -> Option<String> {
    if mode != ExternalLibraryMode::RustCrateMapping {
        return None;
    }
    let crate_name = rust_target?;
    let simple = owner
        .split('.')
        .filter(|segment| !segment.is_empty())
        .next_back()
        .unwrap_or(owner);
    let rust_owner = if simple
        .chars()
        .next()
        .is_some_and(|ch| ch.is_ascii_lowercase())
    {
        crate::parser::to_snake_case(simple)
    } else {
        upper_camel_from_snake_or_preserved(simple)
    };
    Some(format!("{crate_name}::{rust_owner}"))
}

fn qualified_static_owner_expr_type_name(
    receiver: &Expr,
    method: &str,
    arg_count: usize,
    types: &TypeEnv,
    facts: &FactSet,
) -> Option<String> {
    if crate::stdlib::is_known_object_inherited_method(method, arg_count) {
        return None;
    }
    let owner = static_owner_expr_type_name(receiver, types, facts)?;
    if let Some(alias) = crate::javalibs::preferred_static_owner_alias(&owner, method, arg_count) {
        return Some(rust_static_owner_type_name_with_facts(alias, facts));
    }
    Some(owner)
}

fn static_owner_expr_type_name(
    receiver: &Expr,
    types: &TypeEnv,
    facts: &FactSet,
) -> Option<String> {
    match receiver {
        Expr::Var(name, _) => {
            if types.local_type(name).is_some() || types.field_type(name).is_some() {
                return None;
            }
            let owner = types
                .static_type_alias(name)
                .map(str::to_string)
                .unwrap_or_else(|| upper_camel_from_snake_or_preserved(name));
            Some(rust_static_owner_type_name_with_facts(&owner, facts))
        }
        Expr::FieldAccess(inner, field, _) => {
            if is_static_constant_member(field) {
                return None;
            }
            if static_owner_field_access_resolves_to_source_field(inner, field, types) {
                return None;
            }
            let _ = static_owner_expr_type_name(inner, types, facts)?;
            Some(upper_camel_from_snake_or_preserved(field))
        }
        _ => None,
    }
}

fn static_owner_field_access_resolves_to_source_field(
    owner: &Expr,
    field: &str,
    types: &TypeEnv,
) -> bool {
    let Some(owner_name) = static_owner_expr_java_type_name(owner, types) else {
        return false;
    };
    let field_alias = crate::parser::to_snake_case(field);
    types.type_field_type(&owner_name, field).is_some()
        || types.type_field_type(&owner_name, &field_alias).is_some()
}

fn static_owner_expr_java_type_name(receiver: &Expr, types: &TypeEnv) -> Option<String> {
    match receiver {
        Expr::Var(name, _) => {
            if types.local_type(name).is_some() || types.field_type(name).is_some() {
                return None;
            }
            Some(
                types
                    .static_type_alias(name)
                    .map(str::to_string)
                    .unwrap_or_else(|| name.clone()),
            )
        }
        Expr::FieldAccess(inner, field, _) => {
            if is_static_constant_member(field)
                || static_owner_field_access_resolves_to_source_field(inner, field, types)
            {
                return None;
            }
            let owner = static_owner_expr_java_type_name(inner, types)?;
            Some(format!("{owner}.{field}"))
        }
        _ => None,
    }
}

fn upper_camel_from_snake_or_preserved(name: &str) -> String {
    if name
        .chars()
        .next()
        .is_some_and(|ch| ch.is_ascii_uppercase())
    {
        return name.to_string();
    }
    let mut out = String::new();
    let mut uppercase_next = true;
    for ch in name.chars() {
        if ch == '_' {
            uppercase_next = true;
        } else if uppercase_next {
            out.push(ch.to_ascii_uppercase());
            uppercase_next = false;
        } else {
            out.push(ch);
        }
    }
    out
}

fn is_static_constant_member(member: &str) -> bool {
    member
        .chars()
        .any(|ch| ch == '_' || ch.is_ascii_uppercase())
        && member
            .chars()
            .all(|ch| ch == '_' || ch.is_ascii_uppercase() || ch.is_ascii_digit())
}

pub(crate) fn plan_native_collection_static_call<'a>(
    receiver: Option<&'a Expr>,
    name: &str,
    resolved: Option<&ResolvedCall>,
    types: &TypeEnv,
    facts: &FactSet,
) -> Option<CallTargetPlan<'a>> {
    let receiver = receiver?;
    let written_owner = match receiver {
        Expr::Var(name, _) => name.clone(),
        receiver => crate::stdlib::qualified_static_owner_java_name(receiver)?,
    };
    let root = written_owner.split('.').next()?;
    if types.local_type(root).is_some() || types.field_type(root).is_some() {
        return None;
    }
    let receiver_name = types
        .static_type_alias(&written_owner)
        .unwrap_or(&written_owner);
    let receiver_key = crate::stdlib::canonical_external_receiver_type_key(receiver_name);
    if name == "generate"
        && native_static_owner_matches(receiver_name, "Stream")
        && !java_type_owner_is_parsed_source(receiver_name, types, facts)
        && !resolved_static_owner_shadows_native_owner(resolved, receiver_name, "Stream", types, facts)
        && !static_type_alias_shadows_native_owner(receiver_name, "Stream", types)
    {
        return Some(CallTargetPlan::NativeCollectionStatic {
            method: NativeCollectionStaticMethod::StreamGenerate,
        });
    }
    if name == "generate"
        && let Some(kind) = PrimitiveStreamKind::for_owner(receiver_name)
        && native_static_owner_matches(receiver_name, kind.java_name())
        && !java_type_owner_is_parsed_source(receiver_name, types, facts)
        && !resolved_static_owner_shadows_native_owner(resolved, receiver_name, kind.java_name(), types, facts)
        && !static_type_alias_shadows_native_owner(receiver_name, kind.java_name(), types)
    {
        return Some(CallTargetPlan::NativeCollectionStatic {
            method: NativeCollectionStaticMethod::PrimitiveStreamGenerate { kind },
        });
    }
    for (owner, matches_method, method) in [
        (
            "Spliterators",
            matches!(name, "spliteratorUnknownSize" | "spliterator_unknown_size"),
            NativeCollectionStaticMethod::SpliteratorUnknownSize,
        ),
        (
            "StreamSupport",
            name == "stream",
            NativeCollectionStaticMethod::StreamFromSpliterator,
        ),
    ] {
        if matches_method
            && native_static_owner_matches(receiver_name, owner)
            && !java_type_owner_is_parsed_source(receiver_name, types, facts)
            && !resolved_static_owner_shadows_native_owner(resolved, receiver_name, owner, types, facts)
            && !static_type_alias_shadows_native_owner(receiver_name, owner, types)
        {
            return Some(CallTargetPlan::NativeCollectionStatic { method });
        }
    }
    if native_static_owner_matches(receiver_name, "Arrays") {
        if java_type_owner_is_parsed_source(receiver_name, types, facts)
            || resolved_static_owner_shadows_native_owner(resolved, receiver_name, "Arrays", types, facts)
            || static_type_alias_shadows_native_owner(receiver_name, "Arrays", types)
        {
            return None;
        }
        let method = match name {
            "asList" | "as_list" => NativeCollectionStaticMethod::ArraysAsList,
            "equals" => NativeCollectionStaticMethod::ArraysEquals,
            "deepEquals" | "deep_equals" => NativeCollectionStaticMethod::ArraysDeepEquals,
            "binarySearch" | "binary_search" => NativeCollectionStaticMethod::ArraysBinarySearch,
            "compare" => NativeCollectionStaticMethod::ArraysCompare,
            "mismatch" => NativeCollectionStaticMethod::ArraysMismatch,
            "hashCode" | "hash_code" => NativeCollectionStaticMethod::ArraysHashCode,
            "deepHashCode" | "deep_hash_code" => NativeCollectionStaticMethod::ArraysDeepHashCode,
            "copyOf" | "copy_of" => NativeCollectionStaticMethod::ArraysCopyOf,
            "copyOfRange" | "copy_of_range" => NativeCollectionStaticMethod::ArraysCopyOfRange,
            "toString" | "to_string" => NativeCollectionStaticMethod::ArraysToString,
            "deepToString" | "deep_to_string" => NativeCollectionStaticMethod::ArraysDeepToString,
            _ => return None,
        };
        return Some(CallTargetPlan::NativeCollectionStatic { method });
    }
    if native_static_owner_matches(receiver_name, "Collections") {
        if java_type_owner_is_parsed_source(receiver_name, types, facts)
            || resolved_static_owner_shadows_native_owner(
                resolved,
                receiver_name,
                "Collections",
                types, facts,
            )
            || static_type_alias_shadows_native_owner(receiver_name, "Collections", types)
        {
            return None;
        }
        let method = match name {
            "emptyList" | "empty_list" => NativeCollectionStaticMethod::CollectionsEmptyList,
            "emptySet" | "empty_set" => NativeCollectionStaticMethod::CollectionsEmptySet,
            "emptyMap" | "empty_map" => NativeCollectionStaticMethod::CollectionsEmptyMap,
            "emptySortedSet" | "empty_sorted_set" => {
                NativeCollectionStaticMethod::CollectionsEmptySortedSet
            }
            "unmodifiableCollection" | "unmodifiable_collection" => {
                NativeCollectionStaticMethod::CollectionsUnmodifiableCollection
            }
            "unmodifiableList" | "unmodifiable_list" => {
                NativeCollectionStaticMethod::CollectionsUnmodifiableList
            }
            "unmodifiableSet" | "unmodifiable_set" => {
                NativeCollectionStaticMethod::CollectionsUnmodifiableSet
            }
            "unmodifiableMap" | "unmodifiable_map" => {
                NativeCollectionStaticMethod::CollectionsUnmodifiableMap
            }
            "singleton" => NativeCollectionStaticMethod::CollectionsSingleton,
            "singletonList" | "singleton_list" => {
                NativeCollectionStaticMethod::CollectionsSingletonList
            }
            "singletonMap" | "singleton_map" => {
                NativeCollectionStaticMethod::CollectionsSingletonMap
            }
            "nCopies" | "n_copies" => NativeCollectionStaticMethod::CollectionsNCopies,
            _ => return None,
        };
        return Some(CallTargetPlan::NativeCollectionStatic { method });
    }
    if receiver_key == "EnumSet" {
        if java_type_owner_is_parsed_source(receiver_name, types, facts)
            || resolved_static_owner_shadows_native_owner(resolved, receiver_name, "EnumSet", types, facts)
            || static_type_alias_shadows_native_owner(receiver_name, "EnumSet", types)
        {
            return None;
        }
        let method = match name {
            "of" => NativeCollectionStaticMethod::EnumSetOf,
            "allOf" | "all_of" => NativeCollectionStaticMethod::EnumSetAllOf,
            "complementOf" | "complement_of" => NativeCollectionStaticMethod::EnumSetComplementOf,
            _ => return None,
        };
        return Some(CallTargetPlan::NativeCollectionStatic { method });
    }
    None
}

fn plan_native_collection_receiver_call<'a>(
    receiver: &'a Expr,
    name: &str,
    args: Option<&'a [Expr]>,
    types: &TypeEnv,
) -> Option<CallTargetPlan<'a>> {
    let receiver_ty = infer_expr_type(receiver, types);
    plan_native_collection_receiver_call_for_type(receiver, name, args, &receiver_ty, types)
}

pub(crate) fn plan_native_collection_receiver_call_for_type<'a>(
    receiver: &'a Expr,
    name: &str,
    args: Option<&'a [Expr]>,
    receiver_ty: &JavaType,
    types: &TypeEnv,
) -> Option<CallTargetPlan<'a>> {
    let receiver_ty = effective_native_collection_receiver_type(receiver_ty);
    let kind = crate::stdlib::native_collection_receiver_kind_for_type(&receiver_ty)?;
    let method = match (kind, name) {
        (_, "toString" | "to_string") => NativeCollectionMethod::ToString,
        (_, "size") => NativeCollectionMethod::Len,
        (_, "isEmpty") => NativeCollectionMethod::IsEmpty,
        (_, "clear") => NativeCollectionMethod::Clear,
        (_, "toArray" | "to_array") => NativeCollectionMethod::ToArray {
            has_destination: args.is_some_and(|args| !args.is_empty()),
        },
        (crate::stdlib::JavaCollectionKind::List, "hashCode" | "hash_code") => {
            NativeCollectionMethod::ListHashCode
        }
        (crate::stdlib::JavaCollectionKind::List, "add")
            if args.is_some_and(|args| args.len() == 2) =>
        {
            NativeCollectionMethod::ListInsert
        }
        (crate::stdlib::JavaCollectionKind::List, "add")
            if matches!(
                native_queue_receiver_kind(&receiver_ty),
                Some(NativeQueueReceiverKind::ArrayBlockingQueue)
            ) && args.is_none_or(|args| args.len() == 1) =>
        {
            NativeCollectionMethod::ArrayBlockingQueueAdd
        }
        (crate::stdlib::JavaCollectionKind::List, "add")
            if matches!(
                native_queue_receiver_kind(&receiver_ty),
                Some(NativeQueueReceiverKind::PriorityQueue)
            ) =>
        {
            NativeCollectionMethod::PriorityQueueAdd
        }
        (crate::stdlib::JavaCollectionKind::List, "add") => NativeCollectionMethod::ListAdd,
        (crate::stdlib::JavaCollectionKind::List, name)
            if native_deque_insert_method(
                &receiver_ty,
                name,
                args.map_or(1, |args| args.len()),
            )
            .is_some() =>
        {
            native_deque_insert_method(&receiver_ty, name, args.map_or(1, |args| args.len()))?
        }
        (crate::stdlib::JavaCollectionKind::List, "put")
            if matches!(
                native_queue_receiver_kind(&receiver_ty),
                Some(NativeQueueReceiverKind::ArrayBlockingQueue)
            ) && args.is_none_or(|args| args.len() == 1) =>
        {
            NativeCollectionMethod::ArrayBlockingQueuePut
        }
        (crate::stdlib::JavaCollectionKind::List, "offer")
            if matches!(
                native_queue_receiver_kind(&receiver_ty),
                Some(NativeQueueReceiverKind::ArrayBlockingQueue)
            ) && args.is_none_or(|args| args.len() == 1) =>
        {
            NativeCollectionMethod::ArrayBlockingQueueOffer
        }
        (crate::stdlib::JavaCollectionKind::List, "offer")
            if matches!(
                native_queue_receiver_kind(&receiver_ty),
                Some(NativeQueueReceiverKind::ArrayBlockingQueue)
            ) && args.is_some_and(|args| args.len() == 3) =>
        {
            NativeCollectionMethod::ArrayBlockingQueueTimedOffer
        }
        (crate::stdlib::JavaCollectionKind::List, "offer")
            if matches!(
                native_queue_receiver_kind(&receiver_ty),
                Some(NativeQueueReceiverKind::PriorityQueue)
            ) =>
        {
            NativeCollectionMethod::PriorityQueueAdd
        }
        (crate::stdlib::JavaCollectionKind::List, "offer")
            if native_queue_receiver_kind(&receiver_ty)
                .is_some_and(NativeQueueReceiverKind::offer_always_inserts) =>
        {
            NativeCollectionMethod::ListAdd
        }
        (crate::stdlib::JavaCollectionKind::List, "get") => NativeCollectionMethod::ListGet,
        (crate::stdlib::JavaCollectionKind::List, "subList" | "sub_list") => {
            NativeCollectionMethod::ListSubList
        }
        (crate::stdlib::JavaCollectionKind::List, "indexOf" | "index_of")
            if crate::stdlib::native_collection_remove_has_indexed_overload(&receiver_ty) == Some(true) => {
            NativeCollectionMethod::ListIndexOf
        }
        (crate::stdlib::JavaCollectionKind::List, "set") => NativeCollectionMethod::ListSet,
        (crate::stdlib::JavaCollectionKind::List, name)
            if native_queue_receiver_kind(&receiver_ty).is_some()
                && is_queue_head_peek_method(name)
                && args.is_some_and(|args| args.is_empty()) =>
        {
            NativeCollectionMethod::QueuePeek
        }
        (crate::stdlib::JavaCollectionKind::List, name)
            if native_queue_receiver_kind(&receiver_ty).is_some()
                && is_queue_head_poll_method(name)
                && args.is_some_and(|args| args.is_empty()) =>
        {
            NativeCollectionMethod::QueuePoll
        }
        (crate::stdlib::JavaCollectionKind::List, "poll")
            if matches!(
                native_queue_receiver_kind(&receiver_ty),
                Some(NativeQueueReceiverKind::ArrayBlockingQueue)
            ) && args.is_some_and(|args| args.len() == 2) =>
        {
            NativeCollectionMethod::ArrayBlockingQueueTimedPoll
        }
        (crate::stdlib::JavaCollectionKind::List, "take")
            if matches!(
                native_queue_receiver_kind(&receiver_ty),
                Some(NativeQueueReceiverKind::ArrayBlockingQueue)
            ) && args.is_some_and(|args| args.is_empty()) =>
        {
            NativeCollectionMethod::ArrayBlockingQueueTake
        }
        (crate::stdlib::JavaCollectionKind::List, "remainingCapacity")
            if matches!(
                native_queue_receiver_kind(&receiver_ty),
                Some(NativeQueueReceiverKind::ArrayBlockingQueue)
            ) && args.is_some_and(|args| args.is_empty()) =>
        {
            NativeCollectionMethod::ArrayBlockingQueueRemainingCapacity
        }
        (crate::stdlib::JavaCollectionKind::List, name)
            if native_queue_receiver_kind(&receiver_ty).is_some()
                && is_queue_head_read_method(name)
                && args.is_some_and(|args| args.is_empty()) =>
        {
            NativeCollectionMethod::QueueElement
        }
        (crate::stdlib::JavaCollectionKind::List, name)
            if native_queue_receiver_kind(&receiver_ty).is_some()
                && is_queue_tail_read_method(name)
                && args.is_some_and(|args| args.is_empty()) =>
        {
            NativeCollectionMethod::QueueLastElement
        }
        (crate::stdlib::JavaCollectionKind::List, name)
            if native_queue_receiver_kind(&receiver_ty).is_some()
                && is_queue_head_remove_method(name)
                && args.is_some_and(|args| args.is_empty()) =>
        {
            NativeCollectionMethod::QueueRemove
        }
        (crate::stdlib::JavaCollectionKind::List, name)
            if native_queue_receiver_kind(&receiver_ty).is_some()
                && is_queue_tail_remove_method(name)
                && args.is_some_and(|args| args.is_empty()) =>
        {
            NativeCollectionMethod::QueueLastRemove
        }
        (crate::stdlib::JavaCollectionKind::List, "remove") => match list_remove_argument(&receiver_ty, args, types) {
            NativeListRemoveArgument::Index => NativeCollectionMethod::ListRemoveIndex,
            NativeListRemoveArgument::Object => NativeCollectionMethod::ListRemoveObject,
            NativeListRemoveArgument::Unproven => return None,
        },
        (crate::stdlib::JavaCollectionKind::List, "contains") => NativeCollectionMethod::Contains,
        (kind, name)
            if (kind == crate::stdlib::JavaCollectionKind::List || kind.is_set_like())
                && NativeCollectionMethod::for_bulk_collection_name(name).is_some() =>
        {
            NativeCollectionMethod::for_bulk_collection_name(name)?
        }
        (kind, "hashCode" | "hash_code") if kind.is_set_like() => {
            NativeCollectionMethod::SetHashCode
        }
        (kind, "contains") if kind.is_set_like() => NativeCollectionMethod::Contains,
        (kind, "add") if kind.is_set_like() => NativeCollectionMethod::SetInsert,
        (kind, "remove") if kind.is_set_like() => NativeCollectionMethod::SetRemove,
        (kind, "hashCode" | "hash_code") if kind.is_map_like() => {
            NativeCollectionMethod::MapHashCode
        }
        (kind, "putAll" | "put_all") if kind.is_map_like() => NativeCollectionMethod::Extend,
        (kind, "put") if kind.is_map_like() => NativeCollectionMethod::MapInsert,
        (kind, "putIfAbsent" | "put_if_absent") if kind.is_map_like() => {
            NativeCollectionMethod::MapPutIfAbsent
        }
        (kind, "get") if kind.is_map_like() => NativeCollectionMethod::MapGet,
        (kind, "getOrDefault" | "get_or_default") if kind.is_map_like() => {
            NativeCollectionMethod::MapGetOrDefault
        }
        (kind, "remove") if kind.is_map_like() => NativeCollectionMethod::MapRemove,
        (kind, "containsKey" | "contains_key") if kind.is_map_like() => {
            NativeCollectionMethod::MapContainsKey
        }
        (kind, "containsValue" | "contains_value") if kind.is_map_like() => {
            NativeCollectionMethod::MapContainsValue
        }
        (kind, "keySet" | "key_set") if kind.is_map_like() => NativeCollectionMethod::MapKeys,
        (kind, "values") if kind.is_map_like() => NativeCollectionMethod::MapValues,
        (kind, "entrySet" | "entry_set") if kind.is_map_like() => NativeCollectionMethod::MapIter,
        (crate::stdlib::JavaCollectionKind::SortedMap, "firstKey" | "first_key") => {
            NativeCollectionMethod::MapFirstKey
        }
        (crate::stdlib::JavaCollectionKind::SortedMap, "lastKey" | "last_key") => {
            NativeCollectionMethod::MapLastKey
        }
        (crate::stdlib::JavaCollectionKind::SortedMap, "lowerKey" | "lower_key") => {
            NativeCollectionMethod::MapLowerKey
        }
        (crate::stdlib::JavaCollectionKind::SortedMap, "floorKey" | "floor_key") => {
            NativeCollectionMethod::MapFloorKey
        }
        (crate::stdlib::JavaCollectionKind::SortedMap, "ceilingKey" | "ceiling_key") => {
            NativeCollectionMethod::MapCeilingKey
        }
        (crate::stdlib::JavaCollectionKind::SortedMap, "higherKey" | "higher_key") => {
            NativeCollectionMethod::MapHigherKey
        }
        (crate::stdlib::JavaCollectionKind::List, "iterator") => NativeCollectionMethod::Iterator,
        (crate::stdlib::JavaCollectionKind::List, "listIterator" | "list_iterator") => {
            NativeCollectionMethod::ListIterator
        }
        (kind, "iterator") if kind.is_set_like() => NativeCollectionMethod::Iterator,
        _ => return None,
    };
    Some(CallTargetPlan::NativeCollectionMethod {
        receiver,
        receiver_ty: Some(receiver_ty),
        method,
    })
}

fn list_remove_argument(receiver: &JavaType, args: Option<&[Expr]>, types: &TypeEnv) -> NativeListRemoveArgument {
    match args {
        Some([arg]) => NativeListRemoveArgument::for_receiver_and_java_type(receiver, &infer_expr_type(arg, types)),
        _ => NativeListRemoveArgument::Unproven,
    }
}

#[cfg(test)]
mod list_remove_selection_contracts {
    use super::*;
    use crate::java_ir::{CallKind, Literal, ResolvedCall};
    fn named(name: &str) -> JavaType { JavaType::Named { name: name.into(), args: vec![] } }
    #[test]
    fn logical_remove_selection_distinguishes_integral_indices_from_boxed_object_queries() {
        for primitive in [PrimitiveType::Byte, PrimitiveType::Short, PrimitiveType::Char, PrimitiveType::Int] {
            assert_eq!(NativeListRemoveArgument::for_java_type(&JavaType::Primitive(primitive)), NativeListRemoveArgument::Index);
        }
        for primitive in [PrimitiveType::Long, PrimitiveType::Float, PrimitiveType::Double, PrimitiveType::Boolean] {
            assert_eq!(NativeListRemoveArgument::for_java_type(&JavaType::Primitive(primitive)), NativeListRemoveArgument::Object);
        }
        for reference in [named("java.lang.Integer"), named("T"), JavaType::String, JavaType::Unknown("null".into()), JavaType::Array(Box::new(named("Item")))] {
            assert_eq!(NativeListRemoveArgument::for_java_type(&reference), NativeListRemoveArgument::Object);
        }
        for unproved in [JavaType::Unknown("unresolved".into()), JavaType::Unknown("lambda".into()), JavaType::Void, JavaType::Wildcard(None), JavaType::Nullable(Box::new(JavaType::Primitive(PrimitiveType::Int)))] {
            assert_eq!(NativeListRemoveArgument::for_java_type(&unproved), NativeListRemoveArgument::Unproven);
        }
    }
    #[test]
    fn nested_index_of_and_resolved_argument_returns_drive_the_same_remove_product() {
        let list = JavaType::Named { name: "java.util.List".into(), args: vec![named("Item")] };
        let receiver = Expr::Var("values".into(), Default::default());
        let mut env = TypeEnv::new(); env.insert_local("values", list.clone());
        let index = Expr::Call { origin: Default::default(), receiver: Some(Box::new(receiver.clone())), name: "indexOf".into(), type_args: vec![], args: vec![Expr::Literal(Literal::Null)], resolved: None };
        assert_eq!(infer_expr_type(&index, &env), JavaType::Primitive(PrimitiveType::Int));
        let arguments = [index];
        assert!(matches!(plan_native_collection_receiver_call_for_type(&receiver,"remove",Some(&arguments),&list,&env), Some(CallTargetPlan::NativeCollectionMethod { method: NativeCollectionMethod::ListRemoveIndex, .. })));
        let boxed = Expr::Call { origin: Default::default(), receiver: None, name: "identity".into(), type_args: vec![], args: vec![Expr::Literal(Literal::Int(1))], resolved: Some(ResolvedCall { invocation: None, declaring_type: "P".into(), rust_name: "identity".into(), kind: CallKind::Static, type_args: vec![], return_type: named("java.lang.Integer"), arg_target_types: vec![], arg_coercions: vec![] }) };
        let arguments = [boxed];
        assert!(matches!(plan_native_collection_receiver_call_for_type(&receiver,"remove",Some(&arguments),&list,&env), Some(CallTargetPlan::NativeCollectionMethod { method: NativeCollectionMethod::ListRemoveObject, .. })));
        let arguments = [Expr::Var("unknown".into(), Default::default())];
        assert!(plan_native_collection_receiver_call_for_type(&receiver,"remove",Some(&arguments),&list,&env).is_none());
    }
    #[test]
    fn removal_uses_the_static_java_api_instead_of_the_shared_list_storage_kind() {
        let receiver = Expr::Var("values".into(), Default::default()); let env = TypeEnv::new();
        let arguments = [Expr::Literal(Literal::Int(0))];
        for owner in ["Collection", "Queue", "Deque", "ArrayDeque", "PriorityQueue", "java.util.concurrent.ArrayBlockingQueue"] {
            let ty = JavaType::Named { name: owner.into(), args: vec![named("java.lang.Integer")] };
            assert_eq!(NativeListRemoveArgument::for_receiver_and_java_type(&ty,&JavaType::Primitive(PrimitiveType::Int)),NativeListRemoveArgument::Object,"{owner}");
            assert!(matches!(plan_native_collection_receiver_call_for_type(&receiver,"remove",Some(&arguments),&ty,&env),Some(CallTargetPlan::NativeCollectionMethod{method:NativeCollectionMethod::ListRemoveObject,..})),"{owner}");
            assert!(plan_native_collection_receiver_call_for_type(&receiver,"indexOf",Some(&arguments),&ty,&env).is_none(),"{owner}");
        }
        for owner in ["List", "java.util.ArrayList", "LinkedList"] {
            let ty = JavaType::Named { name: owner.into(), args: vec![named("java.lang.Integer")] };
            assert!(matches!(plan_native_collection_receiver_call_for_type(&receiver,"remove",Some(&arguments),&ty,&env),Some(CallTargetPlan::NativeCollectionMethod{method:NativeCollectionMethod::ListRemoveIndex,..})),"{owner}");
        }
        let queue = JavaType::Named { name:"java.util.Queue".into(), args:vec![named("java.lang.Integer")] };
        let empty = [];
        assert!(matches!(plan_native_collection_receiver_call_for_type(&receiver,"remove",Some(&empty),&queue,&env),Some(CallTargetPlan::NativeCollectionMethod{method:NativeCollectionMethod::QueueRemove,..})));
        assert_eq!(NativeListRemoveArgument::for_receiver_and_java_type(&named("q.List"),&JavaType::Primitive(PrimitiveType::Int)),NativeListRemoveArgument::Unproven);
    }
}

fn plan_native_print_stream_format_call<'a>(
    receiver: &'a Expr,
    name: &str,
    arg_count: usize,
    resolved: Option<&ResolvedCall>,
    facts: &FactSet,
    types: &TypeEnv,
) -> Option<CallTargetPlan<'a>> {
    if arg_count == 0 || !matches!(name, "printf" | "format") {
        return None;
    }
    let ty = infer_expr_type(receiver, types);
    let ty = crate::types::optional_element_type(&ty).unwrap_or(ty);
    let owner = match &ty {
        JavaType::Named { name, .. } | JavaType::Unknown(name) => name.as_str(),
        _ => return None,
    };
    let owner = resolved
        .map(|call| call.declaring_type.as_str())
        .unwrap_or(owner);
    if java_type_owner_is_parsed_source(owner, types, facts) {
        return None;
    }
    let native_stream = crate::stdlib::canonical_external_receiver_type_key(owner) == "PrintStream";
    let system_stream = matches!(receiver,Expr::FieldAccess(owner,field, _) if native_system_stream_field(owner,field,types,facts).is_some());
    if !native_stream && !system_stream {
        return None;
    }
    Some(CallTargetPlan::NativeJavaInstance {
        receiver,
        method: NativeJavaInstanceMethod::PrintStreamFormat,
    })
}

/// Source declaration identity wins over a native utility's familiar name.
/// Resolve lexical/import aliases before consulting exact parsed-source facts;
/// canonical runtime aliases must not erase a source owner's identity here.
pub(crate) fn java_type_owner_is_parsed_source(
    owner: &str,
    types: &TypeEnv,
    facts: &FactSet,
) -> bool {
    let qualified_owner = types.static_type_alias(owner).unwrap_or(owner);
    if types.is_emitted_source_owner(qualified_owner) {
        return true;
    }
    facts.type_capability_overrides.iter().any(|capability| {
        capability.provenance == crate::facts::FactProvenance::ParsedSource
            && capability.type_name == qualified_owner
    })
}

/// Native buffer overloads are selected by actual parameter descriptors. The
/// legacy arity-only facade fallback cannot distinguish get(int)/get(byte[])
/// or scalar put from its array/buffer overloads.
fn native_buffer_operation_plan_with_index<'a>(
    receiver: &'a Expr, name: &str, arg_count: usize, args: Option<&[Expr]>,
    resolved: Option<&ResolvedCall>, facts: &FactSet, external_index: &ExternalFactLookupIndex<'_>, types: &TypeEnv,
) -> Option<CallTargetPlan<'a>> {
    if !matches!(name,"put" | "get") { return None; }
    let inferred = infer_expr_type(receiver,types);
    let ty = crate::types::optional_element_type(&inferred).unwrap_or(inferred);
    let JavaType::Named { name: owner, args: parameters } = &ty else { return None; };
    if !parameters.is_empty() || types.is_type_parameter_name(owner)
        || types.is_type_parameter_name(owner.split('.').next().unwrap_or(owner))
        || types.local_type_prefix_blocks(owner.split('.').next().unwrap_or(owner))
        || java_type_owner_is_parsed_source(owner,types,facts)
    { return None; }
    let byte = match owner.as_str() {
        "ByteBuffer" | "java.nio.ByteBuffer" | "JavaNioByteBuffer" => true,
        "CharBuffer" | "java.nio.CharBuffer" | "JavaNioCharBuffer" => false,
        _ => return None,
    };
    if !crate::native_operation_backend::default_owner(owner,facts)
        || resolved.is_some_and(|call| java_type_owner_is_parsed_source(&call.declaring_type,types,facts))
    { return None; }
    let declaring_family = |declared: &str| if byte {
        matches!(declared,"ByteBuffer" | "java.nio.ByteBuffer" | "JavaNioByteBuffer")
    } else { matches!(declared,"CharBuffer" | "java.nio.CharBuffer" | "JavaNioCharBuffer") };
    // A simple TYPE token still obeys its exact import/namespace binding. A
    // foreign import cannot borrow the builtin's same-leaf scalar ABI.
    if types.static_type_alias(owner).is_some_and(|alias| !declaring_family(alias)) { return None; }
    let selected_types = match resolved {
        Some(call) if call.invocation_is_consistent() && call.kind == CallKind::Instance
            && declaring_family(&call.declaring_type)
            && call.arg_target_types.len() == arg_count => Some(call.arg_target_types.clone()),
        Some(_) => None,
        None if arg_count == 0 => Some(Vec::new()),
        None => args.and_then(|args|inferred_argument_java_types_with_facts(args,facts,external_index,types,None)),
    };
    let actual_types = selected_types.as_deref().unwrap_or(&[]);
    // Explicit provider replacements keep their own dispatch and ABI. This
    // guard owns only the current default native operation.
    if !crate::native_operation_backend::default_member(owner,name,arg_count,actual_types,facts) { return None; }
    let element = if byte { PrimitiveType::Byte } else { PrimitiveType::Char };
    let recipe = match (name,actual_types) {
        ("get",[]) if arg_count == 0 => Some((if byte {"JavaNioByteBuffer::get"} else {"CharBuffer::get"},
            Vec::new(),Vec::new(),true)),
        ("get",[JavaType::Primitive(PrimitiveType::Int)]) => Some((if byte {"JavaNioByteBuffer::get_at"} else {"CharBuffer::get_index"},
            vec![TypePattern::exact("int")],vec![FacadeSlot::Owned],false)),
        ("put",[JavaType::Primitive(actual)]) if *actual == element => Some((if byte {"JavaNioByteBuffer::put"} else {"CharBuffer::put_char"},
            vec![TypePattern::exact(if byte {"byte"} else {"char"})],vec![FacadeSlot::Owned],true)),
        ("get",[actual]) if byte && matches!(crate::types::without_nullable(actual),JavaType::Array(element)
            if **element == JavaType::Primitive(PrimitiveType::Byte)) => Some(("JavaNioByteBuffer::get_array",
                vec![TypePattern::exact("byte[]")],vec![FacadeSlot::Optional(Box::new(FacadeSlot::Borrowed))],true)),
        ("get", [actual, JavaType::Primitive(PrimitiveType::Int), JavaType::Primitive(PrimitiveType::Int)])
            if byte && matches!(crate::types::without_nullable(actual), JavaType::Array(element)
                if **element == JavaType::Primitive(PrimitiveType::Byte)) =>
            Some(("JavaNioByteBuffer::get_array_range",
                vec![TypePattern::exact("byte[]"), TypePattern::exact("int"), TypePattern::exact("int")],
                vec![FacadeSlot::Optional(Box::new(FacadeSlot::Borrowed)), FacadeSlot::Owned, FacadeSlot::Owned],
                true)),
        _ => None,
    };
    if selected_types.is_some()
        && let Some((path,patterns,slots,mutates_receiver)) = recipe
        && resolved.is_none_or(|call| call.rust_name == name || path.rsplit("::").next() == Some(call.rust_name.as_str()))
        && let Some(abi) = facts.facade_abi_for_external_call(owner,name,arg_count,actual_types)
        && abi.provenance == FactProvenance::BuiltinExternalModel
        && abi.key.kind() == crate::facts::CallableKind::Method
        && declaring_family(abi.key.owner_type()) && abi.key.member_name() == name
        && matches!(abi.key.staticness(),Staticness::Instance | Staticness::Unknown)
        && abi.key.params() == patterns && abi.rust_path == path
        && abi.receiver == ReceiverAbi::BorrowedSelf && abi.args == slots
        && abi.return_slot == FacadeSlot::Owned && abi.result == ResultAbi::ResultWrapped
        && abi.borrow_source.is_none() && abi.borrowed_return_recovery.is_none()
    {
        return Some(CallTargetPlan::ExternalFacadeReceiver {
            receiver, rust_path:abi.rust_path.clone(), receiver_abi:abi.receiver, result_abi:abi.result,
            mutates_receiver, noop_facade_method_call:false, receiver_type:owner.clone(),
            method_name:name.into(),arg_count,
        });
    }
    Some(CallTargetPlan::NativeJavaInstance { receiver, method: NativeJavaInstanceMethod::UnsupportedBufferOperation })
}

// Unit-only compatibility entry; production reuses the surrounding immutable
// lookup index instead of rebuilding it for every scalar buffer operation.
#[cfg(test)]
fn native_buffer_operation_plan<'a>(receiver: &'a Expr, name: &str, arg_count: usize,
    args: Option<&[Expr]>, resolved: Option<&ResolvedCall>, facts: &FactSet, types: &TypeEnv,
) -> Option<CallTargetPlan<'a>> {
    native_buffer_operation_plan_with_index(receiver,name,arg_count,args,resolved,facts,&facts.external_lookup_index(),types)
}

fn plan_native_java_receiver_call<'a>(
    receiver: &'a Expr,
    name: &str,
    arg_count: usize,
    resolved: Option<&ResolvedCall>,
    types: &TypeEnv,
    facts: &FactSet,
) -> Option<CallTargetPlan<'a>> {
    // Nullability can render a source reference as Optional<Source>. The
    // selected Java declaration still owns get/isPresent/toString; this
    // physical carrier is not evidence of a java.util.Optional invocation.
    if resolved
        .is_some_and(|call| java_type_owner_is_parsed_source(&call.declaring_type, types, facts))
    {
        return None;
    }
    let receiver_ty = infer_expr_type(receiver, types);
    // A declared JDK Optional owns its get/isPresent/orElse operations even
    // when its payload is a parsed source class. Payload emission ownership
    // must not turn Optional<T>.get into a method call on T.
    if receiver_source_type_name(receiver, types)
        .or_else(|| java_type_name(&receiver_ty))
        .is_some_and(|owner| !java_type_owner_is_parsed_source(owner, types, facts))
        && let Some(method) =
            native_optional_receiver_method(receiver, &receiver_ty, name, arg_count, types, facts)
    {
        return Some(CallTargetPlan::NativeJavaInstance { receiver, method });
    }
    let element = crate::types::optional_element_type(&receiver_ty);
    if [&receiver_ty, element.as_ref().unwrap_or(&receiver_ty)]
        .into_iter()
        .any(|ty| {
            matches!(ty, JavaType::Named { name, .. } | JavaType::Unknown(name)
            if java_type_owner_is_parsed_source(name, types, facts))
        })
    {
        return None;
    }
    if let Some(method) =
        native_optional_receiver_method(receiver, &receiver_ty, name, arg_count, types, facts)
    {
        return Some(CallTargetPlan::NativeJavaInstance { receiver, method });
    }
    let effective_receiver_ty =
        crate::types::optional_element_type(&receiver_ty).unwrap_or(receiver_ty);
    if let Some(method) = reference_stream_close_operation(receiver, name, arg_count, resolved, types, facts) {
        return Some(CallTargetPlan::NativeJavaInstance { receiver, method });
    }
    // These checked adapters are owned only by the selected standard JDK
    // carrier, including its inherited BaseStream member. A familiar leaf or
    // a logical type parameter cannot authorize the native runtime recipe.
    if let JavaType::Named { name: owner, .. } = &effective_receiver_ty
        && !types.is_type_parameter_name(owner)
        && !types.is_type_parameter_name(owner.split('.').next().unwrap_or(owner))
        && !types.local_type_prefix_blocks(owner.split('.').next().unwrap_or(owner))
        && matches!(owner.as_str(), "Stream" | "java.util.stream.Stream" | "Iterator" | "java.util.Iterator")
    {
        let backend = |owners: &[&str], member: &str| owners.iter().all(|owner|
            crate::native_operation_backend::default_owner(owner, facts)
                && crate::native_operation_backend::default_member(owner, member, 0, &[], facts));
        let selected_owner = types.static_type_alias(owner).unwrap_or(owner);
        let declared_by = |owners: &[&str]| resolved.is_none_or(|call|
            call.kind == CallKind::Instance && owners.contains(&call.declaring_type.as_str()));
        let method = match (selected_owner, name, arg_count) {
            ("Stream" | "java.util.stream.Stream", "iterator", 0)
                if declared_by(&["Stream", "java.util.stream.Stream", "BaseStream", "java.util.stream.BaseStream"])
                    && native_reference_stream_operation_backend("iterator", &[], facts)
                    && backend(&["Stream", "java.util.stream.Stream", "BaseStream", "java.util.stream.BaseStream"], "iterator") =>
                Some(NativeJavaInstanceMethod::StreamIterator),
            ("Iterator" | "java.util.Iterator", "hasNext" | "has_next", 0)
                if declared_by(&["Iterator", "java.util.Iterator"])
                    && backend(&["Iterator", "java.util.Iterator"], name) =>
                Some(NativeJavaInstanceMethod::IteratorHasNext),
            ("Iterator" | "java.util.Iterator", "next", 0)
                if declared_by(&["Iterator", "java.util.Iterator"])
                    && backend(&["Iterator", "java.util.Iterator"], name) =>
                Some(NativeJavaInstanceMethod::IteratorNext),
            _ => None,
        };
        if let Some(method) = method {
            return Some(CallTargetPlan::NativeJavaInstance { receiver, method });
        }
    }
    if let JavaType::Named { name: owner, .. } = &effective_receiver_ty
        && (crate::stdlib::canonical_external_receiver_type_key(owner) == "Stream"
            || PrimitiveStreamKind::for_owner(owner).is_some())
    {
        let method = match (name, arg_count) {
            ("limit", 1) => Some(NativeJavaInstanceMethod::StreamLimit),
            ("sequential", 0) => Some(NativeJavaInstanceMethod::StreamSequential),
            ("close", 0) => Some(NativeJavaInstanceMethod::StreamClose),
            _ => None,
        };
        if let Some(method) = method {
            return Some(CallTargetPlan::NativeJavaInstance { receiver, method });
        }
    }
    if crate::effective_facts::EffectiveFacts::new(facts).native_jdk_string_owner(&effective_receiver_ty).is_some()
        && let Some(method) = native_java_string_instance_method(name, arg_count)
    {
        return Some(CallTargetPlan::NativeJavaInstance { receiver, method });
    }
    if matches!(name, "charValue" | "char_value") && arg_count == 0
        && crate::java_character_reference_plan::selected(&effective_receiver_ty, types, facts)
        && crate::java_character_reference_plan::member_backend(name, &[], facts)
    {
        return Some(CallTargetPlan::NativeJavaInstance { receiver, method: NativeJavaInstanceMethod::CharacterCharValue });
    }
    let method = match (&effective_receiver_ty, name) {
        (JavaType::Named { name: owner, .. }, "name")
            if arg_count == 0
                && crate::stdlib::canonical_external_receiver_type_key(owner) == "Enum"
                && !crate::effective_facts::EffectiveFacts::new(facts)
                    .parsed_source_controls_native_carrier(&effective_receiver_ty) =>
        {
            NativeJavaInstanceMethod::EnumName
        }
        (JavaType::Named { name, .. } | JavaType::Unknown(name), "toString" | "to_string")
            if arg_count == 0 && platform_type_has_direct_object_to_string(name) =>
        {
            NativeJavaInstanceMethod::ObjectToString
        }
        (JavaType::Named { name, .. }, "get") if arg_count == 1 && is_bitset_receiver(name) => {
            NativeJavaInstanceMethod::BitSetGet
        }
        (JavaType::Named { name, .. }, "exists") if arg_count == 0 && is_file_receiver(name) => {
            NativeJavaInstanceMethod::FileExists
        }
        (JavaType::Named { name, .. }, "ready") if arg_count == 0 && is_reader_receiver(name) => {
            NativeJavaInstanceMethod::ReaderReady
        }
        (JavaType::Named { name, .. }, "readLine" | "read_line")
            if arg_count == 0 && is_reader_receiver(name) =>
        {
            NativeJavaInstanceMethod::ReaderReadLine
        }
        (JavaType::Primitive(source), "byteValue" | "byte_value") if arg_count == 0 => {
            NativeJavaInstanceMethod::PrimitiveNumberValue {
                source: Some(*source),
                target: PrimitiveType::Byte,
            }
        }
        (JavaType::Primitive(source), "shortValue" | "short_value") if arg_count == 0 => {
            NativeJavaInstanceMethod::PrimitiveNumberValue {
                source: Some(*source),
                target: PrimitiveType::Short,
            }
        }
        (JavaType::Primitive(source), "charValue" | "char_value") if arg_count == 0 => {
            NativeJavaInstanceMethod::PrimitiveNumberValue {
                source: Some(*source),
                target: PrimitiveType::Char,
            }
        }
        (JavaType::Primitive(source), "intValue" | "int_value") if arg_count == 0 => {
            NativeJavaInstanceMethod::PrimitiveNumberValue {
                source: Some(*source),
                target: PrimitiveType::Int,
            }
        }
        (JavaType::Primitive(source), "longValue" | "long_value") if arg_count == 0 => {
            NativeJavaInstanceMethod::PrimitiveNumberValue {
                source: Some(*source),
                target: PrimitiveType::Long,
            }
        }
        (JavaType::Primitive(source), "floatValue" | "float_value") if arg_count == 0 => {
            NativeJavaInstanceMethod::PrimitiveNumberValue {
                source: Some(*source),
                target: PrimitiveType::Float,
            }
        }
        (JavaType::Primitive(source), "doubleValue" | "double_value") if arg_count == 0 => {
            NativeJavaInstanceMethod::PrimitiveNumberValue {
                source: Some(*source),
                target: PrimitiveType::Double,
            }
        }
        (JavaType::Primitive(source), "hashCode" | "hash_code") if arg_count == 0 => {
            NativeJavaInstanceMethod::PrimitiveHashCode { source: *source }
        }
        (JavaType::Primitive(source), "compareTo" | "compare_to") if arg_count == 1 => {
            NativeJavaInstanceMethod::PrimitiveCompareTo { source: *source }
        }
        (JavaType::Named { name, .. } | JavaType::Unknown(name), method)
            if arg_count == 0
                && !matches!(name.as_str(), "Character" | "java.lang.Character")
                && crate::stdlib::boxed_primitive_type(name.rsplit('.').next().unwrap_or(name))
                    .is_some()
                && primitive_value_method_target(method).is_some() =>
        {
            let source =
                crate::stdlib::boxed_primitive_type(name.rsplit('.').next().unwrap_or(name));
            NativeJavaInstanceMethod::PrimitiveNumberValue {
                source,
                target: primitive_value_method_target(method)
                    .expect("checked primitive value method target"),
            }
        }
        (JavaType::Named { name, .. } | JavaType::Unknown(name), "hashCode" | "hash_code")
            if arg_count == 0
                && crate::stdlib::boxed_primitive_type(name.rsplit('.').next().unwrap_or(name))
                    .is_some() =>
        {
            NativeJavaInstanceMethod::PrimitiveHashCode {
                source: crate::stdlib::boxed_primitive_type(
                    name.rsplit('.').next().unwrap_or(name),
                )
                .expect("checked boxed primitive hashCode owner"),
            }
        }
        (JavaType::Named { name, .. } | JavaType::Unknown(name), "compareTo" | "compare_to")
            if arg_count == 1
                && !name.contains('$')
                && (crate::stdlib::boxed_primitive_type(name).is_some()
                    || name.strip_prefix("java.lang.").and_then(crate::stdlib::boxed_primitive_type).is_some())
                && EffectiveFacts::new(facts).allows_platform_hierarchy_fallback(name) =>
        {
            let source = crate::stdlib::boxed_primitive_type(name.strip_prefix("java.lang.").unwrap_or(name))
                .expect("selected native boxed primitive compareTo owner");
            if crate::java_number_plan::numeric_wrapper_rust_name(source).is_some() {
                NativeJavaInstanceMethod::BoxedPrimitiveCompareTo { source }
            } else { NativeJavaInstanceMethod::PrimitiveCompareTo { source } }
        }
        (JavaType::Named { name, .. }, "format")
            if arg_count == 1 && is_message_format_receiver(name) =>
        {
            NativeJavaInstanceMethod::MessageFormatFormat
        }
        (JavaType::Named { name, .. }, "format") if arg_count == 1 && is_format_receiver(name) => {
            NativeJavaInstanceMethod::DecimalFormatFormat
        }
        (_, "equals")
            if arg_count == 1
                && crate::shape_projection::java_type_is_erased_object_storage(
                    &effective_receiver_ty,
                )
                && !crate::effective_facts::EffectiveFacts::new(facts)
                    .parsed_source_controls_native_carrier(&effective_receiver_ty) =>
        {
            NativeJavaInstanceMethod::VirtualObjectEquals
        }
        (_, "equals") if arg_count == 1 => NativeJavaInstanceMethod::Equals,
        _ => return None,
    };
    Some(CallTargetPlan::NativeJavaInstance { receiver, method })
}

fn platform_type_has_direct_object_to_string(type_name: &str) -> bool {
    let canonical = crate::stdlib::canonical_external_receiver_type_key(type_name);
    let simple = canonical.rsplit('.').next().unwrap_or(&canonical);
    crate::stdlib::platform_type_has_erased_display_support(simple)
}

fn native_optional_receiver_method(
    _receiver: &Expr,
    receiver_ty: &JavaType,
    name: &str,
    arg_count: usize,
    _types: &TypeEnv,
    facts: &FactSet,
) -> Option<NativeJavaInstanceMethod> {
    let required = crate::types::without_nullable(receiver_ty);
    let payload = crate::stdlib::canonical_native_optional_payload_type(required, facts)?;
    let JavaType::Named { name: owner, .. } = required else { return None; };
    match (name, arg_count) {
        (_, 0) if crate::stdlib::primitive_optional_get_payload(owner, name).is_some() => {
            Some(NativeJavaInstanceMethod::OptionalGet)
        }
        ("isPresent" | "is_present", 0) => Some(NativeJavaInstanceMethod::OptionalIsPresent),
        ("get", 0) if owner == "java.util.Optional" => Some(NativeJavaInstanceMethod::OptionalGet),
        ("orElse" | "or_else", 1) => {
            let _ = payload;
            Some(NativeJavaInstanceMethod::OptionalOrElse)
        }
        _ => None,
    }
}

fn plan_resolved_native_java_receiver_call<'a>(
    receiver: &'a Expr,
    name: &str,
    arg_count: usize,
    resolved: Option<&ResolvedCall>,
    types: &TypeEnv,
    facts: &FactSet,
) -> Option<CallTargetPlan<'a>> {
    let call = resolved?;
    if java_type_owner_is_parsed_source(&call.declaring_type, types, facts) {
        return None;
    }
    if call.kind != CallKind::Instance || !is_string_receiver(&call.declaring_type) {
        return None;
    }
    let receiver_ty = infer_expr_type(receiver, types);
    let receiver_ty = crate::types::nullable_element_type(&receiver_ty).unwrap_or(receiver_ty);
    crate::effective_facts::EffectiveFacts::new(facts).native_jdk_string_owner(&receiver_ty)?;
    let method = native_java_string_instance_method(name, arg_count)?;
    Some(CallTargetPlan::NativeJavaInstance { receiver, method })
}

pub(crate) fn native_java_string_instance_method(
    name: &str,
    arg_count: usize,
) -> Option<NativeJavaInstanceMethod> {
    Some(match (name, arg_count) {
        ("length", 0) => NativeJavaInstanceMethod::StringLen,
        ("isEmpty", 0) => NativeJavaInstanceMethod::StringIsEmpty,
        ("trim", 0) => NativeJavaInstanceMethod::StringTrim,
        ("toLowerCase", 0) => NativeJavaInstanceMethod::StringToLowercase,
        ("toUpperCase", 0) => NativeJavaInstanceMethod::StringToUppercase,
        ("toString", 0) => NativeJavaInstanceMethod::StringToString,
        ("contains", 1) => NativeJavaInstanceMethod::StringContains,
        ("startsWith", 1) => NativeJavaInstanceMethod::StringStartsWith,
        ("endsWith", 1) => NativeJavaInstanceMethod::StringEndsWith,
        ("replace", 2) => NativeJavaInstanceMethod::StringReplace,
        ("replaceFirst" | "replace_first", 2) => NativeJavaInstanceMethod::StringReplaceFirst,
        ("replaceAll" | "replace_all", 2) => NativeJavaInstanceMethod::StringReplaceAll,
        ("matches", 1) => NativeJavaInstanceMethod::StringMatches,
        ("split", 1 | 2) => NativeJavaInstanceMethod::StringSplit,
        ("substring", 1 | 2) => NativeJavaInstanceMethod::StringSubstring,
        ("toCharArray" | "to_char_array", 0) => NativeJavaInstanceMethod::StringToCharArray,
        ("hashCode" | "hash_code", 0) => NativeJavaInstanceMethod::StringHashCode,
        ("getBytes" | "get_bytes", 0) => NativeJavaInstanceMethod::StringGetBytes,
        ("getBytes" | "get_bytes", 1) => NativeJavaInstanceMethod::StringGetBytesWithCharset,
        ("indexOf" | "index_of", 1 | 2) => NativeJavaInstanceMethod::StringIndexOf,
        ("lastIndexOf" | "last_index_of", 1 | 2) => NativeJavaInstanceMethod::StringLastIndexOf,
        ("charAt" | "char_at", 1) => NativeJavaInstanceMethod::StringCharAt,
        ("compareTo" | "compare_to", 1) => NativeJavaInstanceMethod::StringCompareTo,
        ("compareToIgnoreCase" | "compare_to_ignore_case", 1) => {
            NativeJavaInstanceMethod::StringCompareToIgnoreCase
        }
        ("equalsIgnoreCase" | "equals_ignore_case", 1) => {
            NativeJavaInstanceMethod::StringEqualsIgnoreCase
        }
        _ => return None,
    })
}

pub(crate) fn native_java_instance_receiver_type_hint(
    name: &str,
    arg_count: usize,
) -> Option<JavaType> {
    native_java_string_instance_method(name, arg_count).map(|_| JavaType::String)
}

/// Select the real JDK Integer instance operation for an unbound reference.
/// Namespace selection and backend policy remain separate from Rust spelling.
pub(crate) fn native_boxed_compare_method_reference(
    target: &str, method: &str, types: &TypeEnv, facts: &FactSet,
) -> Option<NativeJavaInstanceMethod> {
    if !matches!(method, "compareTo" | "compare_to") { return None; }
    let owner = native_static_namespace_owner(target, types, "Integer")?;
    if !matches!(owner, "Integer" | "java.lang.Integer")
        || java_type_owner_is_parsed_source(owner, types, facts)
        || !native_static_default_backend(owner, "Integer", method, 1, facts)
    { return None; }
    Some(NativeJavaInstanceMethod::PrimitiveCompareTo { source: PrimitiveType::Int })
}

pub(crate) fn native_java_unbound_method_reference_receiver_type(target: &str) -> Option<JavaType> {
    match crate::stdlib::canonical_external_receiver_type_key(target).as_str() {
        "String" => Some(JavaType::String),
        "Integer" => Some(JavaType::Named {
            name: "Integer".to_string(),
            args: Vec::new(),
        }),
        "Double" => Some(JavaType::Named {
            name: "Double".to_string(),
            args: Vec::new(),
        }),
        "Float" => Some(JavaType::Named {
            name: "Float".to_string(),
            args: Vec::new(),
        }),
        _ => None,
    }
}

fn is_string_receiver(name: &str) -> bool {
    matches!(name, "String" | "java.lang.String")
}

fn primitive_value_method_target(method: &str) -> Option<PrimitiveType> {
    match method {
        "byteValue" | "byte_value" => Some(PrimitiveType::Byte),
        "shortValue" | "short_value" => Some(PrimitiveType::Short),
        "charValue" | "char_value" => Some(PrimitiveType::Char),
        "intValue" | "int_value" => Some(PrimitiveType::Int),
        "longValue" | "long_value" => Some(PrimitiveType::Long),
        "floatValue" | "float_value" => Some(PrimitiveType::Float),
        "doubleValue" | "double_value" => Some(PrimitiveType::Double),
        _ => None,
    }
}

fn is_format_receiver(name: &str) -> bool {
    matches!(
        crate::stdlib::canonical_external_receiver_type_key(name)
            .rsplit('.')
            .next()
            .unwrap_or(name),
        "DecimalFormat" | "NumberFormat" | "DateFormat" | "MessageFormat" | "Format"
    )
}

fn is_message_format_receiver(name: &str) -> bool {
    matches!(
        crate::stdlib::canonical_external_receiver_type_key(name)
            .rsplit('.')
            .next()
            .unwrap_or(name),
        "MessageFormat"
    )
}

fn is_file_receiver(name: &str) -> bool {
    matches!(
        crate::stdlib::canonical_external_receiver_type_key(name)
            .rsplit('.')
            .next()
            .unwrap_or(name),
        "File"
    )
}

fn is_bitset_receiver(name: &str) -> bool {
    matches!(
        crate::stdlib::canonical_external_receiver_type_key(name)
            .rsplit('.')
            .next()
            .unwrap_or(name),
        "BitSet"
    )
}

fn is_reader_receiver(name: &str) -> bool {
    matches!(
        crate::stdlib::canonical_external_receiver_type_key(name)
            .rsplit('.')
            .next()
            .unwrap_or(name),
        "Reader" | "BufferedReader" | "InputStreamReader"
    )
}



#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NativeQueueReceiverKind {
    Queue,
    Deque,
    PriorityQueue,
    ArrayDeque,
    ArrayBlockingQueue,
    LinkedList,
}

impl NativeQueueReceiverKind {
    fn from_simple_name(name: &str) -> Option<Self> {
        match name {
            "Queue" => Some(Self::Queue),
            "Deque" => Some(Self::Deque),
            "PriorityQueue" => Some(Self::PriorityQueue),
            "ArrayDeque" => Some(Self::ArrayDeque),
            "ArrayBlockingQueue" => Some(Self::ArrayBlockingQueue),
            "LinkedList" => Some(Self::LinkedList),
            _ => None,
        }
    }

    fn offer_always_inserts(self) -> bool {
        matches!(self, Self::ArrayDeque | Self::LinkedList)
    }
}

fn native_queue_receiver_kind(ty: &JavaType) -> Option<NativeQueueReceiverKind> {
    let (JavaType::Named { name, .. } | JavaType::Unknown(name)) = ty else {
        return None;
    };
    crate::stdlib::canonical_external_receiver_type_key(name)
        .rsplit('.')
        .next()
        .and_then(NativeQueueReceiverKind::from_simple_name)
}

fn native_deque_insert_method(
    ty: &JavaType,
    name: &str,
    arity: usize,
) -> Option<NativeCollectionMethod> {
    if arity != 1
        || !matches!(
            native_queue_receiver_kind(ty),
            Some(
                NativeQueueReceiverKind::Deque
                    | NativeQueueReceiverKind::ArrayDeque
                    | NativeQueueReceiverKind::LinkedList
            )
        )
    {
        return None;
    }
    let (front, returns_bool) = match name {
        "push" | "addFirst" | "add_first" => (true, false),
        "addLast" | "add_last" => (false, false),
        "offerFirst" | "offer_first" => (true, true),
        "offerLast" | "offer_last" => (false, true),
        _ => return None,
    };
    Some(NativeCollectionMethod::QueueInsert {
        front,
        returns_bool,
    })
}

fn is_queue_head_read_method(name: &str) -> bool {
    matches!(name, "element" | "getFirst" | "get_first")
}

fn is_queue_tail_read_method(name: &str) -> bool {
    matches!(name, "getLast" | "get_last")
}

fn is_queue_head_peek_method(name: &str) -> bool {
    matches!(name, "peek" | "peekFirst" | "peek_first")
}

fn is_queue_head_poll_method(name: &str) -> bool {
    matches!(name, "poll" | "pollFirst" | "poll_first")
}

fn is_queue_head_remove_method(name: &str) -> bool {
    matches!(name, "remove" | "removeFirst" | "remove_first" | "pop")
}

fn is_queue_tail_remove_method(name: &str) -> bool {
    matches!(name, "removeLast" | "remove_last")
}

/// Distinguish Java null from a semantic Optional object's empty carrier.
pub(crate) fn checked_identity_argument_has_null_carrier(
    actual: &RustSlotShape,
    resolved: Option<&ResolvedCall>,
) -> bool {
    let _ = resolved;
    crate::types::nullable_element_type(&actual.java_ty).is_some()
}

/// Recover the source through the same guarded call plan used by lowering.
/// Source lookalikes and shadowed owners still win.
pub(crate) fn checked_identity_source_argument<'a>(
    expr: &'a Expr,
    types: &TypeEnv,
    facts: &FactSet,
) -> Option<&'a Expr> {
    let Expr::Call {
        receiver,
        name,
        args,
        resolved,
        ..
    } = expr
    else {
        return None;
    };
    // Reject unrelated calls before doing owner/fact lookup on hot flow paths.
    if !matches!(name.as_str(), "requireNonNull" | "require_non_null") {
        return None;
    }
    let target = plan_native_java_static_call(
        receiver.as_deref(),
        name,
        args.len(),
        Some(args),
        facts,
        types,
        resolved.as_ref(),
    )?;
    args.get(target.checked_identity_argument_index()?)
}

/// Use the ordinary native static-owner proof, including unresolved standard
/// calls, aliases and source/value shadowing. Analyses must not require a
/// resolver record when lowering can already select this platform boundary.
pub(crate) fn native_objects_equals_operands<'a>(
    expr: &'a Expr,
    types: &TypeEnv,
    facts: &FactSet,
) -> Option<(&'a Expr, &'a Expr)> {
    let Expr::Call {
        receiver,
        name,
        args,
        resolved,
        ..
    } = expr
    else {
        return None;
    };
    if name != "equals" || args.len() != 2 {
        return None;
    }
    matches!(
        plan_native_java_static_call(
            receiver.as_deref(),
            name,
            args.len(),
            Some(args),
            facts,
            types,
            resolved.as_ref()
        ),
        Some(CallTargetPlan::NativeJavaStatic {
            method: NativeJavaStaticMethod::ObjectsEquals
        })
    )
    .then(|| (&args[0], &args[1]))
}

// This helper consumes an independently proved Java TYPE owner. It never
// resolves a written qualifier or grants execution from a familiar leaf name.
fn native_class_for_name_operation<'a>(
    owner:&str,name:&str,args:&'a[Expr],resolved:Option<&ResolvedCall>,types:&TypeEnv,facts:&FactSet,
)->Option<CallTargetPlan<'a>> {
    if !crate::native_reflection_provider::selected_class(owner,facts)
        || crate::native_reflection_provider::operation(owner,name,args.len(),facts)!=Some(crate::native_reflection_provider::Operation::ForName)
        || global_native_member_override(facts,name,args.len())
    {return None;}
    let [argument]=args else{return None;};
    let actual=infer_expr_type(argument,types);
    if !crate::native_reflection_provider::for_name_argument(&actual,facts){return None;}
    if resolved.is_some_and(|call| call.kind!=CallKind::Static || !call.invocation_is_consistent()
        || !matches!(call.declaring_type.as_str(),"Class"|"java.lang.Class")
        || java_type_owner_is_parsed_source(&call.declaring_type,types,facts)
        || call.arg_target_types.len()!=1
        || EffectiveFacts::new(facts).native_jdk_string_owner(crate::types::without_nullable(&call.arg_target_types[0])).is_none())
    {return None;}
    let abi=facts.facade_abi_for_external_call(owner,name,1,&[actual])?;
    if abi.provenance!=crate::facts::FactProvenance::BuiltinExternalModel
        || abi.rust_path!="JavaClass::<()>::for_native_name_result"
        || abi.receiver!=ReceiverAbi::AssociatedFunction
        || abi.args!=[FacadeSlot::Optional(Box::new(FacadeSlot::Owned))]
        || abi.result!=ResultAbi::ResultWrapped
    {return None;}
    Some(CallTargetPlan::NativeJavaStatic {method:NativeJavaStaticMethod::ClassForName})
}

fn is_stock_math_random_owner(owner: &str) -> bool {
    matches!(owner, "Math" | "java.lang.Math")
}

pub(crate) fn math_random_call_agrees(
    target: &CallTargetPlan<'_>,
    resolved: Option<&ResolvedCall>,
    types: &TypeEnv,
    facts: &FactSet,
) -> bool {
    !matches!(target, CallTargetPlan::NativeJavaStatic { method: NativeJavaStaticMethod::MathRandom })
        || resolved.is_none_or(|call| {
            call.kind == CallKind::Static
                && call.invocation_is_consistent()
                && is_stock_math_random_owner(&call.declaring_type)
                && !java_type_owner_is_parsed_source(&call.declaring_type, types, facts)
                && call.arg_target_types.is_empty()
                && call.return_type == JavaType::Primitive(PrimitiveType::Double)
                && call.invocation.as_ref().is_none_or(|invocation| invocation.declaration.java_name == "random")
        })
}

pub(crate) fn floating_classification_call_agrees(
    target: &CallTargetPlan<'_>,
    resolved: Option<&ResolvedCall>,
    types: &TypeEnv,
    facts: &FactSet,
) -> bool {
    let CallTargetPlan::NativeJavaStatic {
        method: NativeJavaStaticMethod::FloatingClassification { predicate, primitive },
    } = target else {
        return true;
    };
    let simple = if *primitive == PrimitiveType::Float { "Float" } else { "Double" };
    let java_name = if *predicate == "is_finite" { "isFinite" } else { "isInfinite" };
    resolved.is_none_or(|call| {
        call.kind == CallKind::Static
            && call.invocation_is_consistent()
            && native_static_owner_matches(&call.declaring_type, simple)
            && !java_type_owner_is_parsed_source(&call.declaring_type, types, facts)
            && call.arg_target_types == [JavaType::Primitive(*primitive)]
            && call.return_type == JavaType::Primitive(PrimitiveType::Boolean)
            && call.invocation.as_ref().is_none_or(|invocation| invocation.declaration.java_name == java_name)
    })
}

fn plan_native_java_static_call<'a>(
    receiver: Option<&'a Expr>,
    name: &str,
    _arg_count: usize,
    args: Option<&'a [Expr]>,
    facts: &FactSet,
    types: &TypeEnv,
    resolved: Option<&ResolvedCall>,
) -> Option<CallTargetPlan<'a>> {
    if resolved.is_some_and(|call|types.scoped_type_prefix_bindings().is_some_and(|scope|scope.committed_source_static_call(call))){return None;}
    if name == "digit"
        && resolved.is_some_and(|call| call.kind != CallKind::Static
            || !call.invocation_is_consistent()
            || !matches!(call.declaring_type.as_str(), "Character" | "java.lang.Character")
            || call.arg_target_types != [JavaType::Primitive(PrimitiveType::Char), JavaType::Primitive(PrimitiveType::Int)]
            || call.return_type != JavaType::Primitive(PrimitiveType::Int)
            || call.invocation.as_ref().is_some_and(|invocation|
                invocation.declaration.java_name != "digit"))
    { return None; }
    if matches!(name, "isJavaIdentifierPart" | "is_java_identifier_part")
        && resolved.is_some_and(|call| call.kind != CallKind::Static
            || !call.invocation_is_consistent()
            || !matches!(call.declaring_type.as_str(), "Character" | "java.lang.Character")
            || call.arg_target_types != [JavaType::Primitive(PrimitiveType::Char)]
            || call.return_type != JavaType::Primitive(PrimitiveType::Boolean)
            || call.invocation.as_ref().is_some_and(|invocation|
                invocation.declaration.java_name != "isJavaIdentifierPart"))
    { return None; }
    if matches!(name,"currentTimeMillis"|"current_time_millis")
        && resolved.is_some_and(|call|call.kind!=CallKind::Static||!call.invocation_is_consistent()
            || !matches!(call.declaring_type.as_str(),"System"|"java.lang.System")
            || !call.arg_target_types.is_empty()
            || java_type_owner_is_parsed_source(&call.declaring_type,types,facts))
    {return None;}
    if matches!(name,"forName"|"for_name")
        && native_utility_static_owner(receiver,resolved,types,facts,"Class").is_some()
        && let Some(target)=native_class_for_name_operation("java.lang.Class",name,args?,resolved,types,facts)
    {return Some(target);}
    let qualified_owner;
    let receiver_name = match receiver? {
        Expr::Var(name, _) => name.as_str(),
        expr @ Expr::FieldAccess(..) => {
            qualified_owner = static_owner_expr_java_type_name(expr, types)?;
            let key = crate::stdlib::canonical_external_receiver_type_key(&qualified_owner);
            let key = crate::javalibs::native_java_static_owner_alias(&key).unwrap_or(&key);
            let key = key.rsplit('.').next().unwrap_or(key);
            if !native_static_owner_qualified_names(key).contains(&qualified_owner.as_str()) {
                return None;
            }
            // An explicitly qualified platform owner cannot be shadowed by
            // a same-named source declaration in another package.
            return plan_native_java_static_owner_call_with_facts(&qualified_owner, name, args, types, facts)
                .filter(|target| character_intrinsic_call_agrees(target, resolved)
                    && math_random_call_agrees(target, resolved, types, facts)
                    && floating_classification_call_agrees(target, resolved, types, facts));
        }
        _ => return None,
    };
    if java_type_owner_is_parsed_source(receiver_name, types, facts) {
        return None;
    }
    if !receiver_is_native_static_owner(receiver_name, types) {
        return None;
    }
    let receiver_key = crate::stdlib::canonical_external_receiver_type_key(receiver_name);
    let receiver_key =
        crate::javalibs::native_java_static_owner_alias(&receiver_key).unwrap_or(&receiver_key);
    let unbound_lowercase_string_format = receiver_name == "string"
        && receiver_key == "String"
        && name == "format"
        && types.local_type(receiver_name).is_none()
        && types.field_type(receiver_name).is_none()
        && types.static_type_alias(receiver_name).is_none();
    let imported_lowercase_native_owner = types
        .static_type_alias(receiver_name)
        .is_some_and(|alias| native_static_owner_qualified_names(receiver_key).contains(&alias))
        && types.local_type(receiver_name).is_none()
        && types.field_type(receiver_name).is_none();
    if unqualified_lowercase_native_static_owner_alias(receiver_name, receiver_key)
        && !unbound_lowercase_string_format
        && !imported_lowercase_native_owner
    {
        return None;
    }
    let receiver_simple = receiver_key.rsplit('.').next().unwrap_or(receiver_key);
    if resolved_static_owner_shadows_native_owner(resolved, receiver_name, receiver_simple, types, facts)
        || static_type_alias_shadows_native_owner(receiver_name, receiver_simple, types)
    {
        return None;
    }
    plan_native_java_static_owner_call_with_facts(receiver_name, name, args, types, facts)
        .filter(|target| character_intrinsic_call_agrees(target, resolved)
                    && math_random_call_agrees(target, resolved, types, facts)
                    && floating_classification_call_agrees(target, resolved, types, facts))
}

fn unqualified_lowercase_native_static_owner_alias(
    receiver_name: &str,
    receiver_key: &str,
) -> bool {
    receiver_name != receiver_key
        && !receiver_name.contains('.')
        && receiver_name
            .chars()
            .next()
            .is_some_and(|ch| ch.is_ascii_lowercase())
}

pub(crate) fn implicit_java_lang_static_owner_is_unshadowed(
    receiver_name: &str,
    receiver_key: &str,
    types: &TypeEnv,
) -> bool {
    types.local_type(receiver_name).is_none()
        && types.field_type(receiver_name).is_none()
        && types
            .static_type_alias(receiver_name)
            .is_none_or(|alias| native_static_owner_matches(alias, receiver_key))
        && native_static_owner_qualified_names(receiver_key)
            .iter()
            .any(|qualified| qualified.starts_with("java.lang."))
}

/// A lexical value binding plus a selected source declaration outranks a
/// platform utility's familiar spelling, including after later retargeting.
pub(crate) fn resolved_source_static_value_receiver(
    receiver_name: &str,
    resolved: Option<&ResolvedCall>,
    types: &TypeEnv,
    facts: &FactSet,
) -> bool {
    let Some(call) = resolved.filter(|call| call.kind == CallKind::Static) else {
        return false;
    };
    // A selected source static declaration reached through a bound value is
    // stronger than a platform-looking variable name. Its nullable value is
    // evaluated by the caller, but Java does not dereference it for dispatch.
    if let Some(bound) = types.local_type(receiver_name).or_else(|| types.field_type(receiver_name)) {
        let bound = crate::types::without_nullable(bound);
        if let JavaType::Named { name, .. } | JavaType::Unknown(name) = bound
            && java_type_owner_is_parsed_source(name, types, facts)
            && java_type_owner_is_parsed_source(&call.declaring_type, types, facts)
            && (name == &call.declaring_type
                || facts.hierarchy_subtype_policy(bound, &JavaType::Named {
                    name: call.declaring_type.clone(), args: Vec::new(),
                }).reaches())
        {
            return true;
        }
    }
    false
}

fn resolved_static_owner_shadows_native_owner(
    resolved: Option<&ResolvedCall>,
    receiver_name: &str,
    native_owner: &str,
    types: &TypeEnv,
    facts: &FactSet,
) -> bool {
    let Some(call) = resolved else {
        return false;
    };
    if call.kind != CallKind::Static {
        return false;
    }
    if resolved_source_static_value_receiver(receiver_name, resolved, types, facts) {
        return true;
    }
    if native_static_owner_qualified_names(native_owner).contains(&call.declaring_type.as_str()) {
        return false;
    }
    if types
        .static_type_alias(receiver_name)
        .is_some_and(|alias| native_static_owner_qualified_names(native_owner).contains(&alias))
    {
        return false;
    }
    if types.static_type_alias(receiver_name).is_some_and(|alias| {
        crate::facts::external_type_name_matches(alias, &call.declaring_type)
            && !native_static_owner_qualified_names(native_owner).contains(&alias)
    }) {
        return true;
    }
    let declaring_key = crate::stdlib::canonical_external_receiver_type_key(&call.declaring_type);
    if let Some(alias) = crate::javalibs::native_java_static_owner_alias(&declaring_key)
        && native_static_owner_matches(alias, native_owner)
    {
        return false;
    }
    if native_static_owner_matches(&call.declaring_type, native_owner) {
        return false;
    }

    // A resolver result for a differently-qualified source type is not, by
    // itself, proof that the type is visible through this leaf receiver. In a
    // multi-file batch an unrelated nested `Outer.Double` must not steal the
    // implicit `java.lang.Double` binding. Same-package/imported/lexical source
    // types have an explicit static alias in the lowering environment; a
    // genuinely same-named top-level source type is exact here.
    call.declaring_type == receiver_name
        || types.static_type_alias(receiver_name).is_some_and(|alias| {
            crate::facts::external_type_name_matches(alias, &call.declaring_type)
        })
}

fn static_type_alias_shadows_native_owner(
    receiver_name: &str,
    native_owner: &str,
    types: &TypeEnv,
) -> bool {
    types
        .static_type_alias(receiver_name)
        .is_some_and(|alias| !native_static_owner_matches(alias, native_owner))
}

pub(crate) fn native_static_owner_matches(owner: &str, native_owner: &str) -> bool {
    // Qualified Java identity is stronger than a facade's lossy display key.
    // Canonicalization may retain only StringBuilder/Math/etc.; it must not
    // turn example.StringBuilder into java.lang.StringBuilder.
    let qualified = native_static_owner_qualified_names(native_owner);
    if owner.contains('.') && !qualified.is_empty() {
        return qualified.iter().any(|known| owner == *known);
    }
    let owner_key = crate::stdlib::canonical_external_receiver_type_key(owner);
    let owner_key =
        crate::javalibs::native_java_static_owner_alias(&owner_key).unwrap_or(owner_key.as_str());
    let native_owner_key = crate::stdlib::canonical_external_receiver_type_key(native_owner);
    let native_owner_key = crate::javalibs::native_java_static_owner_alias(&native_owner_key)
        .unwrap_or(native_owner_key.as_str());
    if owner_key == native_owner_key {
        return true;
    }
    if owner == native_owner {
        return true;
    }
    native_static_owner_qualified_names(native_owner)
        .iter()
        .any(|known| owner == *known)
}

fn native_static_owner_qualified_names(native_owner: &str) -> &'static [&'static str] {
    match native_owner {
        "Spliterators" => &["java.util.Spliterators"],
        "StreamSupport" => &["java.util.stream.StreamSupport"],
        "Stream" => &["java.util.stream.Stream"],
        "IntStream" => &["java.util.stream.IntStream"],
        "LongStream" => &["java.util.stream.LongStream"],
        "DoubleStream" => &["java.util.stream.DoubleStream"],
        "Arrays" => &["java.util.Arrays"],
        "Collections" => &["java.util.Collections"],
        "Comparator" => &["java.util.Comparator"],
        "Objects" => &["java.util.Objects"],
        "Math" => &[
            "java.lang.Math",
            "java.lang.StrictMath",
            "org.apache.commons.math3.util.FastMath",
        ],
        "Byte" => &["java.lang.Byte"],
        "Short" => &["java.lang.Short"],
        "Integer" => &["java.lang.Integer"],
        "Long" => &["java.lang.Long"],
        "Float" => &["java.lang.Float"],
        "Double" => &["java.lang.Double"],
        "Character" => &["java.lang.Character"],
        "System" => &["java.lang.System"],
        "Thread" => &["java.lang.Thread"],
        "String" => &["java.lang.String"],
        "Class" => &["java.lang.Class"],
        "StringBuilder" => &["java.lang.StringBuilder"],
        "StringBuffer" => &["java.lang.StringBuffer"],
        "Optional" => &["java.util.Optional"],
        "JavaUtilOptional" => &["java.util.Optional"],
        "OptionalInt" => &["java.util.OptionalInt"],
        "OptionalLong" => &["java.util.OptionalLong"],
        "OptionalDouble" => &["java.util.OptionalDouble"],
        _ => &[],
    }
}

fn receiver_is_native_static_owner(receiver_name: &str, types: &TypeEnv) -> bool {
    let canonical = crate::stdlib::canonical_external_receiver_type_key(receiver_name);
    let receiver_key =
        crate::javalibs::native_java_static_owner_alias(&canonical).unwrap_or(canonical.as_str());
    let receiver_simple = receiver_key.rsplit('.').next().unwrap_or(receiver_key);
    types.static_type_alias(receiver_name).is_some()
        || receiver_name
            .chars()
            .next()
            .is_some_and(|ch| ch.is_ascii_uppercase())
        || receiver_name.contains('.')
        || (types.local_type(receiver_name).is_none()
            && !native_static_owner_qualified_names(receiver_simple).is_empty())
}

/// Actual emission uses this current-backend gate. The underlying selector
/// remains a namespace/operation-shape query for support inventory only.
pub(crate) fn native_system_identity_hash_code_allowed(owner:&str, method:&str, facts:&FactSet)->bool {
    if !matches!(owner,"System"|"java.lang.System") || !matches!(method,"identityHashCode"|"identity_hash_code"){return false;}
    let effective=crate::effective_facts::EffectiveFacts::new(facts);
    if !effective.allows_platform_hierarchy_fallback("java.lang.System"){return false;}
    let names=["System","java.lang.System"];
    if names.iter().any(|owner|effective.external_crate_rust_type_name_for(owner).is_some() || effective.external_rust_crate_mapping_pack_for_type(owner).is_some()){return false;}
    let member=|owner:Option<&str>,name:&str|owner.is_some_and(|owner|names.contains(&owner)) && matches!(name,"identityHashCode"|"identity_hash_code");
    !(facts.external_api_effect_facts.iter().any(|f| f.provenance==crate::facts::FactProvenance::UserOverride && member(f.receiver_type.as_deref(),&f.method_name))
        || facts.external_crate_api_mapping_facts.iter().any(|f|member(Some(&f.receiver_type),&f.method_name))
        || facts.facade_abi_facts.iter().any(|f|member(Some(f.key.owner_type()),f.key.member_name()))
        || facts.external_rust_result_facts.iter().any(|f|f.provenance==crate::facts::FactProvenance::UserOverride && member(f.receiver_type.as_deref(),&f.method_name))
        || facts.external_rust_return_type_facts.iter().any(|f|f.provenance==crate::facts::FactProvenance::UserOverride && member(f.receiver_type.as_deref(),&f.method_name)))
}

pub(crate) fn plan_native_java_static_owner_call_with_facts<'a>(
    receiver_name:&str,name:&str,args:Option<&'a[Expr]>,types:&TypeEnv,facts:&FactSet,
)->Option<CallTargetPlan<'a>> {
    if matches!(name,"forName"|"for_name") {
        let owner=native_static_namespace_owner(receiver_name,types,"Class")?;
        if native_static_owner_matches(owner,"Class")
            && !java_type_owner_is_parsed_source(owner,types,facts)
            && let Some(target)=native_class_for_name_operation(owner,name,args?,None,types,facts)
        {return Some(target);}
    }
    if name == "random"
        && args.is_some_and(|args| args.is_empty())
        && let Some(owner) = native_static_namespace_owner(receiver_name, types, "Math")
        && is_stock_math_random_owner(owner)
        && !java_type_owner_is_parsed_source(owner, types, facts)
        && native_static_default_backend("java.lang.Math", "Math", name, 0, facts)
    {
        return Some(CallTargetPlan::NativeJavaStatic { method: NativeJavaStaticMethod::MathRandom });
    }
    let target=plan_native_java_static_owner_call(receiver_name,name,args,types)?;
    if let CallTargetPlan::NativeJavaStatic {
        method: NativeJavaStaticMethod::FloatingClassification { primitive, .. },
    } = &target {
        let (platform, simple) = if *primitive == PrimitiveType::Float {
            ("java.lang.Float", "Float")
        } else {
            ("java.lang.Double", "Double")
        };
        let owner = native_static_namespace_owner(receiver_name, types, simple)?;
        if !native_static_owner_matches(owner, simple)
            || java_type_owner_is_parsed_source(owner, types, facts)
            || !native_static_default_backend(platform, simple, name, 1, facts)
        {
            return None;
        }
    }
    if let CallTargetPlan::NativeJavaStatic {
        method: NativeJavaStaticMethod::CharacterTransform { primitive, .. },
    } = target {
        let owner = native_static_namespace_owner(receiver_name, types, "Character")?;
        if !character_case_backend(owner, name, primitive, types, facts) {
            return None;
        }
    }
    if let CallTargetPlan::NativeJavaStatic {
        method: NativeJavaStaticMethod::CharacterPredicate { java_name, primitive },
    } = target {
        let owner = native_static_namespace_owner(receiver_name, types, "Character")?;
        if !character_predicate_backend(owner, java_name, primitive, types, facts) {
            return None;
        }
    }
    if matches!(target, CallTargetPlan::NativeJavaStatic { method: NativeJavaStaticMethod::CharacterDigitChar }) {
        let owner = native_static_namespace_owner(receiver_name, types, "Character")?;
        let ty = JavaType::Named { name: owner.into(), args: vec![] };
        let [character, radix] = args? else { return None; };
        if !native_static_owner_matches(owner, "Character")
            || global_native_member_override(facts, "digit", 2)
            || !crate::java_character_reference_plan::selected(&ty, types, facts)
            || !crate::java_character_reference_plan::char_argument(&infer_expr_type(character, types), types, facts)
            || !matches!(infer_expr_type(radix, types), JavaType::Primitive(PrimitiveType::Byte | PrimitiveType::Short | PrimitiveType::Char | PrimitiveType::Int))
            || !crate::java_character_reference_plan::member_backend("digit",
                &[JavaType::Primitive(PrimitiveType::Char), JavaType::Primitive(PrimitiveType::Int)], facts)
        { return None; }
    }
    if matches!(target, CallTargetPlan::NativeJavaStatic { method: NativeJavaStaticMethod::CharacterIsJavaIdentifierPartChar }) {
        let owner = native_static_namespace_owner(receiver_name, types, "Character")?;
        let ty = JavaType::Named { name: owner.into(), args: vec![] };
        let [argument] = args? else { return None; };
        if !native_static_owner_matches(owner, "Character")
            || !crate::java_character_reference_plan::selected(&ty, types, facts)
            || !crate::java_character_reference_plan::char_argument(&infer_expr_type(argument, types), types, facts)
            || ["isJavaIdentifierPart", "is_java_identifier_part"].into_iter().any(|method|
                !crate::java_character_reference_plan::member_backend(method,
                    &[JavaType::Primitive(PrimitiveType::Char)], facts))
        { return None; }
    }
    if let CallTargetPlan::NativeJavaStatic { method:
        NativeJavaStaticMethod::BoxedNumericTextFactory { primitive, .. }
        | NativeJavaStaticMethod::BoxedPrimitiveValueOf { primitive } } = &target
    {
        let JavaType::Named { name: platform, .. } = crate::java_number_plan::numeric_wrapper_java_type(*primitive)? else { return None; };
        let simple = platform.rsplit('.').next()?;
        let selected = native_static_namespace_owner(receiver_name, types, simple)?;
        if !native_static_owner_matches(selected, simple)
            || java_type_owner_is_parsed_source(selected, types, facts)
            || (types.scoped_type_prefix_bindings().is_none()
                && static_type_alias_shadows_native_owner(receiver_name, simple, types))
        { return None; }
    }
    if let CallTargetPlan::NativeJavaStatic { method: NativeJavaStaticMethod::BoxedNumericTextFactory { primitive, .. } } = &target {
        return native_boxed_numeric_text_operation(*primitive, name, args?, types, facts)
            .map(|receipt| CallTargetPlan::NativeJavaStatic { method: receipt.method() });
    }
    if let CallTargetPlan::NativeJavaStatic { method: NativeJavaStaticMethod::BoxedPrimitiveValueOf { primitive } } = &target {
        let owner = crate::java_number_plan::numeric_wrapper_java_type(*primitive)?;
        if crate::conversion_plan::native_boxed_numeric_default_owner(&owner, facts) != Some(*primitive)
            || !native_boxed_numeric_operation_backend(*primitive, "valueOf", &[JavaType::Primitive(*primitive)], facts)
        { return None; }
    }
    if matches!(target, CallTargetPlan::NativeJavaStatic { method: NativeJavaStaticMethod::CharacterValueOf }) {
        let owner = native_static_namespace_owner(receiver_name, types, "Character")?;
        let ty = JavaType::Named { name: owner.into(), args: vec![] };
        let [argument] = args? else { return None; };
        if crate::java_character_reference_plan::legacy_scalar_value_of(&ty, args?, types, facts) {
            return Some(CallTargetPlan::NativeJavaStatic { method: NativeJavaStaticMethod::CharacterScalarValueOf });
        }
        if !crate::java_character_reference_plan::selected(&ty, types, facts)
            || !crate::java_character_reference_plan::char_argument(&infer_expr_type(argument, types), types, facts)
            || !crate::java_character_reference_plan::member_backend("valueOf", &[JavaType::Primitive(PrimitiveType::Char)], facts)
        { return None; }
    }
    if matches!(target,CallTargetPlan::NativeJavaStatic{method:NativeJavaStaticMethod::SystemCurrentTimeMillis}) {
        let owner=native_static_namespace_owner(receiver_name,types,"System")?;
        if !native_static_owner_matches(owner,"System")
            || java_type_owner_is_parsed_source(owner,types,facts)
            || !crate::native_process_clock::selected(owner,name,args?.len(),facts)
        {return None;}
    }
    if matches!(target,CallTargetPlan::NativeJavaStatic{method:NativeJavaStaticMethod::SystemIdentityHashCode}) {
        let owner=native_static_namespace_owner(receiver_name,types,"System")?;
        if !native_system_identity_hash_code_allowed(owner,name,facts){return None;}
    }
    if matches!(target,CallTargetPlan::NativeJavaStatic{method:NativeJavaStaticMethod::StringFormat|NativeJavaStaticMethod::StringJoin|NativeJavaStaticMethod::StringValueOf|NativeJavaStaticMethod::StringValueOfCharRange})
        && crate::effective_facts::EffectiveFacts::new(facts).native_jdk_string_owner(&JavaType::String).is_none()
    {return None;}
    Some(target)
}

/// An owned original initializer TYPE qualifier is already selected. Rebuilding
/// its canonical name as an expression would incorrectly let a VALUE named
/// `java` shadow a written `String` qualifier. Keep the exact current-site proof
/// through operation selection without changing normal written-name lookup.
pub(crate) fn plan_native_java_static_for_initializer<'a>(
    proof:&crate::original_java_authority::CurrentInitializerTypeScope<'_>,
    receiver:&Expr,name:&str,args:&'a[Expr],resolved:Option<&ResolvedCall>,
    types:&TypeEnv,facts:&FactSet,
)->Option<CallTargetPlan<'a>> {
    let owner=proof.selected_owner(receiver)?;
    let key=crate::stdlib::canonical_external_receiver_type_key(&owner);
    let key=crate::javalibs::native_java_static_owner_alias(&key).unwrap_or(&key);
    let simple=key.rsplit('.').next()?;
    // An exact canonical native identity, not a simple-name permission grant.
    if !native_static_owner_qualified_names(simple).contains(&owner.as_str())
        ||java_type_owner_is_parsed_source(&owner,types,facts)
        ||resolved.is_some_and(|call|call.kind!=CallKind::Static
            ||!call.invocation_is_consistent()
            ||types.scoped_type_prefix_bindings().is_some_and(|scope|scope.committed_source_static_call(call))
            ||java_type_owner_is_parsed_source(&call.declaring_type,types,facts)
            ||call.invocation.as_ref().is_some_and(|receipt|java_type_owner_is_parsed_source(&receipt.declaration.declaring_type,types,facts))
            ||!native_static_owner_matches(&call.declaring_type,simple))
        ||!native_static_default_backend(&owner,simple,name,args.len(),facts)
    {return None;}
    if simple=="Class" {
        return native_class_for_name_operation(&owner,name,args,resolved,types,facts);
    }
    if name == "random" && args.is_empty() && is_stock_math_random_owner(&owner) {
        let target = CallTargetPlan::NativeJavaStatic { method: NativeJavaStaticMethod::MathRandom };
        return math_random_call_agrees(&target, resolved, types, facts).then_some(target);
    }
    let target=native_static_method_for_selected_owner(simple,name,Some(args),types)?;
    if !floating_classification_call_agrees(&target, resolved, types, facts) {
        return None;
    }
    if matches!(target, CallTargetPlan::NativeJavaStatic { method: NativeJavaStaticMethod::CharacterValueOf })
        && crate::java_character_reference_plan::legacy_scalar_value_of(
            &JavaType::Named { name: owner.clone(), args: vec![] }, args, types, facts)
    {
        return Some(CallTargetPlan::NativeJavaStatic { method: NativeJavaStaticMethod::CharacterScalarValueOf });
    }
    match &target {
        CallTargetPlan::NativeJavaStatic { method: NativeJavaStaticMethod::CharacterTransform { primitive, .. } }
            if !character_case_backend(&owner, name, *primitive, types, facts)
                || !character_intrinsic_call_agrees(&target, resolved) => None,
        CallTargetPlan::NativeJavaStatic { method: NativeJavaStaticMethod::CharacterPredicate { java_name, primitive } }
            if !character_predicate_backend(&owner, java_name, *primitive, types, facts)
                || !character_intrinsic_call_agrees(&target, resolved) => None,
        CallTargetPlan::NativeJavaStatic { method: NativeJavaStaticMethod::CharacterValueOf }
            if !crate::java_character_reference_plan::selected(&crate::java_character_reference_plan::java_type(), types, facts)
                || !crate::java_character_reference_plan::member_backend("valueOf", &[JavaType::Primitive(PrimitiveType::Char)], facts)
                || !args.first().is_some_and(|arg| crate::java_character_reference_plan::char_argument(&infer_expr_type(arg, types), types, facts)) => None,
        CallTargetPlan::NativeJavaStatic{method:NativeJavaStaticMethod::SystemCurrentTimeMillis}
            if !crate::native_process_clock::selected(&owner,name,args.len(),facts)=>None,
        CallTargetPlan::NativeJavaStatic{method:NativeJavaStaticMethod::SystemIdentityHashCode}
            if !native_system_identity_hash_code_allowed(&owner,name,facts)=>None,
        CallTargetPlan::NativeJavaStatic{method:NativeJavaStaticMethod::StringFormat|NativeJavaStaticMethod::StringJoin|NativeJavaStaticMethod::StringValueOf|NativeJavaStaticMethod::StringValueOfCharRange}
            if crate::effective_facts::EffectiveFacts::new(facts).native_jdk_string_owner(&JavaType::String).is_none()=>None,
        _=>Some(target),
    }
}

// This new proof-bound fast path cannot replace a selected provider ABI/model.
// Ordinary written-name planning remains responsible for that custom plan.
fn native_static_default_backend(owner:&str,simple:&str,name:&str,arity:usize,facts:&FactSet)->bool {
    if global_native_member_override(facts,name,arity){return false;}
    let effective=crate::effective_facts::EffectiveFacts::new(facts);
    let names=[owner,simple];
    if names.iter().any(|owner|!effective.allows_platform_hierarchy_fallback(owner)
        ||effective.external_crate_rust_type_name_for(owner).is_some()
        ||effective.external_rust_crate_mapping_pack_for_type(owner).is_some()){return false;}
    let member=|owner:Option<&str>,method:&str,count:Option<usize>|owner.is_some_and(|owner|names.contains(&owner))
        &&(method==name||crate::parser::to_snake_case(method)==crate::parser::to_snake_case(name))
        &&count.is_none_or(|count|count==arity);
    !(facts.external_api_effect_facts.iter().any(|f|f.provenance==FactProvenance::UserOverride&&member(f.receiver_type.as_deref(),&f.method_name,f.arg_count))
        ||facts.external_crate_api_mapping_facts.iter().any(|f|member(Some(&f.receiver_type),&f.method_name,f.arg_count))
        ||facts.facade_abi_facts.iter().any(|f|f.provenance!=FactProvenance::BuiltinExternalModel&&member(Some(f.key.owner_type()),f.key.member_name(),Some(f.key.arity())))
        ||facts.external_rust_result_facts.iter().any(|f|f.provenance==FactProvenance::UserOverride&&member(f.receiver_type.as_deref(),&f.method_name,f.arg_count))
        ||facts.external_rust_return_type_facts.iter().any(|f|f.provenance==FactProvenance::UserOverride&&member(f.receiver_type.as_deref(),&f.method_name,f.arg_count)))
}

pub(crate) fn plan_native_java_static_owner_call<'a>(
    receiver_name: &str,
    name: &str,
    args: Option<&'a [Expr]>,
    types: &TypeEnv,
) -> Option<CallTargetPlan<'a>> {
    // Refinement and support-planning paths also call this shared entry
    // directly. Never turn a lexically bound source owner into a native alias.
    let bound_owner = types.static_type_alias(receiver_name).unwrap_or(receiver_name);
    if types.scoped_type_prefix_bindings().is_none() && types.is_emitted_source_owner(bound_owner) {
        return None;
    }
    let receiver_key = crate::stdlib::canonical_external_receiver_type_key(receiver_name);
    let receiver_key =
        crate::javalibs::native_java_static_owner_alias(&receiver_key).unwrap_or(&receiver_key);
    let receiver_simple = receiver_key.rsplit('.').next().unwrap_or(receiver_key);
    let selected_owner=native_static_namespace_owner(receiver_name,types,receiver_simple)?;
    if types.scoped_type_prefix_bindings().is_some()
        && (!native_static_owner_matches(selected_owner,receiver_simple) || types.is_emitted_source_owner(selected_owner)){return None;}
    native_static_method_for_selected_owner(receiver_simple,name,args,types)
}

// Operation/overload selection only. Both callers must first establish the
// selected TYPE owner; this private table never queries Java expression roots.
fn native_static_method_for_selected_owner<'a>(
    receiver_simple:&str,name:&str,args:Option<&'a[Expr]>,types:&TypeEnv,
)->Option<CallTargetPlan<'a>> {
    if let Some(primitive) = crate::stdlib::boxed_primitive_type(&receiver_simple)
        && crate::java_number_plan::numeric_wrapper_rust_name(primitive).is_some()
        && let Some(args) = args
        && ((matches!(name, "valueOf" | "value_of") && matches!(args.len(), 1 | 2)
            && args.first().is_some_and(|arg| {
                let ty = infer_expr_type(arg, types);
                crate::types::optional_element_type(&ty).unwrap_or(ty) == JavaType::String
                    || matches!(arg, Expr::Literal(crate::java_ir::Literal::Null))
            })) || (name == "decode" && args.len() == 1 && !matches!(primitive, PrimitiveType::Float | PrimitiveType::Double)))
    {
        return Some(CallTargetPlan::NativeJavaStatic { method: NativeJavaStaticMethod::BoxedNumericTextFactory { primitive, decode: name == "decode" } });
    }
    let method = match (receiver_simple, name) {
        ("Math", "max") => NativeJavaStaticMethod::MathMax {
            primitive: math_binary_overload_primitive(args, types),
        },
        ("Math", "min") => NativeJavaStaticMethod::MathMin {
            primitive: math_binary_overload_primitive(args, types),
        },
        ("Math", "log") => NativeJavaStaticMethod::MathLog,
        ("Math", "log1p") => math_unary_f64_method("log1p", "ln_1p"),
        ("Math", "log10") => NativeJavaStaticMethod::MathLog10,
        ("Math", "exp") => NativeJavaStaticMethod::MathExp,
        ("Math", "expm1") => math_unary_f64_method("expm1", "exp_m1"),
        ("Math", "sqrt") => NativeJavaStaticMethod::MathSqrt,
        ("Math", "pow") => NativeJavaStaticMethod::MathPow,
        ("Math", "ceil") => NativeJavaStaticMethod::MathCeil,
        ("Math", "floor") => NativeJavaStaticMethod::MathFloor,
        ("Math", "sin") => math_unary_f64_method("sin", "sin"),
        ("Math", "cos") => math_unary_f64_method("cos", "cos"),
        ("Math", "tan") => math_unary_f64_method("tan", "tan"),
        ("Math", "asin") => math_unary_f64_method("asin", "asin"),
        ("Math", "acos") => math_unary_f64_method("acos", "acos"),
        ("Math", "atan") => math_unary_f64_method("atan", "atan"),
        ("Math", "sinh") => math_unary_f64_method("sinh", "sinh"),
        ("Math", "cosh") => math_unary_f64_method("cosh", "cosh"),
        ("Math", "tanh") => math_unary_f64_method("tanh", "tanh"),
        ("Math", "cbrt") => math_unary_f64_method("cbrt", "cbrt"),
        ("Math", "rint") => math_unary_f64_method("rint", "round_ties_even"),
        ("Math", "signum") => math_unary_f64_method("signum", "signum"),
        ("Math", "toRadians" | "to_radians") => math_unary_f64_method("toRadians", "to_radians"),
        ("Math", "toDegrees" | "to_degrees") => math_unary_f64_method("toDegrees", "to_degrees"),
        ("Math", "atan2") => math_binary_f64_method("atan2", "atan2"),
        ("Math", "hypot") => math_binary_f64_method("hypot", "hypot"),
        ("Math", "round") => NativeJavaStaticMethod::MathRound {
            source: math_unary_overload_primitive(args, types, PrimitiveType::Double),
        },
        ("Math", "abs") => NativeJavaStaticMethod::MathAbs {
            source: math_unary_overload_primitive(args, types, PrimitiveType::Int),
        },
        ("Math", "toIntExact" | "to_int_exact") => NativeJavaStaticMethod::MathToIntExact,
        ("Math", "multiplyExact" | "multiply_exact") => NativeJavaStaticMethod::MathMultiplyExact {
            primitive: math_binary_overload_primitive(args, types),
        },
        ("Math", "addExact" | "add_exact") => NativeJavaStaticMethod::MathAddExact {
            primitive: math_binary_overload_primitive(args, types),
        },
        ("Math", "subtractExact" | "subtract_exact") => NativeJavaStaticMethod::MathSubtractExact {
            primitive: math_binary_overload_primitive(args, types),
        },
        ("Math", "getExponent" | "get_exponent") => NativeJavaStaticMethod::MathGetExponent {
            source: math_unary_overload_primitive(args, types, PrimitiveType::Double),
        },
        ("Math", "nextDown" | "next_down") => NativeJavaStaticMethod::MathNextDown {
            // As with scalb, integral arguments widen to the float overload.
            primitive: if math_unary_overload_primitive(args, types, PrimitiveType::Double)
                == PrimitiveType::Double
            {
                PrimitiveType::Double
            } else {
                PrimitiveType::Float
            },
        },
        ("Math", "scalb") => NativeJavaStaticMethod::MathScalb {
            // Only the first parameter distinguishes the overloads. Integral
            // and float inputs select float; a double input selects double.
            primitive: if args
                .and_then(|args| args.first())
                .and_then(|arg| expr_numeric_primitive(arg, types))
                .unwrap_or(PrimitiveType::Double)
                == PrimitiveType::Double
            {
                PrimitiveType::Double
            } else {
                PrimitiveType::Float
            },
        },
        ("Math", "copySign" | "copy_sign") => {
            let sources = args.and_then(|args| if let [a,b] = args { Some((
                expr_numeric_primitive(a, types).unwrap_or(PrimitiveType::Double),
                expr_numeric_primitive(b, types).unwrap_or(PrimitiveType::Double),
            )) } else { None }).unwrap_or((PrimitiveType::Double, PrimitiveType::Double));
            NativeJavaStaticMethod::MathCopySign {
                primitive: if sources.0 == PrimitiveType::Double || sources.1 == PrimitiveType::Double {
                    PrimitiveType::Double
                } else { PrimitiveType::Float },
                magnitude: sources.0, sign: sources.1,
            }
        },
        ("Integer" | "Long", "divideUnsigned" | "divide_unsigned" | "remainderUnsigned" | "remainder_unsigned") =>
            NativeJavaStaticMethod::IntegralUnsignedDivision {
                primitive: if receiver_simple == "Long" { PrimitiveType::Long } else { PrimitiveType::Int },
                remainder: matches!(name, "remainderUnsigned" | "remainder_unsigned"),
            },
        ("Integer" | "Long", "compare" | "compareUnsigned" | "compare_unsigned") =>
            NativeJavaStaticMethod::IntegralCompare {
                primitive: if receiver_simple == "Long" { PrimitiveType::Long } else { PrimitiveType::Int },
                unsigned: name != "compare",
            },
        ("Integer" | "Long", "signum") => NativeJavaStaticMethod::IntegralSignum {
            primitive: if receiver_simple == "Long" { PrimitiveType::Long } else { PrimitiveType::Int },
        },
        ("Integer", "toUnsignedLong" | "to_unsigned_long") => NativeJavaStaticMethod::IntegerToUnsignedLong,
        ("Math", "floorDiv" | "floor_div") => NativeJavaStaticMethod::MathFloorDiv {
            primitive: math_binary_overload_primitive(args, types),
        },
        ("Math", "floorMod" | "floor_mod") => math_floor_mod_method(args, types),
        ("Byte", "parseByte" | "parse_byte") => NativeJavaStaticMethod::ByteParseByte,
        ("Short", "parseShort" | "parse_short") => NativeJavaStaticMethod::ShortParseShort,
        ("Boolean", "parseBoolean" | "parse_boolean") => {
            NativeJavaStaticMethod::BooleanParseBoolean
        }
        ("Integer", "parseInt" | "parse_int") => NativeJavaStaticMethod::IntegerParseInt,
        ("Integer" | "Long", "toHexString" | "to_hex_string" | "toOctalString" | "to_octal_string"
            | "toBinaryString" | "to_binary_string") => NativeJavaStaticMethod::IntegralFormat {
            primitive: if receiver_simple == "Long" { PrimitiveType::Long } else { PrimitiveType::Int },
            radix: match name { "toHexString" | "to_hex_string" => 16, "toOctalString" | "to_octal_string" => 8, _ => 2 },
        },
        ("Integer" | "Long", "toString" | "to_string") => NativeJavaStaticMethod::IntegralToString {
            primitive: if receiver_simple == "Long" { PrimitiveType::Long } else { PrimitiveType::Int },
        },
        ("Integer", "decode") => NativeJavaStaticMethod::IntegerDecode,
        ("Integer" | "Long", "bitCount" | "bit_count") => NativeJavaStaticMethod::IntegralBitCount {
            primitive: if receiver_simple == "Long" { PrimitiveType::Long } else { PrimitiveType::Int },
        },
        ("Integer" | "Long", "numberOfTrailingZeros" | "number_of_trailing_zeros"
            | "numberOfLeadingZeros" | "number_of_leading_zeros") => NativeJavaStaticMethod::IntegralZeroCount {
            primitive: if receiver_simple == "Long" { PrimitiveType::Long } else { PrimitiveType::Int },
            leading: matches!(name, "numberOfLeadingZeros" | "number_of_leading_zeros"),
        },
        ("Integer" | "Long", "rotateLeft" | "rotate_left" | "rotateRight" | "rotate_right")
            if args.is_none_or(|args| args.len() == 2) => NativeJavaStaticMethod::IntegralRotate {
                primitive: if receiver_simple == "Long" { PrimitiveType::Long } else { PrimitiveType::Int },
                left: matches!(name, "rotateLeft" | "rotate_left"),
            },
        ("Integer", "valueOf" | "value_of")
            if args
                .and_then(|args| args.first())
                .is_some_and(|arg| matches!(infer_expr_type(arg, types), JavaType::String)) =>
        {
            NativeJavaStaticMethod::IntegerValueOfString
        }
        ("Byte", "valueOf" | "value_of")
            if args
                .and_then(|args| args.first())
                .is_some_and(|arg| matches!(infer_expr_type(arg, types), JavaType::String)) =>
        {
            NativeJavaStaticMethod::ByteParseByte
        }
        ("Short", "valueOf" | "value_of")
            if args
                .and_then(|args| args.first())
                .is_some_and(|arg| matches!(infer_expr_type(arg, types), JavaType::String)) =>
        {
            NativeJavaStaticMethod::ShortParseShort
        }
        ("Long", "valueOf" | "value_of")
            if args
                .and_then(|args| args.first())
                .is_some_and(|arg| matches!(infer_expr_type(arg, types), JavaType::String)) =>
        {
            NativeJavaStaticMethod::LongParseLong
        }
        ("Float", "valueOf" | "value_of")
            if args
                .and_then(|args| args.first())
                .is_some_and(|arg| matches!(infer_expr_type(arg, types), JavaType::String)) =>
        {
            NativeJavaStaticMethod::FloatParseFloat
        }
        ("Double", "valueOf" | "value_of")
            if args
                .and_then(|args| args.first())
                .is_some_and(|arg| matches!(infer_expr_type(arg, types), JavaType::String)) =>
        {
            NativeJavaStaticMethod::DoubleParseDouble
        }
        ("Boolean", "valueOf" | "value_of")
            if args.and_then(|args| args.first())
                .is_some_and(|arg| matches!(infer_expr_type(arg, types), JavaType::String)) =>
        {
            NativeJavaStaticMethod::BooleanParseBoolean
        }
        (owner, "valueOf" | "value_of")
            if owner != "Character" && crate::stdlib::boxed_primitive_type(owner).is_some()
                && args.is_some_and(|args| args.len() == 1 && {
                    let ty = infer_expr_type(&args[0], types);
                    let ty = crate::types::optional_element_type(&ty).unwrap_or(ty);
                    matches!(&ty, JavaType::Primitive(_))
                        || matches!(&ty, JavaType::Named { name, .. } | JavaType::Unknown(name)
                            if crate::stdlib::boxed_primitive_type(name.rsplit('.').next().unwrap_or(name.as_str())).is_some())
                }) =>
        {
            NativeJavaStaticMethod::BoxedPrimitiveValueOf {
                primitive: crate::stdlib::boxed_primitive_type(owner)?,
            }
        }
        ("Long", "parseLong" | "parse_long") => NativeJavaStaticMethod::LongParseLong,
        ("Float", "parseFloat" | "parse_float") => NativeJavaStaticMethod::FloatParseFloat,
        ("Double", "parseDouble" | "parse_double") => NativeJavaStaticMethod::DoubleParseDouble,
        ("Float", "toString" | "to_string") => NativeJavaStaticMethod::FloatingToString {
            source: PrimitiveType::Float,
        },
        ("Double", "toString" | "to_string") => NativeJavaStaticMethod::FloatingToString {
            source: PrimitiveType::Double,
        },
        ("Character", "valueOf" | "value_of") if args.is_some_and(|args| args.len() == 1 && {
            let ty = infer_expr_type(&args[0], types);
            ty == JavaType::Primitive(PrimitiveType::Char)
                || matches!(crate::types::without_nullable(&ty), JavaType::Named { name, args } if args.is_empty() && matches!(name.as_str(), "Character" | "java.lang.Character"))
        }) => NativeJavaStaticMethod::CharacterValueOf,
        ("Character", "toChars" | "to_chars") => NativeJavaStaticMethod::CharacterToChars,
        ("Character", "digit")
            if args.is_some_and(|args| {
                let [character, radix] = args else { return false; };
                (matches!(infer_expr_type(character, types), JavaType::Primitive(PrimitiveType::Char))
                    || matches!(crate::types::without_nullable(&infer_expr_type(character, types)),
                        JavaType::Named { name, args } if args.is_empty()
                            && matches!(name.as_str(), "Character" | "java.lang.Character")))
                    && matches!(infer_expr_type(radix, types), JavaType::Primitive(PrimitiveType::Byte | PrimitiveType::Short | PrimitiveType::Char | PrimitiveType::Int))
            }) =>
        {
            NativeJavaStaticMethod::CharacterDigitChar
        }
        ("Character", "toString" | "to_string") => NativeJavaStaticMethod::CharacterToString,
        ("Double" | "Float", "isNaN" | "is_na_n") => NativeJavaStaticMethod::FloatingIsNaN,
        ("Double" | "Float", "isInfinite" | "is_infinite" | "isFinite" | "is_finite")
            if args.is_none_or(|args| args.len() == 1) => NativeJavaStaticMethod::FloatingClassification {
                predicate: if matches!(name, "isInfinite" | "is_infinite") { "is_infinite" } else { "is_finite" },
                primitive: if receiver_simple == "Float" { PrimitiveType::Float } else { PrimitiveType::Double },
            },
        ("Double" | "Float", "compare") => NativeJavaStaticMethod::FloatingCompare {
            primitive: if receiver_simple == "Float" { PrimitiveType::Float } else { PrimitiveType::Double },
        },
        ("Character", "isDigit" | "is_digit" | "isLetter" | "is_letter") => {
            let [argument] = args? else { return None; };
            NativeJavaStaticMethod::CharacterPredicate {
                java_name: if matches!(name, "isDigit" | "is_digit") { "isDigit" } else { "isLetter" },
                primitive: character_integral_parameter(argument, types)?,
            }
        }
        ("Character", "isWhitespace" | "is_whitespace") => {
            NativeJavaStaticMethod::CharacterIsWhitespace
        }
        ("Character", "isJavaIdentifierPart" | "is_java_identifier_part")
            if args.is_some_and(|args| matches!(args, [argument]
                if infer_expr_type(argument, types) == JavaType::Primitive(PrimitiveType::Char)
                    || matches!(crate::types::without_nullable(&infer_expr_type(argument, types)),
                        JavaType::Named { name, args } if args.is_empty()
                            && matches!(name.as_str(), "Character" | "java.lang.Character")))) =>
        {
            NativeJavaStaticMethod::CharacterIsJavaIdentifierPartChar
        }
        ("Character", "toUpperCase" | "to_upper_case" | "toLowerCase" | "to_lower_case") => {
            let [argument] = args? else { return None; };
            NativeJavaStaticMethod::CharacterTransform {
                primitive: character_integral_parameter(argument, types)?,
                upper: matches!(name, "toUpperCase" | "to_upper_case"),
            }
        }
        ("System", "currentTimeMillis" | "current_time_millis") if args.is_some_and(|args|args.is_empty()) => NativeJavaStaticMethod::SystemCurrentTimeMillis,
        ("System", "identityHashCode" | "identity_hash_code") => NativeJavaStaticMethod::SystemIdentityHashCode,
        ("System", "gc") => NativeJavaStaticMethod::SystemGc,
        ("System", "exit") => NativeJavaStaticMethod::SystemExit,
        ("Thread", "sleep") => NativeJavaStaticMethod::ThreadSleep,
        ("String", "format") => NativeJavaStaticMethod::StringFormat,
        ("String", "join") => NativeJavaStaticMethod::StringJoin,
        ("String", "valueOf" | "value_of") if args.is_some_and(|args| args.len() == 3) => {
            NativeJavaStaticMethod::StringValueOfCharRange
        }
        ("String", "valueOf" | "value_of") => NativeJavaStaticMethod::StringValueOf,
        ("Optional" | "JavaUtilOptional" | "OptionalInt" | "OptionalLong" | "OptionalDouble", "empty") => NativeJavaStaticMethod::OptionalEmpty,
        ("Optional" | "JavaUtilOptional" | "OptionalInt" | "OptionalLong" | "OptionalDouble", "of") => NativeJavaStaticMethod::OptionalOf,
        ("Optional" | "JavaUtilOptional", "ofNullable" | "of_nullable") => {
            NativeJavaStaticMethod::OptionalOfNullable
        }
        ("Objects", "equals") => NativeJavaStaticMethod::ObjectsEquals,
        ("Objects", "toString" | "to_string") => NativeJavaStaticMethod::ObjectsToString,
        ("Objects", "requireNonNull" | "require_non_null") => {
            NativeJavaStaticMethod::ObjectsRequireNonNull
        }
        ("Objects", "nonNull" | "non_null") => NativeJavaStaticMethod::ObjectsNonNull,
        ("Objects", "isNull" | "is_null") => NativeJavaStaticMethod::ObjectsIsNull,
        _ => return None,
    };
    Some(CallTargetPlan::NativeJavaStatic { method })
}

pub(crate) fn is_character_case_name(name: &str) -> bool {
    matches!(name, "toUpperCase" | "to_upper_case" | "toLowerCase" | "to_lower_case")
}

pub(crate) fn is_character_intrinsic_name(name: &str) -> bool {
    is_character_case_name(name) || matches!(name, "isDigit" | "is_digit" | "isLetter" | "is_letter")
}

pub(crate) fn native_character_case_return_type(
    receiver: Option<&Expr>,
    name: &str,
    args: &[Expr],
    types: &TypeEnv,
) -> Option<JavaType> {
    if !is_character_case_name(name) { return None; }
    let [argument] = args else { return None; };
    let written = static_owner_expr_java_type_name(receiver?, types)?;
    let owner = native_static_namespace_owner(&written, types, "Character")?;
    if !native_static_owner_matches(owner, "Character") || types.is_emitted_source_owner(owner) {
        return None;
    }
    character_integral_parameter(argument, types).map(JavaType::Primitive)
}

fn character_integral_parameter(argument: &Expr, types: &TypeEnv) -> Option<PrimitiveType> {
    let ty = infer_expr_type(argument, types);
    let ty = crate::types::optional_element_type(&ty).unwrap_or(ty);
    let actual_primitive = match crate::types::without_nullable(&ty) {
        JavaType::Primitive(primitive) => *primitive,
        JavaType::Named { name, args } if args.is_empty() => {
            let owner = types.static_type_alias(name).unwrap_or(name);
            crate::stdlib::boxed_primitive_type(owner.strip_prefix("java.lang.").unwrap_or(owner))?
        }
        _ => return None,
    };
    match actual_primitive {
        PrimitiveType::Char => Some(PrimitiveType::Char),
        PrimitiveType::Byte | PrimitiveType::Short | PrimitiveType::Int => Some(PrimitiveType::Int),
        _ => None,
    }
}

fn character_case_backend(owner: &str, name: &str, primitive: PrimitiveType, types: &TypeEnv, facts: &FactSet) -> bool {
    let ty = JavaType::Named { name: owner.into(), args: vec![] };
    let parameter = [JavaType::Primitive(primitive)];
    native_static_owner_matches(owner, "Character")
        && crate::java_character_reference_plan::selected(&ty, types, facts)
        && crate::java_character_reference_plan::member_backend(name, &parameter, facts)
}

fn character_predicate_backend(
    owner: &str, name: &str, primitive: PrimitiveType, types: &TypeEnv, facts: &FactSet,
) -> bool {
    let ty = JavaType::Named { name: owner.into(), args: vec![] };
    native_static_owner_matches(owner, "Character")
        && crate::java_character_reference_plan::selected(&ty, types, facts)
        && character_predicate_member_backend(name, primitive, facts)
}

fn character_predicate_member_backend(name: &str, primitive: PrimitiveType, facts: &FactSet) -> bool {
    let snake = crate::parser::to_snake_case(name);
    let parameter = [JavaType::Primitive(primitive)];
    !global_native_member_override(facts, name, 1)
        && [name, snake.as_str()].into_iter()
            .all(|member| crate::java_character_reference_plan::member_backend(member, &parameter, facts))
}

fn character_intrinsic_call_agrees(target: &CallTargetPlan<'_>, resolved: Option<&ResolvedCall>) -> bool {
    let CallTargetPlan::NativeJavaStatic { method } = target else { return true; };
    let (canonical, parameter, result) = match method {
        NativeJavaStaticMethod::CharacterTransform { primitive, upper } => (
            if *upper { "toUpperCase" } else { "toLowerCase" },
            *primitive,
            *primitive,
        ),
        NativeJavaStaticMethod::CharacterPredicate { java_name, primitive } => (
            *java_name,
            *primitive,
            PrimitiveType::Boolean,
        ),
        _ => return true,
    };
    resolved.is_none_or(|call| {
        call.kind == CallKind::Static
            && call.invocation_is_consistent()
            && matches!(call.declaring_type.as_str(), "Character" | "java.lang.Character")
            && call.arg_target_types == [JavaType::Primitive(parameter)]
            && call.return_type == JavaType::Primitive(result)
            && call.invocation.as_ref().is_none_or(|invocation|
                invocation.declaration.java_name == canonical)
    })
}

fn math_unary_f64_method(
    java_name: &'static str,
    rust_method: &'static str,
) -> NativeJavaStaticMethod {
    NativeJavaStaticMethod::MathUnaryF64 {
        java_name,
        rust_method,
    }
}

fn math_binary_f64_method(
    java_name: &'static str,
    rust_method: &'static str,
) -> NativeJavaStaticMethod {
    NativeJavaStaticMethod::MathBinaryF64 {
        java_name,
        rust_method,
    }
}

fn math_floor_mod_method(args: Option<&[Expr]>, types: &TypeEnv) -> NativeJavaStaticMethod {
    let left = args
        .and_then(|args| args.first())
        .and_then(|expr| expr_numeric_primitive(expr, types));
    let right = args
        .and_then(|args| args.get(1))
        .and_then(|expr| expr_numeric_primitive(expr, types));
    let primitive = numeric_binary_overload_primitive(left, right, PrimitiveType::Int);
    let return_primitive = if matches!(left, Some(PrimitiveType::Long))
        && !matches!(right, Some(PrimitiveType::Long))
    {
        PrimitiveType::Int
    } else {
        primitive
    };
    NativeJavaStaticMethod::MathFloorMod {
        primitive,
        return_primitive,
    }
}

fn math_binary_overload_primitive(args: Option<&[Expr]>, types: &TypeEnv) -> PrimitiveType {
    let Some([left, right]) = args else {
        return PrimitiveType::Int;
    };
    numeric_binary_overload_primitive(
        expr_numeric_primitive(left, types),
        expr_numeric_primitive(right, types),
        PrimitiveType::Int,
    )
}

fn math_unary_overload_primitive(
    args: Option<&[Expr]>,
    types: &TypeEnv,
    default: PrimitiveType,
) -> PrimitiveType {
    let Some([arg]) = args else {
        return default;
    };
    expr_numeric_primitive(arg, types).unwrap_or(default)
}

fn expr_numeric_primitive(expr: &Expr, types: &TypeEnv) -> Option<PrimitiveType> {
    let ty = infer_expr_type(expr, types);
    // Solved nullable boxed values retain an outer Optional carrier in the
    // shape environment. Nullability does not change numeric overload choice;
    // the selected primitive argument slot performs the checked unboxing.
    match crate::types::without_nullable(&crate::types::optional_element_type(&ty).unwrap_or(ty)) {
        JavaType::Primitive(primitive) => Some(*primitive),
        JavaType::Named { name, args } if args.is_empty() => {
            crate::stdlib::boxed_primitive_type(name)
        }
        _ => None,
    }
}

fn numeric_binary_overload_primitive(
    left: Option<PrimitiveType>,
    right: Option<PrimitiveType>,
    default: PrimitiveType,
) -> PrimitiveType {
    use PrimitiveType::*;
    match std::cmp::max(primitive_numeric_rank(left), primitive_numeric_rank(right)) {
        5 => Double,
        4 => Float,
        3 => Long,
        2 => Int,
        _ => default,
    }
}

fn primitive_numeric_rank(primitive: Option<PrimitiveType>) -> u8 {
    use PrimitiveType::*;
    match primitive {
        Some(Double) => 5,
        Some(Float) => 4,
        Some(Long) => 3,
        Some(Int | Short | Byte | Char) => 2,
        _ => 0,
    }
}

fn plan_java_class_static_call<'a>(
    receiver: Option<&'a Expr>,
    name: &str,
) -> Option<CallTargetPlan<'a>> {
    let Some(Expr::Var(receiver_name, _)) = receiver else {
        return None;
    };
    if crate::stdlib::canonical_external_receiver_type_key(receiver_name) == "Class"
        && name == "forName"
    {
        return Some(CallTargetPlan::JavaClassStatic {
            rust_name: "for_name".to_string(),
        });
    }
    None
}

fn plan_external_crate_receiver_call<'a>(
    receiver: &'a Expr,
    name: &str,
    arg_count: usize,
    facts: &FactSet,
    external_index: &ExternalFactLookupIndex<'_>,
    types: &TypeEnv,
) -> Option<CallTargetPlan<'a>> {
    let receiver_name = external_receiver_expr_type_key_with_index(
        receiver,
        name,
        facts,
        external_index,
        types,
        None,
    )?;
    let effect = external_index
        .external_api_effect_for_receiver_with_arity(Some(&receiver_name), name, Some(arg_count))
        .cloned()
        .or_else(|| {
            crate::external_packs::external_api_effect_for_receiver_with_arity(
                Some(&receiver_name),
                name,
                Some(arg_count),
            )
        })
        .or_else(|| {
            external_index
                .external_api_effect_for_receiver(Some(&receiver_name), name)
                .cloned()
        })
        .or_else(|| {
            crate::external_packs::external_api_effect_for_receiver(Some(&receiver_name), name)
        });
    if effect
        .as_ref()
        .is_some_and(|effect| effect.provenance != FactProvenance::ExternalLibraryPack)
    {
        return None;
    }
    let pack = external_index
        .external_library_pack_for_type(&receiver_name)
        .cloned()
        .or_else(|| crate::external_packs::external_library_pack_for_type(&receiver_name))?;
    if pack.mode != ExternalLibraryMode::RustCrateMapping {
        return None;
    }
    let mapping = facts
        .external_crate_api_mapping_for_receiver(
            &receiver_name,
            name,
            effect.as_ref().and_then(|effect| effect.arg_count),
        )
        .cloned()
        .or_else(|| {
            crate::external_packs::external_crate_api_mapping_for_receiver(
                &receiver_name,
                name,
                effect.as_ref().and_then(|effect| effect.arg_count),
            )
        });
    if effect.is_none() && mapping.is_none() {
        return None;
    }
    Some(CallTargetPlan::ExternalCrateReceiver {
        receiver,
        receiver_type: receiver_name.clone(),
        method_name: name.to_string(),
        crate_name: pack.rust_target.clone()?,
        rust_name: mapping
            .map(|mapping| mapping.rust_name)
            .unwrap_or_else(|| external_method_rust_name_with_external_index(&receiver_name, name, arg_count, external_index)),
        mutates_receiver: effect.as_ref().is_some_and(|effect| {
            effect.receiver_mutability == ReceiverMutabilityFact::MutatesReceiver
        }),
    })
}

fn plan_external_crate_static_call(
    receiver: &Expr,
    name: &str,
    arg_count: usize,
    facts: &FactSet,
    external_index: &ExternalFactLookupIndex<'_>,
    types: &TypeEnv,
) -> Option<CallTargetPlan<'static>> {
    let Expr::Var(receiver_name, _) = receiver else {
        return None;
    };
    if types.local_type(receiver_name).is_some()
        || (types.static_type_alias(receiver_name).is_none()
            && types.field_type(receiver_name).is_some())
    {
        return None;
    }
    if crate::stdlib::is_known_object_inherited_method(name, arg_count) {
        return None;
    }
    let receiver_key = types
        .static_type_alias(receiver_name)
        .map(crate::stdlib::canonical_external_receiver_type_key)
        .unwrap_or_else(|| crate::stdlib::canonical_external_receiver_type_key(receiver_name));
    if plan_native_java_static_owner_call(&receiver_key, name, None, types).is_some() {
        return None;
    }
    let effect = external_index
        .external_api_effect_for_receiver_with_arity(Some(&receiver_key), name, Some(arg_count))
        .cloned()
        .or_else(|| {
            crate::external_packs::external_api_effect_for_receiver_with_arity(
                Some(&receiver_key),
                name,
                Some(arg_count),
            )
        })
        .or_else(|| {
            external_index
                .external_api_effect_for_receiver(Some(&receiver_key), name)
                .cloned()
        })
        .or_else(|| {
            crate::external_packs::external_api_effect_for_receiver(Some(&receiver_key), name)
        })?;
    if effect.provenance != FactProvenance::ExternalLibraryPack {
        return None;
    }
    let pack = external_index
        .external_library_pack_for_type(&receiver_key)
        .cloned()
        .or_else(|| crate::external_packs::external_library_pack_for_type(&receiver_key))?;
    if pack.mode != ExternalLibraryMode::RustCrateMapping {
        return None;
    }
    let mapping = facts
        .external_crate_api_mapping_for_receiver(&receiver_key, name, effect.arg_count)
        .cloned()
        .or_else(|| {
            crate::external_packs::external_crate_api_mapping_for_receiver(
                &receiver_key,
                name,
                effect.arg_count,
            )
        });
    Some(CallTargetPlan::StaticOwner {
        owner: rust_static_owner_type_name_with_facts(&receiver_key, facts),
        rust_name: mapping
            .map(|mapping| mapping.rust_name)
            .unwrap_or_else(|| external_method_rust_name_with_external_index(&receiver_key, name, arg_count, external_index)),
    })
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct NativeNumericConstructor {
    pub primitive: PrimitiveType,
    pub argument_primitive: PrimitiveType,
    pub text: bool,
}
pub(crate) fn plan_native_numeric_constructor(
    ty: &JavaType, resolved: Option<&ResolvedConstructor>, args: &[Expr], types: &TypeEnv, facts: &FactSet,
) -> Option<NativeNumericConstructor> {
    if args.len() != 1 { return None; }
    let effective = crate::effective_facts::EffectiveFacts::new(facts);
    let primitive = effective.native_boxed_number_primitive(ty)?;
    let actual = infer_expr_type(&args[0], types);
    let actual = crate::types::optional_element_type(&actual).unwrap_or(actual);
    let text = actual == JavaType::String || resolved.and_then(|r| r.params.first()).is_some_and(|p| p.ty == JavaType::String)
        || matches!(args[0], Expr::Literal(crate::java_ir::Literal::Null));
    let actual_primitive = match actual { JavaType::Primitive(p) => Some(p), _ => effective.native_boxed_number_primitive(&actual) };
    let argument_primitive = if primitive == PrimitiveType::Float && actual_primitive == Some(PrimitiveType::Double) {
        PrimitiveType::Double
    } else { primitive };
    Some(NativeNumericConstructor { primitive, argument_primitive, text })
}

pub fn plan_new_target_with_facts(
    ty: &JavaType,
    resolved: Option<&ResolvedConstructor>,
    representations: &RepresentationPlan,
    facts: &FactSet,
    arg_count: usize,
) -> NewTargetPlan {
    let owner_ty = resolved
        .map(|resolved| resolved.constructed_type.clone())
        .unwrap_or_else(|| ty.clone());
    let rust_name = constructor_rust_name(&owner_ty, resolved, facts, arg_count);
    let external_crate = plan_external_crate_constructor(&owner_ty, &rust_name, facts, arg_count);
    let native_collection = plan_native_collection_constructor(&owner_ty, arg_count, facts);
    let native_string = plan_native_string_constructor(&owner_ty, arg_count, None, facts);
    NewTargetPlan::new(
        value_shape_for_java_type(representations, owner_ty),
        rust_name,
        external_crate,
        native_collection,
        native_string,
    )
}

pub fn plan_new_target_for_args_with_facts(
    ty: &JavaType,
    resolved: Option<&ResolvedConstructor>,
    representations: &RepresentationPlan,
    facts: &FactSet,
    args: &[Expr],
    types: &TypeEnv,
) -> NewTargetPlan {
    let owner_ty = resolved
        .map(|resolved| resolved.constructed_type.clone())
        .unwrap_or_else(|| ty.clone());
    let rust_name = constructor_rust_name(&owner_ty, resolved, facts, args.len());
    let external_crate = plan_external_crate_constructor(&owner_ty, &rust_name, facts, args.len());
    let native_collection =
        plan_native_collection_constructor_for_args(&owner_ty, args, types, facts)
            .or_else(|| plan_native_collection_constructor(&owner_ty, args.len(), facts));
    let native_string = plan_native_string_constructor(&owner_ty, args.len(), Some((args, types)), facts);
    let mut owner_shape = value_shape_for_java_type(representations, owner_ty);
    if native_collection.is_some() {
        crate::signature::project_semantic_hash_collection_view(
            &mut owner_shape,
            &types.type_parameter_names(),
            facts,
            representations,
        );
    }
    NewTargetPlan::new(
        owner_shape,
        rust_name,
        external_crate,
        native_collection,
        native_string,
    )
}

fn constructor_rust_name(
    owner_ty: &JavaType,
    resolved: Option<&ResolvedConstructor>,
    facts: &FactSet,
    arg_count: usize,
) -> String {
    let declared_owner = resolved.map(|constructor| constructor.declaring_type.as_str())
        .or_else(|| java_type_name(owner_ty));
    if let Some(owner @ ("java.util.StringTokenizer" | "StringTokenizer")) = declared_owner
        && matches!(arg_count, 1..=3)
        && !EffectiveFacts::new(facts).has_parsed_source_type_capability_for_name(owner)
        && crate::native_operation_backend::default_owner("java.util.StringTokenizer", facts)
        && facts.external_constructor_rust_result_for(owner, arg_count).is_some_and(|fact| {
            fact.returns_result && fact.provenance == crate::facts::FactProvenance::BuiltinExternalModel
        })
    {
        return format!("new_{arg_count}_result");
    }
    if let Some(owner @ ("java.io.ByteArrayOutputStream" | "ByteArrayOutputStream")) = declared_owner
        && arg_count == 1
        && !EffectiveFacts::new(facts).has_parsed_source_type_capability_for_name(owner)
        && crate::native_print_writer_original_provider::current(owner, facts)
        && facts.external_constructor_rust_result_for(owner, 1).is_some_and(|fact| {
            fact.returns_result && fact.provenance == crate::facts::FactProvenance::BuiltinExternalModel
        })
    {
        return "new_1".into();
    }
    if let Some(resolved) = resolved {
        let resolved_name = constructor_member_rust_name(&resolved.rust_name);
        // A selected emitted SOURCE declaration owns its member ABI. External
        // packs also carry simple-name aliases (for example HTSJDK's
        // BinaryCodec), which cannot rename an unrelated source constructor.
        if EffectiveFacts::new(facts)
            .has_parsed_source_type_capability_for_name(&resolved.declaring_type)
        {
            return resolved_name.to_string();
        }
        // Source/context summaries can resolve an external constructor before
        // overload-aware Rust naming has been applied. A bare `new` is not an
        // authoritative overload identity when the external contract exposes
        // multiple constructor arities (for example `File(path)` and
        // `File(parent, child)`). Recover that identity from the same facts
        // used by the unresolved path.
        if resolved_name == "new"
            && (builtin_facade_constructor_uses_arity_name(&resolved.declaring_type)
                || external_constructor_needs_arity_name(&resolved.declaring_type, facts))
        {
            return format!("new_{arg_count}");
        }
        if resolved_name == "new"
            && java_buffered_reader_capacity_constructor(&resolved.declaring_type, arg_count)
        {
            return "new_2".to_string();
        }
        return resolved_name.to_string();
    }
    let Some(type_name) = java_type_name(owner_ty) else {
        return "new".to_string();
    };
    if builtin_facade_constructor_uses_arity_name(type_name) {
        return format!("new_{arg_count}");
    }
    if java_buffered_reader_capacity_constructor(type_name, arg_count) {
        return "new_2".to_string();
    }
    if java_atomic_constructor_uses_zero_arg_name(type_name, arg_count) {
        return "new_0".to_string();
    }
    if external_constructor_needs_arity_name(type_name, facts) {
        format!("new_{arg_count}")
    } else {
        "new".to_string()
    }
}

fn java_buffered_reader_capacity_constructor(type_name: &str, arg_count: usize) -> bool {
    arg_count == 2
        && crate::stdlib::canonical_external_receiver_type_key(type_name) == "BufferedReader"
}

fn java_atomic_constructor_uses_zero_arg_name(type_name: &str, arg_count: usize) -> bool {
    arg_count == 0
        && matches!(
            crate::stdlib::canonical_external_receiver_type_key(type_name).as_str(),
            "AtomicBoolean" | "AtomicInteger" | "AtomicLong"
        )
}

fn constructor_member_rust_name(rust_name: &str) -> &str {
    rust_name.rsplit("::").next().unwrap_or(rust_name)
}

fn builtin_facade_constructor_uses_arity_name(type_name: &str) -> bool {
    crate::facts::external_type_name_matches(type_name, "java.io.File")
        || matches!(
            crate::stdlib::canonical_external_receiver_type_key(type_name).as_str(),
            "StringBuilder"
                | "StringBuffer"
                | "SplittableRandom"
                | "StringTokenizer"
                | "BitSet"
                | "JarEntry"
                | "ZipEntry"
                | "OutputStreamWriter"
        )
}

pub(crate) fn plan_native_string_constructor(
    owner_ty: &JavaType,
    arg_count: usize,
    args_and_types: Option<(&[Expr], &TypeEnv)>,
    facts: &FactSet,
) -> Option<NativeStringNewTarget> {
    let effective = crate::effective_facts::EffectiveFacts::new(facts);
    effective.native_jdk_string_owner(owner_ty)?;
    let first_type = args_and_types.and_then(|(args, types)| {
        args.first().map(|arg| {
            let ty = infer_expr_type(arg, types);
            crate::types::optional_element_type(&ty).unwrap_or(ty)
        })
    });
    if arg_count == 1 && first_type.as_ref().is_some_and(|ty| effective.native_jdk_string_owner(ty).is_some()) {
        return Some(NativeStringNewTarget::FromString);
    }
    if let Some(JavaType::Array(element)) = first_type.as_ref() {
        match (element.as_ref(), arg_count) {
            (JavaType::Primitive(PrimitiveType::Char), 1) => {
                return Some(NativeStringNewTarget::FromChars);
            }
            (JavaType::Primitive(PrimitiveType::Char), 3) => {
                return Some(NativeStringNewTarget::FromCharRange);
            }
            (JavaType::Primitive(PrimitiveType::Int), 3) => {
                return Some(NativeStringNewTarget::FromCodePointRange);
            }
            _ => {}
        }
    }
    if args_and_types.is_some()
        && !matches!(first_type.as_ref(),
        Some(JavaType::Array(element)) if matches!(element.as_ref(), JavaType::Primitive(PrimitiveType::Byte)))
    {
        return None;
    }
    if let Some((args, types)) = args_and_types {
        let final_type = args.last().map(|arg| {
            let ty = infer_expr_type(arg, types);
            crate::types::optional_element_type(&ty).unwrap_or(ty)
        });
        match (arg_count, final_type) {
            (2, Some(JavaType::String)) => return Some(NativeStringNewTarget::FromBytesWithName),
            (4, Some(JavaType::String)) => {
                return Some(NativeStringNewTarget::FromByteRangeWithName);
            }
            (
                2,
                Some(JavaType::Primitive(
                    PrimitiveType::Byte
                    | PrimitiveType::Short
                    | PrimitiveType::Char
                    | PrimitiveType::Int,
                )),
            ) => {
                return Some(NativeStringNewTarget::FromBytesWithHighByte);
            }
            (
                4,
                Some(JavaType::Primitive(
                    PrimitiveType::Byte
                    | PrimitiveType::Short
                    | PrimitiveType::Char
                    | PrimitiveType::Int,
                )),
            ) => {
                return Some(NativeStringNewTarget::FromByteRangeWithHighByte);
            }
            _ => {}
        }
        if matches!(arg_count, 2 | 4)
            && args.last().is_some_and(|arg| {
                let ty = infer_expr_type(arg, types);
                let ty = crate::types::optional_element_type(&ty).unwrap_or(ty);
                // The declared CLASS result can retain its original qualified
                // owner. Select the actual native provider in this lexical
                // universe instead of reconstructing identity from an alias.
                crate::external_original_reference_provider::selected(&ty, types, facts)
                    .is_some_and(|provider| provider.is_default_native_charset())
            })
        {
            return Some(if arg_count == 2 {
                NativeStringNewTarget::FromBytesWithCharset
            } else {
                NativeStringNewTarget::FromByteRangeWithCharset
            });
        }
    }
    match arg_count {
        1 => Some(NativeStringNewTarget::FromBytes),
        3 => Some(NativeStringNewTarget::FromByteRange),
        // The second/fourth argument owns the encoding contract. Without a
        // supported typed witness it must not be silently discarded.
        _ => None,
    }
}

pub fn external_facade_method_rust_name_for_abi(
    receiver_type: &str,
    method_name: &str,
    arg_count: usize,
    facts: &FactSet,
) -> String {
    external_method_rust_name(receiver_type, method_name, arg_count, facts)
}

pub fn external_facade_constructor_rust_name_for_abi(
    type_name: &str,
    arg_count: usize,
    facts: &FactSet,
) -> String {
    let owner_ty = JavaType::Named {
        name: type_name.to_string(),
        args: Vec::new(),
    };
    constructor_rust_name(&owner_ty, None, facts, arg_count)
}

pub(crate) fn unresolved_constructor_rust_name_for_facts(
    owner_ty: &JavaType,
    facts: &FactSet,
    arg_count: usize,
) -> String {
    constructor_rust_name(owner_ty, None, facts, arg_count)
}

pub(crate) fn external_method_rust_name(
    receiver_type: &str,
    method_name: &str,
    arg_count: usize,
    facts: &FactSet,
) -> String {
    external_method_rust_name_with_overload_check(receiver_type, method_name, arg_count, || {
        external_method_needs_arity_name(receiver_type, method_name, facts)
    })
}

pub(crate) fn external_method_rust_name_with_external_index(
    receiver_type: &str,
    method_name: &str,
    arg_count: usize,
    external_index: &ExternalFactLookupIndex<'_>,
) -> String {
    external_method_rust_name_with_overload_check(receiver_type, method_name, arg_count, || {
        external_method_needs_arity_name_with_external_index(
            receiver_type,
            method_name,
            external_index,
        )
    })
}

fn external_method_rust_name_with_overload_check(
    receiver_type: &str,
    method_name: &str,
    arg_count: usize,
    overload_check: impl FnOnce() -> bool,
) -> String {
    let base = external_method_base_rust_name(method_name);
    let receiver_key = crate::stdlib::canonical_external_receiver_type_key(receiver_type);
    if boxed_primitive_static_to_string_uses_unsuffixed_name(&receiver_key, &base, arg_count) {
        return base;
    }
    if receiver_key == "PrintStream"
        && matches!(base.as_str(), "print" | "println")
        && arg_count > 0
    {
        return format!("{base}_{arg_count}");
    }
    if java_platform_method_uses_suffix_only_for_multi_arg_overloads(&receiver_key, &base)
        && arg_count == 1
    {
        return base;
    }
    if overload_check() {
        format!("{base}_{arg_count}")
    } else {
        base
    }
}

fn external_method_needs_arity_name_with_external_index(
    receiver_type: &str,
    method_name: &str,
    external_index: &ExternalFactLookupIndex<'_>,
) -> bool {
    let facts = external_index.facts();
    let mut arities =
        external_method_arities_for_with_external_index(external_index, receiver_type, method_name);
    if !facts.disable_builtin_external_packs {
        arities.extend(crate::external_packs::external_api_arities_for_receiver(
            receiver_type,
            method_name,
        ));
        arities.extend(java_platform_method_arities_for(receiver_type, method_name));
    }
    arities.len() > 1
}

fn external_method_base_rust_name(method_name: &str) -> String {
    if method_name
        .strip_prefix('_')
        .is_some_and(|tail| tail.starts_with(|ch: char| ch.is_ascii_digit()))
    {
        method_name.to_string()
    } else {
        crate::parser::to_snake_case(method_name)
    }
}

fn boxed_primitive_static_to_string_uses_unsuffixed_name(
    receiver_key: &str,
    method_name: &str,
    arg_count: usize,
) -> bool {
    method_name == "to_string"
        && arg_count == 1
        && receiver_key
            .rsplit('.')
            .next()
            .and_then(crate::stdlib::boxed_primitive_type)
            .is_some()
}

fn java_platform_method_uses_suffix_only_for_multi_arg_overloads(
    receiver_key: &str,
    method_name: &str,
) -> bool {
    matches!(method_name, "read" | "write" | "sleep")
        && java_platform_method_arities_for(receiver_key, method_name).contains(&1)
}

fn external_method_rust_name_for_receiver(
    receiver: &Expr,
    method_name: &str,
    arg_count: usize,
    facts: &FactSet,
    external_index: &ExternalFactLookupIndex<'_>,
    types: &TypeEnv,
) -> Option<String> {
    let receiver_type = external_receiver_expr_type_key_with_index(
        receiver,
        method_name,
        facts,
        external_index,
        types,
        None,
    )?;
    Some(external_method_rust_name_with_external_index(
        &receiver_type,
        method_name,
        arg_count,
        external_index,
    ))
}

fn external_method_needs_arity_name(
    receiver_type: &str,
    method_name: &str,
    facts: &FactSet,
) -> bool {
    let mut arities = external_method_arities_for(facts, receiver_type, method_name);
    if !facts.disable_builtin_external_packs {
        arities.extend(crate::external_packs::external_api_arities_for_receiver(
            receiver_type,
            method_name,
        ));
        arities.extend(java_platform_method_arities_for(receiver_type, method_name));
    }
    arities.len() > 1
}

fn java_platform_method_arities_for(receiver_type: &str, method_name: &str) -> BTreeSet<usize> {
    (0..=4)
        .filter(|arity| {
            crate::external_packs::java_platform_api_effect_for_receiver_with_arity(
                receiver_type,
                method_name,
                Some(*arity),
            )
            .is_some()
        })
        .collect()
}

fn external_method_arities_for(
    facts: &FactSet,
    receiver_type: &str,
    method_name: &str,
) -> BTreeSet<usize> {
    facts
        .external_api_effect_facts
        .iter()
        .filter_map(|fact| {
            let fact_receiver = fact.receiver_type.as_deref()?;
            if !external_method_name_matches(&fact.method_name, method_name)
                || !external_method_receiver_matches(fact_receiver, receiver_type)
            {
                return None;
            }
            fact.arg_count
        })
        .collect()
}

fn external_method_arities_for_with_external_index(
    external_index: &ExternalFactLookupIndex<'_>,
    receiver_type: &str,
    method_name: &str,
) -> BTreeSet<usize> {
    let mut arities = BTreeSet::new();
    external_index.visit_external_api_effect_candidates(method_name, |fact| {
        let Some(fact_receiver) = fact.receiver_type.as_deref() else {
            return;
        };
        if external_method_receiver_matches(fact_receiver, receiver_type)
            && external_method_name_matches(&fact.method_name, method_name)
            && let Some(arg_count) = fact.arg_count
        {
            arities.insert(arg_count);
        }
    });
    arities
}

fn external_method_receiver_matches(fact_receiver: &str, query_receiver: &str) -> bool {
    if fact_receiver == query_receiver {
        return true;
    }
    let fact_aliases = external_method_receiver_aliases(fact_receiver);
    let query_aliases = external_method_receiver_aliases(query_receiver);
    if fact_aliases
        .iter()
        .any(|fact_alias| query_aliases.contains(fact_alias))
    {
        return true;
    }
    let fact_key = crate::stdlib::canonical_external_receiver_type_key(fact_receiver);
    let query_key = crate::stdlib::canonical_external_receiver_type_key(query_receiver);
    if fact_key == query_key {
        return true;
    }
    fact_key
        .rsplit('.')
        .next()
        .is_some_and(|simple| simple == query_key)
        || query_key
            .rsplit('.')
            .next()
            .is_some_and(|simple| simple == fact_key)
}

fn external_method_receiver_aliases(receiver: &str) -> BTreeSet<String> {
    let canonical = crate::stdlib::canonical_external_receiver_type_key(receiver);
    let mut aliases = BTreeSet::from([
        receiver.to_string(),
        canonical.clone(),
        crate::java_naming::rust_name_for_java_named_type(receiver),
        crate::java_naming::rust_name_for_java_named_type(&canonical),
    ]);
    if let Some(simple) = receiver.rsplit('.').next() {
        aliases.insert(simple.to_string());
        aliases.insert(crate::java_naming::rust_name_for_java_named_type(simple));
    }
    if let Some(simple) = canonical.rsplit('.').next() {
        aliases.insert(simple.to_string());
        aliases.insert(crate::java_naming::rust_name_for_java_named_type(simple));
    }
    aliases
}

fn external_method_name_matches(fact_method_name: &str, query_method_name: &str) -> bool {
    fact_method_name == query_method_name
        || crate::parser::to_snake_case(fact_method_name)
            == crate::parser::to_snake_case(query_method_name)
}

fn external_constructor_needs_arity_name(type_name: &str, facts: &FactSet) -> bool {
    let mut arities = external_constructor_arities_for(facts, type_name);
    if !facts.disable_builtin_external_packs {
        arities.extend(crate::external_packs::external_constructor_arities_for(
            type_name,
        ));
    }
    arities.len() > 1
}

fn external_constructor_arities_for(facts: &FactSet, type_name: &str) -> BTreeSet<usize> {
    facts
        .external_constructor_facts
        .iter()
        .filter(|fact| external_constructor_type_matches(&fact.type_name, type_name))
        .map(|fact| fact.arg_types.len())
        .collect()
}

fn external_constructor_type_matches(fact_type_name: &str, query_type_name: &str) -> bool {
    if fact_type_name == query_type_name {
        return true;
    }
    let fact_key = crate::stdlib::canonical_external_receiver_type_key(fact_type_name);
    let query_key = crate::stdlib::canonical_external_receiver_type_key(query_type_name);
    if fact_key == query_key {
        return true;
    }
    fact_key
        .rsplit('.')
        .next()
        .is_some_and(|simple| simple == query_key)
        || query_key
            .rsplit('.')
            .next()
            .is_some_and(|simple| simple == fact_key)
}

fn plan_native_collection_constructor(
    ty: &JavaType,
    arg_count: usize,
    facts: &FactSet,
) -> Option<NativeCollectionNewTarget> {
    let kind = native_collection_constructor_kind_with_facts(ty, facts)?;
    match arg_count {
        0 => Some(NativeCollectionNewTarget::Empty { kind }),
        1 => Some(NativeCollectionNewTarget::FromSingleArg { kind }),
        _ => None,
    }
}

pub(crate) fn plan_native_collection_constructor_for_args(
    ty: &JavaType,
    args: &[Expr],
    types: &TypeEnv,
    facts: &FactSet,
) -> Option<NativeCollectionNewTarget> {
    let kind = native_collection_constructor_kind_with_facts(ty, facts)?;
    match args {
        [] => Some(NativeCollectionNewTarget::Empty { kind }),
        [arg] if enum_map_constructor_class_token(ty, arg, types) => {
            Some(NativeCollectionNewTarget::Empty { kind })
        }
        [arg]
            if kind.supports_capacity_constructor()
                && is_integral_capacity_arg(arg, types, facts) =>
        {
            Some(NativeCollectionNewTarget::WithCapacity { kind })
        }
        [arg] if is_collection_source_arg(arg, types) => {
            let source_kind =
                crate::stdlib::java_collection_kind_for_type(&infer_expr_type(arg, types))?;
            Some(NativeCollectionNewTarget::FromSource { kind, source_kind })
        }
        [arg]
            if matches!(
                native_queue_receiver_kind(ty),
                Some(NativeQueueReceiverKind::PriorityQueue)
            ) && is_priority_queue_comparator_constructor_arg(arg, types, facts) =>
        {
            if priority_queue_comparator_constructor_arg_is_callback_param(arg, types) {
                Some(NativeCollectionNewTarget::PriorityQueueComparatorCallback { kind })
            } else if priority_queue_comparator_constructor_arg_is_callable_facade(arg, types) {
                Some(NativeCollectionNewTarget::PriorityQueueComparatorFacade { kind })
            } else if priority_queue_comparator_constructor_arg_is_comparator_object_binding(
                arg, types,
            ) {
                Some(NativeCollectionNewTarget::PriorityQueueComparator { kind })
            } else if priority_queue_comparator_constructor_arg_is_opaque_comparator(arg, types) {
                Some(NativeCollectionNewTarget::PriorityQueueComparatorUnsupported { kind })
            } else {
                Some(NativeCollectionNewTarget::PriorityQueueComparator { kind })
            }
        }
        [Expr::FieldAccess(owner, field, _)]
            if kind == crate::stdlib::JavaCollectionKind::SortedMap
                && field == "CASE_INSENSITIVE_ORDER"
                && native_utility_static_owner(Some(owner), None, types, facts, "String")
                    .is_some() =>
        {
            Some(NativeCollectionNewTarget::CaseInsensitiveStringMap { kind })
        }
        [_] => Some(NativeCollectionNewTarget::FromSingleArg { kind }),
        _ => None,
    }
}

fn enum_map_constructor_class_token(ty: &JavaType, arg: &Expr, types: &TypeEnv) -> bool {
    let (JavaType::Named { name, .. } | JavaType::Unknown(name)) = ty else {
        return false;
    };
    if crate::stdlib::canonical_external_receiver_type_key(name)
        .rsplit('.')
        .next()
        != Some("EnumMap")
    {
        return false;
    }
    matches!(
        infer_expr_type(arg, types),
        JavaType::Named { name, .. }
            if matches!(name.rsplit('.').next(), Some("Class" | "JavaClass"))
    )
}

fn native_collection_constructor_kind_with_facts(
    ty: &JavaType,
    facts: &FactSet,
) -> Option<crate::stdlib::JavaCollectionKind> {
    if let JavaType::Named { name, .. } | JavaType::Unknown(name) = ty
        && java_type_owner_is_parsed_source(name, &TypeEnv::default(), facts)
    {
        return None;
    }
    crate::stdlib::native_collection_constructor_kind_for_type(ty)
}

fn is_integral_capacity_arg(arg: &Expr, types: &TypeEnv, facts: &FactSet) -> bool {
    if let Expr::Call {
        receiver: Some(receiver),
        name,
        args,
        ..
    } = arg
        && args.is_empty()
        && matches!(
            plan_native_collection_receiver_call(receiver, name, None, types),
            Some(CallTargetPlan::NativeCollectionMethod {
                method: NativeCollectionMethod::Len,
                ..
            })
        )
    {
        return true;
    }
    let inferred = infer_expr_type(arg, types);
    let inferred = if matches!(inferred, JavaType::Unknown(_))
        && let Expr::Call {
            receiver,
            name,
            args,
            ..
        } = arg
    {
        let external_index = facts.external_lookup_index();
        external_call_effect_with_external_index(
            receiver.as_deref(),
            name,
            args,
            facts,
            &external_index,
            types,
            None,
        )
        .and_then(|effect| effect.return_type.clone())
        .unwrap_or(inferred)
    } else {
        inferred
    };
    match inferred {
        JavaType::Primitive(
            crate::java_ir::PrimitiveType::Byte
            | crate::java_ir::PrimitiveType::Short
            | crate::java_ir::PrimitiveType::Int
            | crate::java_ir::PrimitiveType::Long,
        ) => true,
        JavaType::Named { name, .. } => matches!(
            crate::stdlib::canonical_external_receiver_type_key(&name)
                .rsplit('.')
                .next(),
            Some("Byte" | "Short" | "Integer" | "Long")
        ),
        _ => false,
    }
}

fn is_collection_source_arg(arg: &Expr, types: &TypeEnv) -> bool {
    let arg_ty = infer_expr_type(arg, types);
    crate::stdlib::java_collection_kind_for_type(&arg_ty).is_some()
        || crate::types::sequence_element_type(&arg_ty).is_some()
}

fn is_priority_queue_comparator_constructor_arg(
    arg: &Expr,
    types: &TypeEnv,
    facts: &FactSet,
) -> bool {
    let arg_ty = infer_expr_type(arg, types);
    let arg_ty = crate::types::without_nullable(&arg_ty).clone();
    match &arg_ty {
        JavaType::Named { name, .. } | JavaType::Unknown(name) => {
            if crate::stdlib::canonical_external_receiver_type_key(name)
                .rsplit('.')
                .next()
                .is_some_and(|simple| simple == "Comparator")
            {
                return true;
            }
        }
        _ => {}
    }
    facts
        .hierarchy_subtype_policy(
            &arg_ty,
            &JavaType::Named {
                name: "Comparator".to_string(),
                args: Vec::new(),
            },
        )
        .reaches()
}

fn priority_queue_comparator_constructor_arg_is_opaque_comparator(
    arg: &Expr,
    types: &TypeEnv,
) -> bool {
    if is_anonymous_priority_queue_comparator_arg(arg) {
        return false;
    }
    let arg_ty = infer_expr_type(arg, types);
    let arg_ty = crate::types::without_nullable(&arg_ty).clone();
    match &arg_ty {
        JavaType::Named { name, .. } | JavaType::Unknown(name) => {
            crate::stdlib::canonical_external_receiver_type_key(name)
                .rsplit('.')
                .next()
                .is_some_and(|simple| simple == "Comparator")
        }
        _ => false,
    }
}

fn priority_queue_comparator_constructor_arg_is_callback_param(
    arg: &Expr,
    types: &TypeEnv,
) -> bool {
    let Expr::Var(name, _) = arg else {
        return false;
    };
    types.is_param(name)
        && priority_queue_comparator_constructor_arg_is_opaque_comparator(arg, types)
}

fn priority_queue_comparator_constructor_arg_is_callable_facade(
    arg: &Expr,
    types: &TypeEnv,
) -> bool {
    let Expr::Var(name, _) = arg else {
        return false;
    };
    types.is_callable_local(name)
        && priority_queue_comparator_constructor_arg_is_opaque_comparator(arg, types)
}

fn priority_queue_comparator_constructor_arg_is_comparator_object_binding(
    arg: &Expr,
    types: &TypeEnv,
) -> bool {
    let comparator_object_binding = match arg {
        Expr::Var(name, _) => {
            types.is_comparator_object_local(name) || types.is_comparator_object_field(name)
        }
        Expr::FieldAccess(receiver, field, _) if matches!(receiver.as_ref(), Expr::This) => {
            types.is_comparator_object_field(field)
        }
        _ => false,
    };
    comparator_object_binding
        && priority_queue_comparator_constructor_arg_is_opaque_comparator(arg, types)
}

fn is_anonymous_priority_queue_comparator_arg(arg: &Expr) -> bool {
    let Expr::New {
        ty,
        args,
        body: Some(_),
        ..
    } = arg
    else {
        return false;
    };
    args.is_empty() && concrete_type_simple_name_is(ty, "Comparator")
}

fn concrete_type_simple_name_is(ty: &JavaType, expected: &str) -> bool {
    match ty {
        JavaType::Nullable(inner) => concrete_type_simple_name_is(inner, expected),
        JavaType::Named { name, .. } | JavaType::Unknown(name) => {
            crate::stdlib::canonical_external_receiver_type_key(name)
                .rsplit('.')
                .next()
                .is_some_and(|simple| simple == expected)
        }
        _ => false,
    }
}

fn plan_external_crate_constructor(
    ty: &JavaType,
    rust_name: &str,
    facts: &FactSet,
    arg_count: usize,
) -> Option<ExternalCrateNewTarget> {
    let type_name = java_type_name(ty)?.to_string();
    let arg_types = vec![JavaType::Unknown("_".to_string()); arg_count];
    let constructor = facts
        .external_constructor_for(&type_name, &arg_types)
        .cloned()
        .or_else(|| crate::external_packs::external_constructor_for(&type_name, &arg_types))?;
    if constructor.provenance != FactProvenance::ExternalLibraryPack {
        return None;
    }
    let pack = facts
        .external_library_pack_for_type(&type_name)
        .cloned()
        .or_else(|| crate::external_packs::external_library_pack_for_type(&type_name))?;
    if pack.mode != ExternalLibraryMode::RustCrateMapping {
        return None;
    }
    let mapping = facts
        .external_crate_constructor_mapping_for(&type_name, arg_count)
        .cloned()
        .or_else(|| {
            crate::external_packs::external_crate_constructor_mapping_for(&type_name, arg_count)
        });
    Some(ExternalCrateNewTarget::new(
        pack.rust_target.clone()?,
        mapping
            .as_ref()
            .and_then(|mapping| mapping.rust_type_name.clone())
            .unwrap_or_else(|| {
                type_name
                    .rsplit('.')
                    .next()
                    .unwrap_or(&type_name)
                    .to_string()
            }),
        mapping
            .map(|mapping| mapping.rust_name)
            .unwrap_or_else(|| rust_name.to_string()),
    ))
}

fn java_type_name(ty: &JavaType) -> Option<&str> {
    match ty {
        JavaType::String => Some("String"),
        JavaType::Named { name, .. } | JavaType::Unknown(name) => Some(name),
        _ => None,
    }
}

pub fn resolved_call_arg_shapes(
    call: &ResolvedCall,
    arg_count: usize,
    signatures: &SignaturePlan,
) -> Vec<RustSlotShape> {
    (0..arg_count)
        .map(|index| {
            signatures
                .method_arg_shape_by_rust_name(&call.declaring_type, &call.rust_name, index)
                .unwrap_or_else(|| resolved_call_boundary_arg_shape(call, index))
        })
        .collect()
}

fn resolved_call_signature_arg_shapes(
    call: &ResolvedCall,
    arg_count: usize,
    signatures: &SignaturePlan,
) -> Option<Vec<RustSlotShape>> {
    let signature =
        signatures.method_signature_by_rust_name(&call.declaring_type, &call.rust_name)?;
    if signature.params().len() != arg_count {
        return None;
    }
    Some(
        signature
            .params()
            .iter()
            .enumerate()
            .map(|(index, param)| resolved_signature_arg_shape(call, index, param.shape()))
            .collect(),
    )
}

fn resolved_call_signature_arg_shapes_by_java_key(
    call: &ResolvedCall,
    source_name: &str,
    arg_count: usize,
    signatures: &SignaturePlan,
) -> Option<Vec<RustSlotShape>> {
    if call.arg_target_types.len() != arg_count {
        return None;
    }
    let signature = signatures.resolved_source_method_signature(call, source_name)?;
    if signature.params().len() != arg_count {
        return None;
    }
    Some(
        signature
            .params()
            .iter()
            .enumerate()
            .map(|(index, param)| resolved_signature_arg_shape(call, index, param.shape()))
            .collect(),
    )
}

fn resolved_call_signature_arg_shapes_by_args(
    call: &ResolvedCall,
    source_name: &str,
    args: &[Expr],
    signatures: &SignaturePlan,
    facts: &FactSet,
    types: &TypeEnv,
) -> Option<Vec<RustSlotShape>> {
    let arg_types = args
        .iter()
        .map(|arg| crate::types::infer_expr_type(arg, types))
        .collect::<Vec<_>>();
    let (_, signature) = signatures
        .method_signature_by_base_name_and_arg_types_with_facts(
            &call.declaring_type,
            source_name,
            &arg_types,
            facts,
        )
        .or_else(|| {
            signatures.method_signature_by_base_name_and_arg_types(
                &call.declaring_type,
                source_name,
                &arg_types,
            )
        })
        .or_else(|| {
            signatures.method_signature_by_base_name_and_arity(
                &call.declaring_type,
                source_name,
                args.len(),
            )
        })?;
    if signature.params().len() != args.len() {
        return None;
    }
    Some(
        signature
            .params()
            .iter()
            .enumerate()
            .map(|(index, param)| resolved_signature_arg_shape(call, index, param.shape()))
            .collect(),
    )
}

pub(crate) fn resolved_signature_arg_shape(
    call: &ResolvedCall,
    index: usize,
    solved: &RustSlotShape,
) -> RustSlotShape {
    if crate::inherited_members::java_type_contains_synthesized_source_wildcard(&solved.java_ty) {
        // Wildcard reification has replaced a pre-rewrite owner parameter
        // (for example `H extends Model<?>`) with a fresh callable generic
        // (`Model<W>`).  Rust infers W from the actual argument.  Overlaying
        // the Java resolver's stale H here reverses that ABI rewrite and can
        // request an impossible conversion between two identical carriers.
        // Protect the witness positions, not ordinary sibling method binders
        // which still need the resolver's caller-frame instantiation.
        return call.arg_target_types.get(index)
            .map(|inferred| {
                crate::shape_projection::specialize_resolved_argument_preserving_source_wildcards(
                    solved, inferred,
                )
            })
            .unwrap_or_else(|| solved.clone());
    }
    call.arg_target_types.get(index)
        .filter(|specialized| {
            // The emitted signature may have selected a more concrete native
            // carrier than the Java declaration (for example `Map<K,V>`
            // consistently backed by `TreeMap`, rendered as `BTreeMap`).  A
            // resolver `TreeMap -> Map` widening describes Java assignability,
            // not permission to replace that emitted ABI with `HashMap`.
            // Overlay only a true same-constructor generic specialization, or
            // a resolver-proven generic inference such as `T -> String`.
            java_types_have_same_erased_identity(&solved.java_ty, specialized)
                || call.invocation.as_ref().is_some_and(|r|call.invocation_is_consistent() && r.generic_formal_argument(index))
                || call.arg_coercions.iter().any(|coercion| {
                    coercion.arg_index == index
                        && coercion.kind == crate::java_ir::JavaCoercionKind::GenericInference
                })
        })
        .map(|specialized| {
            crate::shape_projection::specialize_slot_shape_java_type(solved, specialized)
        })
        .unwrap_or_else(|| solved.clone())
}

/// Reapplies resolver-owned generic instantiation after an emitted ABI plan
/// has supplied its authoritative ownership, view, and dispatch shapes.
pub(crate) fn specialize_resolved_call_argument_plan(
    plan: ArgumentLoweringPlan,
    call: &ResolvedCall,
) -> ArgumentLoweringPlan {
    match plan {
        ArgumentLoweringPlan::Shaped(shapes) => ArgumentLoweringPlan::Shaped(
            shapes
                .iter()
                .enumerate()
                .map(|(index, shape)| resolved_signature_arg_shape(call, index, shape))
                .collect(),
        ),
        other => other,
    }
}

/// Instantiate only declaration-proven binders in an emitted source ABI.
/// This also covers a null argument: its conversion evidence is NullToReference,
/// not GenericInference, but sibling arguments can still infer the method's
/// binder. Retain the solved carrier constructor and synthesized witnesses.
pub(crate) fn specialize_resolved_source_call_argument_plan(
    plan: ArgumentLoweringPlan,
    call: &ResolvedCall,
    owner_type_params: &[String],
    method: &crate::java_ir::MethodDecl,
) -> ArgumentLoweringPlan {
    let substitutions =
        crate::resolve::resolved_method_type_substitutions(owner_type_params, method, call);
    match plan {
        ArgumentLoweringPlan::Shaped(shapes) => ArgumentLoweringPlan::Shaped(
            shapes
                .into_iter()
                .enumerate()
                .map(|(index, shape)| {
                    let java_ty = crate::resolve::substitute_method_type_variables(
                        &shape.java_ty,
                        &substitutions,
                    );
                    let mut specialized =
                        crate::shape_projection::specialize_slot_shape_java_type(&shape, &java_ty);
                    let direct_binder = method
                        .params
                        .get(index)
                        .and_then(|param| match &param.ty {
                            JavaType::Unknown(name) => Some(name),
                            JavaType::Named { name, args } if args.is_empty() => Some(name),
                            _ => None,
                        })
                        .is_some_and(|name| {
                            owner_type_params.contains(name) || method.type_params.contains(name)
                        });
                    if direct_binder
                        && shape.dispatch == crate::slot_shape::DispatchShape::Concrete
                        && shape.view == crate::slot_shape::ViewShape::Native
                        && !shape.native_allocation.shared()
                        && matches!(
                            shape.ownership,
                            OwnershipShape::SharedBorrow | OwnershipShape::MutableBorrow
                        )
                    {
                        specialized.borrow_target = crate::slot_shape::BorrowTarget::Carrier;
                    }
                    specialized
                })
                .collect(),
        ),
        other => other,
    }
}

fn resolved_call_boundary_arg_shape(call: &ResolvedCall, index: usize) -> RustSlotShape {
    let java_ty = resolved_call_arg_target_type(call, index)
        .cloned()
        .unwrap_or_else(|| JavaType::Unknown(format!("{}:arg{index}", call.rust_name)));
    RustSlotShape::for_storage(java_ty)
}

pub(crate) fn resolved_call_arg_target_type(
    call: &ResolvedCall,
    index: usize,
) -> Option<&JavaType> {
    if let Some(receipt)=&call.invocation {
        return call.invocation_is_consistent().then(||receipt.argument_targets.get(index)).flatten();
    }
    // Coercion evidence describes each actual argument after overload and
    // variable-arity selection; arg_target_types retains formal array slots.
    call.arg_coercions
        .iter()
        .find(|coercion| coercion.arg_index == index)
        .map(|coercion| &coercion.target)
        .or_else(|| call.arg_target_types.get(index))
}

pub fn plan_call_arguments(
    resolved: Option<&ResolvedCall>,
    arg_count: usize,
    signatures: &SignaturePlan,
) -> ArgumentLoweringPlan {
    resolved
        .map(|call| {
            ArgumentLoweringPlan::Shaped(resolved_call_arg_shapes(call, arg_count, signatures))
        })
        .unwrap_or(ArgumentLoweringPlan::Unshaped { arg_count })
}

fn reference_stream_close_operation(
    receiver: &Expr,
    name: &str,
    arg_count: usize,
    resolved: Option<&ResolvedCall>,
    types: &TypeEnv,
    facts: &FactSet,
) -> Option<NativeJavaInstanceMethod> {
    let (method, formal) = match (name, arg_count) {
        ("close", 0) => (NativeJavaInstanceMethod::ReferenceStreamClose, Vec::new()),
        ("onClose" | "on_close", 1) => (
            NativeJavaInstanceMethod::ReferenceStreamOnClose,
            vec![JavaType::Named { name: "java.lang.Runnable".into(), args: Vec::new() }],
        ),
        _ => return None,
    };
    if resolved.is_some_and(|call| {
        call.kind != CallKind::Instance
            || !matches!(call.declaring_type.as_str(),
                "java.util.stream.BaseStream" | "BaseStream" | "java.util.stream.Stream" | "Stream")
    }) || !native_reference_stream_expression(receiver, types, facts)
        || !native_reference_stream_operation_backend(name, &formal, facts)
        || !crate::native_operation_backend::default_owner("java.util.stream.BaseStream", facts)
        || !crate::native_operation_backend::default_member(
            "java.util.stream.BaseStream", name, arg_count, &formal, facts,
        )
    {
        return None;
    }
    Some(method)
}

fn native_stream_argument_plan(
    receiver: Option<&Expr>,
    name: &str,
    resolved: Option<&ResolvedCall>,
    arg_count: usize,
    facts: &FactSet,
    types: &TypeEnv,
) -> Option<ArgumentLoweringPlan> {
    if arg_count != 1 || !matches!(name, "limit" | "onClose" | "on_close") {
        return None;
    }
    let CallTargetPlan::NativeJavaInstance { method, .. } =
        plan_call_target_with_facts_and_arity(receiver, name, arg_count, resolved, facts, types)
    else { return None; };
    let ty = match method {
        NativeJavaInstanceMethod::StreamLimit => JavaType::Primitive(PrimitiveType::Long),
        NativeJavaInstanceMethod::ReferenceStreamOnClose => crate::types::optional_java_type(
            JavaType::Named { name: "java.lang.Runnable".into(), args: Vec::new() },
        ),
        _ => return None,
    };
    Some(ArgumentLoweringPlan::Shaped(vec![RustSlotShape::for_storage(ty)]))
}

pub fn plan_call_arguments_with_facts(
    receiver: Option<&Expr>,
    name: &str,
    resolved: Option<&ResolvedCall>,
    arg_count: usize,
    signatures: &SignaturePlan,
    facts: &FactSet,
    types: &TypeEnv,
) -> ArgumentLoweringPlan {
    if let Some(plan) = native_stream_argument_plan(receiver, name, resolved, arg_count, facts, types) {
        return plan;
    }
    if let Some(shapes) = native_boxed_primitive_arg_shapes(receiver, name, arg_count, types) {
        return ArgumentLoweringPlan::Shaped(shapes);
    }
    if let Some(call) = resolved {
        if let Some(shapes) =
            native_collection_arg_shapes_with_facts(receiver, name, arg_count, types, facts)
        {
            return ArgumentLoweringPlan::Shaped(shapes);
        }
        // The facade ABI describes the concrete Rust boundary.  Java source
        // signatures only establish language-level parameter types and can
        // therefore be less specific about Rust borrowing (for example a
        // mutable byte buffer is merely `byte[]` in Java).
        if let Some(plan) =
            facade_abi_call_arg_plan_for_resolved(call, name, arg_count, None, facts, types)
        {
            return plan;
        }
        if let Some(plan) = facade_abi_call_arg_plan(receiver, name, arg_count, None, facts, types)
        {
            return plan;
        }
        if let Some(shapes) =
            resolved_call_signature_arg_shapes_by_java_key(call, name, arg_count, signatures)
        {
            return ArgumentLoweringPlan::Shaped(shapes);
        }
        if let Some(shapes) = resolved_call_signature_arg_shapes(call, arg_count, signatures) {
            return ArgumentLoweringPlan::Shaped(shapes);
        }
        if let Some(shapes) = external_call_arg_shapes_for_resolved(call, name, arg_count, facts) {
            return ArgumentLoweringPlan::Shaped(shapes);
        }
        if let Some(shapes) = external_call_arg_shapes(receiver, name, arg_count, facts, types) {
            return ArgumentLoweringPlan::Shaped(shapes);
        }
        return ArgumentLoweringPlan::Shaped(resolved_call_arg_shapes(call, arg_count, signatures));
    }

    // A facade ABI is a complete Rust boundary. Prefer it over a set of
    // per-argument effects, which may intentionally describe only selected
    // parameters; letting a partial effect set win fills the remaining slots
    // conservatively and can erase ABI facts such as `InputStream.read`'s
    // mutable byte buffer.
    facade_abi_call_arg_plan(receiver, name, arg_count, None, facts, types)
        .or_else(|| {
            external_call_arg_shapes(receiver, name, arg_count, facts, types)
                .map(ArgumentLoweringPlan::Shaped)
        })
        .or_else(|| {
            native_collection_arg_shapes_with_facts(receiver, name, arg_count, types, facts)
                .map(ArgumentLoweringPlan::Shaped)
        })
        .unwrap_or(ArgumentLoweringPlan::Unshaped { arg_count })
}

pub(crate) fn native_integral_text_argument_plan(
    method: NativeJavaStaticMethod,
    arg_count: usize,
) -> Option<ArgumentLoweringPlan> {
    let primitive = match method {
        NativeJavaStaticMethod::IntegralFormat { primitive, .. } if arg_count == 1 => primitive,
        NativeJavaStaticMethod::IntegralToString { primitive } if matches!(arg_count, 1 | 2) => {
            primitive
        }
        _ => return None,
    };
    let mut shapes = vec![RustSlotShape::for_storage(JavaType::Primitive(primitive))];
    if arg_count == 2 {
        shapes.push(RustSlotShape::for_storage(JavaType::Primitive(
            PrimitiveType::Int,
        )));
    }
    Some(ArgumentLoweringPlan::Shaped(shapes))
}

pub(crate) fn native_floating_classification_argument_plan(
    method: NativeJavaStaticMethod,
    arg_count: usize,
) -> Option<ArgumentLoweringPlan> {
    let NativeJavaStaticMethod::FloatingClassification { primitive, .. } = method else {
        return None;
    };
    (arg_count == 1).then(|| ArgumentLoweringPlan::Shaped(vec![
        RustSlotShape::for_storage(JavaType::Primitive(primitive)),
    ]))
}

pub fn plan_call_arguments_with_facts_and_args(
    receiver: Option<&Expr>,
    name: &str,
    resolved: Option<&ResolvedCall>,
    args: &[Expr],
    signatures: &SignaturePlan,
    facts: &FactSet,
    types: &TypeEnv,
) -> ArgumentLoweringPlan {
    let arg_count = args.len();
    if let Some(plan) = native_stream_argument_plan(receiver, name, resolved, arg_count, facts, types) {
        return plan;
    }
    if matches!(name, "isInfinite" | "is_infinite" | "isFinite" | "is_finite")
        && let CallExprPlan::Target(CallTargetPlan::NativeJavaStatic { method }) =
            plan_call_expr(receiver, name, args, resolved, facts, types)
        && let Some(plan) = native_floating_classification_argument_plan(method, arg_count)
    {
        return plan;
    }
    if is_character_intrinsic_name(name)
        && let CallExprPlan::Target(CallTargetPlan::NativeJavaStatic {
            method: NativeJavaStaticMethod::CharacterTransform { primitive, .. }
                | NativeJavaStaticMethod::CharacterPredicate { primitive, .. },
        }) = plan_call_expr(receiver, name, args, resolved, facts, types)
    {
        return ArgumentLoweringPlan::Shaped(vec![RustSlotShape::for_storage(
            JavaType::Primitive(primitive),
        )]);
    }
    if let CallTargetPlan::NativeJavaStatic { method } =
        plan_call_target_with_facts_and_arity(receiver, name, arg_count, resolved, facts, types)
        && let Some(plan) = native_integral_text_argument_plan(method, arg_count)
    {
        // The native formal, not the actual char/byte/boxed carrier, owns
        // widening and checked unboxing. Share the plan with effect analysis.
        return plan;
    }
    if matches!(name, "nextDown" | "next_down")
        && arg_count == 1
        && matches!(
            plan_call_target_with_facts_and_arity(
                receiver, name, arg_count, resolved, facts, types,
            ),
            CallTargetPlan::NativeJavaStatic {
                method: NativeJavaStaticMethod::MathNextDown { .. },
            }
        )
    {
        let primitive = if expr_numeric_primitive(&args[0], types).unwrap_or(PrimitiveType::Double)
            == PrimitiveType::Double
        {
            PrimitiveType::Double
        } else {
            PrimitiveType::Float
        };
        return ArgumentLoweringPlan::Shaped(vec![RustSlotShape::for_storage(
            JavaType::Primitive(primitive),
        )]);
    }
    if name == "scalb"
        && arg_count == 2
        && matches!(
            plan_call_target_with_facts_and_arity(
                receiver, name, arg_count, resolved, facts, types,
            ),
            CallTargetPlan::NativeJavaStatic {
                method: NativeJavaStaticMethod::MathScalb { .. },
            }
        )
    {
        // The native boundary is shared by emission and exception analysis.
        // Source lookalikes must first pass the ordinary owner/target proof.
        let primitive = if expr_numeric_primitive(&args[0], types).unwrap_or(PrimitiveType::Double)
            == PrimitiveType::Double
        {
            PrimitiveType::Double
        } else {
            PrimitiveType::Float
        };
        return ArgumentLoweringPlan::Shaped(vec![
            RustSlotShape::for_storage(JavaType::Primitive(primitive)),
            RustSlotShape::for_storage(JavaType::Primitive(PrimitiveType::Int)),
        ]);
    }
    if let Some(receiver) = receiver {
        let ty = crate::types::infer_expr_type(receiver, types);
        let base = crate::types::optional_element_type(&ty).unwrap_or(ty);
        let effective = crate::effective_facts::EffectiveFacts::new(facts);
        if let JavaType::Named {
            args: type_args, ..
        } = &base
            && let Some(functional) = effective.native_functional_carrier(&base)
            && functional.method() == name
            && functional.inputs().len() == arg_count
            && let Some(inputs) = functional.input_types(type_args)
        {
            return ArgumentLoweringPlan::Shaped(
                inputs
                    .into_iter()
                    .map(|ty| {
                        crate::shape_projection::storage_arg_shape_with_effective_facts(
                            ty, &effective,
                        )
                    })
                    .collect(),
            );
        }
    }
    if let Some(shapes) = native_boxed_primitive_arg_shapes(receiver, name, arg_count, types) {
        return ArgumentLoweringPlan::Shaped(shapes);
    }
    if let Some(shapes) = native_string_search_arg_shapes(receiver, name, args, types) {
        return ArgumentLoweringPlan::Shaped(shapes);
    }
    if let Some(call) = resolved {
        if let Some(shapes) =
            native_collection_arg_shapes_with_facts(receiver, name, arg_count, types, facts)
        {
            return ArgumentLoweringPlan::Shaped(shapes);
        }
        if let Some(plan) =
            facade_abi_call_arg_plan_for_resolved(call, name, arg_count, Some(args), facts, types)
        {
            return plan;
        }
        // Resolution may retain a synthetic or hierarchy declaring owner;
        // the receiver's declared type can still name the concrete facade.
        if let Some(plan) =
            facade_abi_call_arg_plan(receiver, name, arg_count, Some(args), facts, types)
        {
            return plan;
        }
        if call.rust_name == crate::parser::to_snake_case(name)
            && let Some(shapes) =
                inherited_external_call_arg_shapes(receiver, name, arg_count, facts, types)
        {
            return ArgumentLoweringPlan::Shaped(shapes);
        }
        if let Some(shapes) =
            resolved_call_signature_arg_shapes_by_java_key(call, name, arg_count, signatures)
        {
            return ArgumentLoweringPlan::Shaped(shapes);
        }
        if let Some(shapes) = resolved_call_signature_arg_shapes(call, arg_count, signatures) {
            return ArgumentLoweringPlan::Shaped(shapes);
        }
        if let Some(shapes) =
            resolved_call_signature_arg_shapes_by_args(call, name, args, signatures, facts, types)
        {
            return ArgumentLoweringPlan::Shaped(shapes);
        }
        if let Some(shapes) = external_call_arg_shapes_for_resolved(call, name, arg_count, facts) {
            return ArgumentLoweringPlan::Shaped(shapes);
        }
        if let Some(shapes) = external_call_arg_shapes(receiver, name, arg_count, facts, types) {
            return ArgumentLoweringPlan::Shaped(shapes);
        }
        return ArgumentLoweringPlan::Shaped(resolved_call_arg_shapes(call, arg_count, signatures));
    }

    facade_abi_call_arg_plan(receiver, name, arg_count, Some(args), facts, types)
        .or_else(|| {
            external_call_arg_shapes_with_args(receiver, name, args, facts, types)
                .map(ArgumentLoweringPlan::Shaped)
        })
        .or_else(|| {
            native_collection_arg_shapes_with_facts(receiver, name, arg_count, types, facts)
                .map(ArgumentLoweringPlan::Shaped)
        })
        .or_else(|| {
            conservative_external_mutator_arg_shapes(receiver, name, args, signatures, facts, types)
                .map(ArgumentLoweringPlan::Shaped)
        })
        .unwrap_or(ArgumentLoweringPlan::Unshaped { arg_count })
}

fn inherited_external_call_arg_shapes(
    receiver: Option<&Expr>,
    name: &str,
    arg_count: usize,
    facts: &FactSet,
    types: &TypeEnv,
) -> Option<Vec<RustSlotShape>> {
    let receiver_ty = receiver.map(|receiver| infer_expr_type(receiver, types))?;
    let receiver_ty = crate::types::optional_element_type(&receiver_ty).unwrap_or(receiver_ty);
    let direct_owner = java_type_name(&receiver_ty)?;
    let inherited_owner =
        external_argument_owner_from_reachable_hierarchy(direct_owner, name, arg_count, facts)?;
    let effective_facts = EffectiveFacts::new(facts);
    let inherited_receiver_ty = JavaType::Named {
        name: inherited_owner.clone(),
        args: Vec::new(),
    };
    (0..arg_count)
        .map(|index| {
            facts
                .external_api_argument_effect_for_receiver_with_arity(
                    Some(&inherited_owner),
                    name,
                    Some(arg_count),
                    index,
                )
                .cloned()
                .or_else(|| {
                    (!facts.disable_builtin_external_packs)
                        .then(|| {
                            crate::external_packs::external_api_argument_effect_for_receiver_with_arity(
                                Some(&inherited_owner),
                                name,
                                Some(arg_count),
                                index,
                            )
                        })
                        .flatten()
                })
                .map(|effect| {
                    argument_shape_from_external_effect(
                        &effect,
                        Some(&inherited_receiver_ty),
                        &effective_facts,
                    )
                })
        })
        .collect()
}

/// Boxed Java primitives use value carriers in Rust.  Their instance-method
/// arguments therefore cross an unboxing boundary even though resolution
/// still records the source-level wrapper type (`Integer`, `Long`, ...).
/// Plan that boundary explicitly so nullable fields and borrowed projections
/// become copy values before native primitive lowering consumes them.
fn native_boxed_primitive_arg_shapes(
    receiver: Option<&Expr>,
    name: &str,
    arg_count: usize,
    types: &TypeEnv,
) -> Option<Vec<RustSlotShape>> {
    if !matches!(name, "compareTo" | "compare_to") || arg_count != 1 {
        return None;
    }
    let receiver_ty = receiver.map(|receiver| infer_expr_type(receiver, types))?;
    let source = match crate::types::without_nullable(&receiver_ty).clone() {
        JavaType::Primitive(source) => source,
        JavaType::Named { name, .. } | JavaType::Unknown(name) => {
            crate::stdlib::boxed_primitive_type(name.rsplit('.').next().unwrap_or(&name))?
        }
        _ => return None,
    };
    Some(vec![RustSlotShape::conservative(JavaType::Primitive(
        source,
    ))])
}

fn native_string_search_arg_shapes(
    receiver: Option<&Expr>,
    name: &str,
    args: &[Expr],
    types: &TypeEnv,
) -> Option<Vec<RustSlotShape>> {
    if !matches!(
        name,
        "indexOf" | "index_of" | "lastIndexOf" | "last_index_of"
    ) || !matches!(args.len(), 1 | 2)
        || receiver
            .map(|receiver| infer_expr_type(receiver, types))
            .and_then(|ty| crate::types::optional_element_type(&ty).or(Some(ty)))
            != Some(JavaType::String)
    {
        return None;
    }
    let needle_ty = infer_expr_type(&args[0], types);
    let needle_element =
        crate::types::optional_element_type(&needle_ty).unwrap_or_else(|| needle_ty.clone());
    let is_character = matches!(needle_element, JavaType::Primitive(PrimitiveType::Char))
        || matches!(&needle_element, JavaType::Named { name, .. }
            if crate::stdlib::canonical_external_receiver_type_key(name) == "Character");
    if !is_character {
        return None;
    }
    let mut shapes = vec![RustSlotShape::for_storage(JavaType::Primitive(
        PrimitiveType::Char,
    ))];
    if args.len() == 2 {
        shapes.push(RustSlotShape::for_storage(JavaType::Primitive(
            PrimitiveType::Int,
        )));
    }
    Some(shapes)
}

pub fn native_collection_arg_shapes_with_facts(
    receiver: Option<&Expr>,
    name: &str,
    arg_count: usize,
    types: &TypeEnv,
    facts: &FactSet,
) -> Option<Vec<RustSlotShape>> {
    let receiver = receiver?;
    let receiver_ty = infer_expr_type(receiver, types);
    let receiver_ty = effective_native_collection_receiver_type(&receiver_ty);
    let method = if native_queue_receiver_kind(&receiver_ty).is_some()
        && is_queue_head_peek_method(name)
        && arg_count == 0
    {
        NativeCollectionMethod::QueuePeek
    } else if native_queue_receiver_kind(&receiver_ty).is_some()
        && is_queue_head_poll_method(name)
        && arg_count == 0
    {
        NativeCollectionMethod::QueuePoll
    } else if native_queue_receiver_kind(&receiver_ty).is_some()
        && is_queue_head_read_method(name)
        && arg_count == 0
    {
        NativeCollectionMethod::QueueElement
    } else if native_queue_receiver_kind(&receiver_ty).is_some()
        && is_queue_tail_read_method(name)
        && arg_count == 0
    {
        NativeCollectionMethod::QueueLastElement
    } else if native_queue_receiver_kind(&receiver_ty).is_some()
        && is_queue_head_remove_method(name)
        && arg_count == 0
    {
        NativeCollectionMethod::QueueRemove
    } else if native_queue_receiver_kind(&receiver_ty).is_some()
        && is_queue_tail_remove_method(name)
        && arg_count == 0
    {
        NativeCollectionMethod::QueueLastRemove
    } else if matches!(
        native_queue_receiver_kind(&receiver_ty),
        Some(NativeQueueReceiverKind::ArrayBlockingQueue)
    ) && name == "offer"
        && arg_count == 3
    {
        NativeCollectionMethod::ArrayBlockingQueueTimedOffer
    } else if matches!(
        native_queue_receiver_kind(&receiver_ty),
        Some(NativeQueueReceiverKind::ArrayBlockingQueue)
    ) && name == "poll"
        && arg_count == 2
    {
        NativeCollectionMethod::ArrayBlockingQueueTimedPoll
    } else if matches!(
        native_queue_receiver_kind(&receiver_ty),
        Some(NativeQueueReceiverKind::ArrayBlockingQueue)
    ) && name == "take"
        && arg_count == 0
    {
        NativeCollectionMethod::ArrayBlockingQueueTake
    } else if matches!(
        native_queue_receiver_kind(&receiver_ty),
        Some(NativeQueueReceiverKind::ArrayBlockingQueue)
    ) && name == "remainingCapacity"
        && arg_count == 0
    {
        NativeCollectionMethod::ArrayBlockingQueueRemainingCapacity
    } else if matches!(
        crate::stdlib::native_collection_receiver_kind_for_type(&receiver_ty),
        Some(crate::stdlib::JavaCollectionKind::List)
    ) && name == "add"
        && arg_count == 2
    {
        NativeCollectionMethod::ListInsert
    } else {
        match plan_native_collection_receiver_call(receiver, name, None, types)? {
            CallTargetPlan::NativeCollectionMethod { method, .. } => method,
            _ => return None,
        }
    };
    native_collection_method_arg_shapes(&receiver_ty, method, arg_count, facts)
}

pub(crate) fn native_collection_method_arg_shapes(
    receiver_ty: &JavaType,
    method: NativeCollectionMethod,
    arg_count: usize,
    facts: &FactSet,
) -> Option<Vec<RustSlotShape>> {
    let effective_facts = EffectiveFacts::new(facts);
    let receiver_ty = effective_native_collection_receiver_type(receiver_ty);
    let shapes = match method {
        NativeCollectionMethod::ListAdd
        | NativeCollectionMethod::QueueInsert { .. }
        | NativeCollectionMethod::PriorityQueueAdd
        | NativeCollectionMethod::ArrayBlockingQueueAdd
        | NativeCollectionMethod::ArrayBlockingQueueOffer
        | NativeCollectionMethod::ArrayBlockingQueuePut
        | NativeCollectionMethod::SetInsert
            if arg_count == 1 =>
        {
            vec![collection_element_arg_shape_with_effective_facts(
                &receiver_ty,
                &effective_facts,
            )?]
        }
        NativeCollectionMethod::ListInsert if arg_count == 2 => {
            vec![
                RustSlotShape::for_storage(JavaType::Primitive(PrimitiveType::Int)),
                collection_element_arg_shape_with_effective_facts(&receiver_ty, &effective_facts)?,
            ]
        }
        NativeCollectionMethod::ArrayBlockingQueueTimedOffer if arg_count == 3 => vec![
            collection_element_arg_shape_with_effective_facts(&receiver_ty, &effective_facts)?,
            RustSlotShape::for_storage(JavaType::Primitive(PrimitiveType::Long)),
            RustSlotShape::for_storage(JavaType::Named {
                name: "TimeUnit".to_string(),
                args: Vec::new(),
            }),
        ],
        NativeCollectionMethod::ArrayBlockingQueueTimedPoll if arg_count == 2 => vec![
            RustSlotShape::for_storage(JavaType::Primitive(PrimitiveType::Long)),
            RustSlotShape::for_storage(JavaType::Named {
                name: "TimeUnit".to_string(),
                args: Vec::new(),
            }),
        ],
        NativeCollectionMethod::ArrayBlockingQueueTake
        | NativeCollectionMethod::ArrayBlockingQueueRemainingCapacity
            if arg_count == 0 =>
        {
            Vec::new()
        }
        NativeCollectionMethod::AddAll
        | NativeCollectionMethod::RemoveAll
        | NativeCollectionMethod::ContainsAll
        | NativeCollectionMethod::RetainAll
        | NativeCollectionMethod::Extend
            if arg_count == 1 =>
        {
            vec![storage_arg_shape_with_effective_facts(
                receiver_ty.clone(),
                &effective_facts,
            )]
        }
        NativeCollectionMethod::ListHashCode
        | NativeCollectionMethod::SetHashCode
        | NativeCollectionMethod::MapHashCode
            if arg_count == 0 =>
        {
            Vec::new()
        }
        NativeCollectionMethod::MapInsert | NativeCollectionMethod::MapPutIfAbsent
            if arg_count == 2 =>
        {
            let (key_ty, value_ty) = crate::stdlib::java_map_type_args(&receiver_ty)?;
            vec![
                storage_arg_shape_with_effective_facts(key_ty.clone(), &effective_facts),
                storage_arg_shape_with_effective_facts(value_ty.clone(), &effective_facts),
            ]
        }
        NativeCollectionMethod::MapGetOrDefault if arg_count == 2 => {
            let (key_ty, value_ty) = crate::stdlib::java_map_type_args(&receiver_ty)?;
            vec![
                borrowed_sequence_element_shape(key_ty.clone()),
                storage_arg_shape_with_effective_facts(value_ty.clone(), &effective_facts),
            ]
        }
        NativeCollectionMethod::ListGet if arg_count == 1 => {
            vec![RustSlotShape::for_storage(JavaType::Primitive(
                PrimitiveType::Int,
            ))]
        }
        NativeCollectionMethod::ListSubList if arg_count == 2 => {
            vec![
                RustSlotShape::for_storage(JavaType::Primitive(PrimitiveType::Int)),
                RustSlotShape::for_storage(JavaType::Primitive(PrimitiveType::Int)),
            ]
        }
        NativeCollectionMethod::ListIndexOf if arg_count == 1 => {
            let element_ty = crate::types::sequence_element_type(&receiver_ty)?;
            vec![borrowed_sequence_element_shape(element_ty.clone())]
        }
        NativeCollectionMethod::ListSet if arg_count == 2 => {
            let element_ty = crate::types::sequence_element_type(&receiver_ty)?;
            vec![
                RustSlotShape::for_storage(JavaType::Primitive(PrimitiveType::Int)),
                collection_element_arg_shape_with_effective_facts(&receiver_ty, &effective_facts)
                    .unwrap_or_else(|| {
                        storage_arg_shape_with_effective_facts(element_ty.clone(), &effective_facts)
                    }),
            ]
        }
        NativeCollectionMethod::ListRemoveIndex if arg_count == 1 => {
            vec![RustSlotShape::for_storage(JavaType::Primitive(
                PrimitiveType::Int,
            ))]
        }
        NativeCollectionMethod::ListRemoveObject if arg_count == 1 => {
            let element_ty = crate::types::sequence_element_type(&receiver_ty)?;
            vec![borrowed_sequence_element_shape(element_ty.clone())]
        }
        NativeCollectionMethod::QueueElement
        | NativeCollectionMethod::QueuePeek
        | NativeCollectionMethod::QueuePoll
        | NativeCollectionMethod::QueueRemove
            if arg_count == 0 =>
        {
            Vec::new()
        }
        NativeCollectionMethod::Contains if arg_count == 1 => {
            let element_ty = crate::types::sequence_element_type(&receiver_ty)?;
            vec![borrowed_sequence_element_shape(element_ty.clone())]
        }
        NativeCollectionMethod::SetRemove if arg_count == 1 => {
            let element_ty = crate::types::sequence_element_type(&receiver_ty)?;
            vec![borrowed_sequence_element_shape(element_ty.clone())]
        }
        NativeCollectionMethod::MapGet
        | NativeCollectionMethod::MapRemove
        | NativeCollectionMethod::MapContainsKey
            if arg_count == 1 =>
        {
            let (key_ty, _) = crate::stdlib::java_map_type_args(&receiver_ty)?;
            vec![borrowed_sequence_element_shape(key_ty.clone())]
        }
        NativeCollectionMethod::MapContainsValue if arg_count == 1 => {
            let (_, value_ty) = crate::stdlib::java_map_type_args(&receiver_ty)?;
            vec![borrowed_sequence_element_shape(value_ty.clone())]
        }
        NativeCollectionMethod::MapLowerKey
        | NativeCollectionMethod::MapFloorKey
        | NativeCollectionMethod::MapCeilingKey
        | NativeCollectionMethod::MapHigherKey
            if arg_count == 1 =>
        {
            let (key_ty, _) = crate::stdlib::java_map_type_args(&receiver_ty)?;
            vec![borrowed_sequence_element_shape(key_ty.clone())]
        }
        NativeCollectionMethod::MapValues if arg_count == 0 => Vec::new(),
        NativeCollectionMethod::MapFirstKey | NativeCollectionMethod::MapLastKey
            if arg_count == 0 =>
        {
            Vec::new()
        }
        NativeCollectionMethod::ToArray { .. } if matches!(arg_count, 0 | 1) => Vec::new(),
        NativeCollectionMethod::Iterator if arg_count == 0 => Vec::new(),
        NativeCollectionMethod::ListIterator if arg_count == 0 => Vec::new(),
        NativeCollectionMethod::ListIterator if arg_count == 1 => {
            vec![RustSlotShape::for_storage(JavaType::Primitive(
                PrimitiveType::Int,
            ))]
        }
        _ => return None,
    };
    Some(shapes)
}

fn collection_element_arg_shape_with_effective_facts(
    receiver_ty: &JavaType,
    facts: &EffectiveFacts<'_>,
) -> Option<RustSlotShape> {
    let element_ty = crate::types::sequence_element_type(receiver_ty)
        .or_else(|| raw_sequence_receiver_erased_element_type(receiver_ty))?;
    Some(storage_arg_shape_with_effective_facts(element_ty, facts))
}

pub(crate) fn raw_sequence_receiver_erased_element_type(
    receiver_ty: &JavaType,
) -> Option<JavaType> {
    let JavaType::Named { name, args } = receiver_ty else {
        return None;
    };
    if !args.is_empty()
        || !crate::stdlib::java_collection_kind_for_name(name).is_some_and(|kind| {
            kind == crate::stdlib::JavaCollectionKind::List || kind.is_set_like()
        })
    {
        return None;
    }
    Some(JavaType::Named {
        name: "Object".to_string(),
        args: Vec::new(),
    })
}

pub(crate) fn plan_native_collection_extend_arg(
    receiver_ty: &JavaType,
    receiver_shape: &RustSlotShape,
    arg_shape: &RustSlotShape,
) -> Option<NativeCollectionExtendArgPlan> {
    // A semantic view and its nominal type are one shape decision. Local
    // inference can still retain the initializer's LinkedHashSet type while
    // its solved ABI is Set + JavaSemanticHash; do not split that pair.
    let receiver_ty = effective_native_collection_receiver_type(
        if receiver_shape.view == ViewShape::JavaSemanticHash {
            &receiver_shape.java_ty
        } else {
            receiver_ty
        },
    );
    // A Java bulk insertion copies references out of its source collection.
    // A loop variable for an inner `List<? extends T>` is represented as a
    // shared borrow of the native Vec, but its view remains `Native` rather
    // than `Slice`.  Ownership plus sequence identity is the authoritative
    // distinction here; requiring the incidental Slice view sent that case
    // through the owned-source path and emitted `Vec::extend(&Vec<T>)`.
    let borrowed_sequence = arg_shape.ownership == OwnershipShape::SharedBorrow
        && (arg_shape.view == ViewShape::Slice
            || crate::types::sequence_element_type(&arg_shape.java_ty).is_some()
            || crate::types::optional_element_type(&arg_shape.java_ty)
                .and_then(|ty| crate::types::sequence_element_type(&ty))
                .is_some());
    if borrowed_sequence {
        let element_ty = crate::types::sequence_element_type(&receiver_ty)?;
        return Some(NativeCollectionExtendArgPlan::BorrowedSequenceSource {
            element_shape: RustSlotShape::for_storage(element_ty),
        });
    }

    let mut slot_shape = RustSlotShape::for_storage(receiver_ty);
    if matches!(
        receiver_shape.view,
        ViewShape::Native | ViewShape::JavaSemanticHash
    ) {
        // Bulk insertion must target the receiver's actual equality carrier,
        // not reconstruct a structural HashSet from its Java nominal type.
        slot_shape.view = receiver_shape.view.clone();
    }
    Some(NativeCollectionExtendArgPlan::OwnedSource { slot_shape })
}

fn effective_native_collection_receiver_type(receiver_ty: &JavaType) -> JavaType {
    crate::types::optional_element_type(receiver_ty)
        .filter(|element_ty| crate::stdlib::java_collection_kind_for_type(element_ty).is_some())
        .unwrap_or_else(|| receiver_ty.clone())
}

pub(crate) fn external_call_arg_shapes(
    receiver: Option<&Expr>,
    name: &str,
    arg_count: usize,
    facts: &FactSet,
    types: &TypeEnv,
) -> Option<Vec<RustSlotShape>> {
    external_call_arg_shapes_core(receiver, name, arg_count, None, facts, types)
}

pub(crate) fn external_call_arg_shapes_with_args(
    receiver: Option<&Expr>,
    name: &str,
    args: &[Expr],
    facts: &FactSet,
    types: &TypeEnv,
) -> Option<Vec<RustSlotShape>> {
    external_call_arg_shapes_core(
        receiver,
        name,
        args.len(),
        Some(&inferred_argument_java_types(args, types)),
        facts,
        types,
    )
}

fn external_call_arg_shapes_core(
    receiver: Option<&Expr>,
    name: &str,
    arg_count: usize,
    arg_types: Option<&[JavaType]>,
    facts: &FactSet,
    types: &TypeEnv,
) -> Option<Vec<RustSlotShape>> {
    let receiver_name =
        external_call_argument_receiver_key(receiver, name, arg_count, facts, types);
    let receiver_ty = receiver.map(|receiver| infer_expr_type(receiver, types));
    external_call_arg_shapes_for_receiver_metadata(
        receiver_name.as_deref(),
        name,
        arg_count,
        arg_types,
        receiver_ty.as_ref(),
        facts,
    )
}

/// A selected mapped target already owns its Java receiver identity. Reusing
/// that identity also handles chained calls whose lightweight TypeEnv cannot
/// independently recover the intermediate external return type.
pub(crate) fn external_call_arg_shapes_for_owner(
    receiver_name: &str,
    name: &str,
    arg_types: &[JavaType],
    facts: &FactSet,
) -> Option<Vec<RustSlotShape>> {
    let receiver_ty = JavaType::Named {
        name: receiver_name.to_string(),
        args: Vec::new(),
    };
    external_call_arg_shapes_for_receiver_metadata(
        Some(receiver_name),
        name,
        arg_types.len(),
        Some(arg_types),
        Some(&receiver_ty),
        facts,
    )
}

fn external_call_arg_shapes_for_receiver_metadata(
    receiver_name: Option<&str>,
    name: &str,
    arg_count: usize,
    arg_types: Option<&[JavaType]>,
    receiver_ty: Option<&JavaType>,
    facts: &FactSet,
) -> Option<Vec<RustSlotShape>> {
    let effective_facts = EffectiveFacts::new(facts);
    if name == "format" && receiver_name.is_some_and(is_string_formatting_receiver) {
        return None;
    }
    let mut saw_fact = false;
    let shapes = (0..arg_count)
        .map(|index| {
            if let Some(effect) = facts.external_api_argument_effect_for_receiver_with_arity(
                receiver_name,
                name,
                Some(arg_count),
                index,
            ) {
                saw_fact = true;
                argument_shape_from_external_effect(effect, receiver_ty, &effective_facts)
            } else if let Some(effect) =
                crate::external_packs::external_api_argument_effect_for_receiver_with_arity(
                    receiver_name,
                    name,
                    Some(arg_count),
                    index,
                )
            {
                saw_fact = true;
                argument_shape_from_external_effect(&effect, receiver_ty, &effective_facts)
            } else {
                unspecified_external_argument_shape(
                    name,
                    index,
                    arg_types.and_then(|arg_types| arg_types.get(index).cloned()),
                )
            }
        })
        .collect();
    saw_fact.then_some(shapes)
}

fn unspecified_external_argument_shape(
    name: &str,
    index: usize,
    java_ty: Option<JavaType>,
) -> RustSlotShape {
    let java_ty = java_ty.unwrap_or_else(|| JavaType::Unknown(format!("{name}:arg{index}")));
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

fn facade_abi_call_arg_plan(
    receiver: Option<&Expr>,
    name: &str,
    arg_count: usize,
    args: Option<&[Expr]>,
    facts: &FactSet,
    types: &TypeEnv,
) -> Option<ArgumentLoweringPlan> {
    let receiver_name =
        external_call_argument_receiver_key(receiver, name, arg_count, facts, types)?;
    let key = CallableKey::method(
        receiver_name,
        name.to_string(),
        Staticness::Unknown,
        arg_count,
    );
    let abi = if let Some(args) = args {
        let arg_types = inferred_argument_java_types(args, types);
        facts
            .facade_abi_for_call(&key, &arg_types)
            .or_else(|| unresolved_primitive_facade_abi_fallback(facts, &key, &arg_types))
    } else {
        facts.facade_abi_for_external_method(key.owner_type(), key.member_name(), key.arity())
    }?;
    let collection_arg_types =
        facade_abi_native_collection_arg_java_types(receiver, name, arg_count, types, facts);
    facade_abi_argument_lowering_plan(
        abi,
        arg_count,
        args,
        types,
        collection_arg_types.as_deref(),
        facts,
    )
}

fn facade_abi_call_arg_plan_for_resolved(
    call: &ResolvedCall,
    source_name: &str,
    arg_count: usize,
    args: Option<&[Expr]>,
    facts: &FactSet,
    types: &TypeEnv,
) -> Option<ArgumentLoweringPlan> {
    let key = CallableKey::resolved_method(call, Staticness::Unknown, arg_count);
    let source_key = CallableKey::method(
        call.declaring_type.clone(),
        source_name.to_string(),
        Staticness::Unknown,
        arg_count,
    );
    let abi = if let Some(args) = args {
        let arg_types = inferred_argument_java_types(args, types);
        facts
            .facade_abi_for_call(&key, &arg_types)
            .or_else(|| facts.facade_abi_for_call(&source_key, &arg_types))
            .or_else(|| unresolved_primitive_facade_abi_fallback(facts, &key, &arg_types))
            .or_else(|| unresolved_primitive_facade_abi_fallback(facts, &source_key, &arg_types))
    } else {
        facts
            .facade_abi_for_key(&key)
            .or_else(|| facts.facade_abi_for_key(&source_key))
    };
    abi.and_then(|abi| facade_abi_argument_lowering_plan(abi, arg_count, args, types, None, facts))
}

pub(crate) fn facade_abi_argument_plan_for_rust_path(
    rust_path: &str,
    arg_count: usize,
    args: Option<&[Expr]>,
    types: &TypeEnv,
    facts: &FactSet,
) -> Option<ArgumentLoweringPlan> {
    facts
        .facade_abi_facts
        .iter()
        .rev()
        .find(|abi| abi.rust_path == rust_path && abi.args.len() == arg_count)
        .and_then(|abi| facade_abi_argument_lowering_plan(abi, arg_count, args, types, None, facts))
}

pub(crate) fn facade_abi_argument_plan_for_rust_method_name(
    rust_method: &str,
    arg_count: usize,
    args: Option<&[Expr]>,
    types: &TypeEnv,
    facts: &FactSet,
) -> Option<ArgumentLoweringPlan> {
    facts
        .facade_abi_facts
        .iter()
        .rev()
        .find(|abi| {
            abi.args.len() == arg_count
                && abi.rust_path.rsplit("::").next().unwrap_or(&abi.rust_path) == rust_method
        })
        .and_then(|abi| facade_abi_argument_lowering_plan(abi, arg_count, args, types, None, facts))
}

fn unresolved_primitive_facade_abi_fallback<'a>(
    facts: &'a FactSet,
    key: &CallableKey,
    arg_types: &[JavaType],
) -> Option<&'a FacadeAbiFact> {
    if arg_types.len() != 1 || !matches!(arg_types.first(), Some(JavaType::Unknown(_))) {
        return None;
    }
    facts.facade_abi_facts.iter().rev().find(|fact| {
        fact.key.member_name() == key.member_name()
            && fact.key.kind() == key.kind()
            && (fact.key.staticness() == key.staticness()
                || fact.key.staticness() == Staticness::Unknown
                || key.staticness() == Staticness::Unknown)
            && fact.key.arity() == key.arity()
            && fact.args.len() == 1
            && fact.rust_path.rsplit("::").next() == Some("write_int")
            && matches!(
                fact.key.params(),
                [TypePattern::Exact(type_key)]
                    if matches!(type_key.as_str(), "byte" | "short" | "char" | "int")
            )
            && external_method_receiver_matches(fact.key.owner_type(), key.owner_type())
    })
}

pub(crate) fn facade_abi_for_receiver_call<'a>(
    receiver: &Expr,
    name: &str,
    args: &[Expr],
    facts: &'a FactSet,
    external_index: &ExternalFactLookupIndex<'_>,
    types: &TypeEnv,
) -> Option<&'a FacadeAbiFact> {
    let receiver_name = external_receiver_expr_type_key_with_index(
        receiver,
        name,
        facts,
        external_index,
        types,
        None,
    )?;
    let arg_types = inferred_argument_java_types(args, types);
    facts.facade_abi_for_external_call(&receiver_name, name, args.len(), &arg_types)
}

/// Select the current facade ABI from a caller-proved physical receiver type.
/// This does not resolve a Java invocation or prove that a value owns a native
/// header. Lowering supplies that independent solved storage proof before
/// using this API to refine an otherwise unresolved receiver fallback.
pub(crate) fn facade_target_for_typed_instance_receiver<'a>(
    receiver: &'a Expr,
    receiver_ty: &JavaType,
    name: &str,
    args: &[Expr],
    facts: &FactSet,
    types: &TypeEnv,
) -> Option<CallTargetPlan<'a>> {
    let payload = crate::types::without_nullable(receiver_ty);
    if matches!(payload, JavaType::Unknown(_)) { return None; }
    let owner = crate::stdlib::external_api_method_receiver_owner_key(payload, types, name)?;
    for candidate in std::iter::once(owner.as_str()).chain(java_type_name(payload)) {
        if types.is_type_parameter_name(candidate)
            || java_type_owner_is_parsed_source(candidate, types, facts)
        { return None; }
        let effective = EffectiveFacts::new(facts);
        if effective.external_crate_rust_type_name_for(candidate).is_some()
            || effective.external_rust_crate_mapping_pack_for_type(candidate).is_some()
            || facts.external_crate_api_mapping_for_receiver(candidate, name, Some(args.len())).is_some()
        { return None; }
    }
    let arg_types = inferred_argument_java_types(args, types);
    let key = CallableKey::method(&owner, name, Staticness::Instance, args.len());
    let abi = facts.facade_abi_for_call(&key, &arg_types)?;
    (abi.args.len() == args.len() && matches!(abi.receiver,
        ReceiverAbi::BorrowedSelf | ReceiverAbi::MutBorrowedSelf | ReceiverAbi::OwnedSelf))
        .then(|| facade_target_from_abi(receiver, abi, facts))
}

#[cfg(test)]
mod typed_receiver_facade_contracts {
    use super::*;

    fn unresolved_field_call() -> (Expr, JavaType, FactSet) {
        let parsed = crate::parser::parse_java_source(
            "class Holder { java.util.Date date; } class Use { static Holder receiver(){return null;} static long argument(){return 1L;} static void run(){receiver().date.setTime(argument());} }",
        );
        let mut facts = crate::stdlib::rust_stdlib_signature_facts();
        let resolved = crate::resolve::resolve_program_with_source_program_and_facts(
            &parsed.program, parsed.diagnostics, &parsed.program, &facts,
        );
        assert!(!resolved.diagnostics.has_errors(), "{:?}", resolved.diagnostics);
        facts.extend_from(resolved.facts);
        let field_ty = resolved.program.types[0].members.iter().find_map(|member| match member {
            crate::java_ir::Member::Field(field) if field.name == "date" => Some(field.ty.clone()), _ => None,
        }).unwrap();
        let mut selected = None;
        crate::semantic_analysis::walk_program_exprs(&resolved.program, &mut |expr| {
            if matches!(expr, Expr::Call { name, .. } if name == "setTime") { selected = Some(expr.clone()); }
        });
        (selected.unwrap(), crate::types::optional_java_type(field_ty), facts)
    }

    #[test]
    fn solved_receiver_type_selects_plain_facade_without_fabricating_invocation() {
        let (expr, receiver_ty, facts) = unresolved_field_call();
        let Expr::Call { receiver: Some(receiver), name, args, resolved, .. } = &expr
            else { panic!("actual field call"); };
        assert!(resolved.is_none(), "this regression must retain the actual missing receipt");
        let types = TypeEnv::new();
        assert!(matches!(infer_expr_type(receiver, &types), JavaType::Unknown(_)));
        let target = facade_target_for_typed_instance_receiver(receiver, &receiver_ty, name, args, &facts, &types)
            .expect("provided actual nullable Date field type owns its current facade ABI");
        assert!(matches!(target, CallTargetPlan::ExternalFacadeReceiver {
            ref rust_path, receiver_abi: ReceiverAbi::BorrowedSelf, result_abi: ResultAbi::Plain, ..
        } if rust_path == "JavaUtilDate::set_time"), "{target:?}");
        assert!(resolved.is_none());
    }

    #[test]
    fn solved_receiver_type_refuses_source_binder_unknown_and_mapped_backends() {
        let (expr, receiver_ty, facts) = unresolved_field_call();
        let Expr::Call { receiver: Some(receiver), name, args, .. } = &expr else { panic!("actual field call"); };
        let types = TypeEnv::new();
        let mut shadowed = facts.clone();
        let source = crate::parser::parse_java_source("package java.util; class Date { void setTime(long value){} }");
        shadowed.extend_from(crate::resolve::declaration_facts_from_program(&source.program));
        // The helper's source-owner guard consumes the actual selected name.
        let source_ty = JavaType::Named { name: "Date".into(), args: vec![] };
        assert!(facade_target_for_typed_instance_receiver(receiver, &source_ty, name, args, &shadowed, &types).is_none());
        let mut mapped = facts.clone();
        mapped.external_crate_type_mapping_facts.push(crate::facts::ExternalCrateTypeMappingFact {
            type_name: "java.util.Date".into(), rust_type_name: "custom::Date".into(),
            reference_identity_method: None, provenance: FactProvenance::UserOverride,
        });
        assert!(facade_target_for_typed_instance_receiver(receiver, &receiver_ty, name, args, &mapped, &types).is_none());
        let mut binder = TypeEnv::new(); binder.insert_type_param_declaration("T", None);
        let binder_ty = JavaType::Named { name: "T".into(), args: vec![] };
        assert!(facade_target_for_typed_instance_receiver(receiver, &binder_ty, name, args, &facts, &binder).is_none());
        assert!(facade_target_for_typed_instance_receiver(receiver, &JavaType::Unknown("date".into()), name, args, &facts, &types).is_none());
    }
}

fn facade_abi_argument_lowering_plan(
    abi: &FacadeAbiFact,
    arg_count: usize,
    args: Option<&[Expr]>,
    types: &TypeEnv,
    arg_java_types: Option<&[JavaType]>,
    facts: &FactSet,
) -> Option<ArgumentLoweringPlan> {
    if abi.args.len() != arg_count {
        return None;
    }
    let effective_facts = EffectiveFacts::new(facts);
    let mut shapes = Vec::with_capacity(arg_count);
    let mut slots = Vec::with_capacity(arg_count);
    let mut has_explicit_slot = false;
    for (index, slot) in abi.args.iter().enumerate() {
        let java_ty = arg_java_types
            .and_then(|arg_types| arg_types.get(index).cloned())
            .or_else(|| inferred_argument_java_type(args, index, types))
            .map(|java_ty| facade_abi_effective_argument_java_type(abi, index, java_ty, facts))
            .unwrap_or_else(|| JavaType::Unknown("Object".to_string()));
        match slot {
            FacadeSlot::BorrowedCarrier => {
                has_explicit_slot = true;
                slots.push(Slot::BorrowedCarrier(java_ty));
            }
            FacadeSlot::Index => {
                has_explicit_slot = true;
                slots.push(index_slot());
            }
            _ => {
                let mut shape = rust_slot_shape_from_facade_arg_slot(slot, java_ty, &effective_facts);
                if let Some(contract) = facts.native_argument_allocation_for_abi(abi) {
                    for (argument, path, placement) in &contract.arguments {
                        if *argument != index { continue; }
                        shape.require_native_allocation_at(path, *placement);
                        if path.is_empty() {
                            shape.borrow_target = crate::slot_shape::BorrowTarget::Carrier;
                            shape.view = crate::slot_shape::ViewShape::Native;
                        }
                    }
                }
                slots.push(argument_slot(shape.clone()));
                shapes.push(shape);
            }
        }
    }
    if has_explicit_slot {
        Some(ArgumentLoweringPlan::Slotted(slots))
    } else {
        Some(ArgumentLoweringPlan::Shaped(shapes))
    }
}

fn facade_abi_effective_argument_java_type(
    abi: &FacadeAbiFact,
    index: usize,
    java_ty: JavaType,
    facts: &FactSet,
) -> JavaType {
    // ABI ownership/view slots do not erase a Java parameter's declared
    // primitive type. Reuse argument metadata for ordinary invocation widening,
    // so a byte/short/char argument reaches an int-taking runtime as i32.
    // The selected overload's exact Java formal is stronger than the older
    // arity-only argument metadata (for example group(int) versus group(String)).
    let selected_formal = abi.key.params().get(index).and_then(|pattern| match pattern {
        crate::facts::TypePattern::Exact(key) => Some(crate::parser::parse_hierarchy_type(key.as_str())),
        _ => None,
    });
    let declared = selected_formal.as_ref().or_else(|| facts
        .external_api_argument_effect_for_receiver_with_arity(
            Some(abi.key.owner_type()), abi.key.member_name(), Some(abi.key.arity()), index,
        ).and_then(|effect| effect.parameter_type.as_ref()));
    if let Some(declared) = declared
        && EffectiveFacts::new(facts).native_sequence_reference_carrier(declared)
    {
        // The runtime boundary erases a concrete implementation into the
        // selected sequence protocol, not into a monomorphized source owner.
        return declared.clone();
    }
    if matches!(&java_ty, JavaType::Unknown(name) if name == "null")
        && let Some(declared) = declared
        && !matches!(declared, JavaType::Primitive(_) | JavaType::Void)
    {
        // Null has no independent carrier type. Ownership/view metadata must
        // preserve the selected Java formal instead of producing Option<Any>.
        return declared.clone();
    }
    let primitive = match &java_ty {
        JavaType::Primitive(actual) => Some(*actual),
        _ => crate::facts::native_invocation_unboxed_primitive(&java_ty, facts),
    };
    if let (Some(actual), Some(JavaType::Primitive(target))) = (primitive, declared)
        && crate::types::primitive_widening_steps(actual, *target).is_some()
    {
        return JavaType::Primitive(*target);
    }
    if index == 0
        && abi.rust_path.rsplit("::").next().unwrap_or(&abi.rust_path) == "write_int"
        && matches!(
            java_ty,
            JavaType::Primitive(PrimitiveType::Byte | PrimitiveType::Short | PrimitiveType::Char)
        )
    {
        JavaType::Primitive(PrimitiveType::Int)
    } else {
        java_ty
    }
}

pub(crate) fn native_cursor_returned_child(
    receiver_ty: &JavaType,
    name: &str,
    arg_count: usize,
    types: &TypeEnv,
    facts: &FactSet,
) -> Option<JavaType> {
    if arg_count != 0 || !matches!(name, "next" | "next_element" | "previous") {
        return None;
    }
    // A nullable cursor is still the same selected native cursor protocol.
    // The collection-only helper deliberately does not recognize Iterator,
    // so using it here discarded the physical stored child on escaped fields.
    // Peel only Java storage nullability, never a genuine Optional container.
    let ty = crate::types::without_nullable(receiver_ty).clone();
    let JavaType::Named { name: owner, .. } = &ty else {
        return None;
    };
    if java_type_owner_is_parsed_source(owner, types, facts) {
        return None;
    }
    if !matches!(crate::stdlib::canonical_external_receiver_type_key(owner).as_str(),
        "Iterator" | "java.util.Iterator" | "JavaIterator" |
        "ListIterator" | "java.util.ListIterator" | "JavaListIterator") {
        return None;
    }
    let effective = EffectiveFacts::new(facts);
    let child = if name == "previous" {
        effective.native_list_cursor_element_type(&ty)
    } else {
        effective.native_cursor_element_type(&ty)
    }?;
    Some(crate::shape_projection::native_protocol_child_java_type(&ty, 0, &effective).unwrap_or(child))
}

pub(crate) fn native_class_enum_constants_element(
    receiver_ty: &JavaType,
    name: &str,
    arg_count: usize,
    types: &TypeEnv,
    facts: &FactSet,
) -> Option<JavaType> {
    if arg_count != 0 || !matches!(name, "getEnumConstants" | "get_enum_constants") {
        return None;
    }
    let ty =
        crate::types::optional_element_type(receiver_ty).unwrap_or_else(|| receiver_ty.clone());
    let JavaType::Named { name: owner, args } = &ty else {
        return None;
    };
    if crate::stdlib::canonical_external_receiver_type_key(owner) != "Class"
        || java_type_owner_is_parsed_source(owner, types, facts)
    {
        return None;
    }
    Some(match args.first() {
        Some(JavaType::Wildcard(None)) | None => JavaType::Named {
            name: "java.lang.Object".into(),
            args: vec![],
        },
        Some(argument) => crate::types::generic_read_type_preserving_optional(argument),
    })
}

pub(crate) fn native_list_cursor_written_child(
    receiver_ty: &JavaType,
    name: &str,
    arg_count: usize,
    types: &TypeEnv,
    facts: &FactSet,
) -> Option<JavaType> {
    let ty = effective_native_collection_receiver_type(receiver_ty);
    let JavaType::Named { name: owner, args } = &ty else {
        return None;
    };
    if java_type_owner_is_parsed_source(owner, types, facts)
        || args.len() != 1
        || arg_count != 1
        || !matches!(name, "set" | "add")
    {
        return None;
    }
    EffectiveFacts::new(facts).native_list_cursor_element_type(&ty)
}

fn facade_abi_native_collection_arg_java_types(
    receiver: Option<&Expr>,
    name: &str,
    arg_count: usize,
    types: &TypeEnv,
    facts: &FactSet,
) -> Option<Vec<JavaType>> {
    let receiver = receiver?;
    let receiver_ty = infer_expr_type(receiver, types);
    let receiver_ty = effective_native_collection_receiver_type(&receiver_ty);
    if let Some(child) =
        native_list_cursor_written_child(&receiver_ty, name, arg_count, types, facts)
    {
        // The selected native cursor ABI writes its physical stored child,
        // including Optional and nested allocation metadata carried in T.
        return Some(vec![child]);
    }
    let method = if native_queue_receiver_kind(&receiver_ty).is_some()
        && is_queue_head_peek_method(name)
        && arg_count == 0
    {
        NativeCollectionMethod::QueuePeek
    } else if native_queue_receiver_kind(&receiver_ty).is_some()
        && is_queue_head_poll_method(name)
        && arg_count == 0
    {
        NativeCollectionMethod::QueuePoll
    } else if native_queue_receiver_kind(&receiver_ty).is_some()
        && is_queue_head_read_method(name)
        && arg_count == 0
    {
        NativeCollectionMethod::QueueElement
    } else if native_queue_receiver_kind(&receiver_ty).is_some()
        && is_queue_tail_read_method(name)
        && arg_count == 0
    {
        NativeCollectionMethod::QueueLastElement
    } else if native_queue_receiver_kind(&receiver_ty).is_some()
        && is_queue_head_remove_method(name)
        && arg_count == 0
    {
        NativeCollectionMethod::QueueRemove
    } else if native_queue_receiver_kind(&receiver_ty).is_some()
        && is_queue_tail_remove_method(name)
        && arg_count == 0
    {
        NativeCollectionMethod::QueueLastRemove
    } else if matches!(
        native_queue_receiver_kind(&receiver_ty),
        Some(NativeQueueReceiverKind::ArrayBlockingQueue)
    ) && name == "offer"
        && arg_count == 3
    {
        NativeCollectionMethod::ArrayBlockingQueueTimedOffer
    } else if matches!(
        native_queue_receiver_kind(&receiver_ty),
        Some(NativeQueueReceiverKind::ArrayBlockingQueue)
    ) && name == "poll"
        && arg_count == 2
    {
        NativeCollectionMethod::ArrayBlockingQueueTimedPoll
    } else if matches!(
        native_queue_receiver_kind(&receiver_ty),
        Some(NativeQueueReceiverKind::ArrayBlockingQueue)
    ) && name == "take"
        && arg_count == 0
    {
        NativeCollectionMethod::ArrayBlockingQueueTake
    } else if matches!(
        native_queue_receiver_kind(&receiver_ty),
        Some(NativeQueueReceiverKind::ArrayBlockingQueue)
    ) && name == "remainingCapacity"
        && arg_count == 0
    {
        NativeCollectionMethod::ArrayBlockingQueueRemainingCapacity
    } else if matches!(
        crate::stdlib::native_collection_receiver_kind_for_type(&receiver_ty),
        Some(crate::stdlib::JavaCollectionKind::List)
    ) && name == "add"
        && arg_count == 2
    {
        NativeCollectionMethod::ListInsert
    } else {
        match plan_native_collection_receiver_call(receiver, name, None, types)? {
            CallTargetPlan::NativeCollectionMethod { method, .. } => method,
            _ => return None,
        }
    };
    match method {
        NativeCollectionMethod::ListAdd
        | NativeCollectionMethod::QueueInsert { .. }
        | NativeCollectionMethod::PriorityQueueAdd
        | NativeCollectionMethod::ArrayBlockingQueueAdd
        | NativeCollectionMethod::ArrayBlockingQueueOffer
        | NativeCollectionMethod::ArrayBlockingQueuePut
        | NativeCollectionMethod::SetInsert
            if arg_count == 1 =>
        {
            crate::types::sequence_mutation_element_type(&receiver_ty)
                .map(|element_ty| vec![element_ty])
        }
        NativeCollectionMethod::ListInsert if arg_count == 2 => {
            crate::types::sequence_mutation_element_type(&receiver_ty)
                .map(|element_ty| vec![JavaType::Primitive(PrimitiveType::Int), element_ty])
        }
        NativeCollectionMethod::ArrayBlockingQueueTimedOffer if arg_count == 3 => {
            crate::types::sequence_mutation_element_type(&receiver_ty).map(|element_ty| {
                vec![
                    element_ty,
                    JavaType::Primitive(PrimitiveType::Long),
                    JavaType::Named {
                        name: "TimeUnit".to_string(),
                        args: Vec::new(),
                    },
                ]
            })
        }
        NativeCollectionMethod::ArrayBlockingQueueTimedPoll if arg_count == 2 => Some(vec![
            JavaType::Primitive(PrimitiveType::Long),
            JavaType::Named {
                name: "TimeUnit".to_string(),
                args: Vec::new(),
            },
        ]),
        NativeCollectionMethod::ArrayBlockingQueueTake
        | NativeCollectionMethod::ArrayBlockingQueueRemainingCapacity
            if arg_count == 0 =>
        {
            Some(Vec::new())
        }
        NativeCollectionMethod::AddAll
        | NativeCollectionMethod::RemoveAll
        | NativeCollectionMethod::ContainsAll
        | NativeCollectionMethod::RetainAll
        | NativeCollectionMethod::Extend
            if arg_count == 1 =>
        {
            None
        }
        NativeCollectionMethod::ListHashCode
        | NativeCollectionMethod::SetHashCode
        | NativeCollectionMethod::MapHashCode
            if arg_count == 0 =>
        {
            Some(Vec::new())
        }
        NativeCollectionMethod::MapInsert | NativeCollectionMethod::MapPutIfAbsent
            if arg_count == 2 =>
        {
            let (key_ty, value_ty) = crate::stdlib::java_map_type_args(&receiver_ty)?;
            Some(vec![key_ty.clone(), value_ty.clone()])
        }
        NativeCollectionMethod::MapGetOrDefault if arg_count == 2 => {
            let (key_ty, value_ty) = crate::stdlib::java_map_type_args(&receiver_ty)?;
            Some(vec![key_ty.clone(), value_ty.clone()])
        }
        NativeCollectionMethod::ListGet if arg_count == 1 => {
            Some(vec![JavaType::Primitive(PrimitiveType::Int)])
        }
        NativeCollectionMethod::ListSubList if arg_count == 2 => Some(vec![
            JavaType::Primitive(PrimitiveType::Int),
            JavaType::Primitive(PrimitiveType::Int),
        ]),
        NativeCollectionMethod::ListIndexOf if arg_count == 1 => {
            crate::types::sequence_element_type(&receiver_ty).map(|element_ty| vec![element_ty])
        }
        NativeCollectionMethod::ListSet if arg_count == 2 => {
            crate::types::sequence_mutation_element_type(&receiver_ty)
                .map(|element_ty| vec![JavaType::Primitive(PrimitiveType::Int), element_ty])
        }
        NativeCollectionMethod::ListRemoveIndex if arg_count == 1 => {
            Some(vec![JavaType::Primitive(PrimitiveType::Int)])
        }
        NativeCollectionMethod::ListRemoveObject if arg_count == 1 => {
            crate::types::sequence_element_type(&receiver_ty).map(|element_ty| vec![element_ty])
        }
        NativeCollectionMethod::QueueElement
        | NativeCollectionMethod::QueuePeek
        | NativeCollectionMethod::QueuePoll
        | NativeCollectionMethod::QueueRemove
            if arg_count == 0 =>
        {
            Some(Vec::new())
        }
        NativeCollectionMethod::Contains if arg_count == 1 => {
            crate::types::sequence_element_type(&receiver_ty).map(|element_ty| vec![element_ty])
        }
        NativeCollectionMethod::SetRemove if arg_count == 1 => {
            crate::types::sequence_element_type(&receiver_ty).map(|element_ty| vec![element_ty])
        }
        NativeCollectionMethod::MapGet
        | NativeCollectionMethod::MapRemove
        | NativeCollectionMethod::MapContainsKey
            if arg_count == 1 =>
        {
            let (key_ty, _) = crate::stdlib::java_map_type_args(&receiver_ty)?;
            Some(vec![key_ty.clone()])
        }
        NativeCollectionMethod::MapContainsValue if arg_count == 1 => {
            let (_, value_ty) = crate::stdlib::java_map_type_args(&receiver_ty)?;
            Some(vec![value_ty.clone()])
        }
        NativeCollectionMethod::MapLowerKey
        | NativeCollectionMethod::MapFloorKey
        | NativeCollectionMethod::MapCeilingKey
        | NativeCollectionMethod::MapHigherKey
            if arg_count == 1 =>
        {
            let (key_ty, _) = crate::stdlib::java_map_type_args(&receiver_ty)?;
            Some(vec![key_ty.clone()])
        }
        NativeCollectionMethod::MapValues if arg_count == 0 => Some(Vec::new()),
        NativeCollectionMethod::MapFirstKey | NativeCollectionMethod::MapLastKey
            if arg_count == 0 =>
        {
            Some(Vec::new())
        }
        NativeCollectionMethod::ToArray { .. } if matches!(arg_count, 0 | 1) => {
            Some(if arg_count == 0 {
                Vec::new()
            } else {
                vec![receiver_ty]
            })
        }
        NativeCollectionMethod::Iterator if arg_count == 0 => Some(Vec::new()),
        NativeCollectionMethod::ListIterator if arg_count == 0 => Some(Vec::new()),
        NativeCollectionMethod::ListIterator if arg_count == 1 => {
            Some(vec![JavaType::Primitive(PrimitiveType::Int)])
        }
        _ => None,
    }
}

fn inferred_argument_java_type(
    args: Option<&[Expr]>,
    index: usize,
    types: &TypeEnv,
) -> Option<JavaType> {
    args?.get(index).map(|arg| infer_expr_type(arg, types))
}

fn inferred_argument_java_types(args: &[Expr], types: &TypeEnv) -> Vec<JavaType> {
    args.iter().map(|arg| infer_expr_type(arg, types)).collect()
}

/// Logical argument typing follows the original AST only. In particular a
/// nested native call may have no ResolvedCall while its selected typed effect
/// has an exact Java result. Do not borrow a stale external resolved.return_type
/// or retry rejected metadata as though it had been absent. No call is lowered,
/// evaluated or deep-cloned by this query. The finite intrinsic operation table
/// is consulted only for its child call, never by replanning the enclosing call.
fn inferred_argument_java_types_with_facts(args: &[Expr], facts: &FactSet,
    index: &ExternalFactLookupIndex<'_>, types: &TypeEnv, current_type: Option<&str>,
) -> Option<Vec<JavaType>> {
    args.iter().map(|arg|inferred_argument_java_type_with_facts(arg,facts,index,types,current_type)).collect()
}
fn inferred_argument_java_type_with_facts(expr: &Expr, facts: &FactSet,
    index: &ExternalFactLookupIndex<'_>, types: &TypeEnv, current_type: Option<&str>,
) -> Option<JavaType> {
    match expr {
        Expr::Call {receiver,name,args,resolved,..} => {
            // Validate receiver producers too; a receiver's claimed return may
            // not manufacture an external owner after its own selection failed.
            if let Some(receiver)=receiver.as_deref()
                && matches!(receiver,Expr::Call {..})
            { inferred_argument_java_type_with_facts(receiver,facts,index,types,current_type)?; }
            if let Some(call)=resolved
                && java_type_owner_is_parsed_source(&call.declaring_type,types,facts)
            {
                if !call.invocation_is_consistent()
                    || types.is_type_parameter_name(&call.declaring_type)
                    || types.is_type_parameter_name(call.declaring_type.split('.').next()?)
                {return None;}
                // SOURCE invocation typing remains its existing independent
                // lane; builtin external leaf effects grant it no authority.
                inferred_argument_java_types_with_facts(args,facts,index,types,current_type)?;
                return Some(infer_expr_type(expr,types));
            }
            external_call_java_return_type_with_args(receiver.as_deref(),name,args,facts,index,types,current_type,resolved.as_ref())
                .or_else(||native_intrinsic_argument_java_type(expr,facts,index,types,current_type))
        }
        Expr::Cast {ty,expr,..} => {
            inferred_argument_java_type_with_facts(expr,facts,index,types,current_type)?;
            Some(ty.clone())
        }
        Expr::Unary {op,expr} => {
            let operand=inferred_argument_java_type_with_facts(expr,facts,index,types,current_type)?;
            crate::types::unary_result_type(*op,&operand,None)
        }
        Expr::Binary {op,left,right} => {
            let left=inferred_argument_java_type_with_facts(left,facts,index,types,current_type)?;
            let right=inferred_argument_java_type_with_facts(right,facts,index,types,current_type)?;
            // Reuse Java promotion on a shallow type-only expression, never
            // clone/re-resolve a Java subtree. Unknown operands cannot borrow
            // numeric inference's conservative int fallback.
            if matches!(left,JavaType::Unknown(_)) || matches!(right,JavaType::Unknown(_)) {return None;}
            let numeric=|ty:&JavaType|matches!(ty,JavaType::Primitive(p)if crate::types::is_numeric_primitive_type(*p));
            let booleans=left==JavaType::Primitive(PrimitiveType::Boolean)&&right==left;
            if !matches!(op,crate::java_ir::BinaryOp::Eq|crate::java_ir::BinaryOp::Ne
                |crate::java_ir::BinaryOp::Lt|crate::java_ir::BinaryOp::Le|crate::java_ir::BinaryOp::Gt|crate::java_ir::BinaryOp::Ge)
                && !(numeric(&left)&&numeric(&right))
                && !(booleans&&matches!(op,crate::java_ir::BinaryOp::BitAnd|crate::java_ir::BinaryOp::BitOr
                    |crate::java_ir::BinaryOp::BitXor|crate::java_ir::BinaryOp::And|crate::java_ir::BinaryOp::Or|crate::java_ir::BinaryOp::Assign))
                && !(*op==crate::java_ir::BinaryOp::Add&&(left==JavaType::String||right==JavaType::String))
            {return None;}
            let mut operands=TypeEnv::new();operands.insert_local("__left",left);operands.insert_local("__right",right);
            Some(infer_expr_type(&Expr::Binary {op:*op,
                left:Box::new(Expr::Var("__left".into(),Default::default())),
                right:Box::new(Expr::Var("__right".into(),Default::default()))},&operands))
        }
        Expr::Ternary {condition,then_expr,else_expr,..} => {
            inferred_argument_java_type_with_facts(condition,facts,index,types,current_type)?;
            let yes=inferred_argument_java_type_with_facts(then_expr,facts,index,types,current_type)?;
            let no=inferred_argument_java_type_with_facts(else_expr,facts,index,types,current_type)?;
            if let Some(result)=crate::primitive_conditional_type::result_type(then_expr,&yes,else_expr,&no){return Some(result);}
            if yes==no{return Some(yes);}
            if matches!(&yes,JavaType::Unknown(name)if name=="null") && !matches!(no,JavaType::Primitive(_)|JavaType::Void){return Some(no);}
            if matches!(&no,JavaType::Unknown(name)if name=="null") && !matches!(yes,JavaType::Primitive(_)|JavaType::Void){return Some(yes);}
            if matches!(&yes,JavaType::Nullable(inner)if inner.as_ref()==&no){return Some(yes);}
            if matches!(&no,JavaType::Nullable(inner)if inner.as_ref()==&yes){return Some(no);}
            None
        }
        _ => Some(infer_expr_type(expr,types)),
    }
}

/// Some existing native intrinsics have an argument-sensitive Java schema but
/// no external-effect row. Retain those operations only under their current
/// namespace/backend/operation selection; a primitive claimed by a resolved
/// call or legacy leaf-name metadata alone is never this evidence.
fn native_intrinsic_argument_java_type(expr:&Expr,facts:&FactSet,index:&ExternalFactLookupIndex<'_>,
    types:&TypeEnv,current_type:Option<&str>,
)->Option<JavaType>{
    if let Some(result)=native_static_intrinsic_argument_java_type(expr,facts,index,types,current_type){return Some(result);}
    let Expr::Call{receiver:Some(receiver),name,args,resolved,..}=expr else{return None;};
    let receiver_type=inferred_argument_java_type_with_facts(receiver,facts,index,types,current_type)?;
    let required=crate::types::without_nullable(&receiver_type);
    let actual=inferred_argument_java_types_with_facts(args,facts,index,types,current_type)?;
    if name=="clone" && args.is_empty() && matches!(required,JavaType::Array(_)) {
        // Java arrays have their own final, covariant shallow-clone operation;
        // ordinary SOURCE Object.clone is not this intrinsic.
        fn array_key(ty:&JavaType)->Option<String>{Some(match ty{
            JavaType::Array(child)=>format!("{}[]",array_key(child)?),
            JavaType::Primitive(p)=>format!("{p:?}").to_ascii_lowercase(),
            JavaType::String=>"java.lang.String".into(),
            JavaType::Named{name,..}=>name.clone(),_=>return None,
        })}
        let owner=array_key(required)?;
        if !crate::native_operation_backend::default_owner(&owner,facts)
            || !crate::native_operation_backend::default_member(&owner,name,0,&[],facts)
            || !crate::native_operation_backend::default_member("java.lang.Object",name,0,&[],facts)
            || resolved.as_ref().is_some_and(|call|!call.invocation_is_consistent()||call.kind!=CallKind::Instance
                ||call.rust_name!="clone"||!call.arg_target_types.is_empty()
                ||crate::parser::parse_hierarchy_type(&call.declaring_type)!=*required)
        {return None;}
        return Some(required.clone());
    }
    let owner=match required{JavaType::String=>"java.lang.String",JavaType::Named{name,..}=>name.as_str(),_=>return None};
    if java_type_owner_is_parsed_source(owner,types,facts)
        || types.is_type_parameter_name(owner)||types.is_type_parameter_name(owner.split('.').next()?)
        || types.local_type_prefix_blocks(owner.split('.').next()?)
        || types.static_type_alias(owner).is_some_and(|alias|alias!=owner
            &&crate::stdlib::canonical_external_receiver_type_key(alias)!=crate::stdlib::canonical_external_receiver_type_key(owner))
        || !crate::native_operation_backend::default_owner(owner,facts)
        || !crate::native_operation_backend::default_member(owner,name,args.len(),&actual,facts)
    {return None;}
    if let Some(call)=resolved {
        if !call.invocation_is_consistent()||call.kind!=CallKind::Instance
            ||crate::stdlib::canonical_external_receiver_type_key(&call.declaring_type)!=crate::stdlib::canonical_external_receiver_type_key(owner)
            ||call.rust_name!=crate::parser::to_snake_case(name)||call.arg_target_types.len()!=actual.len()
            ||!actual.iter().zip(&call.arg_target_types).all(|(a,b)|a==b||matches!((a,b),
                (JavaType::Primitive(a),JavaType::Primitive(b))if crate::types::primitive_widens_to(*a,*b)))
        {return None;}
    }
    let mut operands=types.clone();operands.insert_local("__native_receiver_type",receiver_type.clone());
    let typed_receiver=Expr::Var("__native_receiver_type".into(),Default::default());
    let arguments=actual.iter().enumerate().map(|(i,ty)|{
        let token=format!("__native_argument_type_{i}");operands.insert_local(&token,ty.clone());Expr::Var(token,Default::default())
    }).collect::<Vec<_>>();
    // Query only this strict child operation on type-only operands. The outer
    // call is never replanned, and no Java expression is evaluated or cloned.
    let selected=plan_call_target_with_external_index_and_args(Some(&typed_receiver),name,&arguments,resolved.as_ref(),facts,index,&operands);
    match selected {
        CallTargetPlan::NativeJavaInstance{method:NativeJavaInstanceMethod::UnsupportedBufferOperation,..}=>return None,
        CallTargetPlan::NativeJavaInstance{..}|CallTargetPlan::NativeCollectionMethod{..}=>{},
        CallTargetPlan::ExternalFacadeReceiver{rust_path,noop_facade_method_call:false,..}=>{
            let abi=facts.facade_abi_for_external_call(owner,name,args.len(),&actual)?;
            if abi.provenance!=FactProvenance::BuiltinExternalModel||abi.rust_path!=rust_path{return None;}
        },
        _=>return None,
    }
    crate::stdlib::known_external_method_return_type_for_call(Some(required),name,&actual)
}

fn native_static_intrinsic_argument_java_type(expr:&Expr,facts:&FactSet,index:&ExternalFactLookupIndex<'_>,
    types:&TypeEnv,current_type:Option<&str>,
)->Option<JavaType>{
    let Expr::Call{receiver:Some(receiver),name,args,resolved,..}=expr else{return None;};
    let written=match receiver.as_ref(){Expr::Var(owner,_)=>owner.clone(),other=>crate::stdlib::qualified_static_owner_java_name(other)?};
    let canonical=crate::stdlib::canonical_external_receiver_type_key(&written);
    let family=crate::javalibs::native_java_static_owner_alias(&canonical).unwrap_or(&canonical).rsplit('.').next()?;
    if native_static_owner_qualified_names(family).is_empty(){return None;}
    native_utility_static_owner(Some(receiver),resolved.as_ref(),types,facts,family)?;
    let owner=native_static_namespace_owner(&written,types,family)?;
    let actual=inferred_argument_java_types_with_facts(args,facts,index,types,current_type)?;
    if !crate::native_operation_backend::default_owner(owner,facts)
        || !crate::native_operation_backend::default_member(owner,name,args.len(),&actual,facts)
    {return None;}
    if let Some(call)=resolved {
        if !call.invocation_is_consistent() || call.kind!=CallKind::Static
            || !native_static_owner_matches(&call.declaring_type,family)
            || call.rust_name!=crate::parser::to_snake_case(name)
            || call.arg_target_types.len()!=actual.len()
            || !actual.iter().zip(&call.arg_target_types).all(|(a,b)|a==b||matches!((a,b),
                (JavaType::Primitive(a),JavaType::Primitive(b))if crate::types::primitive_widens_to(*a,*b)))
        {return None;}
    }
    if family=="Math" && actual.iter().any(|ty|!matches!(ty,JavaType::Primitive(p)if crate::types::is_numeric_primitive_type(*p))
        && EffectiveFacts::new(facts).native_boxed_number_primitive(ty).is_none()) {return None;}
    // Select on shallow typed operands, so overload selection sees the same
    // effective child results. No Java call subtree is cloned or evaluated.
    let mut operands=types.clone();
    let arguments=actual.iter().enumerate().map(|(i,ty)|{
        let token=format!("__native_argument_type_{i}");operands.insert_local(&token,ty.clone());
        Expr::Var(token,Default::default())
    }).collect::<Vec<_>>();
    let selected=plan_native_java_static_owner_call_with_facts(&written,name,Some(&arguments),&operands,facts)?;
    if !matches!(selected,CallTargetPlan::NativeJavaStatic{..}){return None;}
    crate::stdlib::known_external_method_return_type_for_call(
        Some(&JavaType::Named{name:owner.into(),args:vec![]}),name,&actual)
        // Some certified native operations (notably Character.digit(char,int))
        // have their exact Java product schema on the selected opcode, without
        // a duplicate legacy metadata row. Precise argument-sensitive metadata
        // takes precedence, including the float/double Math.round distinction.
        .or_else(||native_java_call_lowered_type(&selected).and_then(|ty|ty.java_ty().cloned()))
}

pub(crate) fn external_call_arg_shapes_for_resolved(
    call: &ResolvedCall,
    source_name: &str,
    arg_count: usize,
    facts: &FactSet,
) -> Option<Vec<RustSlotShape>> {
    let staticness = match call.kind {
        CallKind::Instance => Staticness::Instance,
        CallKind::Static => Staticness::Static,
    };
    let key = CallableKey::resolved_method(call, staticness, arg_count);
    let effective_facts = EffectiveFacts::new(facts);
    let receiver_ty = JavaType::Named {
        name: call.declaring_type.clone(),
        args: Vec::new(),
    };
    let mut saw_fact = false;
    let shapes = (0..arg_count)
        .map(|index| {
            if let Some(effect) = facts
                .external_api_argument_effect_for_key(&key, index)
                .or_else(|| {
                    facts.external_api_argument_effect_for_receiver_with_arity(
                        Some(&call.declaring_type),
                        source_name,
                        Some(arg_count),
                        index,
                    )
                })
                .or_else(|| {
                    facts.external_api_argument_effect_for_receiver_with_arity(
                        Some(&call.declaring_type),
                        &call.rust_name,
                        Some(arg_count),
                        index,
                    )
                })
            {
                saw_fact = true;
                argument_shape_from_external_effect(effect, Some(&receiver_ty), &effective_facts)
            } else {
                resolved_call_boundary_arg_shape(call, index)
            }
        })
        .collect();
    saw_fact.then_some(shapes)
}

fn is_string_formatting_receiver(receiver: &str) -> bool {
    matches!(
        receiver.rsplit('.').next().unwrap_or(receiver),
        "DecimalFormat" | "NumberFormat" | "DateFormat" | "MessageFormat" | "Format"
    )
}

pub fn external_constructor_arg_shapes(
    ty: &JavaType,
    rust_name: &str,
    arg_count: usize,
    facts: &FactSet,
) -> Option<Vec<RustSlotShape>> {
    let effective_facts = EffectiveFacts::new(facts);
    let receiver_name = java_type_name(ty)?;
    if arg_count == 1
        && rust_name == "new"
        && receiver_name
            .rsplit('.')
            .next()
            .is_some_and(|simple| simple == "File")
    {
        return Some(vec![RustSlotShape::for_storage(JavaType::String)]);
    }
    let mut saw_fact = false;
    let shapes = (0..arg_count)
        .map(|index| {
            if let Some(effect) =
                facts.external_constructor_argument_effect_for(receiver_name, arg_count, index)
            {
                saw_fact = true;
                argument_shape_from_external_constructor_effect(effect, &effective_facts)
            } else if let Some(effect) = facts.external_api_argument_effect_for_receiver_with_arity(
                Some(receiver_name),
                rust_name,
                Some(arg_count),
                index,
            ) {
                saw_fact = true;
                argument_shape_from_external_effect(effect, Some(ty), &effective_facts)
            } else if let Some(effect) =
                crate::external_packs::external_api_argument_effect_for_receiver_with_arity(
                    Some(receiver_name),
                    rust_name,
                    Some(arg_count),
                    index,
                )
            {
                saw_fact = true;
                argument_shape_from_external_effect(&effect, Some(ty), &effective_facts)
            } else if rust_name != "new"
                && let Some(effect) = facts.external_api_argument_effect_for_receiver_with_arity(
                    Some(receiver_name),
                    "new",
                    Some(arg_count),
                    index,
                )
            {
                // External manifests describe constructor arguments under the
                // Java member name `new`; emitted facade constructors may be
                // arity-disambiguated as `new_N`.
                saw_fact = true;
                argument_shape_from_external_effect(effect, Some(ty), &effective_facts)
            } else if rust_name != "new"
                && let Some(effect) =
                    crate::external_packs::external_api_argument_effect_for_receiver_with_arity(
                        Some(receiver_name),
                        "new",
                        Some(arg_count),
                        index,
                    )
            {
                saw_fact = true;
                argument_shape_from_external_effect(&effect, Some(ty), &effective_facts)
            } else {
                RustSlotShape::conservative(JavaType::Unknown(format!("{rust_name}:arg{index}")))
            }
        })
        .collect();
    saw_fact.then_some(shapes)
}

pub fn external_constructor_arg_shapes_with_args(
    ty: &JavaType,
    rust_name: &str,
    args: &[Expr],
    signatures: &SignaturePlan,
    facts: &FactSet,
    types: &TypeEnv,
) -> Option<Vec<RustSlotShape>> {
    let arg_count = args.len();
    let receiver_name = java_type_name(ty)?;
    let effective_facts = EffectiveFacts::new(facts);
    let actual_arg_types = args
        .iter()
        .map(|arg| infer_arg_storage_java_type(arg, signatures, types))
        .collect::<Vec<_>>();
    let modeled_constructor = facts
        .external_constructor_for(receiver_name, &actual_arg_types)
        .cloned()
        .or_else(|| {
            (!facts.disable_builtin_external_packs)
                .then(|| {
                    crate::external_packs::external_constructor_for(
                        receiver_name,
                        &actual_arg_types,
                    )
                })
                .flatten()
        });
    let mut saw_fact = false;
    let shapes = args
        .iter()
        .enumerate()
        .map(|(index, _arg)| {
            let actual_arg_type = actual_arg_types[index].clone();
            if receiver_name == "String" && args.len() == 1 && actual_arg_type == JavaType::String {
                saw_fact = true;
                RustSlotShape::for_storage(JavaType::String)
            } else if let Some(effect) =
                crate::external_packs::java_platform_constructor_argument_effect_for_actual_arg(
                    receiver_name,
                    arg_count,
                    index,
                    &actual_arg_type,
                )
            {
                saw_fact = true;
                argument_shape_from_external_constructor_effect(&effect, &effective_facts)
            } else if let Some(effect) =
                facts.external_constructor_argument_effect_for(receiver_name, arg_count, index)
            {
                saw_fact = true;
                // ABI inspection can prove borrowing/nullability for a Rust
                // generic parameter without identifying a Java formal type.
                // Such evidence refines the actual argument, not Object.
                let mut effect = effect.clone();
                if effect.parameter_type.is_none() {
                    effect.parameter_type = Some(actual_arg_type);
                }
                argument_shape_from_external_constructor_effect(&effect, &effective_facts)
            } else if let Some(effect) =
                crate::external_packs::java_platform_constructor_argument_effect_for(
                    receiver_name,
                    arg_count,
                    index,
                )
            {
                saw_fact = true;
                argument_shape_from_external_constructor_effect(&effect, &effective_facts)
            } else if let Some(effect) = facts.external_api_argument_effect_for_receiver_with_arity(
                Some(receiver_name),
                rust_name,
                Some(arg_count),
                index,
            ) {
                saw_fact = true;
                argument_shape_from_external_effect(effect, Some(ty), &effective_facts)
            } else if let Some(effect) =
                crate::external_packs::external_api_argument_effect_for_receiver_with_arity(
                    Some(receiver_name),
                    rust_name,
                    Some(arg_count),
                    index,
                )
            {
                saw_fact = true;
                argument_shape_from_external_effect(&effect, Some(ty), &effective_facts)
            } else if rust_name != "new"
                && let Some(effect) = facts.external_api_argument_effect_for_receiver_with_arity(
                    Some(receiver_name),
                    "new",
                    Some(arg_count),
                    index,
                )
            {
                saw_fact = true;
                argument_shape_from_external_effect(effect, Some(ty), &effective_facts)
            } else if rust_name != "new"
                && let Some(effect) =
                    crate::external_packs::external_api_argument_effect_for_receiver_with_arity(
                        Some(receiver_name),
                        "new",
                        Some(arg_count),
                        index,
                    )
            {
                saw_fact = true;
                argument_shape_from_external_effect(&effect, Some(ty), &effective_facts)
            } else if let Some(parameter_type) = modeled_constructor
                .as_ref()
                .and_then(|constructor| constructor.arg_types.get(index))
            {
                saw_fact = true;
                // An arity-only external constructor's `_` is absence of a
                // formal-type constraint, not an erased Object ABI. Preserve
                // the actual argument type for overloaded/generic adapters.
                let parameter_type = if matches!(parameter_type, JavaType::Unknown(name) if name == "_") {
                    actual_arg_type
                } else {
                    parameter_type.clone()
                };
                RustSlotShape::for_storage(parameter_type)
            } else {
                RustSlotShape::conservative(JavaType::Unknown(format!("{rust_name}:arg{index}")))
            }
        })
        .collect();
    saw_fact.then_some(shapes)
}

fn argument_shape_from_external_constructor_effect(
    effect: &crate::facts::ExternalConstructorArgumentEffectFact,
    facts: &EffectiveFacts<'_>,
) -> RustSlotShape {
    argument_shape_from_external_metadata(
        effect.parameter_type.clone(),
        effect.parameter_nullability,
        effect.argument_mutability,
        effect.alias_policy,
        false,
        false,
        facts,
    )
}

fn external_call_argument_receiver_key(
    receiver: Option<&Expr>,
    name: &str,
    arg_count: usize,
    facts: &FactSet,
    types: &TypeEnv,
) -> Option<String> {
    receiver
        .and_then(|receiver| static_call_argument_owner_key(receiver, types))
        .or_else(|| {
            receiver.and_then(|receiver| {
                static_utility_argument_owner_key(receiver, name, arg_count, facts, types)
            })
        })
        .or_else(|| {
            receiver.and_then(|receiver| {
                let receiver_ty = infer_expr_type(receiver, types);
                let direct_receiver = java_type_name(&receiver_ty).map(str::to_string);
                if direct_receiver.as_ref().is_some_and(|owner| {
                    facts
                        .facade_abi_for_external_method(owner, name, arg_count)
                        .is_some()
                }) {
                    return direct_receiver;
                }
                let receiver_ty =
                    crate::types::optional_element_type(&receiver_ty).unwrap_or(receiver_ty);
                let direct_receiver = java_type_name(&receiver_ty).map(str::to_string)?;
                external_argument_owner_from_reachable_hierarchy(
                    &direct_receiver,
                    name,
                    arg_count,
                    facts,
                )
                .or(Some(direct_receiver))
            })
        })
        .or_else(|| {
            static_member_import_owner_for_call(name, types)
                .map(crate::stdlib::canonical_external_receiver_type_key)
        })
}

fn external_argument_owner_from_reachable_hierarchy(
    receiver: &str,
    name: &str,
    arg_count: usize,
    facts: &FactSet,
) -> Option<String> {
    let receiver_ty = JavaType::Named {
        name: receiver.to_string(),
        args: Vec::new(),
    };
    let mut candidates = facts
        .reachable_hierarchy_edges_for_type(&receiver_ty)
        .into_iter()
        .map(|edge| edge.super_name)
        .filter(|owner| {
            (0..arg_count).any(|index| {
                facts
                    .external_api_argument_effect_for_receiver_with_arity(
                        Some(owner),
                        name,
                        Some(arg_count),
                        index,
                    )
                    .is_some()
                    || (!facts.disable_builtin_external_packs
                        && crate::external_packs::external_api_argument_effect_for_receiver_with_arity(
                            Some(owner),
                            name,
                            Some(arg_count),
                            index,
                        )
                        .is_some())
            })
        })
        .collect::<Vec<_>>();
    candidates.sort_by(|left, right| {
        crate::stdlib::canonical_external_receiver_type_key(left)
            .cmp(&crate::stdlib::canonical_external_receiver_type_key(right))
    });
    candidates.dedup_by(|left, right| crate::facts::external_type_name_matches(left, right));
    (candidates.len() == 1).then(|| candidates.remove(0))
}

fn static_utility_argument_owner_key(
    receiver: &Expr,
    name: &str,
    arg_count: usize,
    facts: &FactSet,
    types: &TypeEnv,
) -> Option<String> {
    let Expr::Var(receiver_name, _) = receiver else {
        return None;
    };
    if types.local_type(receiver_name).is_some()
        || (types.static_type_alias(receiver_name).is_none()
            && types.field_type(receiver_name).is_some())
    {
        return None;
    }
    let query_owner = crate::stdlib::canonical_external_receiver_type_key(receiver_name);
    if crate::stdlib::is_known_object_inherited_method(name, arg_count) {
        return None;
    }
    if facts
        .external_api_effect_for_receiver_with_arity(Some(&query_owner), name, Some(arg_count))
        .is_some()
        || crate::external_packs::external_api_effect_for_receiver_with_arity(
            Some(&query_owner),
            name,
            Some(arg_count),
        )
        .is_some()
    {
        return Some(query_owner);
    }
    if crate::stdlib::external_api_method_role(Some(&query_owner), name, arg_count)
        != ExternalApiRole::Unknown
        && (unproven_simple_receiver_can_be_static_owner(receiver_name)
            || query_owner != receiver_name.as_str())
    {
        return Some(query_owner);
    }
    let rust_owner = upper_camel_from_snake_or_preserved(receiver_name);
    facts
        .facade_abi_for_external_method(&rust_owner, name, arg_count)
        .map(|_| rust_owner)
}

fn static_call_argument_owner_key(receiver: &Expr, types: &TypeEnv) -> Option<String> {
    if let Some(owner) = imported_static_owner_for_call(receiver, types) {
        return Some(crate::stdlib::canonical_external_receiver_type_key(owner));
    }
    crate::stdlib::qualified_static_owner_java_name(receiver)
}

fn imported_static_owner_for_call<'a>(receiver: &Expr, types: &'a TypeEnv) -> Option<&'a str> {
    let Expr::Var(receiver_name, _) = receiver else {
        return None;
    };
    if types.local_type(receiver_name).is_some()
        || (types.static_type_alias(receiver_name).is_none()
            && types.field_type(receiver_name).is_some())
    {
        return None;
    }
    types.static_type_alias(receiver_name)
}

fn static_member_import_owner_for_call<'a>(name: &str, types: &'a TypeEnv) -> Option<&'a str> {
    types
        .static_member_import_owner(name)
        .or_else(|| types.static_member_import_owner(&crate::parser::to_snake_case(name)))
}

fn conservative_external_mutator_arg_shapes(
    receiver: Option<&Expr>,
    name: &str,
    args: &[Expr],
    signatures: &SignaturePlan,
    facts: &FactSet,
    types: &TypeEnv,
) -> Option<Vec<RustSlotShape>> {
    if args.is_empty() {
        return None;
    }

    let receiver_name = receiver
        .and_then(|receiver| java_type_name(&infer_expr_type(receiver, types)).map(str::to_string));
    let role = facts
        .external_api_effect_for_receiver_with_arity(
            receiver_name.as_deref(),
            name,
            Some(args.len()),
        )
        .map(|effect| effect.role)
        .unwrap_or_else(|| {
            crate::stdlib::external_api_method_role(receiver_name.as_deref(), name, args.len())
        });

    if !matches!(
        role,
        ExternalApiRole::Setter | ExternalApiRole::FluentMutator | ExternalApiRole::IndexedSetter
    ) {
        return None;
    }

    let effective_facts = EffectiveFacts::new(facts);
    Some(
        args.iter()
            .map(|arg| {
                storage_arg_shape_with_effective_facts(
                    infer_arg_storage_java_type(arg, signatures, types),
                    &effective_facts,
                )
            })
            .collect(),
    )
}

fn infer_arg_storage_java_type(
    arg: &Expr,
    signatures: &SignaturePlan,
    types: &TypeEnv,
) -> JavaType {
    let inferred = infer_expr_type(arg, types);
    if !matches!(inferred, JavaType::Unknown(_)) {
        return inferred;
    }
    static_field_shape_for_expr(arg, signatures, types)
        .map(|shape| shape.java_ty.clone())
        .unwrap_or(inferred)
}

fn static_field_shape_for_expr<'a>(
    arg: &Expr,
    signatures: &'a SignaturePlan,
    types: &TypeEnv,
) -> Option<&'a RustSlotShape> {
    let Expr::FieldAccess(receiver, field, _) = arg else {
        return None;
    };
    let Expr::Var(owner, _) = receiver.as_ref() else {
        return None;
    };
    let owner_upper = upper_camel_from_snake_or_preserved(owner);
    let field_snake = crate::parser::to_snake_case(field);
    let mut owners = vec![owner.as_str(), owner_upper.as_str()];
    if let Some(alias) = types.static_type_alias(owner) {
        owners.push(alias);
    }
    owners.into_iter().find_map(|owner| {
        signatures
            .field_shape(owner, field)
            .or_else(|| signatures.field_shape(owner, &field_snake))
    })
}

fn argument_shape_from_external_effect(
    effect: &ExternalApiArgumentEffectFact,
    receiver_ty: Option<&JavaType>,
    facts: &EffectiveFacts<'_>,
) -> RustSlotShape {
    let keep_concrete_unknown = effect.parameter_type.is_none()
        && receiver_ty.is_some_and(|receiver_ty| {
            external_generic_facade_receiver_keeps_argument_concrete(receiver_ty, facts)
        });
    argument_shape_from_external_metadata(
        effect.parameter_type.clone(),
        effect.parameter_nullability,
        effect.argument_mutability,
        effect.alias_policy,
        keep_concrete_unknown,
        external_argument_effect_allows_nullable_borrowed_slot(effect),
        facts,
    )
}

fn external_argument_effect_allows_nullable_borrowed_slot(
    effect: &ExternalApiArgumentEffectFact,
) -> bool {
    effect.parameter_index == 0
        && matches!(effect.method_name.as_str(), "writeObject" | "write_object")
        && effect
            .receiver_type
            .as_deref()
            .map(crate::stdlib::canonical_external_receiver_type_key)
            .and_then(|receiver| receiver.rsplit('.').next().map(str::to_string))
            .is_some_and(|simple| {
                matches!(
                    simple.as_str(),
                    "ObjectOutputStream" | "JavaIoObjectOutputStream"
                )
            })
}

fn argument_shape_from_external_metadata(
    parameter_type: Option<JavaType>,
    parameter_nullability: NullabilityState,
    argument_mutability: ReceiverMutabilityFact,
    alias_policy: ExternalArgumentAliasPolicy,
    keep_concrete_unknown: bool,
    allow_nullable_borrowed_slot: bool,
    facts: &EffectiveFacts<'_>,
) -> RustSlotShape {
    let base_java_ty = parameter_type.unwrap_or_else(|| JavaType::Unknown("Object".to_string()));
    let mut java_ty = base_java_ty.clone();
    let parameter_nullability = external_parameter_nullability_policy(parameter_nullability);
    if matches!(
        parameter_nullability,
        NullabilityState::MaybeNull | NullabilityState::DefinitelyNull
    ) {
        java_ty = crate::types::optional_java_type(java_ty);
    }
    let mut shape = RustSlotShape::conservative(java_ty);
    if let Some(HierarchyStrategy::DynTrait { trait_name }) =
        facts.object_representation_override_strategy_for(&base_java_ty)
        && !external_crate_mapped_dyn_trait_argument(&base_java_ty, facts)
    {
        apply_required_dispatch(
            &mut shape,
            DispatchShape::DynTrait {
                trait_name: trait_name.clone(),
            },
        );
    }

    if keep_concrete_unknown {
        if !matches!(shape.java_ty, JavaType::Primitive(_)) {
            shape.ownership = OwnershipShape::Owned;
        }
        return shape;
    }

    let nullable_argument = crate::types::optional_element_type(&shape.java_ty).is_some();
    let allow_alias_borrow = !nullable_argument || allow_nullable_borrowed_slot;
    match alias_policy {
        ExternalArgumentAliasPolicy::Borrowed
            if allow_alias_borrow && base_java_ty == JavaType::String =>
        {
            apply_borrowed_string_content_projection(&mut shape);
        }
        ExternalArgumentAliasPolicy::Borrowed
            if allow_alias_borrow && matches!(base_java_ty, JavaType::Array(_)) =>
        {
            apply_borrowed_sequence_content_projection(&mut shape);
        }
        ExternalArgumentAliasPolicy::Borrowed
            if allow_alias_borrow
                && !matches!(base_java_ty, JavaType::Primitive(_) | JavaType::Void) =>
        {
            shape.ownership = OwnershipShape::SharedBorrow;
        }
        ExternalArgumentAliasPolicy::NoAlias | ExternalArgumentAliasPolicy::Escapes => {
            if !matches!(base_java_ty, JavaType::Primitive(_) | JavaType::Void) {
                shape.ownership = OwnershipShape::Owned;
            }
        }
        ExternalArgumentAliasPolicy::Unknown | ExternalArgumentAliasPolicy::Borrowed => {}
    }

    if argument_mutability == ReceiverMutabilityFact::MutatesReceiver
        && !matches!(shape.java_ty, JavaType::Primitive(_))
    {
        shape.ownership = OwnershipShape::MutableBorrow;
        shape.mutability = MutabilityShape::Mutable;
    }

    shape
}

fn external_crate_mapped_dyn_trait_argument(
    java_ty: &JavaType,
    facts: &EffectiveFacts<'_>,
) -> bool {
    let JavaType::Named { name, args } = java_ty else {
        return false;
    };
    if !args.is_empty() {
        return false;
    }
    let canonical = crate::stdlib::canonical_external_receiver_type_key(name);
    facts
        .external_library_pack_for_type(&canonical)
        .is_some_and(|pack| pack.mode == ExternalLibraryMode::RustCrateMapping)
}

fn external_generic_facade_receiver_keeps_argument_concrete(
    receiver_ty: &JavaType,
    facts: &EffectiveFacts<'_>,
) -> bool {
    if !facts.is_final_type(receiver_ty) {
        return false;
    }
    if crate::stdlib::java_collection_kind_for_type(receiver_ty).is_some() {
        return true;
    }
    let Some(receiver_name) = java_type_name(receiver_ty) else {
        return false;
    };
    facts
        .external_library_pack_for_type(receiver_name)
        .is_some()
}

pub fn resolved_constructor_arg_shapes(
    constructor: &ResolvedConstructor,
    arg_count: usize,
    signatures: &SignaturePlan,
) -> Vec<RustSlotShape> {
    (0..arg_count)
        .map(|index| {
            signatures
                .constructor_arg_shape_by_rust_name(
                    &constructor.declaring_type,
                    &constructor.rust_name,
                    index,
                )
                .map(|mut shape| {
                    let declared = shape.java_ty.clone();
                    if let Some(resolved_param) = constructor.params.get(index)
                        && shape.java_ty != resolved_param.ty
                    {
                        // The signature owns the solved Rust ABI, but its Java
                        // type can still contain the declaring class's generic
                        // parameter (`Box<E>::new(E)`). Resolution has already
                        // specialized that parameter from the constructed type
                        // (`new Box<Packet>(this)`). Keep ownership/view/
                        // dispatch from the signature and replace only this
                        // stale Java identity so lowering does not invent an
                        // erased downcast from `Packet` back to `E`.
                        shape = crate::shape_projection::specialize_slot_shape_java_type(
                            &shape,
                            &resolved_param.ty,
                        );
                    }
                    signatures.source_generic_allocations.project_instantiated_declared_slot(
                        &constructor.declaring_type, &declared, &mut shape,
                    );
                    shape
                })
                .unwrap_or_else(|| resolved_constructor_boundary_arg_shape(constructor, index))
        })
        .collect()
}

fn resolved_constructor_boundary_arg_shape(
    constructor: &ResolvedConstructor,
    index: usize,
) -> RustSlotShape {
    constructor
        .params
        .get(index)
        .map(|param| RustSlotShape::for_storage(param.ty.clone()))
        .unwrap_or_else(|| {
            RustSlotShape::for_storage(JavaType::Unknown(format!(
                "{}:arg{index}",
                constructor.rust_name
            )))
        })
}

pub fn plan_constructor_arguments(
    resolved: Option<&ResolvedConstructor>,
    arg_count: usize,
    signatures: &SignaturePlan,
) -> ArgumentLoweringPlan {
    resolved
        .map(|constructor| {
            ArgumentLoweringPlan::Shaped(resolved_constructor_arg_shapes(
                constructor,
                arg_count,
                signatures,
            ))
        })
        .unwrap_or(ArgumentLoweringPlan::Unshaped { arg_count })
}

#[cfg(test)]
mod tests {
    #[test]
    fn generic_stream_generate_selection_keeps_owner_and_value_authority() {
        use super::*;
        let facts = FactSet::default();
        let mut types = TypeEnv::new();
        for owner in ["Stream", "java.util.stream.Stream"] {
            let receiver = owner.split('.').map(str::to_string).fold(None, |tree, part| {
                Some(match tree { None => Expr::Var(part, Default::default()), Some(tree) => Expr::FieldAccess(Box::new(tree), part, Default::default()) })
            }).unwrap();
            assert!(matches!(plan_native_collection_static_call(Some(&receiver), "generate", None, &types, &facts),
                Some(CallTargetPlan::NativeCollectionStatic { method: NativeCollectionStaticMethod::StreamGenerate })));
        }
        let receiver = Expr::Var("Stream".into(), Default::default());
        types.insert_static_type_alias("Stream", "other.Stream");
        assert!(plan_native_collection_static_call(Some(&receiver), "generate", None, &types, &facts).is_none());
        types.insert_static_type_alias("Stream", "java.util.stream.Stream");
        types.insert_local("Stream", JavaType::String);
        assert!(plan_native_collection_static_call(Some(&receiver), "generate", None, &types, &facts).is_none());
        assert!(intrinsic_call_result_abi(&CallTargetPlan::NativeCollectionStatic {
            method: NativeCollectionStaticMethod::StreamGenerate,
        }).is_some());
    }

    #[test]
    fn selected_native_abi_uses_primitive_formals_for_nullable_boxed_inputs() {
        use super::*;
        let facts = crate::stdlib::rust_stdlib_signature_facts();
        let nullable = crate::types::optional_java_type(crate::parser::parse_hierarchy_type("Integer"));
        let args = vec![Expr::Var("start".into(), Default::default()), Expr::Var("end".into(), Default::default())];
        let mut types = TypeEnv::new();
        types.insert_local("start", nullable.clone());
        types.insert_local("end", nullable.clone());
        let abi = facts.facade_abi_for_external_call("CharSequence", "subSequence", 2,
            &[nullable.clone(), nullable]).expect("unboxing invocation selects real native ABI");
        let plan = facade_abi_argument_lowering_plan(abi, 2, Some(&args), &types, None, &facts).unwrap();
        let ArgumentLoweringPlan::Shaped(shapes) = plan else { panic!("{plan:?}"); };
        assert!(shapes.iter().all(|shape| shape.java_ty == JavaType::Primitive(PrimitiveType::Int)), "{shapes:?}");
    }

    #[test]
    fn case_insensitive_map_factory_requires_the_platform_comparator_constant() {
        use super::*;
        let ty = crate::parser::parse_hierarchy_type("java.util.TreeMap<String, Integer>");
        let comparator = Expr::FieldAccess(
            Box::new(Expr::Var("String".into(), Default::default())),
            "CASE_INSENSITIVE_ORDER".into(), Default::default(),
        );
        let facts = FactSet::default();
        let mut types = TypeEnv::new();
        assert!(matches!(
            plan_native_collection_constructor_for_args(&ty, &[comparator.clone()], &types, &facts),
            Some(NativeCollectionNewTarget::CaseInsensitiveStringMap { .. })
        ));
        types.insert_local(
            "String",
            JavaType::Named {
                name: "CustomComparatorOwner".into(),
                args: vec![],
            },
        );
        assert!(matches!(
            plan_native_collection_constructor_for_args(&ty, &[comparator], &types, &facts),
            Some(NativeCollectionNewTarget::FromSingleArg { .. })
        ));
        assert!(matches!(
            plan_native_collection_constructor_for_args(
                &ty,
                &[Expr::Var("customComparator".into(), Default::default())],
                &TypeEnv::new(),
                &facts
            ),
            Some(NativeCollectionNewTarget::FromSingleArg { .. })
        ));
    }
    #[test]
    fn qualified_optional_dispatch_uses_the_receiver_owner_not_a_leaf_binding() {
        use super::*;
        let facts = FactSet::default();
        let payload = JavaType::Named {
            name: "Payload".into(),
            args: vec![],
        };
        let optional = JavaType::Named { name: "java.util.Optional".into(), args: vec![payload] };
        let mut types = TypeEnv::new();
        let mut emission = crate::source_emission::SourceEmissionPlan::default();
        emission.add_program(
            &crate::parser::parse_java_source("class Payload {} class Holder {}").program,
        );
        types.set_source_emission(std::sync::Arc::new(emission));
        types.insert_local(
            "holder",
            JavaType::Named {
                name: "Holder".into(),
                args: vec![],
            },
        );
        types.insert_type_field("Holder", "choice", optional.clone());
        types.insert_field("choice", JavaType::String);
        let real_optional =
            Expr::FieldAccess(Box::new(Expr::Var("holder".into(), Default::default())), "choice".into(), Default::default());
        assert!(matches!(
            plan_native_java_receiver_call(&real_optional, "get", 0, None, &types, &facts),
            Some(CallTargetPlan::NativeJavaInstance {
                method: NativeJavaInstanceMethod::OptionalGet,
                ..
            })
        ));
        types.insert_field("FIRST", optional);
        let foreign_constant =
            Expr::FieldAccess(Box::new(Expr::Var("Mode".into(), Default::default())), "FIRST".into(), Default::default());
        assert!(
            plan_native_java_receiver_call(&foreign_constant, "get", 0, None, &types, &facts)
                .is_none()
        );
    }

    #[test]
    fn native_cursor_reads_preserve_elements_and_restrict_reverse_traversal() {
        use super::*;
        let facts = FactSet::default();
        let types = TypeEnv::default();
        let element = crate::types::optional_java_type(JavaType::String);
        for owner in [
            "Iterator",
            "java.util.Iterator",
            "ListIterator",
            "java.util.ListIterator",
        ] {
            let ty = JavaType::Named {
                name: owner.into(),
                args: vec![element.clone()],
            };
            assert_eq!(
                native_cursor_returned_child(&ty, "next", 0, &types, &facts),
                Some(element.clone())
            );
            assert_eq!(
                native_cursor_returned_child(&ty, "next", 1, &types, &facts),
                None
            );
            assert_eq!(
                native_cursor_returned_child(&ty, "previous", 0, &types, &facts),
                owner.ends_with("ListIterator").then(|| element.clone())
            );
        }
        let source = JavaType::Named {
            name: "example.Iterator".into(),
            args: vec![element],
        };
        assert_eq!(
            native_cursor_returned_child(&source, "next", 0, &types, &facts),
            None
        );
    }

    #[test]
    fn selected_argument_targets_precede_formal_varargs_arrays() {
        use crate::java_ir::*;
        let row = JavaType::Array(Box::new(JavaType::Primitive(PrimitiveType::Double)));
        let matrix = JavaType::Array(Box::new(row.clone()));
        let mut call = ResolvedCall {
            invocation: None,
            declaring_type: "Rows".into(),
            rust_name: "accept".into(),
            kind: CallKind::Static,
            type_args: vec![],
            return_type: JavaType::Void,
            arg_target_types: vec![matrix.clone()],
            arg_coercions: vec![JavaCoercionEvidence {
                arg_index: 0,
                actual: row.clone(),
                target: row.clone(),
                kind: JavaCoercionKind::Identity,
            }],
        };
        assert_eq!(super::resolved_call_arg_target_type(&call, 0), Some(&row));
        assert_eq!(
            super::resolved_call_boundary_arg_shape(&call, 0).java_ty,
            row
        );
        call.arg_coercions.clear();
        assert_eq!(
            super::resolved_call_arg_target_type(&call, 0),
            Some(&matrix)
        );
    }

    #[test]
    fn arity_only_external_constructor_preserves_actual_argument_carrier() {
        let parsed = crate::external_packs::parse_external_pack_manifest(
            "external-pack dep.value dep.Value rust-crate-mapping mapped target=value_runtime\nexternal-pack-constructor dep.value dep.Value 1 mapped rust-type=Value rust=new rust-result=true\n",
        );
        assert!(!parsed.diagnostics().has_errors());
        let mut env = crate::types::TypeEnv::new();
        let actual = crate::java_ir::JavaType::Primitive(crate::java_ir::PrimitiveType::Double);
        env.insert_local("value", actual.clone());
        let shapes = super::external_constructor_arg_shapes_with_args(
            &crate::parser::parse_type("dep.Value"),
            "new",
            &[crate::java_ir::Expr::Var("value".into(), Default::default())],
            &crate::signature::SignaturePlan::default(),
            parsed.facts(),
            &env,
        )
        .unwrap();
        assert_eq!(shapes.len(), 1);
        assert_eq!(shapes[0].java_ty, actual);
        let mut facts = parsed.facts().clone();
        facts.external_constructor_argument_effect_facts.push(
            crate::facts::ExternalConstructorArgumentEffectFact {
                type_name: "dep.Value".into(),
                arg_count: 1,
                parameter_index: 0,
                parameter_type: None,
                parameter_nullability: crate::facts::NullabilityState::DefinitelyNonNull,
                argument_mutability: crate::facts::ReceiverMutabilityFact::ReadOnly,
                alias_policy: crate::facts::ExternalArgumentAliasPolicy::NoAlias,
                provenance: crate::facts::FactProvenance::ExternalLibraryPack,
            },
        );
        let shapes = super::external_constructor_arg_shapes_with_args(
            &crate::parser::parse_type("dep.Value"),
            "new",
            &[crate::java_ir::Expr::Var("value".into(), Default::default())],
            &crate::signature::SignaturePlan::default(),
            &facts,
            &env,
        )
        .unwrap();
        assert_eq!(shapes[0].java_ty, actual);
        assert!(
            super::external_constructor_arg_shapes(
                &crate::parser::parse_type("dep.Value"),
                "new",
                1,
                &crate::facts::FactSet::default(),
            )
            .is_none()
        );
    }

    #[test]
    fn imported_pack_receiver_outranks_simple_builtin_fallback() {
        let parsed = crate::external_packs::parse_external_pack_manifest(
            "external-pack dep.value dep.Value rust-crate-mapping mapped target=value_runtime\nexternal-pack-api dep.value dep.Value copy mapped getter read-only definitely-non-null args=0 return=dep.Value\n",
        );
        assert!(!parsed.diagnostics().has_errors());
        let mut facts = parsed.facts().clone();
        let mut fallback = facts.external_api_effect_facts[0].clone();
        fallback.receiver_type = Some("Value".into());
        fallback.provenance = crate::facts::FactProvenance::BuiltinExternalModel;
        facts.external_api_effect_facts.push(fallback);
        let mut env = crate::types::TypeEnv::new();
        env.insert_local("value", crate::parser::parse_type("Value"));
        env.insert_static_type_alias("Value", "dep.Value");
        let receiver = crate::java_ir::Expr::Var("value".into(), Default::default());
        assert!(matches!(
            super::plan_call_target_with_facts_and_arity(Some(&receiver), "copy", 0, None, &facts, &env),
            super::CallTargetPlan::ExternalCrateReceiver { receiver_type, crate_name, .. }
                if receiver_type == "dep.Value" && crate_name == "value_runtime"
        ));
    }

    #[test]
    fn native_collection_factories_share_qualified_owner_and_shadowing_proofs() {
        use super::*;
        let qualified = Expr::FieldAccess(
            Box::new(Expr::FieldAccess(
                Box::new(Expr::Var("java".to_string(), Default::default())),
                "util".to_string(), Default::default(),
            )),
            "Arrays".to_string(), Default::default(),
        );
        let mut types = TypeEnv::default();
        let facts = FactSet::default();
        for receiver in [&qualified, &Expr::Var("java.util.Arrays".to_string(), Default::default())] {
            assert!(matches!(
                plan_native_collection_static_call(Some(receiver), "asList", None, &types, &facts),
                Some(CallTargetPlan::NativeCollectionStatic {
                    method: NativeCollectionStaticMethod::ArraysAsList
                })
            ));
        }
        let alias = Expr::Var("arrays".to_string(), Default::default());
        types.insert_static_type_alias("arrays", "java.util.Arrays");
        assert!(
            plan_native_collection_static_call(Some(&alias), "asList", None, &types, &facts)
                .is_some()
        );
        types.insert_static_type_alias("arrays", "other.Arrays");
        assert!(
            plan_native_collection_static_call(Some(&alias), "asList", None, &types, &facts)
                .is_none()
        );
        types.insert_local("java", JavaType::String);
        assert!(
            plan_native_collection_static_call(Some(&qualified), "asList", None, &types, &facts)
                .is_none()
        );
    }

    #[test]
    fn bulk_collection_name_metadata_matches_native_receiver_planning() {
        use super::*;
        let receiver = Expr::Var("target".to_string(), Default::default());
        let args = [Expr::Var("source".to_string(), Default::default())];
        for name in [
            "addAll",
            "removeAll",
            "remove_all",
            "containsAll",
            "contains_all",
            "retainAll",
            "retain_all",
        ] {
            let expected = NativeCollectionMethod::for_bulk_collection_name(name).unwrap();
            for owner in ["List", "HashSet"] {
                let ty = JavaType::Named {
                    name: owner.to_string(),
                    args: vec![JavaType::String],
                };
                assert!(matches!(
                    plan_native_collection_receiver_call_for_type(&receiver, name, Some(&args), &ty, &TypeEnv::default()),
                    Some(CallTargetPlan::NativeCollectionMethod { method, .. }) if method == expected
                ));
            }
        }
        for name in ["add", "contains", "size", "putAll", "add_all"] {
            assert!(NativeCollectionMethod::for_bulk_collection_name(name).is_none());
        }
    }

    #[test]
    fn source_generic_null_specialization_preserves_the_solved_carrier() {
        use super::{ArgumentLoweringPlan, specialize_resolved_source_call_argument_plan};
        use crate::java_ir::{
            CallKind, JavaCoercionEvidence, JavaCoercionKind, JavaType, Member, ResolvedCall,
        };
        use crate::slot_shape::{OwnershipShape, RustSlotShape};
        let parsed = crate::parser::parse_java_source(
            "class Use { static <Key> void accept(Key first, java.util.Map<Key, Integer> rest) {} }",
        );
        assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
        let Member::Method(method) = &parsed.program.types[0].members[0] else {
            panic!("method");
        };
        let key = crate::parser::parse_hierarchy_type("Key");
        let mut nullable = RustSlotShape::for_storage(crate::types::optional_java_type(key));
        nullable.ownership = OwnershipShape::SharedBorrow;
        let tree = RustSlotShape::for_storage(crate::parser::parse_hierarchy_type(
            "java.util.TreeMap<Key, Integer>",
        ));
        let call = ResolvedCall {
            invocation: None,
            type_args: Vec::new(),
            declaring_type: "Use".into(),
            rust_name: "accept".into(),
            kind: CallKind::Static,
            return_type: JavaType::Void,
            arg_target_types: vec![
                JavaType::String,
                crate::parser::parse_hierarchy_type("java.util.Map<String, Integer>"),
            ],
            arg_coercions: vec![JavaCoercionEvidence {
                arg_index: 0,
                actual: JavaType::Unknown("null".into()),
                target: JavaType::String,
                kind: JavaCoercionKind::NullToReference,
            }],
        };
        let ArgumentLoweringPlan::Shaped(shapes) = specialize_resolved_source_call_argument_plan(
            ArgumentLoweringPlan::Shaped(vec![nullable, tree]),
            &call,
            &[],
            method,
        ) else {
            panic!("shapes");
        };
        assert_eq!(shapes[0].optional_element_type(), Some(JavaType::String));
        assert_eq!(shapes[0].ownership, OwnershipShape::SharedBorrow);
        assert_eq!(
            shapes[0].borrow_target,
            crate::slot_shape::BorrowTarget::Carrier
        );
        assert_eq!(
            shapes[1].borrow_target,
            crate::slot_shape::BorrowTarget::Payload
        );
        assert_eq!(
            shapes[1].java_ty,
            crate::parser::parse_hierarchy_type("java.util.TreeMap<String, Integer>")
        );
    }

    use super::*;
    use crate::facts::ExternalApiEffectFact;
    use crate::java_ir::Literal;
    use crate::types::optional_java_type;

    #[test]
    fn qualified_pack_static_owner_reuses_declared_simple_facade() {
        let facts = FactSet::default();
        let external_index = facts.external_lookup_index();
        let owner = external_fact_proven_static_owner(
            "htsjdk.variant.variantcontext.Allele",
            "wouldBeSymbolicAllele",
            1,
            &facts,
            &external_index,
        );

        assert_eq!(owner, Some(("Allele".to_string(), "Allele".to_string())));
    }

    #[test]
    fn declared_pack_static_recovery_targets_the_shared_facade_owner() {
        let receiver = Expr::Var("allele".to_string(), Default::default());
        let mut types = TypeEnv::default();
        types.insert_static_type_alias("allele", "htsjdk.variant.variantcontext.Allele");
        let resolved = resolved_instance_call("Array", "would_be_symbolic_allele");

        assert!(matches!(
            plan_call_target_with_facts_and_arity(
                Some(&receiver),
                "wouldBeSymbolicAllele",
                1,
                Some(&resolved),
                &FactSet::default(),
                &types,
            ),
            CallTargetPlan::StaticOwner { owner, rust_name }
                if owner == "Allele" && rust_name == "would_be_symbolic_allele"
        ));
    }

    #[test]
    fn imported_pack_static_owner_outranks_same_normalized_field_name() {
        let receiver = Expr::Var("log".to_string(), Default::default());
        let mut types = TypeEnv::default();
        types.insert_static_type_alias("log", "htsjdk.samtools.util.Log");
        types.insert_field(
            "log",
            JavaType::Named {
                name: "htsjdk.samtools.util.Log".to_string(),
                args: Vec::new(),
            },
        );
        let facts = crate::external_packs::htsjdk_vcf_pack_facts();

        assert!(matches!(
            plan_call_target_with_facts_and_arity(
                Some(&receiver),
                "getInstance",
                1,
                None,
                &facts,
                &types,
            ),
            CallTargetPlan::StaticOwner { owner, rust_name }
                if owner == "Log" && rust_name == "get_instance"
        ));
    }

    #[test]
    fn lowercase_string_format_owner_requires_an_unbound_name() {
        let receiver = Expr::Var("string".to_string(), Default::default());
        let facts = FactSet::default();
        let mut types = TypeEnv::default();

        assert!(matches!(
            plan_native_java_static_call(Some(&receiver), "format", 1, None, &facts, &types, None,),
            Some(CallTargetPlan::NativeJavaStatic {
                method: NativeJavaStaticMethod::StringFormat
            })
        ));

        types.insert_local("string", JavaType::String);
        assert!(
            plan_native_java_static_call(Some(&receiver), "format", 1, None, &facts, &types, None,)
                .is_none()
        );

        let mut types = TypeEnv::default();
        types.insert_static_type_alias("string", "string");
        assert!(
            plan_native_java_static_call(Some(&receiver), "format", 1, None, &facts, &types, None,)
                .is_none()
        );
    }

    #[test]
    fn lowercase_imported_objects_owner_keeps_native_static_dispatch() {
        let receiver = Expr::Var("objects".to_string(), Default::default());
        let facts = FactSet::default();
        let mut types = TypeEnv::default();
        types.insert_static_type_alias("objects", "java.util.Objects");

        assert!(matches!(
            plan_native_java_static_call(
                Some(&receiver),
                "toString",
                2,
                None,
                &facts,
                &types,
                None,
            ),
            Some(CallTargetPlan::NativeJavaStatic {
                method: NativeJavaStaticMethod::ObjectsToString
            })
        ));

        types.insert_local("objects", JavaType::String);
        assert!(
            plan_native_java_static_call(
                Some(&receiver),
                "toString",
                2,
                None,
                &facts,
                &types,
                None,
            )
            .is_none()
        );

        let mut types = TypeEnv::default();
        types.insert_static_type_alias("objects", "Objects");
        assert!(
            plan_native_java_static_call(
                Some(&receiver),
                "toString",
                2,
                None,
                &facts,
                &types,
                None,
            )
            .is_none()
        );
    }

    #[test]
    fn facade_abi_argument_plan_prefers_abi_slot_over_argument_effect() {
        let mut facts = FactSet::default();
        facts.facade_abi_facts.push(FacadeAbiFact {
            key: CallableKey::method_with_params(
                "FacadeOwner",
                "accept",
                Staticness::Unknown,
                vec![TypePattern::exact("String")],
            ),
            rust_path: "facade::FacadeOwner::accept".to_string(),
            receiver: ReceiverAbi::BorrowedSelf,
            args: vec![FacadeSlot::Owned],
            return_slot: FacadeSlot::Owned,
            result: ResultAbi::Plain,
            borrow_source: None,
            borrowed_return_recovery: None,
            provenance: FactProvenance::UserOverride,
        });
        facts
            .external_api_argument_effect_facts
            .push(ExternalApiArgumentEffectFact {
                null_message_function: None,
                method_name: "accept".to_string(),
                receiver_type: Some("FacadeOwner".to_string()),
                arg_count: Some(1),
                parameter_index: 0,
                parameter_type: Some(JavaType::String),
                parameter_nullability: NullabilityState::DefinitelyNonNull,
                argument_mutability: ReceiverMutabilityFact::ReadOnly,
                alias_policy: ExternalArgumentAliasPolicy::Borrowed,
                provenance: FactProvenance::UserOverride,
            });
        let args = vec![Expr::Var("value".to_string(), Default::default())];
        let mut types = TypeEnv::new();
        types.insert_local("value", JavaType::String);

        let plan = facade_abi_argument_plan_for_rust_path(
            "facade::FacadeOwner::accept",
            1,
            Some(&args),
            &types,
            &facts,
        )
        .expect("facade ABI should plan argument slots");
        let ArgumentLoweringPlan::Shaped(shapes) = plan else {
            panic!("owned facade argument should produce shaped plan");
        };
        assert_eq!(shapes.len(), 1);
        assert_eq!(shapes[0].java_ty, JavaType::String);
        assert_eq!(shapes[0].ownership, OwnershipShape::Owned);
        assert_eq!(shapes[0].view, ViewShape::Native);
    }

    #[test]
    fn facade_null_argument_uses_the_declared_reference_carrier() {
        let facts = crate::stdlib::rust_stdlib_signature_facts();
        let types = TypeEnv::new();
        let args = vec![Expr::Literal(crate::java_ir::Literal::Null)];
        let plan = facade_abi_argument_plan_for_rust_path(
            "DoubleConsumer::and_then_result",
            1,
            Some(&args),
            &types,
            &facts,
        )
        .expect("composition has a selected ABI");
        let ArgumentLoweringPlan::Shaped(shapes) = plan else {
            panic!("shaped callback argument");
        };
        let ty =
            crate::types::optional_element_type(&shapes[0].java_ty).expect("nullable callback");
        assert!(
            matches!(ty, JavaType::Named { name, args } if name.ends_with("DoubleConsumer") && args.is_empty())
        );
    }

    #[test]
    fn facade_primitive_argument_widening_uses_declared_metadata_without_narrowing() {
        let mut facts = FactSet::default();
        facts
            .external_api_argument_effect_facts
            .push(ExternalApiArgumentEffectFact {
                null_message_function: None,
                method_name: "take".into(),
                receiver_type: Some("NumericFacade".into()),
                arg_count: Some(1),
                parameter_index: 0,
                parameter_type: Some(JavaType::Primitive(PrimitiveType::Int)),
                parameter_nullability: NullabilityState::DefinitelyNonNull,
                argument_mutability: ReceiverMutabilityFact::ReadOnly,
                alias_policy: ExternalArgumentAliasPolicy::NoAlias,
                provenance: FactProvenance::UserOverride,
            });
        let abi = FacadeAbiFact {
            key: CallableKey::method("NumericFacade", "take", Staticness::Unknown, 1),
            rust_path: "runtime::NumericFacade::take".into(),
            receiver: ReceiverAbi::BorrowedSelf,
            args: vec![FacadeSlot::Owned],
            return_slot: FacadeSlot::Owned,
            result: ResultAbi::Plain,
            borrow_source: None,
            borrowed_return_recovery: None,
            provenance: FactProvenance::UserOverride,
        };
        for actual in [
            PrimitiveType::Byte,
            PrimitiveType::Short,
            PrimitiveType::Char,
        ] {
            assert_eq!(
                facade_abi_effective_argument_java_type(
                    &abi,
                    0,
                    JavaType::Primitive(actual),
                    &facts
                ),
                JavaType::Primitive(PrimitiveType::Int)
            );
        }
        for actual in [
            PrimitiveType::Long,
            PrimitiveType::Boolean,
            PrimitiveType::Double,
        ] {
            assert_eq!(
                facade_abi_effective_argument_java_type(
                    &abi,
                    0,
                    JavaType::Primitive(actual),
                    &facts
                ),
                JavaType::Primitive(actual)
            );
        }
        // Arity-only effects cannot distinguish take(int) from take(String).
        // The selected typed ABI remains the authority for conversion.
        facts.external_api_argument_effect_facts[0].parameter_type = Some(JavaType::String);
        let mut typed_abi = abi.clone();
        typed_abi.key = CallableKey::method_with_params(
            "NumericFacade", "take", Staticness::Unknown,
            vec![TypePattern::Exact(crate::facts::TypeKey::named("int"))],
        );
        assert_eq!(
            facade_abi_effective_argument_java_type(
                &typed_abi, 0, JavaType::Primitive(PrimitiveType::Byte), &facts,
            ),
            JavaType::Primitive(PrimitiveType::Int)
        );
    }

    fn resolved_instance_call(owner: &str, rust_name: &str) -> ResolvedCall {
        ResolvedCall {
            invocation: None,
            type_args: Vec::new(),
            declaring_type: owner.to_string(),
            rust_name: rust_name.to_string(),
            kind: CallKind::Instance,
            return_type: JavaType::Void,
            arg_target_types: Vec::new(),
            arg_coercions: Vec::new(),
        }
    }

    #[test]
    fn native_system_print_statement_refuses_source_resolved_owner() {
        let call = Expr::Call { origin: Default::default(),
            type_args: Vec::new(),
            receiver: Some(Box::new(Expr::FieldAccess(
                Box::new(Expr::Var("System".to_string(), Default::default())),
                "out".to_string(), Default::default(),
            ))),
            name: "println".to_string(),
            args: vec![Expr::Literal(Literal::String("x".to_string()))],
            resolved: Some(resolved_instance_call("Sink", "println")),
        };

        assert_eq!(
            plan_call_statement(&call, &FactSet::default(), &TypeEnv::default()),
            None
        );
    }

    #[test]
    fn native_system_print_statement_keeps_jdk_print_stream_owner() {
        let call = Expr::Call { origin: Default::default(),
            type_args: Vec::new(),
            receiver: Some(Box::new(Expr::FieldAccess(
                Box::new(Expr::Var("System".to_string(), Default::default())),
                "out".to_string(), Default::default(),
            ))),
            name: "println".to_string(),
            args: vec![Expr::Literal(Literal::String("x".to_string()))],
            resolved: Some(resolved_instance_call("PrintStream", "println")),
        };

        let mut types = TypeEnv::default();
        types.insert_type_field(
            "System",
            "out",
            JavaType::Named {
                name: "PrintStream".to_string(),
                args: Vec::new(),
            },
        );

        assert!(matches!(
            plan_call_statement(&call, &FactSet::default(), &types),
            Some(CallStatementPlan::NativeSystemPrintStream {
                stream: NativeSystemStream::Out,
                method: NativePrintStreamMethod::Println,
                ..
            })
        ));
    }

    #[test]
    fn unresolved_system_print_statement_uses_the_declared_stream_contract() {
        let call = Expr::Call { origin: Default::default(),
            type_args: Vec::new(),
            receiver: Some(Box::new(Expr::FieldAccess(
                Box::new(Expr::Var("System".to_string(), Default::default())),
                "err".to_string(), Default::default(),
            ))),
            name: "println".to_string(),
            args: vec![Expr::Literal(Literal::String("x".to_string()))],
            resolved: None,
        };
        let mut facade_types = TypeEnv::default();
        facade_types.insert_type_field(
            "System",
            "err",
            JavaType::Named {
                name: "PrintStream".to_string(),
                args: Vec::new(),
            },
        );
        assert!(matches!(
            plan_call_statement(&call, &FactSet::default(), &facade_types),
            Some(CallStatementPlan::NativeSystemPrintStream { .. })
        ));

        facade_types.insert_type_field(
            "System",
            "err",
            JavaType::Named {
                name: "Sink".to_string(),
                args: Vec::new(),
            },
        );
        assert_eq!(
            plan_call_statement(&call, &FactSet::default(), &facade_types),
            None
        );
    }

    #[test]
    fn external_call_thrown_effect_receiver_lookup_uses_rust_method_name() {
        let parsed = crate::external_packs::parse_external_pack_manifest(
            r#"
            external-pack dep.io dep.io rust-crate-mapping mapped target=dep_io
            external-pack-exception dep.io dep.io.DepIoError checked
            external-pack-api dep.io dep.io.Reader readRecord mapped getter read-only definitely-non-null args=0 return=dep.io.Record throws=dep.io.DepIoError rust=read_record
            "#,
        );
        assert!(
            parsed.diagnostics().is_empty(),
            "manifest parse should be clean: {:?}",
            parsed.diagnostics()
        );

        assert!(external_call_has_thrown_effect_for_receiver(
            parsed.facts(),
            "dep.io.Reader",
            "read_record",
            0,
        ));
    }

    #[test]
    fn erased_object_facade_method_return_uses_unique_typed_erased_facade() {
        let mut facts = FactSet::default();
        facts
            .hierarchy_overrides
            .push(crate::facts::HierarchyOverride {
                type_name: "ExternalFactory.Product.Builder".to_string(),
                strategy: HierarchyStrategy::ErasedObject,
                provenance: FactProvenance::ExternalLibraryPack,
            });
        facts.external_api_effect_facts.push(ExternalApiEffectFact {
            method_name: "toBuilder".to_string(),
            receiver_type: Some("Product".to_string()),
            arg_count: Some(0),
            parameter_patterns: None,
            role: ExternalApiRole::Getter,
            receiver_mutability: ReceiverMutabilityFact::ReadOnly,
            return_type: Some(JavaType::Named {
                name: "Product.Builder".to_string(),
                args: Vec::new(),
            }),
            return_nullability: NullabilityState::DefinitelyNonNull,
            thrown: Vec::new(),
            provenance: FactProvenance::ExternalLibraryPack,
        });

        assert!(matches!(
            erased_object_facade_method_return_lowered_type("toBuilder", 0, &facts),
            Some(LoweredType::RustOwned { .. })
        ));
    }

    #[test]
    fn object_receiver_external_call_lowered_type_uses_erased_facade_method_return() {
        let mut facts = FactSet::default();
        facts
            .hierarchy_overrides
            .push(crate::facts::HierarchyOverride {
                type_name: "ExternalFactory.Product.Builder".to_string(),
                strategy: HierarchyStrategy::ErasedObject,
                provenance: FactProvenance::ExternalLibraryPack,
            });
        facts.external_api_effect_facts.push(ExternalApiEffectFact {
            method_name: "toBuilder".to_string(),
            receiver_type: Some("Product".to_string()),
            arg_count: Some(0),
            parameter_patterns: None,
            role: ExternalApiRole::Getter,
            receiver_mutability: ReceiverMutabilityFact::ReadOnly,
            return_type: Some(JavaType::Named {
                name: "Product.Builder".to_string(),
                args: Vec::new(),
            }),
            return_nullability: NullabilityState::DefinitelyNonNull,
            thrown: Vec::new(),
            provenance: FactProvenance::ExternalLibraryPack,
        });
        let external_index = facts.external_lookup_index();
        let mut types = TypeEnv::new();
        types.insert_local(
            "value",
            JavaType::Named {
                name: "Object".to_string(),
                args: Vec::new(),
            },
        );

        assert!(matches!(
            external_call_lowered_type_with_external_index(
                Some(&Expr::Var("value".to_string(), Default::default())),
                "toBuilder",
                0,
                &facts,
                &external_index,
                &types,
                None,
            ),
            Some(LoweredType::RustOwned { .. })
        ));
    }

    #[test]
    fn external_call_result_wrapper_follows_facade_abi_policy() {
        let mut facts = FactSet::default();
        facts.external_api_effect_facts.push(ExternalApiEffectFact {
            method_name: "read".to_string(),
            receiver_type: Some("Reader".to_string()),
            arg_count: Some(0),
            parameter_patterns: None,
            role: ExternalApiRole::Getter,
            receiver_mutability: ReceiverMutabilityFact::ReadOnly,
            return_type: Some(JavaType::String),
            return_nullability: NullabilityState::DefinitelyNonNull,
            thrown: Vec::new(),
            provenance: FactProvenance::ExternalLibraryPack,
        });
        facts.facade_abi_facts.push(FacadeAbiFact {
            key: CallableKey::method("Reader", "read", Staticness::Unknown, 0),
            rust_path: "reader_facade::Reader::read".to_string(),
            receiver: ReceiverAbi::BorrowedSelf,
            args: Vec::new(),
            return_slot: FacadeSlot::Owned,
            result: ResultAbi::ResultWrapped,
            borrow_source: None,
            borrowed_return_recovery: None,
            provenance: FactProvenance::ExternalLibraryPack,
        });
        let mut types = TypeEnv::new();
        types.insert_local(
            "reader",
            JavaType::Named {
                name: "Reader".to_string(),
                args: Vec::new(),
            },
        );

        assert!(external_call_returns_rust_result(
            Some(&Expr::Var("reader".to_string(), Default::default())),
            "read",
            0,
            &facts,
            &types,
            Some("Owner"),
        ));

        facts.external_api_effect_facts[0].method_name = "getName".to_string();
        facts.external_api_effect_facts[0].thrown = vec![JavaType::Named {
            name: "IOException".to_string(),
            args: Vec::new(),
        }];
        facts.facade_abi_facts[0] = FacadeAbiFact {
            key: CallableKey::method("Reader", "getName", Staticness::Unknown, 0),
            rust_path: "reader_facade::Reader::get_name".to_string(),
            receiver: ReceiverAbi::BorrowedSelf,
            args: Vec::new(),
            return_slot: FacadeSlot::Owned,
            result: ResultAbi::Plain,
            borrow_source: None,
            borrowed_return_recovery: None,
            provenance: FactProvenance::ExternalLibraryPack,
        };

        assert!(!external_call_returns_rust_result(
            Some(&Expr::Var("reader".to_string(), Default::default())),
            "getName",
            0,
            &facts,
            &types,
            Some("Owner"),
        ));
    }

    #[test]
    fn stdlib_external_calls_report_result_wrappers_for_fallible_facades() {
        let facts = crate::stdlib::rust_stdlib_signature_facts();
        let mut types = TypeEnv::new();
        types.insert_static_type_alias("Files", "java.nio.file.Files");
        types.insert_local(
            "path",
            JavaType::Named {
                name: "Path".to_string(),
                args: Vec::new(),
            },
        );
        assert!(external_call_returns_rust_result(
            Some(&Expr::Var("Files".to_string(), Default::default())),
            "readAllLines",
            1,
            &facts,
            &types,
            Some("UseFilesReadAbi"),
        ));

        types.insert_local(
            "input",
            JavaType::Named {
                name: "InputStream".to_string(),
                args: Vec::new(),
            },
        );
        types.insert_local(
            "output",
            JavaType::Named {
                name: "BufferedOutputStream".to_string(),
                args: Vec::new(),
            },
        );
        assert!(external_call_returns_rust_result(
            Some(&Expr::Var("input".to_string(), Default::default())),
            "read",
            3,
            &facts,
            &types,
            None,
        ));
        assert!(external_call_returns_rust_result(
            Some(&Expr::Var("output".to_string(), Default::default())),
            "write",
            3,
            &facts,
            &types,
            None,
        ));
        assert!(external_call_returns_rust_result(
            Some(&Expr::Var("output".to_string(), Default::default())),
            "write",
            1,
            &facts,
            &types,
            None,
        ));
    }

    #[test]
    fn facade_receiver_abi_maps_to_receiver_slot_shapes() {
        let facts = FactSet::default();
        let reader_ty = JavaType::Named {
            name: "Reader".to_string(),
            args: Vec::new(),
        };

        let borrowed =
            facade_receiver_slot_plan(ReceiverAbi::BorrowedSelf, reader_ty.clone(), &facts);
        assert_eq!(borrowed.receiver_abi(), ReceiverAbi::BorrowedSelf);
        let Some(Slot::Argument(borrowed_shape)) = borrowed.slot() else {
            panic!("borrowed receiver should have an argument slot");
        };
        assert_eq!(borrowed_shape.ownership, OwnershipShape::SharedBorrow);
        assert_eq!(borrowed_shape.java_ty, reader_ty);

        let mutable = facade_receiver_slot_plan(
            ReceiverAbi::MutBorrowedSelf,
            JavaType::Named {
                name: "Reader".to_string(),
                args: Vec::new(),
            },
            &facts,
        );
        assert_eq!(mutable.receiver_abi(), ReceiverAbi::MutBorrowedSelf);
        let Some(Slot::Argument(mutable_shape)) = mutable.slot() else {
            panic!("mutable receiver should have an argument slot");
        };
        assert_eq!(mutable_shape.ownership, OwnershipShape::MutableBorrow);
        assert_eq!(mutable_shape.mutability, MutabilityShape::Mutable);

        let associated = facade_receiver_slot_plan(
            ReceiverAbi::AssociatedFunction,
            JavaType::Named {
                name: "Reader".to_string(),
                args: Vec::new(),
            },
            &facts,
        );
        assert_eq!(associated.receiver_abi(), ReceiverAbi::AssociatedFunction);
        assert_eq!(associated.slot(), None);
    }

    #[test]
    fn optional_receiver_slot_plan_maps_mutability_and_projection() {
        let facts = FactSet::default();
        let reader_ty = JavaType::Named {
            name: "Reader".to_string(),
            args: Vec::new(),
        };

        let shared = optional_receiver_slot_plan(reader_ty.clone(), false, true, &facts);
        assert_eq!(shared.receiver_abi(), ReceiverAbi::BorrowedSelf);
        assert_eq!(
            shared.projection(),
            OptionalReceiverProjection::SharedUnchecked
        );
        let Slot::Argument(shared_shape) = shared.slot() else {
            panic!("shared optional receiver should have an argument slot");
        };
        assert_eq!(shared_shape.java_ty, reader_ty);
        assert_eq!(shared_shape.ownership, OwnershipShape::SharedBorrow);
        assert_eq!(shared.element_ownership(), OwnershipShape::SharedBorrow);
        let projection_plan = shared.projection_plan_for_option_shape(
            RustSlotShape::conservative(optional_java_type(reader_ty.clone())),
            &facts,
        );
        let element_shape = projection_plan
            .element_shape()
            .expect("shared optional receiver should plan an optional element borrow");
        assert_eq!(element_shape.java_ty, reader_ty);
        assert_eq!(element_shape.ownership, OwnershipShape::SharedBorrow);

        let mutable = optional_receiver_slot_plan(
            JavaType::Named {
                name: "Reader".to_string(),
                args: Vec::new(),
            },
            true,
            false,
            &facts,
        );
        assert_eq!(mutable.receiver_abi(), ReceiverAbi::MutBorrowedSelf);
        assert_eq!(mutable.projection(), OptionalReceiverProjection::Mutable);
        let Slot::Argument(mutable_shape) = mutable.slot() else {
            panic!("mutable optional receiver should have an argument slot");
        };
        assert_eq!(mutable_shape.ownership, OwnershipShape::MutableBorrow);
        assert_eq!(mutable_shape.mutability, MutabilityShape::Mutable);
        assert_eq!(mutable.element_ownership(), OwnershipShape::MutableBorrow);
        let projection_plan = mutable.projection_plan_for_option_shape(
            RustSlotShape::conservative(optional_java_type(JavaType::Named {
                name: "Reader".to_string(),
                args: Vec::new(),
            })),
            &facts,
        );
        let element_shape = projection_plan
            .element_shape()
            .expect("mutable optional receiver should plan an optional element borrow");
        assert_eq!(element_shape.ownership, OwnershipShape::MutableBorrow);

        let borrowed = optional_borrowed_receiver_slot_plan(reader_ty.clone(), false, &facts);
        assert_eq!(borrowed.receiver_abi(), ReceiverAbi::BorrowedSelf);
        assert_eq!(borrowed.projection(), OptionalReceiverProjection::Borrowed);
        assert_eq!(borrowed.element_ownership(), OwnershipShape::SharedBorrow);
        let Slot::Argument(borrowed_shape) = borrowed.slot() else {
            panic!("borrowed optional receiver should have an argument slot");
        };
        assert_eq!(borrowed_shape.java_ty, reader_ty);
        assert_eq!(borrowed_shape.ownership, OwnershipShape::SharedBorrow);
    }

    #[test]
    fn native_queue_receiver_kind_is_the_single_queue_capability_answer() {
        let queue_kind = |name: &str| {
            native_queue_receiver_kind(&JavaType::Named {
                name: name.to_string(),
                args: Vec::new(),
            })
        };
        assert_eq!(
            queue_kind("java.util.PriorityQueue"),
            Some(NativeQueueReceiverKind::PriorityQueue)
        );
        assert_eq!(
            queue_kind("java.util.concurrent.ArrayBlockingQueue"),
            Some(NativeQueueReceiverKind::ArrayBlockingQueue)
        );
        assert_eq!(
            queue_kind("java.util.ArrayDeque"),
            Some(NativeQueueReceiverKind::ArrayDeque)
        );
        assert_eq!(
            queue_kind("java.util.LinkedList"),
            Some(NativeQueueReceiverKind::LinkedList)
        );
        assert_eq!(queue_kind("java.util.ArrayList"), None);

        assert!(
            !NativeQueueReceiverKind::PriorityQueue.offer_always_inserts(),
            "PriorityQueue offer has ordering semantics, not the generic alias"
        );
        assert!(
            !NativeQueueReceiverKind::ArrayBlockingQueue.offer_always_inserts(),
            "bounded offer needs capacity support"
        );
        assert!(NativeQueueReceiverKind::ArrayDeque.offer_always_inserts());
        assert!(NativeQueueReceiverKind::LinkedList.offer_always_inserts());

        let receiver = Expr::Var("queue".to_string(), Default::default());
        let args = vec![Expr::Literal(Literal::Int(1))];
        let mut types = TypeEnv::new();
        types.insert_local(
            "queue",
            JavaType::Named {
                name: "java.util.PriorityQueue".to_string(),
                args: vec![JavaType::Primitive(PrimitiveType::Int)],
            },
        );
        assert!(matches!(
            plan_native_collection_receiver_call(&receiver, "add", Some(&args), &types),
            Some(CallTargetPlan::NativeCollectionMethod {
                method: NativeCollectionMethod::PriorityQueueAdd,
                ..
            })
        ));
        assert!(matches!(
            plan_native_collection_receiver_call(&receiver, "offer", Some(&args), &types),
            Some(CallTargetPlan::NativeCollectionMethod {
                method: NativeCollectionMethod::PriorityQueueAdd,
                ..
            })
        ));
        assert!(matches!(
            plan_native_collection_receiver_call(&receiver, "poll", Some(&[]), &types),
            Some(CallTargetPlan::NativeCollectionMethod {
                method: NativeCollectionMethod::QueuePoll,
                ..
            })
        ));
        let receiver_ty = JavaType::Named {
            name: "java.util.PriorityQueue".to_string(),
            args: vec![JavaType::Primitive(PrimitiveType::Int)],
        };
        let comparator_arg = vec![Expr::Var("comparator".to_string(), Default::default())];
        let comparator_ty = JavaType::Named {
            name: "java.util.Comparator".to_string(),
            args: vec![JavaType::Primitive(PrimitiveType::Int)],
        };
        types.insert_local("comparator", comparator_ty.clone());
        assert!(matches!(
            plan_native_collection_constructor_for_args(
                &receiver_ty,
                &comparator_arg,
                &types,
                &FactSet::default(),
            ),
            Some(NativeCollectionNewTarget::PriorityQueueComparatorUnsupported { .. })
        ));
        types.mark_callable_local("comparator");
        assert!(matches!(
            plan_native_collection_constructor_for_args(
                &receiver_ty,
                &comparator_arg,
                &types,
                &FactSet::default(),
            ),
            Some(NativeCollectionNewTarget::PriorityQueueComparatorFacade { .. })
        ));
        types.insert_param("param_comparator", comparator_ty);
        let comparator_param_arg = vec![Expr::Var("param_comparator".to_string(), Default::default())];
        assert!(matches!(
            plan_native_collection_constructor_for_args(
                &receiver_ty,
                &comparator_param_arg,
                &types,
                &FactSet::default(),
            ),
            Some(NativeCollectionNewTarget::PriorityQueueComparatorCallback { .. })
        ));
        assert!(matches!(
            native_collection_method_arg_shapes(
                &receiver_ty,
                NativeCollectionMethod::QueuePoll,
                0,
                &FactSet::default(),
            )
            .as_deref(),
            Some([])
        ));

        types.insert_local(
            "blocking",
            JavaType::Named {
                name: "java.util.concurrent.ArrayBlockingQueue".to_string(),
                args: vec![JavaType::String],
            },
        );
        let blocking = Expr::Var("blocking".to_string(), Default::default());
        let value_arg = vec![Expr::Literal(Literal::String("x".to_string()))];
        assert!(matches!(
            plan_native_collection_receiver_call(&blocking, "put", Some(&value_arg), &types),
            Some(CallTargetPlan::NativeCollectionMethod {
                method: NativeCollectionMethod::ArrayBlockingQueuePut,
                ..
            })
        ));
    }

    #[test]
    fn resolved_constructor_name_is_a_member_not_a_rendered_path() {
        assert_eq!(constructor_member_rust_name("new"), "new");
        assert_eq!(constructor_member_rust_name("owner::new_1"), "new_1");
        assert_eq!(
            constructor_member_rust_name("std::rc::Rc::<Wrapper>::new"),
            "new"
        );
    }

    #[test]
    fn resolved_external_constructor_recovers_overload_arity_from_contract() {
        let resolved = ResolvedConstructor {
            invocation: None,
            declaring_type: "java.io.File".to_string(),
            rust_name: "new".to_string(),
            constructed_type: JavaType::Named {
                name: "java.io.File".to_string(),
                args: Vec::new(),
            },
            params: Vec::new(),
            arg_coercions: Vec::new(),
        };

        assert_eq!(
            constructor_rust_name(
                &resolved.constructed_type,
                Some(&resolved),
                &FactSet::default(),
                2,
            ),
            "new_2"
        );
    }

    #[test]
    fn fallback_rust_name_adapters_preserve_overload_boundaries() {
        let receiver = crate::java_ir::Expr::Var("out".to_string(), Default::default());
        let overload_safe_target = apply_fallback_receiver_rust_name(
            CallExprPlan::Target(CallTargetPlan::FallbackReceiver {
                receiver: &receiver,
                rust_name: "println_1".to_string(),
            }),
            Some("println".to_string()),
        );
        assert!(matches!(
            overload_safe_target,
            CallExprPlan::Target(CallTargetPlan::FallbackReceiver {
                rust_name,
                ..
            }) if rust_name == "println_1"
        ));

        let typed_static_overload = apply_fallback_static_owner_rust_name(
            CallExprPlan::Target(CallTargetPlan::StaticOwner {
                owner: "Util".to_string(),
                rust_name: "pick_1".to_string(),
            }),
            Some("pick_int".to_string()),
        );
        assert!(matches!(
            typed_static_overload,
            CallExprPlan::Target(CallTargetPlan::StaticOwner { rust_name, .. })
                if rust_name == "pick_int"
        ));

        let bare_static_overload = apply_fallback_static_owner_rust_name(
            CallExprPlan::Target(CallTargetPlan::StaticOwner {
                owner: "Util".to_string(),
                rust_name: "pick_1".to_string(),
            }),
            Some("pick".to_string()),
        );
        assert!(matches!(
            bare_static_overload,
            CallExprPlan::Target(CallTargetPlan::StaticOwner { rust_name, .. })
                if rust_name == "pick_1"
        ));

        let fallback_self = apply_fallback_self_rust_name(
            CallExprPlan::Target(CallTargetPlan::InstanceSelf { rust_name: "read" }),
            Some("read_1".to_string()),
        );
        assert!(matches!(
            fallback_self,
            CallExprPlan::Target(CallTargetPlan::FallbackSelf { rust_name })
                if rust_name == "read_1"
        ));
    }

    #[test]
    fn indexed_external_method_naming_matches_full_fact_scan_across_aliases() {
        let mut facts = FactSet {
            disable_builtin_external_packs: true,
            ..FactSet::default()
        };
        for arg_count in [0, 2] {
            facts.external_api_effect_facts.push(ExternalApiEffectFact {
                method_name: "readValue".to_string(),
                receiver_type: Some("dep.pkg.Reader".to_string()),
                arg_count: Some(arg_count),
                parameter_patterns: None,
                role: ExternalApiRole::Getter,
                receiver_mutability: ReceiverMutabilityFact::ReadOnly,
                return_type: Some(JavaType::String),
                return_nullability: NullabilityState::DefinitelyNonNull,
                thrown: Vec::new(),
                provenance: FactProvenance::UserOverride,
            });
        }
        facts.external_api_effect_facts.push(ExternalApiEffectFact {
            method_name: "singleValue".to_string(),
            receiver_type: Some("dep.pkg.Reader".to_string()),
            arg_count: Some(1),
            parameter_patterns: None,
            role: ExternalApiRole::Getter,
            receiver_mutability: ReceiverMutabilityFact::ReadOnly,
            return_type: Some(JavaType::String),
            return_nullability: NullabilityState::DefinitelyNonNull,
            thrown: Vec::new(),
            provenance: FactProvenance::ExternalLibraryPack,
        });
        let external_index = facts.external_lookup_index();

        for (owner, method, arity) in [
            ("dep.pkg.Reader", "readValue", 0),
            ("Reader", "read_value", 2),
            ("DepPkgReader", "readValue", 0),
            ("Reader", "single_value", 1),
        ] {
            assert_eq!(
                external_method_rust_name_with_external_index(
                    owner,
                    method,
                    arity,
                    &external_index,
                ),
                external_method_rust_name(owner, method, arity, &facts),
                "indexed overload discovery must preserve naming for {owner}::{method}/{arity}",
            );
        }
        assert_eq!(
            external_method_rust_name_with_external_index(
                "Reader",
                "read_value",
                2,
                &external_index,
            ),
            "read_value_2"
        );
        assert_eq!(
            external_method_rust_name_with_external_index(
                "Reader",
                "single_value",
                1,
                &external_index,
            ),
            "single_value"
        );
    }

    #[test]
    fn platform_display_type_to_string_uses_object_display_plan() {
        let receiver = Expr::Var("value".to_string(), Default::default());
        let mut types = TypeEnv::new();
        types.insert_local(
            "value",
            JavaType::Named {
                name: "java.util.Random".to_string(),
                args: Vec::new(),
            },
        );

        assert!(matches!(
            plan_call_target_with_facts(
                Some(&receiver),
                "toString",
                None,
                &FactSet::default(),
                &types
            ),
            CallTargetPlan::NativeJavaInstance {
                method: NativeJavaInstanceMethod::ObjectToString,
                ..
            }
        ));
    }

    #[test]
    fn selected_array_text_calls_publish_native_string_results_without_operand_inference() {
        for method in [
            NativeCollectionStaticMethod::ArraysToString,
            NativeCollectionStaticMethod::ArraysDeepToString,
        ] {
            let target = CallTargetPlan::NativeCollectionStatic { method };
            let shape = native_java_call_lowered_type(&target)
                .expect("selected array text factories return a Java String")
                .into_slot_shape();
            assert_eq!(shape.java_ty, JavaType::String);
            assert_eq!(shape.ownership, crate::slot_shape::OwnershipShape::Owned);
            assert_eq!(shape.view, crate::slot_shape::ViewShape::Native);
            assert!(shape.optional_element_type().is_none());
            // Call argument erasure must use the selected result carrier even
            // when operand inference is unavailable (for example a retained
            // primitive stream operation). Both Object domains retain the
            // native String reference through the normal sequence adapter.
            for synchronized in [false, true] {
                let mut object = RustSlotShape::conservative(
                    crate::parser::parse_hierarchy_type("java.lang.Object"));
                object.dispatch = crate::slot_shape::DispatchShape::ErasedObject;
                object.native_allocation = crate::storage_strategy::StoragePlacement::new(
                    synchronized, false, synchronized);
                let erasure = crate::conversion_plan::shape_coercion_plan_with_facts(
                    &shape, &object, &FactSet::default());
                assert_eq!(erasure.sequence_erasure(), Some(
                    crate::conversion_plan::SequenceErasurePolicy {
                        kind: crate::conversion_plan::SequenceErasureKind::Native,
                        synchronized,
                    }));
                assert!(erasure.unsupported_diagnostics().is_empty(), "{erasure:?}");
            }
            // The output descriptor does not authorize input shapes or consume
            // operand/callback errors through a new plain-result assertion.
            assert_eq!(intrinsic_call_result_abi(&target), None);
        }
        for method in [
            NativeCollectionStaticMethod::ArraysCopyOf,
            NativeCollectionStaticMethod::ArraysCopyOfRange,
        ] {
            let target = CallTargetPlan::NativeCollectionStatic { method };
            assert!(native_java_call_lowered_type(&target).is_none(),
                "argument-dependent array factories do not acquire String output authority");
        }
    }

    #[test]
    fn open_and_native_object_string_plans_have_distinct_result_contracts() {
        let receiver = Expr::Var("value".to_string(), Default::default());
        let mut types = TypeEnv::new();
        types.insert_type_param_declaration("T", None);
        types.insert_local(
            "value",
            JavaType::Named {
                name: "T".to_string(),
                args: Vec::new(),
            },
        );
        let facts = FactSet::default();
        let open = plan_call_target_with_facts(Some(&receiver), "toString", None, &facts, &types);
        assert_eq!(
            intrinsic_call_result_abi(&open),
            Some(ResultAbi::ResultWrapped)
        );
        assert!(matches!(
            open,
            CallTargetPlan::NativeJavaInstance {
                method: NativeJavaInstanceMethod::VirtualObjectToString,
                ..
            }
        ));
        assert!(
            native_java_call_lowered_type(&open)
                .unwrap()
                .into_slot_shape()
                .optional_element_type()
                .is_some()
        );
        types.insert_local(
            "value",
            JavaType::Named {
                name: "StringBuilder".to_string(),
                args: Vec::new(),
            },
        );
        let native = plan_call_target_with_facts(Some(&receiver), "toString", None, &facts, &types);
        assert_eq!(intrinsic_call_result_abi(&native), Some(ResultAbi::Plain));
        assert!(matches!(
            native,
            CallTargetPlan::NativeJavaInstance {
                method: NativeJavaInstanceMethod::ObjectToString,
                ..
            }
        ));
        assert!(
            native_java_call_lowered_type(&native)
                .unwrap()
                .into_slot_shape()
                .optional_element_type()
                .is_none()
        );
    }

    #[test]
    fn interface_this_and_value_equals_use_checked_dispatch_but_overloads_do_not() {
        let parsed = crate::parser::parse_java_source(
            "interface I<T> { T argument(); default boolean compare() { return this.equals(argument()); } }",
        );
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        let semantic = crate::semantic_analysis::analyze_program(
            &resolved.program,
            &resolved.facts,
            &FactSet::default(),
        );
        let mut types = TypeEnv::new();
        let owner = &resolved.program.types[0];
        types.bind_this_type(owner);
        types.insert_local(
            "value",
            JavaType::Named {
                name: owner.name.clone(),
                args: vec![JavaType::String],
            },
        );
        for receiver in [Expr::This, Expr::Var("value".into(), Default::default())] {
            assert!(matches!(
                plan_call_target_with_facts_and_arity(
                    Some(&receiver),
                    "equals",
                    1,
                    None,
                    &semantic.facts,
                    &types
                ),
                CallTargetPlan::NativeJavaInstance {
                    method: NativeJavaInstanceMethod::VirtualObjectEquals,
                    ..
                }
            ));
            let overload = ResolvedCall {
                invocation: None,
                declaring_type: owner.name.clone(),
                rust_name: "equals_string".into(),
                kind: CallKind::Instance,
                type_args: vec![],
                return_type: JavaType::Primitive(PrimitiveType::Boolean),
                arg_target_types: vec![JavaType::String],
                arg_coercions: vec![],
            };
            assert!(!matches!(
                plan_call_target_with_facts_and_arity(
                    Some(&receiver),
                    "equals",
                    1,
                    Some(&overload),
                    &semantic.facts,
                    &types
                ),
                CallTargetPlan::NativeJavaInstance {
                    method: NativeJavaInstanceMethod::VirtualObjectEquals,
                    ..
                }
            ));
        }
    }

    #[test]
    fn erased_equals_owns_checked_boolean_abi_without_stealing_source_object() {
        let receiver = Expr::Var("value".into(), Default::default());
        let mut types = TypeEnv::new();
        types.insert_local(
            "value",
            crate::types::optional_java_type(crate::parser::parse_hierarchy_type(
                "java.lang.Object",
            )),
        );
        let facts = FactSet::default();
        let target = plan_call_target_with_facts_and_arity(
            Some(&receiver),
            "equals",
            1,
            None,
            &facts,
            &types,
        );
        assert!(matches!(
            target,
            CallTargetPlan::NativeJavaInstance {
                method: NativeJavaInstanceMethod::VirtualObjectEquals,
                ..
            }
        ));
        assert_eq!(
            intrinsic_call_result_abi(&target),
            Some(ResultAbi::ResultWrapped)
        );
        assert_eq!(
            native_java_call_lowered_type(&target)
                .unwrap()
                .into_slot_shape()
                .java_ty,
            JavaType::Primitive(PrimitiveType::Boolean)
        );
        let parsed = crate::parser::parse_java_source(
            "class Object { boolean equals(Object other) { return true; } }",
        );
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        types.insert_local("value", crate::parser::parse_hierarchy_type("Object"));
        let target = plan_call_target_with_facts_and_arity(
            Some(&receiver),
            "equals",
            1,
            None,
            &resolved.facts,
            &types,
        );
        assert!(!matches!(
            target,
            CallTargetPlan::NativeJavaInstance {
                method: NativeJavaInstanceMethod::VirtualObjectEquals,
                ..
            }
        ));
        types.insert_local("value", JavaType::String);
        let target = plan_call_target_with_facts_and_arity(
            Some(&receiver),
            "equals",
            1,
            None,
            &facts,
            &types,
        );
        assert!(matches!(
            target,
            CallTargetPlan::NativeJavaInstance {
                method: NativeJavaInstanceMethod::Equals,
                ..
            }
        ));
        assert_eq!(intrinsic_call_result_abi(&target), None);
    }

    #[test]
    fn fallback_static_owner_receiver_uses_type_spelling_not_value_module() {
        assert!(matches!(
            plan_call_target_with_facts_and_arity(
                Some(&Expr::Var("product".to_string(), Default::default())),
                "newBuilder",
                0,
                None,
                &FactSet::default(),
                &TypeEnv::default(),
            ),
            CallTargetPlan::StaticOwner {
                ref owner,
                ref rust_name,
            } if owner == "Product" && rust_name == "new_builder"
        ));
    }

    #[test]
    fn uppercase_static_utility_receiver_uses_associated_owner_path() {
        for receiver in ["IntervalUtils", "interval_utils"] {
            assert!(matches!(
                plan_call_target_with_facts_and_arity(
                    Some(&Expr::Var(receiver.to_string(), Default::default())),
                    "getSpanningIntervals",
                    2,
                    None,
                    &FactSet::default(),
                    &TypeEnv::default(),
                ),
                CallTargetPlan::StaticOwner {
                    ref owner,
                    ref rust_name,
                } if owner == "IntervalUtils" && rust_name == "get_spanning_intervals"
            ));
        }
    }

    #[test]
    fn native_java_instance_receiver_type_hint_names_string_receivers() {
        assert_eq!(
            native_java_instance_receiver_type_hint("trim", 0),
            Some(JavaType::String)
        );
        assert_eq!(native_java_instance_receiver_type_hint("trim", 1), None);
    }

    #[test]
    fn boxed_character_char_value_uses_original_header_unboxing_plan() {
        let receiver = Expr::Var("value".to_string(), Default::default());
        let mut types = TypeEnv::new();
        types.insert_local(
            "value",
            JavaType::Named {
                name: "Character".to_string(),
                args: Vec::new(),
            },
        );

        assert!(matches!(
            plan_call_target_with_facts_and_arity(
                Some(&receiver),
                "charValue",
                0,
                None,
                &crate::stdlib::rust_stdlib_signature_facts(),
                &types,
            ),
            CallTargetPlan::NativeJavaInstance {
                method: NativeJavaInstanceMethod::CharacterCharValue,
                ..
            }
        ));
    }
}

#[cfg(test)]
mod indexed_call_naming_equivalence_tests {
    use super::*;
    use crate::facts::{
        ExternalApiEffectFact, ExternalApiRole, FactProvenance, NullabilityState,
        ReceiverMutabilityFact,
    };

    fn effect(
        owner: Option<&str>,
        method: &str,
        arity: Option<usize>,
        provenance: FactProvenance,
        result: JavaType,
    ) -> ExternalApiEffectFact {
        ExternalApiEffectFact {
            method_name: method.into(),
            receiver_type: owner.map(str::to_string),
            arg_count: arity,
            parameter_patterns: None,
            role: ExternalApiRole::Getter,
            receiver_mutability: ReceiverMutabilityFact::ReadOnly,
            return_type: Some(result),
            return_nullability: NullabilityState::MaybeNull,
            thrown: vec![],
            provenance,
        }
    }

    #[test]
    fn indexed_call_naming_keeps_legacy_alias_and_wildcard_arity_sets() {
        for disabled in [false, true] {
            let mut facts = FactSet::default();
            facts.disable_builtin_external_packs = disabled;
            for (owner, name, arity) in [
                (Some("dep.pkg.Reader"), "readValue", Some(0)),
                (Some("dep.pkg.Reader"), "read_value", Some(2)),
                (Some("dep.pkg.Reader"), "readValue", None),
                (Some("other.Reader"), "readValue", Some(3)),
                (Some("dep.pkg.Reader"), "getURL", Some(1)),
                (Some("dep.pkg.Reader"), "get_url", Some(4)),
                (Some("dep.pkg.Reader"), "type", Some(1)),
                (Some("dep.pkg.Reader"), "r#type", Some(2)),
                (Some("dep.pkg.Reader"), "foo_1", Some(1)),
                (None, "readValue", Some(7)),
            ] {
                facts.external_api_effect_facts.push(effect(
                    owner,
                    name,
                    arity,
                    FactProvenance::UserOverride,
                    JavaType::String,
                ));
            }
            let index = facts.external_lookup_index();
            for owner in [
                "dep.pkg.Reader",
                "Reader",
                "DepPkgReader",
                "other.Reader",
                "missing.Owner",
                "PrintStream",
                "java.io.Reader",
                "Integer",
            ] {
                for method in [
                    "readValue",
                    "read_value",
                    "getURL",
                    "get_url",
                    "type",
                    "r#type",
                    "foo_1",
                    "missing",
                    "println",
                    "read",
                    "toString",
                ] {
                    assert_eq!(
                        external_method_arities_for_with_external_index(&index, owner, method),
                        external_method_arities_for(&facts, owner, method),
                        "{owner}::{method}"
                    );
                    for arity in [0, 1, 2, 3, 7] {
                        assert_eq!(
                            external_method_rust_name_with_external_index(
                                owner, method, arity, &index
                            ),
                            external_method_rust_name(owner, method, arity, &facts),
                            "{owner}::{method}/{arity}, disabled={disabled}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn indexed_call_naming_reused_effect_queries_keep_override_and_none_order() {
        for reverse in [false, true] {
            let mut facts = FactSet::default();
            facts.disable_builtin_external_packs = true;
            let specific = effect(
                Some("dep.Reader"),
                "getValue",
                Some(1),
                FactProvenance::UserOverride,
                JavaType::String,
            );
            let global = effect(
                None,
                "getValue",
                None,
                FactProvenance::UserOverride,
                JavaType::Primitive(PrimitiveType::Long),
            );
            let pack = effect(
                Some("dep.Reader"),
                "getValue",
                Some(1),
                FactProvenance::ExternalLibraryPack,
                JavaType::Primitive(PrimitiveType::Int),
            );
            let mut rows = vec![specific.clone(), global, pack];
            if reverse {
                rows.reverse();
            }
            facts.external_api_effect_facts = rows;
            let index = facts.external_lookup_index();
            for (owner, method, arity) in [
                (Some("dep.Reader"), "getValue", Some(1)),
                (Some("dep.Reader"), "get_value", None),
                (Some("other.Reader"), "getValue", Some(2)),
                (None, "getValue", Some(1)),
                (Some("dep.Reader"), "missing", Some(1)),
            ] {
                for _ in 0..2 {
                    assert_eq!(
                        index.external_api_effect_for_receiver_with_arity(owner, method, arity),
                        facts.external_api_effect_for_receiver_with_arity(owner, method, arity)
                    );
                }
            }
            assert_eq!(
                index.external_api_effect_for_receiver_with_arity(
                    Some("dep.Reader"),
                    "getValue",
                    Some(1)
                ),
                Some(&specific),
                "receiver-specific override beats global and pack"
            );
        }
    }

    #[test]
    fn indexed_call_naming_resolved_instance_and_static_guards_match_expected_names() {
        let mut facts = FactSet::default();
        facts.disable_builtin_external_packs = true;
        for arity in [0, 2] {
            facts.external_api_effect_facts.push(effect(
                Some("dep.Reader"),
                "readValue",
                Some(arity),
                FactProvenance::UserOverride,
                JavaType::String,
            ));
        }
        let index = facts.external_lookup_index();
        let mut call = ResolvedCall {
            invocation: None,
            declaring_type: "dep.Reader".into(),
            rust_name: "read_value".into(),
            kind: CallKind::Instance,
            type_args: vec![],
            return_type: JavaType::String,
            arg_target_types: vec![],
            arg_coercions: vec![],
        };
        assert_eq!(
            resolved_external_instance_call_rust_name_with_external_index(
                &call,
                "readValue",
                2,
                &facts,
                &index
            ),
            Some("read_value_2".into())
        );
        assert_eq!(
            resolved_external_instance_call_rust_name_with_external_index(
                &call,
                "readValue",
                2,
                &facts,
                &index
            ),
            resolved_external_instance_call_rust_name(&call, "readValue", 2, &facts)
        );
        call.rust_name = "read_value_2".into();
        assert_eq!(
            resolved_external_instance_call_rust_name_with_external_index(
                &call,
                "readValue",
                2,
                &facts,
                &index
            ),
            None
        );
        call.kind = CallKind::Static;
        call.rust_name = "read_value".into();
        assert_eq!(
            resolved_external_instance_call_rust_name_with_external_index(
                &call,
                "readValue",
                2,
                &facts,
                &index
            ),
            None
        );
    }

    #[test]
    fn indexed_call_naming_source_shadow_and_local_value_match_legacy_authority() {
        let parsed = crate::parser::parse_java_source(
            "class Math { static int abs(int value){return value;} }",
        );
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        let index = resolved.facts.external_lookup_index();
        let receiver = Expr::Var("Math".into(), Default::default());
        let types = TypeEnv::new();
        assert!(!matches!(
            plan_call_target_with_external_index_and_arity(
                Some(&receiver),
                "abs",
                1,
                None,
                &resolved.facts,
                &index,
                &types
            ),
            CallTargetPlan::NativeJavaStatic { .. }
        ));
        // Calling a source static method through a value is legal Java.
        // Its resolved source declaration outranks the value's spelling,
        // even when that spelling is also a platform utility owner.
        let parsed = crate::parser::parse_java_source(
            "class CustomFactory { static int requireNonNull(int value) { return value; } } \
             class Caller { static int run() { CustomFactory Objects = new CustomFactory(); \
             return Objects.requireNonNull(7); } }",
        );
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        let call = resolved
            .program
            .types
            .iter()
            .flat_map(|owner| &owner.members)
            .find_map(|member| match member {
                crate::java_ir::Member::Method(method) if method.name == "run" => {
                    method.body.as_ref().and_then(|body| {
                        body.statements.iter().find_map(|stmt| {
                            if let crate::java_ir::Stmt::Return(Some(expr @ Expr::Call { .. })) =
                                stmt
                            {
                                Some(expr)
                            } else {
                                None
                            }
                        })
                    })
                }
                _ => None,
            })
            .expect("resolved source call");
        let Expr::Call {
            receiver: Some(receiver),
            name,
            args,
            resolved: Some(selected),
            ..
        } = call
        else {
            panic!("selected source call: {call:?}");
        };
        assert_eq!(selected.declaring_type, "CustomFactory");
        assert_eq!(selected.kind, CallKind::Static);
        let mut types = TypeEnv::new();
        let Expr::Var(local_name, _) = receiver.as_ref() else {
            panic!("local receiver");
        };
        types.insert_local(
            local_name,
            JavaType::Named {
                name: "CustomFactory".into(),
                args: vec![],
            },
        );
        let index = resolved.facts.external_lookup_index();
        let indexed = plan_call_target_with_external_index_and_arity(
            Some(receiver),
            name,
            args.len(),
            Some(selected),
            &resolved.facts,
            &index,
            &types,
        );
        let legacy = plan_call_target_with_facts_and_arity(
            Some(receiver),
            name,
            args.len(),
            Some(selected),
            &resolved.facts,
            &types,
        );
        assert_eq!(indexed, legacy);
        // Selected-owner correctness has separate semantic regressions below;
        // this performance control verifies exact legacy planner equivalence.
    }
}
#[cfg(test)]
mod source_static_value_owner_tests {
    use super::*;

    fn selected_call<'a>(program: &'a crate::java_ir::Program, method_name: &str) -> &'a Expr {
        program
            .types
            .iter()
            .flat_map(|owner| &owner.members)
            .find_map(|member| {
                let crate::java_ir::Member::Method(method) = member else {
                    return None;
                };
                if method.name != method_name {
                    return None;
                }
                method.body.as_ref()?.statements.iter().find_map(|stmt| {
                    if let crate::java_ir::Stmt::Return(Some(expr @ Expr::Call { .. })) = stmt {
                        Some(expr)
                    } else {
                        None
                    }
                })
            })
            .expect("selected source call")
    }

    #[test]
    fn source_static_value_owner_outranks_platform_looking_value_name() {
        let parsed = crate::parser::parse_java_source(
            "class CustomFactory { static int requireNonNull(int value){return value+100;} } class Calls {static int present(){CustomFactory Objects=new CustomFactory();return Objects.requireNonNull(7);} static int absent(){CustomFactory Objects=null;return Objects.requireNonNull(7);}}",
        );
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        let index = resolved.facts.external_lookup_index();
        for method in ["present", "absent"] {
            let Expr::Call {
                receiver: Some(receiver),
                name,
                args,
                resolved: Some(selected),
                ..
            } = selected_call(&resolved.program, method)
            else {
                panic!("resolved call");
            };
            assert_eq!(selected.declaring_type, "CustomFactory");
            assert_eq!(selected.kind, CallKind::Static);
            let Expr::Var(local, _) = receiver.as_ref() else {
                panic!("local");
            };
            let mut types = TypeEnv::new();
            let ty = JavaType::Named {
                name: "CustomFactory".into(),
                args: vec![],
            };
            types.insert_local(
                local,
                if method == "absent" {
                    crate::types::nullable_java_type(ty)
                } else {
                    ty
                },
            );
            let plan = plan_call_target_with_external_index_and_arity(
                Some(receiver),
                name,
                args.len(),
                Some(selected),
                &resolved.facts,
                &index,
                &types,
            );
            assert!(
                matches!(plan,CallTargetPlan::StaticOwner {ref owner,..} if owner=="CustomFactory"),
                "{plan:?}"
            );
        }
    }

    #[test]
    fn source_static_value_owner_preserves_native_static_through_null() {
        let parsed = crate::parser::parse_java_source(
            "class Calls { static Object run() {java.util.Objects Objects=null;return Objects.requireNonNull(7);} }",
        );
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        let Expr::Call {
            receiver: Some(receiver),
            name,
            args,
            resolved: selected,
            ..
        } = selected_call(&resolved.program, "run")
        else {
            panic!("native call");
        };
        let Expr::Var(local, _) = receiver.as_ref() else {
            panic!("local");
        };
        let mut types = TypeEnv::new();
        types.insert_local(
            local,
            crate::types::nullable_java_type(JavaType::Named {
                name: "java.util.Objects".into(),
                args: vec![],
            }),
        );
        let index = resolved.facts.external_lookup_index();
        let plan = plan_call_target_with_external_index_and_arity(
            Some(receiver),
            name,
            args.len(),
            selected.as_ref(),
            &resolved.facts,
            &index,
            &types,
        );
        assert!(
            matches!(
                plan,
                CallTargetPlan::NativeJavaStatic {
                    method: NativeJavaStaticMethod::ObjectsRequireNonNull
                }
            ),
            "{plan:?}"
        );
    }

    #[test]
    fn source_static_value_owner_requires_actual_source_binding_not_unrelated_summary() {
        let parsed = crate::parser::parse_java_source(
            "class CustomFactory {static int abs(int x){return x+100;}}",
        );
        let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
        let selected = ResolvedCall {
            invocation: None,
            declaring_type: "CustomFactory".into(),
            rust_name: "abs".into(),
            kind: CallKind::Static,
            type_args: vec![],
            return_type: JavaType::Primitive(PrimitiveType::Int),
            arg_target_types: vec![JavaType::Primitive(PrimitiveType::Int)],
            arg_coercions: vec![],
        };
        let types = TypeEnv::new();
        assert!(!resolved_static_owner_shadows_native_owner(
            Some(&selected),
            "Math",
            "Math",
            &types,
            &resolved.facts
        ));
    }
}

#[cfg(test)]
mod canonical_nullable_cursor_contracts {
    use super::*;
    #[test]
    fn nullable_native_cursor_retains_stored_child_without_unwrapping_optional_containers() {
        let facts=crate::stdlib::rust_stdlib_signature_facts();
        let types=crate::types::TypeEnv::new();
        let cursor=crate::parser::parse_hierarchy_type("java.util.Iterator<java.lang.Object>");
        let nullable=crate::types::nullable_java_type(cursor.clone());
        let expected=native_cursor_returned_child(&cursor,"next",0,&types,&facts).unwrap();
        assert_eq!(native_cursor_returned_child(&nullable,"next",0,&types,&facts),Some(expected));
        let optional=crate::java_ir::JavaType::Named{name:"java.util.Optional".into(),args:vec![cursor]};
        assert!(native_cursor_returned_child(&optional,"next",0,&types,&facts).is_none());
        assert!(native_cursor_returned_child(&crate::types::nullable_java_type(optional),"next",0,&types,&facts).is_none());
    }
    #[test]
    fn cursor_projection_keeps_operation_arity_and_foreign_owner_boundaries() {
        let facts=crate::stdlib::rust_stdlib_signature_facts();let types=crate::types::TypeEnv::new();
        for (ty,method,arity,admitted) in [("java.util.ListIterator<String>","previous",0,true),("java.util.Iterator<String>","previous",0,false),("java.util.Iterator<String>","next",1,false),("foreign.Iterator<String>","next",0,false),("java.util.Spliterator<String>","next",0,false)] {
            let ty=crate::types::nullable_java_type(crate::parser::parse_hierarchy_type(ty));
            assert_eq!(native_cursor_returned_child(&ty,method,arity,&types,&facts).is_some(),admitted,"{ty:?}/{method}/{arity}");
        }
    }
}

#[cfg(test)]mod anonymous_construction_contracts {
 use super::*;
 #[test]fn anonymous_construction_type_only_is_unknown_and_only_body_none_is_plain(){
  let ty=JavaType::Named{name:"java.lang.Object".into(),args:vec![]};let mut target=NewTargetPlan::new(RustSlotShape::for_storage(ty),"new".into(),None,None,None);let facts=FactSet::default();
  assert!(matches!(target.construction_kind(),NewConstructionKind::Unknown));assert!(crate::emit::emit_expr(&crate::call_lowering::apply_new_target_with_facts(&target,vec![],&facts)).contains("compile_error!"));
  target.record_construction(&crate::parser::parse_expr("new Object()"));assert!(matches!(target.construction_kind(),NewConstructionKind::Plain));assert!(crate::emit::emit_expr(&crate::call_lowering::apply_new_target_with_facts(&target,vec![],&facts)).contains("JavaPlainObject::new"));
  target.record_construction(&crate::parser::parse_expr("new Object(){}"));assert!(matches!(target.construction_kind(),NewConstructionKind::Anonymous(_)));assert!(crate::emit::emit_expr(&crate::call_lowering::apply_new_target_with_facts(&target,vec![],&facts)).contains("compile_error!"));
 }
 #[test]fn anonymous_construction_lifted_body_keeps_kind_and_compiler_plain_is_explicit(){
  let parsed=crate::parser::parse_java_source("class A {Object make(){return new Object(){};}}");
  let original=parsed.program.types[0].members.iter().find_map(|m|{let crate::java_ir::Member::Method(m)=m else{return None};m.body.as_ref()?.statements.iter().find_map(|s|if let crate::java_ir::Stmt::Return(Some(v@Expr::New{..}))=s{Some(v)}else{None})}).unwrap();
  let mut lifted=original.clone();if let Expr::New{body,..}=&mut lifted{*body=None;}
  let mut target=NewTargetPlan::new(RustSlotShape::for_storage(JavaType::Named{name:"java.lang.Object".into(),args:vec![]}),"new".into(),None,None,None);target.record_construction(&lifted);
  assert!(matches!(target.construction_kind(),NewConstructionKind::Anonymous(Some(_))));assert!(crate::emit::emit_expr(&crate::call_lowering::apply_new_target_with_facts(&target,vec![],&FactSet::default())).contains("compile_error!"));
  let generated=Expr::New{origin:Default::default(),ty:JavaType::Named{name:"java.lang.Object".into(),args:vec![]},infer_type_arguments:false,qualifier:None,args:vec![],body:None,resolved:None};target.record_construction(&generated);assert!(matches!(target.construction_kind(),NewConstructionKind::Plain));assert!(crate::emit::emit_expr(&crate::call_lowering::apply_new_target_with_facts(&target,vec![],&FactSet::default())).contains("JavaPlainObject::new"));
 }
 #[test]fn anonymous_construction_native_collection_shortcuts_do_not_erase_bodies(){
  let source=include_str!("../tests/fixtures/NativeAnonymousConstructorGuardProbe.java");let output=crate::translate_source(source);
  let owner=&output.rust[output.rust.find("impl NativeAnonymousConstructorGuardProbe {").unwrap()..];
  for method in ["__static_values", "__static_mapping", "__static_entry"] {
   let start=owner.find(&format!("pub fn {method}(")).unwrap();let section=&owner[start..];let end=section.find("\n    pub fn ").unwrap_or(section.len());let body=&section[..end];
   assert!(body.contains("compile_error!("),"{method} must reject the unsupported construction: {body}");
   assert!(!body.contains("Default::default()"),"{method} must not silently construct a default value");
  }
 }
 #[test]fn anonymous_construction_ordinary_native_returns_reject_each_body(){
  // Static collection fields may encounter an independent allocation-adapter
  // gate first. Ordinary returns exercise each anonymous-body gate directly.
  let output=crate::translate_source(r#"import java.util.*;
public class OrdinaryNativeAnonymousProbe {
 static List<String> values(){return new ArrayList<String>(){@Override public boolean isEmpty(){return false;}};}
 static Map<String,String> mapping(){return new HashMap<String,String>(){@Override public boolean isEmpty(){return false;}};}
 static Map.Entry<String,String> entry(){return new AbstractMap.SimpleEntry<String,String>("key","value"){@Override public String getKey(){return "override";}};}
 public static void main(String[] args){System.out.println(!values().isEmpty()&&!mapping().isEmpty()&&entry().getKey().equals("override")?0:1);}
}
"#);
  let owner=&output.rust[output.rust.find("impl OrdinaryNativeAnonymousProbe {").unwrap()..];
  for method in ["values", "mapping", "entry"] {
   let start=owner.find(&format!("pub fn {method}(")).unwrap();let section=&owner[start..];let end=section.find("\n    pub fn ").unwrap_or(section.len());let body=&section[..end];
   assert!(body.contains("compile_error!(\"unsupported Java expression: anonymous class body"),"{method} needs its own anonymous-body diagnostic: {body}");
   assert!(!body.contains("Default::default()"));
  }
 }
 #[test]fn anonymous_construction_outer_queue_body_is_not_an_inner_comparator(){
  let output=crate::translate_source(include_str!("../tests/fixtures/AnonymousQueueLambdaProbe.java"));let owner=output.rust.find("impl AnonymousQueueLambdaProbe {").unwrap();let body=&output.rust[owner..];let main=body.find("pub fn main(").unwrap();let body=&body[main..];assert!(body.contains("compile_error!(\"unsupported Java expression: anonymous class body"));
 }
 #[test]fn anonymous_construction_constructor_reference_is_body_free(){
  let output=crate::translate_source(include_str!("../tests/fixtures/PlainObjectConstructorReferenceProbe.java"));assert!(!output.diagnostics.has_errors(),"{:?}",output.diagnostics);assert!(!output.rust.contains("Object construction has no body-free construction proof"));assert!(!output.rust.contains("anonymous construction requires"));
 }
 #[test]fn anonymous_construction_plain_source_Object_shadow_keeps_source_constructor(){
  let source="class Object {int value=11;}class SourceObjectConstructionProbe {static Object make(){return new Object();}static int run(){return make().value;}}";
  let output=crate::translate_source(source);assert!(!output.diagnostics.has_errors(),"{:?}",output.diagnostics);let owner=output.rust.find("impl SourceObjectConstructionProbe {").unwrap();let section=&output.rust[owner..];let make=section.find("pub fn make()").unwrap();let section=&section[make..];let section=&section[..section.find("pub fn run()").unwrap()];assert!(!section.contains("JavaPlainObject::new"));assert!(!section.contains("compile_error!"));
 }
 #[test]fn anonymous_construction_unsupported_bodies_do_not_emit_plain_or_runtime_anonymous_fallback(){
  for (name,source) in [("AnonymousObjectEqualsProbe",include_str!("../tests/fixtures/AnonymousObjectEqualsProbe.java")),("AnonymousInterfaceEqualsProbe",include_str!("../tests/fixtures/AnonymousInterfaceEqualsProbe.java"))]{let output=crate::translate_source(source);assert!(output.rust.contains("compile_error!(\"unsupported Java expression: anonymous class body"));let owner=output.rust.find(&format!("impl {name} {{")).unwrap();let section=&output.rust[owner..];let make=section.find("pub fn make()").unwrap();let section=&section[make..];let section=&section[..section.find("pub fn run()").unwrap()];assert!(!section.contains("JavaPlainObject::new"));assert!(!section.contains("::anonymous()"));}
 }
}

#[cfg(test)]
mod whole_carrier_facade_contracts {
    use super::*;
    #[test]
    fn facade_whole_carrier_plan_defers_actual_allocation_and_nullable_shape() {
        let mut abi=crate::stdlib::rust_stdlib_signature_facts().facade_abi_facts.into_iter().find(|fact| fact.rust_path=="OutputStreamWriter::write_chars").expect("actual writer char-array overload");
        assert_eq!(abi.args.len(),1);
        abi.args[0]=FacadeSlot::BorrowedCarrier;
        let mut types=TypeEnv::new();
        types.insert_local("chars",JavaType::Nullable(Box::new(JavaType::Array(Box::new(JavaType::Primitive(PrimitiveType::Char))))));
        let args=[Expr::Var("chars".into(), Default::default())];
        let plan=facade_abi_argument_lowering_plan(&abi,1,Some(&args),&types,None,&FactSet::default()).unwrap();
        assert!(matches!(plan,ArgumentLoweringPlan::Slotted(ref slots)if matches!(slots.as_slice(),[Slot::BorrowedCarrier(JavaType::Nullable(_))])),"{plan:?}");
        let args=[Expr::Literal(crate::java_ir::Literal::Null)];
        let plan=facade_abi_argument_lowering_plan(&abi,1,Some(&args),&types,None,&FactSet::default()).unwrap();
        assert!(matches!(plan,ArgumentLoweringPlan::Slotted(ref slots)if matches!(slots.as_slice(),[Slot::BorrowedCarrier(JavaType::Array(_))])),"literal null must use the actual selected char[] formal: {plan:?}");
    }
}


#[cfg(test)]
mod native_system_field_contracts {
    use super::*;
    #[test]
    fn qualified_stream_fields_require_type_prefix_and_default_backend() {
        let owner=crate::parser::parse_expr("java.lang.System");
        let env=TypeEnv::new();let facts=FactSet::default();
        assert_eq!(native_system_stream_field(&owner,"out",&env,&facts),Some(NativeSystemStream::Out));
        assert_eq!(native_system_stream_field(&owner,"err",&env,&facts),Some(NativeSystemStream::Err));
        assert!(native_system_stream_field(&owner,"in",&env,&facts).is_none());
        let mut local=env.clone();local.insert_local("java",JavaType::Named{name:"Holder".into(),args:vec![]});
        assert!(native_system_stream_field(&owner,"out",&local,&facts).is_none());
        let mut field=env.clone();field.insert_field("java",JavaType::Named{name:"Holder".into(),args:vec![]});
        assert!(native_system_stream_field(&owner,"out",&field,&facts).is_none());
        let mut overrides=facts.clone();overrides.external_field_value_facts.push(crate::facts::ExternalFieldValueFact{field:crate::facts::FieldKey::named("java.lang.System","out"),rust_value:"custom_stream()".into(),provenance:crate::facts::FactProvenance::UserOverride});
        assert!(native_system_stream_field(&owner,"out",&env,&overrides).is_none());
    }
    #[test]
    fn source_type_prefix_and_source_system_stream_never_become_native() {
        let parsed=crate::parser::parse_java_source("class java {static class lang {static class System {static int out;}}} class System {static int out;}");
        let mut emission=crate::source_emission::SourceEmissionPlan::default();emission.add_program(&parsed.program);
        let mut env=TypeEnv::new();env.set_source_emission(std::sync::Arc::new(emission));
        assert!(native_system_stream_field(&crate::parser::parse_expr("java.lang.System"),"out",&env,&FactSet::default()).is_none());
        assert!(native_system_stream_field(&Expr::Var("System".into(), Default::default()),"out",&env,&FactSet::default()).is_none());
    }
}

#[cfg(test)]
mod system_result_carrier_contracts {
    use super::*;
    #[test]
    fn mapped_print_stream_keeps_java_field_type_but_denies_native_value_and_print_recipe() {
        let parsed=crate::external_packs::parse_external_pack_manifest("external-pack custom.stream java.io.PrintStream rust-crate-mapping mapped target=custom_stream\n");
        assert!(!parsed.diagnostics().has_errors());
        let mut facts=parsed.facts().clone();
        facts.external_crate_type_mapping_facts.push(crate::facts::ExternalCrateTypeMappingFact{type_name:"java.io.PrintStream".into(),rust_type_name:"CustomPrintStream".into(),reference_identity_method:None,provenance:crate::facts::FactProvenance::UserOverride});
        let env=TypeEnv::new();let owner=crate::parser::parse_expr("java.lang.System");
        let expected=JavaType::Named{name:"java.io.PrintStream".into(),args:vec![]};
        for field in ["out","err"] {
            assert_eq!(native_system_stream_field_type(&owner,field,&env,&facts),Some(expected.clone()));
            assert!(native_system_stream_field(&owner,field,&env,&facts).is_none());
            assert!(!native_system_stream_backend_allowed(field,&facts));
            let call=crate::parser::parse_expr(&format!("java.lang.System.{field}.println(7)"));
            assert!(!matches!(plan_call_statement(&call,&facts,&env),Some(CallStatementPlan::NativeSystemPrintStream{..})),"mapped result ABI cannot emit our runtime stream value");
        }
        assert_eq!(crate::slot_render::rust_type_for_java_type_with_facts(&expected,&facts),crate::rust_ir::RustType::Named("custom_stream::CustomPrintStream".into()));
    }
}

#[cfg(test)]
mod initializer_selected_static_recipe_contracts {
    use super::*;
    fn with_owned_initializer(source:&str,inspect:impl FnOnce(&crate::java_ir::Program)) {
        use crate::original_java_authority::{OwnedOriginalAnalysisRequest,OriginalEncoding,OriginalTypeUnitRole,VerifiedOriginalEnvironment};
        let root=std::env::temp_dir().join(format!("java2rust-selected-init-static-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir_all(&root).unwrap();let file=root.join("Host.java");std::fs::write(&file,source).unwrap();
        let mut parsed=crate::parser::parse_java_source(source);assert!(!parsed.diagnostics.has_errors());
        let environment=std::sync::Arc::new(VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest{
            jdk_home:"/usr/lib/jvm/java-19-openjdk-amd64".into(),source_files:vec![file.clone()],encoding:OriginalEncoding::Utf8,workspace:root.join("owned")}).unwrap());
        let context=environment.type_selection_context(&[(file.clone(),OriginalTypeUnitRole::Primary,&parsed)]).unwrap();
        let paths=[(Some(file.as_path()),OriginalTypeUnitRole::Primary)];
        crate::original_string_type_binding::bind_raw_units_with_receipt_and_original_type_context(&mut[(&mut parsed.program,source)],Some(crate::original_string_type_binding::OriginalTypeContextBinding{context:&context,units:&paths})).unwrap();
        inspect(&parsed.program);environment.validate_unchanged().unwrap();std::fs::remove_dir_all(root).unwrap();
    }
    fn initializer(owner:&crate::java_ir::TypeDecl)->&crate::java_ir::InstanceInitializerDecl {
        owner.members.iter().find_map(|member|match member{crate::java_ir::Member::InstanceInitializer(init)=>Some(init),_=>None}).unwrap()
    }
    fn actual_call(init:&crate::java_ir::InstanceInitializerDecl)->(&Expr,&[Expr]) {
        init.body().statements.iter().find_map(|stmt|match stmt{
            crate::java_ir::Stmt::VarDecl{initializer:Some(Expr::Call{receiver:Some(receiver),args,..}),..}=>Some((receiver.as_ref(),args.as_slice())),_=>None}).unwrap()
    }
    #[test]
    fn owned_initializer_native_static_recipe_preserves_type_proof_and_all_vetoes() {
        with_owned_initializer("class Host{{Object java=null;String text=String.valueOf(12);}}",|program|{
            let owner=&program.types[0];let init=initializer(owner);
            let proof=crate::original_java_authority::current_initializer_scope(program,owner,init).expect("real owned original initializer scope");
            let(receiver,args)=actual_call(init);assert_eq!(proof.selected_owner(receiver).as_deref(),Some("java.lang.String"));
            let mut env=TypeEnv::new();env.insert_local("java",crate::parser::parse_type("Object"));proof.install_aliases(&mut env);
            let facts=FactSet::default();
            assert!(plan_native_java_static_owner_call_with_facts("java.lang.String","valueOf",Some(args),&env,&facts).is_none(),"an actually written qualified expression remains VALUE-first");
            assert!(matches!(plan_native_java_static_for_initializer(&proof,receiver,"valueOf",args,None,&env,&facts),Some(CallTargetPlan::NativeJavaStatic{method:NativeJavaStaticMethod::StringValueOf})),"written String TYPE selection survives the unrelated VALUE named java");
            let copied=receiver.clone();assert!(plan_native_java_static_for_initializer(&proof,&copied,"valueOf",args,None,&env,&facts).is_none(),"copied receiver has no exact current-site TYPE role");
            let mut stale_program=program.clone();
            let stale_init=stale_program.types[0].members.iter_mut().find_map(|member|match member{crate::java_ir::Member::InstanceInitializer(init)=>Some(init),_=>None}).unwrap();
            stale_init.body_mut().statements.push(crate::java_ir::Stmt::Expr(Expr::Literal(crate::java_ir::Literal::Int(0))));
            assert!(crate::original_java_authority::current_initializer_scope(&stale_program,&stale_program.types[0],initializer(&stale_program.types[0])).is_none(),"changed body cannot mint the prerequisite scope");
            let mut custom=FactSet::default();custom.external_crate_type_mapping_facts.push(crate::facts::ExternalCrateTypeMappingFact{type_name:"java.lang.String".into(),rust_type_name:"SelectedText".into(),reference_identity_method:None,provenance:FactProvenance::UserOverride});
            assert!(plan_native_java_static_for_initializer(&proof,receiver,"valueOf",args,None,&env,&custom).is_none(),"logical native TYPE selection grants no replaced backend ABI");
            let mut custom=FactSet::default();custom.external_rust_result_facts.push(crate::facts::ExternalRustResultFact{receiver_type:Some("java.lang.String".into()),method_name:"valueOf".into(),arg_count:Some(1),returns_result:true,provenance:FactProvenance::UserOverride});
            assert!(plan_native_java_static_for_initializer(&proof,receiver,"valueOf",args,None,&env,&custom).is_none(),"actual provider method effect wins over builtin fast path");
            let mut global=FactSet::default();
            global.external_rust_result_facts.push(crate::facts::ExternalRustResultFact{receiver_type:None,method_name:"valueOf".into(),arg_count:Some(1),returns_result:true,provenance:FactProvenance::UserOverride});
            assert!(global.external_rust_result_for_receiver(Some("java.lang.String"),"valueOf",Some(1)).is_some_and(|f|f.receiver_type.is_none()&&f.provenance==FactProvenance::UserOverride),"actual global fallback is selected for the native owner");
            assert!(plan_native_java_static_for_initializer(&proof,receiver,"valueOf",args,None,&env,&global).is_none(),"global selected result ABI vetoes the builtin certificate");
            global.external_rust_result_facts[0].arg_count=Some(2);
            assert!(plan_native_java_static_for_initializer(&proof,receiver,"valueOf",args,None,&env,&global).is_some(),"a different global arity is not selected");
            global.external_rust_result_facts[0].arg_count=Some(1);global.external_rust_result_facts[0].method_name="unrelated".into();
            assert!(plan_native_java_static_for_initializer(&proof,receiver,"valueOf",args,None,&env,&global).is_some(),"unrelated global methods do not revoke the default backend");
            let mut global=FactSet::default();
            global.external_api_effect_facts.push(crate::facts::ExternalApiEffectFact{receiver_type:None,method_name:"valueOf".into(),arg_count:Some(1),parameter_patterns:None,role:ExternalApiRole::Getter,receiver_mutability:ReceiverMutabilityFact::ReadOnly,return_type:Some(JavaType::String),return_nullability:NullabilityState::DefinitelyNonNull,thrown:Vec::new(),provenance:FactProvenance::UserOverride});
            assert!(global.external_api_effect_for_receiver_with_arity(Some("java.lang.String"),"valueOf",Some(1)).is_some_and(|f|f.receiver_type.is_none()&&f.provenance==FactProvenance::UserOverride));
            assert!(plan_native_java_static_for_initializer(&proof,receiver,"valueOf",args,None,&env,&global).is_none(),"global selected effect is not bypassed");
            global.external_api_effect_facts[0].method_name="unrelated".into();
            assert!(plan_native_java_static_for_initializer(&proof,receiver,"valueOf",args,None,&env,&global).is_some());
            let mut global=FactSet::default();
            global.external_rust_return_type_facts.push(crate::facts::ExternalRustReturnTypeFact{receiver_type:None,method_name:"valueOf".into(),arg_count:Some(1),rust_type_name:"ProviderValue".into(),return_slot:FacadeSlot::Owned,borrowed_return_recovery:None,provenance:FactProvenance::UserOverride});
            assert!(global.external_rust_return_type_for_receiver(Some("java.lang.String"),"valueOf",Some(1)).is_some_and(|f|f.receiver_type.is_none()&&f.provenance==FactProvenance::UserOverride));
            assert!(plan_native_java_static_for_initializer(&proof,receiver,"valueOf",args,None,&env,&global).is_none(),"global selected physical return type is not replaced");
            let source=crate::parser::parse_java_source("class Source{static int valueOf(int n){return n;}}class Use{int run(){return Source.valueOf(12);}}");
            let resolved=crate::resolve::resolve_program(&source.program,source.diagnostics);
            assert!(!resolved.diagnostics.has_errors(),"{:?}",resolved.diagnostics);
            let mut calls=vec![];for ty in &resolved.program.types{for member in &ty.members{if let crate::java_ir::Member::Method(method)=member{if let Some(body)=&method.body{crate::semantic_analysis::walk_block_exprs(body,&mut|e|{if let Expr::Call{resolved:Some(call),..}=e{calls.push(call.clone());}});}}}}
            let selected=calls.into_iter().find(|call|call.declaring_type=="Source").expect("actual selected SOURCE method");
            assert!(selected.invocation.is_some()&&selected.invocation_is_consistent());
            let symbols=crate::resolve::source_symbols_from_program(&resolved.program);
            let mut source_env=env.clone();source_env.set_scoped_type_prefix_bindings(symbols.scoped_type_prefix_bindings("Use",&resolved.program.imports).unwrap());
            assert!(plan_native_java_static_for_initializer(&proof,receiver,"valueOf",args,Some(&selected),&source_env,&facts).is_none(),"committed SOURCE invocation is never rescued by an independent native TYPE proof");
            let mut stale=selected;stale.declaring_type="java.lang.String".into();assert!(!stale.invocation_is_consistent());
            assert!(plan_native_java_static_for_initializer(&proof,receiver,"valueOf",args,Some(&stale),&env,&facts).is_none(),"stale metadata cannot hide the actual SOURCE receipt");
        });
    }
    #[test]
    fn owned_initializer_source_same_leaf_never_gets_native_static_recipe() {
        with_owned_initializer("package p;class Host{{int n=String.valueOf(12);}}class String{static int valueOf(int n){return n;}}",|program|{
            let owner=&program.types[0];let init=initializer(owner);
            let proof=crate::original_java_authority::current_initializer_scope(program,owner,init).unwrap();let(receiver,args)=actual_call(init);
            let source_owner=program.types.iter().find(|ty|ty.name!=owner.name).unwrap();
            let source_names=source_owner.source_names.as_ref().expect("actual parsed source declaration identity");
            assert!(source_names.original_declaration.is_some());
            assert_eq!(proof.selected_owner(receiver).as_deref(),Some(source_names.canonical.as_str()),"the actual owned canonical SOURCE declaration is selected, independently of its raw wire name");
            let mut env=TypeEnv::new();proof.install_aliases(&mut env);
            assert!(plan_native_java_static_for_initializer(&proof,receiver,"valueOf",args,None,&env,&FactSet::default()).is_none());
        });
    }
}

#[cfg(test)]
mod construction_native_physical_abi_contracts {
    use super::*;
    #[test]
    fn actual_solved_native_string_set_abi_rejects_shared_or_replaced_carriers() {
        let parsed=crate::parser::parse_java_source("class Host{static int run(){java.util.HashSet<String> values=new java.util.HashSet<>();values.add(\"x\");return values.size();}}");
        let resolved=crate::resolve::resolve_program(&parsed.program,parsed.diagnostics);
        assert!(!resolved.diagnostics.has_errors(),"{:?}",resolved.diagnostics);
        let program=&resolved.program;let facts=&resolved.facts;
        let representations=crate::representation::plan_representations(program,facts);
        let usage=crate::usage::analyze_usage_with_facts(program,facts);
        let signatures=crate::signature::solve_signatures_with_facts(program,&representations,&usage,facts);
        let owner=&program.types[0];let method=owner.members.iter().find_map(|m|match m{crate::java_ir::Member::Method(m)if m.name=="run"=>Some(m),_=>None}).unwrap();
        let local=signatures.method_signature(owner,method).unwrap().locals().iter().find(|local|local.name()=="values").expect("actual body-bound local slot");
        let actual=local.shape();assert!(!actual.native_allocation.shared());
        let receiver=Expr::Var("values".into(), Default::default());let mut types=TypeEnv::new();types.insert_local("values",actual.java_ty.clone());
        let insert=plan_call_target_with_facts_and_arity(Some(&receiver),"add",1,None,facts,&types);
        assert!(matches!(insert,CallTargetPlan::NativeCollectionMethod{method:NativeCollectionMethod::SetInsert,..}));
        assert_eq!(construction_native_operation_result_abi(&insert,actual,facts,&representations),Some(ResultAbi::Plain));
        let len=plan_call_target_with_facts_and_arity(Some(&receiver),"size",0,None,facts,&types);
        assert_eq!(construction_native_operation_result_abi(&len,actual,facts,&representations),Some(ResultAbi::Plain));
        let mut global=facts.clone();
        global.external_rust_result_facts.push(crate::facts::ExternalRustResultFact{receiver_type:None,method_name:"add".into(),arg_count:Some(1),returns_result:true,provenance:FactProvenance::UserOverride});
        assert!(global.external_rust_result_for_receiver(Some("java.util.HashSet"),"add",Some(1)).is_some_and(|f|f.receiver_type.is_none()&&f.provenance==FactProvenance::UserOverride));
        assert_eq!(construction_native_operation_result_abi(&insert,actual,&global,&representations),None,"global add result ABI cannot become a Plain construction receipt");
        global.external_rust_result_facts.last_mut().unwrap().arg_count=Some(2);
        assert_eq!(construction_native_operation_result_abi(&insert,actual,&global,&representations),Some(ResultAbi::Plain),"different global arity is not selected");
        global.external_rust_result_facts.last_mut().unwrap().method_name="size".into();global.external_rust_result_facts.last_mut().unwrap().arg_count=Some(0);
        assert_eq!(construction_native_operation_result_abi(&insert,actual,&global,&representations),Some(ResultAbi::Plain),"a size override does not poison add");
        assert_eq!(construction_native_operation_result_abi(&len,actual,&global,&representations),None,"the same override does veto its actual size recipe");
        let mut global=facts.clone();
        global.external_api_effect_facts.push(crate::facts::ExternalApiEffectFact{receiver_type:None,method_name:"add".into(),arg_count:Some(1),parameter_patterns:None,role:ExternalApiRole::Mutator,receiver_mutability:ReceiverMutabilityFact::MutatesReceiver,return_type:Some(JavaType::Primitive(PrimitiveType::Boolean)),return_nullability:NullabilityState::DefinitelyNonNull,thrown:Vec::new(),provenance:FactProvenance::UserOverride});
        assert!(global.external_api_effect_for_receiver_with_arity(Some("java.util.HashSet"),"add",Some(1)).is_some_and(|f|f.receiver_type.is_none()&&f.provenance==FactProvenance::UserOverride));
        assert_eq!(construction_native_operation_result_abi(&insert,actual,&global,&representations),None,"global selected add effects revoke the builtin certificate");
        global.external_api_effect_facts.last_mut().unwrap().method_name="unrelated".into();
        assert_eq!(construction_native_operation_result_abi(&insert,actual,&global,&representations),Some(ResultAbi::Plain));
        let mut global=facts.clone();
        global.external_rust_return_type_facts.push(crate::facts::ExternalRustReturnTypeFact{receiver_type:None,method_name:"add".into(),arg_count:Some(1),rust_type_name:"ProviderResult".into(),return_slot:FacadeSlot::Owned,borrowed_return_recovery:None,provenance:FactProvenance::UserOverride});
        assert_eq!(construction_native_operation_result_abi(&insert,actual,&global,&representations),None,"global physical return ABI also vetoes Plain");
        let mut shared=actual.clone();shared.native_allocation=crate::storage_strategy::StoragePlacement::new(true,true,false);
        assert_eq!(construction_native_operation_result_abi(&insert,&shared,facts,&representations),None,"retained Set insert_result is a distinct physical ABI even for String keys");
        let mut borrowed=actual.clone();borrowed.ownership=crate::slot_shape::OwnershipShape::SharedBorrow;
        assert_eq!(construction_native_operation_result_abi(&insert,&borrowed,facts,&representations),None);
        let JavaType::Named{name,..}=&actual.java_ty else{panic!("native set slot")};
        let mut custom=facts.clone();custom.external_crate_type_mapping_facts.push(crate::facts::ExternalCrateTypeMappingFact{type_name:name.clone(),rust_type_name:"ProviderSet".into(),reference_identity_method:None,provenance:FactProvenance::UserOverride});
        assert_eq!(construction_native_operation_result_abi(&insert,actual,&custom,&representations),None);
    }
}

#[cfg(test)]
#[path = "call_plan_boxed_character_backend_tests.rs"]
mod boxed_character_backend_override_contracts;

#[cfg(test)]
mod native_character_classification_contracts {
    use super::*;

    #[test]
    fn classification_uses_exact_overload_and_honors_owned_member_selection() {
        let receiver = crate::parser::parse_expr("java.lang.Character");
        let args = [Expr::Var("value".into(), Default::default())];
        let mut types = TypeEnv::new();
        let facts = crate::stdlib::rust_stdlib_signature_facts();
        let mut descriptor = ResolvedCall {
            invocation: None,
            declaring_type: "java.lang.Character".into(),
            rust_name: "is_letter".into(),
            kind: CallKind::Static,
            type_args: vec![],
            return_type: JavaType::Primitive(PrimitiveType::Boolean),
            arg_target_types: vec![],
            arg_coercions: vec![],
        };
        for (input, parameter) in [
            (PrimitiveType::Char, PrimitiveType::Char),
            (PrimitiveType::Int, PrimitiveType::Int),
            (PrimitiveType::Byte, PrimitiveType::Int),
        ] {
            types.insert_local("value", JavaType::Primitive(input));
            descriptor.arg_target_types = vec![JavaType::Primitive(parameter)];
            let target = plan_native_java_static_call(
                Some(&receiver), "isLetter", 1, Some(&args), &facts, &types, Some(&descriptor),
            );
            assert!(matches!(target, Some(CallTargetPlan::NativeJavaStatic {
                method: NativeJavaStaticMethod::CharacterPredicate { java_name: "isLetter", primitive },
            }) if primitive == parameter));
        }
        descriptor.arg_target_types = vec![JavaType::Primitive(PrimitiveType::Char)];
        assert!(plan_native_java_static_call(
            Some(&receiver), "isLetter", 1, Some(&args), &facts, &types, Some(&descriptor),
        ).is_none());
        let short = crate::parser::parse_expr("Character");
        types.insert_static_type_alias("Character", "foreign.Character");
        assert!(plan_native_java_static_call(
            Some(&short), "isLetter", 1, Some(&args), &facts, &types, None,
        ).is_none());
        let mut replaced = facts.clone();
        replaced.external_rust_result_facts.push(crate::facts::ExternalRustResultFact {
            receiver_type: Some("java.lang.Character".into()),
            method_name: "is_digit".into(),
            arg_count: Some(1),
            returns_result: true,
            provenance: FactProvenance::UserOverride,
        });
        assert!(plan_native_java_static_call(
            Some(&receiver), "isDigit", 1, Some(&args), &replaced, &types, None,
        ).is_none());
    }
}

#[cfg(test)]
mod native_integer_compare_reference_contracts {
    use super::*;
    #[test]
    fn selected_integer_unbound_compare_uses_native_instance_operation() {
        let facts = FactSet::default(); let env = TypeEnv::default();
        for owner in ["Integer", "java.lang.Integer"] {
            for method in ["compareTo", "compare_to"] {
                assert!(matches!(native_boxed_compare_method_reference(owner,method,&env,&facts),
                    Some(NativeJavaInstanceMethod::PrimitiveCompareTo { source: PrimitiveType::Int })));
            }
        }
        for owner in ["foreign.Integer", "Outer$Integer", "Long"] {
            assert!(native_boxed_compare_method_reference(owner,"compareTo",&env,&facts).is_none());
        }
        let mut mapped = FactSet::default();
        mapped.external_crate_type_mapping_facts.push(crate::facts::ExternalCrateTypeMappingFact {
            type_name: "java.lang.Integer".into(), rust_type_name: "CustomInteger".into(),
            reference_identity_method: None, provenance: FactProvenance::UserOverride,
        });
        assert!(native_boxed_compare_method_reference("java.lang.Integer","compareTo",&env,&mapped).is_none());
        let mut direct = TypeEnv::default();
        direct.insert_local("left", JavaType::Named { name:"java.lang.Integer".into(), args:vec![] });
        assert!(matches!(plan_native_java_receiver_call(&Expr::Var("left".into(), Default::default()), "compareTo",1,None,&direct,&facts),
            Some(CallTargetPlan::NativeJavaInstance { method: NativeJavaInstanceMethod::BoxedPrimitiveCompareTo { source: PrimitiveType::Int }, .. })));
        direct.insert_local("foreign", JavaType::Named { name:"foreign.Integer".into(), args:vec![] });
        assert!(plan_native_java_receiver_call(&Expr::Var("foreign".into(), Default::default()),"compareTo",1,None,&direct,&facts).is_none());
        let mut env = env; env.insert_local("Integer", JavaType::Primitive(PrimitiveType::Int));
        assert!(native_boxed_compare_method_reference("Integer","compareTo",&env,&facts).is_none());
        let mut env = TypeEnv::default(); env.insert_type_param_declaration("Integer", None);
        assert!(native_boxed_compare_method_reference("Integer","compareTo",&env,&facts).is_none());
    }
    #[test]
    fn selected_integer_compare_preserves_parsed_source_owner() {
        let parsed=crate::parser::parse_java_source("class Integer { int compareTo(Integer x) { return 7; } }");
        let resolved=crate::resolve::resolve_program(&parsed.program,parsed.diagnostics);
        assert!(native_boxed_compare_method_reference("Integer","compareTo",&TypeEnv::default(),&resolved.facts).is_none());
    }
}

#[cfg(test)]
mod selected_arrays_as_list_null_contracts {
    use super::*;
    #[test]
    fn selected_arrays_as_list_distinguishes_null_array_and_nullable_elements() {
        let mut env=TypeEnv::default(); let facts=FactSet::default();
        env.insert_local("references", JavaType::Array(Box::new(JavaType::Named { name:"java.lang.Integer".into(),args:vec![] })));
        env.insert_local("primitives", JavaType::Array(Box::new(JavaType::Primitive(PrimitiveType::Int))));
        let owner=crate::parser::parse_expr("java.util.Arrays");
        let target=plan_native_collection_static_call(Some(&owner),"asList",None,&env,&facts).expect("actual selected native Arrays factory");
        let CallTargetPlan::NativeCollectionStatic { method:NativeCollectionStaticMethod::ArraysAsList }=target else { panic!("Arrays.asList factory"); };
        let method=NativeCollectionStaticMethod::ArraysAsList;
        for (arguments, expected) in [
            (vec![crate::parser::parse_expr("null")],true),
            (vec![crate::parser::parse_expr("(Integer)null")],false),
            (vec![crate::parser::parse_expr("null"),crate::parser::parse_expr("1")],false),
            (vec![crate::parser::parse_expr("primitives")],false),
            (vec![crate::parser::parse_expr("references")],true),
        ] { assert_eq!(method.requires_nonnull_argument(0,&arguments,&env),expected,"{arguments:?}"); }
        assert!(!method.requires_nonnull_argument(1,&[crate::parser::parse_expr("null")],&env));
        let parsed=crate::parser::parse_java_source("class Arrays {static Object asList(Object value){return value;}}");
        let resolved=crate::resolve::resolve_program(&parsed.program,parsed.diagnostics);
        assert!(plan_native_collection_static_call(Some(&Expr::Var("Arrays".into(), Default::default())),"asList",None,&env,&resolved.facts).is_none(),"SOURCE namesake does not acquire native operand-null contract");
    }
}

#[cfg(test)]
#[path = "call_plan_arrays_stream_source_tests.rs"]
mod selected_arrays_stream_source_contracts;

#[cfg(test)]
#[path = "call_plan_native_numeric_factory_tests.rs"]
mod native_numeric_factory_selection_contracts;

#[path = "call_plan_native_file.rs"]
mod native_file;
pub(crate) use native_file::native_file_string_constructor;

pub(crate) fn plan_native_character_constructor(
    ty: &JavaType, resolved: Option<&ResolvedConstructor>, args: &[Expr], types: &TypeEnv, facts: &FactSet,
) -> Option<crate::java_character_reference_plan::NativeCharacterConstructor> {
    crate::java_character_reference_plan::constructor(ty, resolved, args, types, facts)
}

#[cfg(test)]
mod native_compiled_class_for_name_contracts {
    use super::*;
    fn facts()->FactSet {
        let mut f=crate::stdlib::rust_stdlib_signature_facts();
        f.native_executable_class_profile=Some(crate::facts::NativeExecutableClassProfile::CompiledSourceClasspath);
        f.native_process_launch_profile=Some(crate::facts::NativeProcessLaunchProfile::LinuxGnu64Utf8Classpath);
        f.java_string_identity_representation=true;
        crate::native_reflection_provider::install_profile_abis(&mut f);f
    }
    fn selected(owner:&str,args:&[Expr],env:&TypeEnv,f:&FactSet)->bool {
        let receiver=crate::parser::parse_expr(owner);
        let index=f.external_lookup_index();
        matches!(plan_call_target_with_external_index_and_args(Some(&receiver),"forName",args,None,f,&index,env),CallTargetPlan::NativeJavaStatic{method:NativeJavaStaticMethod::ClassForName})
    }
    #[test]
    fn exact_native_for_name_uses_nullable_owned_string_and_result_channel() {
        let f=facts();let env=TypeEnv::default();
        for owner in ["Class","java.lang.Class"] {
            for arg in [crate::parser::parse_expr("\"Known\""),crate::parser::parse_expr("null")] {
                assert!(selected(owner,&[arg.clone()],&env,&f),"{owner}: {arg:?}");
                let receiver=crate::parser::parse_expr(owner);
                let plan=plan_call_arguments_with_facts_and_args(Some(&receiver),"forName",None,&[arg],&SignaturePlan::default(),&f,&env);
                let ArgumentLoweringPlan::Shaped(shapes)=plan else{panic!("shaped native String argument")};
                assert_eq!(shapes.len(),1);assert!(shapes[0].optional_element_type().is_some());assert_eq!(shapes[0].ownership,crate::slot_shape::OwnershipShape::Owned);
            }
        }
        let target=CallTargetPlan::NativeJavaStatic {method:NativeJavaStaticMethod::ClassForName};
        assert_eq!(intrinsic_call_result_abi(&target),Some(ResultAbi::ResultWrapped));
        assert_eq!(native_java_call_lowered_type(&target).unwrap().java_ty(),Some(&crate::parser::parse_hierarchy_type("java.lang.Class<?>")));
        assert!(!selected("Class",&[],&env,&f));
        assert!(!selected("Class",&[crate::parser::parse_expr("7")],&env,&f));
    }
    #[test]
    fn native_for_name_cannot_borrow_source_custom_or_value_prefix_authority() {
        let f=facts();let arg=[crate::parser::parse_expr("\"Known\"")];
        let mut absent=f.clone();absent.native_executable_class_profile=None;assert!(!selected("Class",&arg,&TypeEnv::default(),&absent));
        let mut env=TypeEnv::default();env.insert_static_type_alias("Class","foreign.Class");assert!(!selected("Class",&arg,&env,&f));
        let mut env=TypeEnv::default();env.insert_type_param_declaration("Class",None);assert!(!selected("Class",&arg,&env,&f));
        let mut env=TypeEnv::default();env.insert_local("java",crate::parser::parse_hierarchy_type("Prefix"));assert!(!selected("java.lang.Class",&arg,&env,&f));
        let parsed=crate::parser::parse_java_source("class Class{static String forName(String name){return name;}}");
        let mut source=f.clone();source.extend_from(crate::resolve::declaration_facts_from_program(&parsed.program));assert!(!selected("Class",&arg,&TypeEnv::default(),&source));assert!(selected("java.lang.Class",&arg,&TypeEnv::default(),&source));
    }
}

#[cfg(test)]
mod native_process_clock_contracts {
    use super::*;
    fn facts()->FactSet {let mut f=crate::stdlib::rust_stdlib_signature_facts();f.native_process_launch_profile=Some(crate::facts::NativeProcessLaunchProfile::LinuxGnu64Utf8Classpath);f.java_string_identity_representation=true;crate::native_process_clock::install_profile_abis(&mut f);f}
    fn selected(owner:&str,env:&TypeEnv,f:&FactSet)->bool {let receiver=crate::parser::parse_expr(owner);let index=f.external_lookup_index();matches!(plan_call_target_with_external_index_and_args(Some(&receiver),"currentTimeMillis",&[],None,f,&index,env),CallTargetPlan::NativeJavaStatic{method:NativeJavaStaticMethod::SystemCurrentTimeMillis})}
    #[test]
    fn selected_process_wall_clock_has_plain_long_result_and_exact_namespace() {
        let f=facts();let env=TypeEnv::default();
        assert!(selected("System",&env,&f));assert!(selected("java.lang.System",&env,&f));
        let target=CallTargetPlan::NativeJavaStatic{method:NativeJavaStaticMethod::SystemCurrentTimeMillis};
        assert_eq!(intrinsic_call_result_abi(&target),Some(ResultAbi::Plain));assert_eq!(native_java_call_lowered_type(&target).unwrap().java_ty(),Some(&JavaType::Primitive(PrimitiveType::Long)));
        let mut absent=f.clone();absent.native_process_launch_profile=None;assert!(!selected("System",&env,&absent));
        let parsed=crate::parser::parse_java_source("class System{static long currentTimeMillis(){return 47L;}}");let mut source=f.clone();source.extend_from(crate::resolve::declaration_facts_from_program(&parsed.program));assert!(!selected("System",&env,&source));assert!(selected("java.lang.System",&env,&source));
        let mut env=TypeEnv::default();env.insert_local("java",crate::parser::parse_hierarchy_type("Prefix"));assert!(!selected("java.lang.System",&env,&f));
        let mut env=TypeEnv::default();env.insert_static_type_alias("System","foreign.System");assert!(!selected("System",&env,&f));
    }
}

#[cfg(test)]
#[path = "call_plan_stream_iterator_tests.rs"]
mod stream_iterator_contracts;

#[cfg(test)]
#[path = "call_plan_source_abi_tests.rs"]
mod source_abi_contracts;

#[cfg(test)]
mod native_buffer_scalar_dispatch_contracts {
    use super::*;

    fn target<'a>(receiver: &'a Expr, name: &'a str, args: &'a [Expr], facts: &FactSet, types: &TypeEnv) -> CallTargetPlan<'a> {
        plan_call_target_with_external_index_and_args(Some(receiver),name,args,None,facts,&facts.external_lookup_index(),types)
    }
    fn variable(name: &str) -> Expr { Expr::Var(name.into(),Default::default()) }
    fn path(target: &CallTargetPlan<'_>) -> String {
        match target { CallTargetPlan::ExternalFacadeReceiver { rust_path, .. } => rust_path.clone(),
            _ => panic!("expected exact native facade, got {target:?}") }
    }

    #[test]
    fn exact_scalar_and_bulk_buffer_descriptors_select_distinct_real_runtime_calls() {
        let facts = crate::stdlib::rust_stdlib_signature_facts();
        let mut types = TypeEnv::new();
        types.insert_local("buffer",crate::parser::parse_type("java.nio.ByteBuffer"));
        types.insert_local("chars",crate::parser::parse_type("java.nio.CharBuffer"));
        types.insert_local("index",JavaType::Primitive(PrimitiveType::Int));
        types.insert_local("byte",JavaType::Primitive(PrimitiveType::Byte));
        types.insert_local("char",JavaType::Primitive(PrimitiveType::Char));
        types.insert_local("array",JavaType::Array(Box::new(JavaType::Primitive(PrimitiveType::Byte))));
        let (receiver,chars) = (variable("buffer"),variable("chars"));
        let (index,byte,char,array) = ([variable("index")],[variable("byte")],[variable("char")],[variable("array")]);
        assert_eq!(path(&target(&receiver,"get",&[],&facts,&types)),"JavaNioByteBuffer::get");
        assert_eq!(path(&target(&receiver,"get",&index,&facts,&types)),"JavaNioByteBuffer::get_at");
        assert_eq!(path(&target(&receiver,"get",&array,&facts,&types)),"JavaNioByteBuffer::get_array");
        let range = [variable("array"), variable("index"), variable("index")];
        assert_eq!(path(&target(&receiver,"get",&range,&facts,&types)),"JavaNioByteBuffer::get_array_range");
        assert_eq!(path(&target(&receiver,"put",&byte,&facts,&types)),"JavaNioByteBuffer::put");
        assert_eq!(path(&target(&chars,"get",&[],&facts,&types)),"CharBuffer::get");
        assert_eq!(path(&target(&chars,"get",&index,&facts,&types)),"CharBuffer::get_index");
        assert_eq!(path(&target(&chars,"put",&char,&facts,&types)),"CharBuffer::put_char");
        let lookup=facts.external_lookup_index();
        assert_eq!(external_call_java_return_type_with_args(Some(&receiver),"get",&index,&facts,&lookup,&types,None,None),
            Some(JavaType::Primitive(PrimitiveType::Byte)));
        assert_eq!(external_call_java_return_type_with_args(Some(&receiver),"get",&array,&facts,&lookup,&types,None,None),
            Some(crate::parser::parse_type("java.nio.ByteBuffer")));
        let narrow_index=[Expr::Cast {origin:Default::default(),ty:JavaType::Primitive(PrimitiveType::Byte),expr:Box::new(Expr::Literal(crate::java_ir::Literal::Int(2)))}];
        let formal=ResolvedCall {invocation:None,declaring_type:"java.nio.ByteBuffer".into(),rust_name:"get".into(),
            kind:CallKind::Instance,type_args:vec![],return_type:JavaType::Primitive(PrimitiveType::Byte),
            arg_target_types:vec![JavaType::Primitive(PrimitiveType::Int)],arg_coercions:vec![]};
        assert_eq!(path(&native_buffer_operation_plan(&receiver,"get",1,Some(&narrow_index),Some(&formal),&facts,&types).unwrap()),"JavaNioByteBuffer::get_at");
        assert_eq!(external_call_java_return_type_with_args(Some(&receiver),"get",&narrow_index,&facts,&lookup,&types,None,Some(&formal)),Some(JavaType::Primitive(PrimitiveType::Byte)));
        for axis in 0..4 {
            let mut stale=formal.clone();match axis {
                0=>stale.declaring_type="foreign.ByteBuffer".into(),
                1=>stale.kind=CallKind::Static,
                2=>stale.rust_name="put".into(),
                _=>stale.arg_target_types=vec![crate::parser::parse_type("byte[]")],
            }
            assert!(external_call_java_return_type_with_args(Some(&receiver),"get",&narrow_index,&facts,&lookup,&types,None,Some(&stale)).is_none(),"stale selected formal axis {axis}");
        }
        let mut foreign=types.clone();
        foreign.insert_local("buffer",crate::parser::parse_type("foreign.ByteBuffer"));
        assert!(external_call_java_return_type_with_args(Some(&receiver),"get",&index,&facts,&lookup,&foreign,None,None).is_none());
        let mut binder=types.clone();
        binder.insert_local("buffer",crate::parser::parse_type("T"));
        binder.insert_type_param_bound("T",crate::parser::parse_type("java.nio.ByteBuffer"));
        assert!(external_call_java_return_type_with_args(Some(&receiver),"get",&index,&facts,&lookup,&binder,None,None).is_none());
        let parsed_source=crate::parser::parse_java_source(r#"class ByteBuffer {String get(int index){return "";}}"#);
        assert!(!parsed_source.diagnostics.has_errors());
        let mut source=facts.clone();source.extend_from(crate::resolve::declaration_facts_from_program(&parsed_source.program));
        let source_lookup=source.external_lookup_index();
        let mut source_types=types.clone();source_types.insert_local("buffer",crate::parser::parse_type("ByteBuffer"));
        assert!(external_call_java_return_type_with_args(Some(&receiver),"get",&index,&source,&source_lookup,&source_types,None,None).is_none());
        let mut provider=facts.clone();
        for (parameters,result) in [(&index[..],PrimitiveType::Byte),(&array[..],PrimitiveType::Long)] {
            let args=parameters.iter().map(|arg|infer_expr_type(arg,&types)).collect::<Vec<_>>();
            let mut effect=facts.external_api_effect_for_call(Some("java.nio.ByteBuffer"),"get",&args).unwrap().clone();
            effect.receiver_type=Some("foreign.Reader".into());effect.method_name="read".into();
            effect.return_type=Some(JavaType::Primitive(result));effect.provenance=FactProvenance::UserOverride;
            provider.external_api_effect_facts.push(effect);
        }
        let reader=variable("reader");
        let mut provider_types=types.clone();provider_types.insert_local("reader",crate::parser::parse_type("foreign.Reader"));
        let provider_lookup=provider.external_lookup_index();
        assert_eq!(external_call_java_return_type_with_args(Some(&reader),"read",&index,&provider,&provider_lookup,&provider_types,None,None),Some(JavaType::Primitive(PrimitiveType::Byte)));
        assert_eq!(external_call_java_return_type_with_args(Some(&reader),"read",&array,&provider,&provider_lookup,&provider_types,None,None),Some(JavaType::Primitive(PrimitiveType::Long)));
        let lowered = crate::call_lowering::apply_call_target_with_facts(&target(&receiver,"put",&byte,&facts,&types),
            Some(crate::rust_ir::RustExpr::Var("actual_receiver".into())),
            vec![crate::rust_ir::RustExpr::Var("actual_byte".into())],&facts);
        let emitted = crate::emit::emit_expr(&lowered);
        assert_eq!(emitted.matches("actual_receiver").count(),1,"{emitted}");
        assert_eq!(emitted.matches("actual_byte").count(),1,"{emitted}");
        assert_eq!(emitted,"actual_receiver.put(actual_byte)");
        assert!(!emitted.contains("let _ ="),"{emitted}");
    }

    #[test]
    fn unimplemented_buffer_overloads_fail_closed_without_claiming_source_or_foreign_receivers() {
        let facts = crate::stdlib::rust_stdlib_signature_facts();
        let mut types = TypeEnv::new();
        types.insert_local("buffer",crate::parser::parse_type("ByteBuffer"));
        types.insert_local("array",JavaType::Array(Box::new(JavaType::Primitive(PrimitiveType::Byte))));
        let receiver = variable("buffer"); let args = [variable("array")];
        let rejected = target(&receiver,"put",&args,&facts,&types);
        assert!(matches!(rejected,CallTargetPlan::NativeJavaInstance {method:NativeJavaInstanceMethod::UnsupportedBufferOperation,..}));
        let emitted = crate::emit::emit_expr(&crate::call_lowering::apply_call_target_with_facts(&rejected,
            Some(crate::rust_ir::RustExpr::Var("receiver".into())),vec![crate::rust_ir::RustExpr::Var("array".into())],&facts));
        assert!(emitted.contains("compile_error!") && !emitted.contains("let _ ="),"{emitted}");
        let mut missing = facts.clone();
        missing.facade_abi_facts.retain(|row| row.rust_path != "JavaNioByteBuffer::put");
        types.insert_local("byte",JavaType::Primitive(PrimitiveType::Byte));
        assert!(matches!(target(&receiver,"put",&[variable("byte")],&missing,&types),CallTargetPlan::NativeJavaInstance {method:NativeJavaInstanceMethod::UnsupportedBufferOperation,..}));
        for foreign in ["foreign.ByteBuffer","foreign.CharBuffer"] {
            types.insert_local("buffer",crate::parser::parse_type(foreign));
            assert!(native_buffer_operation_plan(&receiver,"put",1,Some(&args),None,&facts,&types).is_none());
            assert!(plan_native_java_receiver_call(&receiver,"put",1,None,&types,&facts).is_none());
        }
        types.insert_local("buffer",crate::parser::parse_type("foreign.CharBuffer"));
        assert!(!matches!(target(&receiver,"position",&[],&facts,&types),
            CallTargetPlan::ExternalFacadeReceiver { ref rust_path, .. }
                if rust_path == "CharBuffer::position"));
        types.insert_local("buffer",crate::parser::parse_type("java.nio.CharBuffer"));
        assert_eq!(path(&target(&receiver,"position",&[],&facts,&types)),"CharBuffer::position");
        types.insert_local("buffer",crate::parser::parse_type("ByteBuffer"));
        types.insert_type_param_bound("ByteBuffer",crate::parser::parse_type("Object"));
        assert!(native_buffer_operation_plan(&receiver,"put",1,Some(&args),None,&facts,&types).is_none());
        let mut prefix = TypeEnv::new();
        prefix.insert_local("buffer",crate::parser::parse_type("java.nio.ByteBuffer"));
        prefix.insert_type_param_bound("java",crate::parser::parse_type("Object"));
        assert!(native_buffer_operation_plan(&receiver,"put",1,Some(&args),None,&facts,&prefix).is_none());
        let mut imported = TypeEnv::new();
        imported.insert_local("buffer",crate::parser::parse_type("ByteBuffer"));
        imported.insert_local("byte",JavaType::Primitive(PrimitiveType::Byte));
        imported.insert_static_type_alias("ByteBuffer","foreign.ByteBuffer");
        let scalar = [variable("byte")];
        assert!(native_buffer_operation_plan(&receiver,"put",1,Some(&scalar),None,&facts,&imported).is_none());
        assert!(!matches!(target(&receiver,"put",&scalar,&facts,&imported),
            CallTargetPlan::ExternalFacadeReceiver {ref rust_path,..} if rust_path == "JavaNioByteBuffer::put"));
        imported.insert_static_type_alias("ByteBuffer","java.nio.ByteBuffer");
        assert_eq!(path(&target(&receiver,"put",&scalar,&facts,&imported)),"JavaNioByteBuffer::put");
        imported.insert_local("buffer",crate::parser::parse_type("JavaNioByteBuffer"));
        imported.insert_static_type_alias("ByteBuffer","foreign.ByteBuffer");
        assert_eq!(path(&target(&receiver,"put",&scalar,&facts,&imported)),"JavaNioByteBuffer::put",
            "an unrelated simple import cannot shadow the actual runtime ABI owner");
        let mut source = facts.clone();
        let mut source_row = source.type_capability_overrides.iter().find(|row|row.type_name == "ByteBuffer").unwrap().clone();
        source_row.provenance = FactProvenance::ParsedSource;
        source.type_capability_overrides.push(source_row);
        let mut source_types = TypeEnv::new(); source_types.insert_local("buffer",crate::parser::parse_type("ByteBuffer"));
        assert!(native_buffer_operation_plan(&receiver,"put",1,Some(&args),None,&source,&source_types).is_none());
    }
    #[test]
    fn nested_buffer_argument_types_use_current_effects_and_preserve_expression_structure() {
        let facts=crate::stdlib::rust_stdlib_signature_facts();let lookup=facts.external_lookup_index();
        let mut types=TypeEnv::new();
        types.insert_local("buffer",crate::parser::parse_type("java.nio.ByteBuffer"));
        types.insert_local("chars",crate::parser::parse_type("java.nio.CharBuffer"));
        types.insert_local("list",crate::parser::parse_type("java.util.ArrayList<String>"));
        types.insert_local("backing",crate::parser::parse_type("byte[]"));
        let buffer=variable("buffer");let chars=variable("chars");
        let position=crate::parser::parse_expr("chars.position()");
        assert!(matches!(infer_expr_type(&position,&types),JavaType::Unknown(_)),
            "this regression must exercise the facts-only producer, not a legacy return row");
        for (receiver,runtime,result) in [(&buffer,"JavaNioByteBuffer::get_at",PrimitiveType::Byte),
                                         (&chars,"CharBuffer::get_index",PrimitiveType::Char)] {
            for source in ["0","chars.position()","chars.position() + 0","(int) chars.position()","+chars.position()",
                           "true ? chars.position() : 0", "Math.abs(-1)", "Math.max(0, chars.position())",
                           "Integer.parseInt(\"1\")", "Character.digit('1', 10)",
                           "\"x\".length()", "\"xy\".indexOf(\"y\")", "list.size()"] {
                let args=[crate::parser::parse_expr(source)];let original=args.clone();
                let selected=target(receiver,"get",&args,&facts,&types);
                assert!(matches!(selected,CallTargetPlan::ExternalFacadeReceiver{..}),"{source}: {selected:?}");
                assert_eq!(path(&selected),runtime,"{source}: {selected:?}");
                assert_eq!(external_call_java_return_type_with_args(Some(receiver),"get",&args,&facts,&lookup,&types,None,None),
                    Some(JavaType::Primitive(result)),"{source}");
                assert_eq!(args,original,"logical typing cannot rewrite any original expression");
            }
        }
        for expression in ["backing.clone()", "true ? backing : null"] {
            let args=[crate::parser::parse_expr(expression)];
            assert_eq!(path(&target(&buffer,"get",&args,&facts,&types)),"JavaNioByteBuffer::get_array","{expression}");
            assert_eq!(external_call_java_return_type_with_args(Some(&buffer),"get",&args,&facts,&lookup,&types,None,None),
                Some(crate::parser::parse_type("java.nio.ByteBuffer")));
        }
        // An external generic declaration can retain T in ResolvedCall while
        // its effective receiver substitutes byte[]. Never require guessed
        // return-type equality before applying the existing substitution.
        let mut provider=facts.clone();
        let mut effect=facts.external_api_effect_for_call(Some("java.nio.CharBuffer"),"position",&[]).unwrap().clone();
        effect.receiver_type=Some("foreign.Provider".into());effect.method_name="read".into();
        effect.return_type=Some(crate::parser::parse_type("T"));effect.provenance=FactProvenance::UserOverride;
        provider.external_api_effect_facts.push(effect);
        let mut env=types.clone();env.insert_local("provider",crate::parser::parse_type("foreign.Provider<byte[]>"));
        let mut generic=crate::parser::parse_expr("provider.read()");
        let Expr::Call{resolved,..}=&mut generic else{panic!()};
        *resolved=Some(ResolvedCall{invocation:None,declaring_type:"foreign.Provider".into(),rust_name:"read".into(),
            kind:CallKind::Instance,type_args:vec![],return_type:crate::parser::parse_type("T"),arg_target_types:vec![],arg_coercions:vec![]});
        let generic=[generic];let index=provider.external_lookup_index();
        assert_eq!(path(&target(&buffer,"get",&generic,&provider,&env)),"JavaNioByteBuffer::get_array");
        assert_eq!(external_call_java_return_type_with_args(Some(&buffer),"get",&generic,&provider,&index,&env,None,None),
            Some(crate::parser::parse_type("java.nio.ByteBuffer")));
        let args=[position];let selected=target(&chars,"get",&args,&facts,&types);
        let lowered=crate::call_lowering::apply_call_target_with_facts(&selected,
            Some(crate::rust_ir::RustExpr::Var("actual_receiver".into())),
            vec![crate::rust_ir::RustExpr::Var("completed_index".into())],&facts);
        let emitted=crate::emit::emit_expr(&lowered);
        assert_eq!(emitted.matches("actual_receiver").count(),1,"{emitted}");
        assert_eq!(emitted.matches("completed_index").count(),1,"{emitted}");
        assert!(emitted.contains("get_index")&&!emitted.contains("let _ ="),"{emitted}");
    }

    #[test]
    fn nested_buffer_argument_types_reject_stale_metadata_and_changed_provider_results() {
        let facts=crate::stdlib::rust_stdlib_signature_facts();let mut types=TypeEnv::new();
        types.insert_local("buffer",crate::parser::parse_type("java.nio.ByteBuffer"));
        types.insert_local("chars",crate::parser::parse_type("java.nio.CharBuffer"));
        let buffer=variable("buffer");
        let original=crate::parser::parse_expr("chars.position()");
        let metadata=ResolvedCall{invocation:None,declaring_type:"java.nio.CharBuffer".into(),rust_name:"position".into(),
            kind:CallKind::Instance,type_args:vec![],return_type:JavaType::Primitive(PrimitiveType::Int),
            arg_target_types:vec![],arg_coercions:vec![]};
        let mut genuine=original.clone();let Expr::Call{resolved,..}=&mut genuine else{panic!()};*resolved=Some(metadata.clone());
        assert_eq!(path(&target(&buffer,"get",&[genuine],&facts,&types)),"JavaNioByteBuffer::get_at");
        for axis in 0..5 {
            let mut changed=metadata.clone();match axis {
                0=>changed.declaring_type="foreign.CharBuffer".into(),
                1=>changed.declaring_type="java.nio.Buffer".into(), // inherited owner needs its own future proof
                2=>changed.rust_name="clear".into(),
                3=>changed.kind=CallKind::Static,
                _=>changed.arg_target_types=vec![JavaType::Primitive(PrimitiveType::Int)],
            }
            for wrap in [false,true] {
                let mut value=original.clone();let Expr::Call{resolved,..}=&mut value else{panic!()};*resolved=Some(changed.clone());
                if wrap {value=Expr::Cast{origin:Default::default(),ty:JavaType::Primitive(PrimitiveType::Int),expr:Box::new(value)};}
                let args=[value];let index=facts.external_lookup_index();
                assert!(matches!(target(&buffer,"get",&args,&facts,&types),
                    CallTargetPlan::NativeJavaInstance{method:NativeJavaInstanceMethod::UnsupportedBufferOperation,..}),"axis{axis} wrap{wrap}");
                assert!(external_call_java_return_type_with_args(Some(&buffer),"get",&args,&facts,&index,&types,None,None).is_none());
            }
        }
        for result in [JavaType::Primitive(PrimitiveType::Long),crate::parser::parse_type("foreign.Reference")] {
            let mut provider=facts.clone();let mut effect=facts.external_api_effect_for_call(Some("java.nio.CharBuffer"),"position",&[]).unwrap().clone();
            effect.return_type=Some(result);effect.provenance=FactProvenance::UserOverride;provider.external_api_effect_facts.push(effect);
            let args=[original.clone()];let index=provider.external_lookup_index();
            assert!(matches!(target(&buffer,"get",&args,&provider,&types),
                CallTargetPlan::NativeJavaInstance{method:NativeJavaInstanceMethod::UnsupportedBufferOperation,..}));
            assert!(external_call_java_return_type_with_args(Some(&buffer),"get",&args,&provider,&index,&types,None,None).is_none());
            // Do not recover int by borrowing the old claimed metadata or by
            // applying numeric inference's unknown/reference -> int fallback.
            let binary=Expr::Binary{op:crate::java_ir::BinaryOp::Add,left:Box::new(original.clone()),
                right:Box::new(crate::parser::parse_expr("0"))};
            assert!(matches!(target(&buffer,"get",&[binary],&provider,&types),
                CallTargetPlan::NativeJavaInstance{method:NativeJavaInstanceMethod::UnsupportedBufferOperation,..}));
        }
        // An authoritative incomplete provider must not regain the old
        // native logical schema through either static or instance fallback.
        for(owner,name,arity,expression)in [("java.lang.String","length",0,"\"x\".length()"),("Math","abs",1,"Math.abs(-1)")] {
            let mut provider=facts.clone();let mut effect=facts.external_api_effect_for_call(Some("java.nio.CharBuffer"),"position",&[]).unwrap().clone();
            effect.receiver_type=Some(owner.into());effect.method_name=name.into();effect.arg_count=Some(arity);
            effect.return_type=None;effect.provenance=FactProvenance::UserOverride;provider.external_api_effect_facts.push(effect);
            let args=[crate::parser::parse_expr(expression)];let index=provider.external_lookup_index();
            assert!(matches!(target(&buffer,"get",&args,&provider,&types),
                CallTargetPlan::NativeJavaInstance{method:NativeJavaInstanceMethod::UnsupportedBufferOperation,..}),"{expression}");
            assert!(external_call_java_return_type_with_args(Some(&buffer),"get",&args,&provider,&index,&types,None,None).is_none());
        }
    }

    #[test]
    fn nested_buffer_argument_types_preserve_source_namespace_and_binder_boundaries() {
        let facts=crate::stdlib::rust_stdlib_signature_facts();let buffer=variable("buffer");
        let mut types=TypeEnv::new();types.insert_local("buffer",crate::parser::parse_type("java.nio.ByteBuffer"));
        for owner in ["foreign.CharBuffer","T","CharBuffer"] {
            let mut env=types.clone();env.insert_local("producer",crate::parser::parse_type(owner));
            if owner=="T" {env.insert_type_param_bound("T",crate::parser::parse_type("java.nio.CharBuffer"));}
            if owner=="CharBuffer" {env.insert_static_type_alias("CharBuffer","foreign.CharBuffer");}
            let args=[crate::parser::parse_expr("producer.position()")];let index=facts.external_lookup_index();
            assert!(matches!(target(&buffer,"get",&args,&facts,&env),
                CallTargetPlan::NativeJavaInstance{method:NativeJavaInstanceMethod::UnsupportedBufferOperation,..}),"{owner}");
            assert!(external_call_java_return_type_with_args(Some(&buffer),"get",&args,&facts,&index,&env,None,None).is_none());
        }
        let mut prefix=types.clone();prefix.insert_local("producer",crate::parser::parse_type("java.nio.CharBuffer"));
        prefix.insert_type_param_declaration("java",None);
        let prefix_args=[crate::parser::parse_expr("producer.position()")];
        let prefix_target=target(&buffer,"get",&prefix_args,&facts,&prefix);
        assert!(native_buffer_operation_plan(&buffer,"get",1,Some(&prefix_args),None,&facts,&prefix).is_none(),"{prefix_target:?}");
        assert!(inferred_argument_java_types_with_facts(&prefix_args,&facts,&facts.external_lookup_index(),&prefix,None).is_none());
        assert!(matches!(prefix_target,CallTargetPlan::FallbackReceiver{..}),
            "shadowed outer TYPE keeps ordinary dispatch, never a native ABI/product: {prefix_target:?}");
        let parsed=crate::parser::parse_java_source("class SourceIndex {int position(){return 1;}} class NativeConsumer {byte read(java.nio.ByteBuffer buffer,SourceIndex producer){return buffer.get(producer.position());}}");
        let resolved=crate::resolve::resolve_program_with_source_program_and_facts(&parsed.program,parsed.diagnostics,&parsed.program,&facts);
        assert!(!resolved.diagnostics.has_errors(),"{:?}",resolved.diagnostics);
        let mut source=facts.clone();source.extend_from(crate::resolve::declaration_facts_from_program(&resolved.program));
        let owner=resolved.program.types.iter().find(|ty|ty.name=="NativeConsumer").unwrap();
        let method=owner.members.iter().find_map(|m|if let crate::java_ir::Member::Method(m)=m{Some(m)}else{None}).unwrap();
        let crate::java_ir::Stmt::Return(Some(Expr::Call{args,..}))=&method.body.as_ref().unwrap().statements[0]else{panic!("actual source caller return")};
        let Expr::Call{resolved:Some(selected),..}=&args[0]else{panic!("actual source producer selection")};
        assert_eq!(selected.declaring_type,"SourceIndex");assert_eq!(selected.return_type,JavaType::Primitive(PrimitiveType::Int));
        assert!(selected.invocation_is_consistent());
        let mut env=types.clone();env.insert_local("producer",crate::parser::parse_type("SourceIndex"));
        assert_eq!(path(&target(&buffer,"get",args,&source,&env)),"JavaNioByteBuffer::get_at",
            "an actual SOURCE int-producing operation remains an int, without a builtin producer loan");
        let shadow=crate::parser::parse_java_source("class CharBuffer {String position(){return \"source\";}}");
        let mut source=facts.clone();source.extend_from(crate::resolve::declaration_facts_from_program(&shadow.program));
        let mut env=types.clone();env.insert_local("producer",crate::parser::parse_type("CharBuffer"));
        assert!(matches!(target(&buffer,"get",&[crate::parser::parse_expr("producer.position()")],&source,&env),
            CallTargetPlan::NativeJavaInstance{method:NativeJavaInstanceMethod::UnsupportedBufferOperation,..}));
        for (family,expression) in [("Math","Math.abs(-1)"),("Integer","Integer.parseInt(\"1\")"),("Character","Character.digit('1',10)")] {
            for axis in 0..3 {
                let mut env=types.clone();let mut selected=facts.clone();
                match axis {
                    0=>env.insert_static_type_alias(family,&format!("foreign.{family}")),
                    1=>env.insert_type_param_declaration(family,None),
                    _=>{let parsed=crate::parser::parse_java_source(&format!("class {family} {{}}"));
                        selected.extend_from(crate::resolve::declaration_facts_from_program(&parsed.program));},
                }
                assert!(matches!(target(&buffer,"get",&[crate::parser::parse_expr(expression)],&selected,&env),
                    CallTargetPlan::NativeJavaInstance{method:NativeJavaInstanceMethod::UnsupportedBufferOperation,..}),"{family} axis{axis}");
            }
        }
        let mut env=types.clone();env.insert_local("backing",crate::parser::parse_type("byte[]"));
        let clone=crate::parser::parse_expr("backing.clone()");
        let mut stale=clone.clone();let Expr::Call{resolved,..}=&mut stale else{panic!()};
        *resolved=Some(ResolvedCall{invocation:None,declaring_type:"foreign.SourceArray".into(),rust_name:"clone".into(),kind:CallKind::Instance,
            type_args:vec![],return_type:crate::parser::parse_type("byte[]"),arg_target_types:vec![],arg_coercions:vec![]});
        assert!(matches!(target(&buffer,"get",&[stale],&facts,&env),CallTargetPlan::NativeJavaInstance{method:NativeJavaInstanceMethod::UnsupportedBufferOperation,..}));
        let mut override_facts=facts.clone();let mut effect=facts.external_api_effect_for_call(Some("java.nio.CharBuffer"),"position",&[]).unwrap().clone();
        effect.receiver_type=Some("byte[]".into());effect.method_name="clone".into();effect.return_type=None;effect.provenance=FactProvenance::UserOverride;
        override_facts.external_api_effect_facts.push(effect);
        assert!(matches!(target(&buffer,"get",&[clone],&override_facts,&env),CallTargetPlan::NativeJavaInstance{method:NativeJavaInstanceMethod::UnsupportedBufferOperation,..}));
    }

    #[test]
    fn scalar_buffer_recipe_rejects_foreign_or_stale_resolved_metadata() {
        let facts = crate::stdlib::rust_stdlib_signature_facts();
        let mut types = TypeEnv::new();
        types.insert_local("buffer",crate::parser::parse_type("java.nio.ByteBuffer"));
        types.insert_local("index",JavaType::Primitive(PrimitiveType::Int));
        let receiver = variable("buffer"); let args = [variable("index")];
        let genuine = ResolvedCall {
            invocation:None,declaring_type:"java.nio.ByteBuffer".into(),rust_name:"get".into(),
            kind:CallKind::Instance,type_args:vec![],return_type:JavaType::Primitive(PrimitiveType::Byte),
            arg_target_types:vec![JavaType::Primitive(PrimitiveType::Int)],arg_coercions:vec![],
        };
        let selected = native_buffer_operation_plan(&receiver,"get",1,Some(&args),Some(&genuine),&facts,&types).unwrap();
        assert_eq!(path(&selected),"JavaNioByteBuffer::get_at");
        for axis in 0..4 {
            let mut changed = genuine.clone();
            match axis {
                0 => changed.declaring_type = "foreign.Other".into(),
                1 => changed.declaring_type = "java.nio.CharBuffer".into(),
                2 => changed.rust_name = "put".into(),
                _ => changed.kind = CallKind::Static,
            }
            assert!(matches!(native_buffer_operation_plan(&receiver,"get",1,Some(&args),Some(&changed),&facts,&types),
                Some(CallTargetPlan::NativeJavaInstance {method:NativeJavaInstanceMethod::UnsupportedBufferOperation,..})),"axis{axis}");
        }
        let mut zero = genuine;
        zero.arg_target_types.clear(); zero.declaring_type = "foreign.Other".into();
        assert!(matches!(native_buffer_operation_plan(&receiver,"get",0,Some(&[]),Some(&zero),&facts,&types),
            Some(CallTargetPlan::NativeJavaInstance {method:NativeJavaInstanceMethod::UnsupportedBufferOperation,..})));
    }

}

#[cfg(test)]
mod native_math_random_contracts {
    use super::*;

    #[test]
    fn math_random_requires_the_selected_stock_owner_and_default_backend() {
        let selected = |owner: &str, types: &TypeEnv, facts: &FactSet| {
            matches!(
                plan_native_java_static_owner_call_with_facts(owner, "random", Some(&[]), types, facts),
                Some(CallTargetPlan::NativeJavaStatic {
                    method: NativeJavaStaticMethod::MathRandom,
                }),
            )
        };
        let types = TypeEnv::new();
        let facts = FactSet::default();
        assert!(selected("Math", &types, &facts));
        assert!(selected("java.lang.Math", &types, &facts));
        for owner in ["StrictMath", "java.lang.StrictMath", "FastMath", "vendor.Math"] {
            assert!(!selected(owner, &types, &facts), "{owner}");
        }

        let mut shadowed = TypeEnv::new();
        shadowed.insert_static_type_alias("Math", "vendor.Math");
        shadowed.insert_local("java", JavaType::String);
        assert!(!selected("Math", &shadowed, &facts));
        assert!(!selected("java.lang.Math", &shadowed, &facts));

        let mut overridden = FactSet::default();
        overridden.external_rust_result_facts.push(crate::facts::ExternalRustResultFact {
            receiver_type: Some("java.lang.Math".into()),
            method_name: "random".into(),
            arg_count: Some(0),
            returns_result: true,
            provenance: FactProvenance::UserOverride,
        });
        assert!(!selected("Math", &types, &overridden));
        assert!(!selected("java.lang.Math", &types, &overridden));
        overridden.external_rust_result_facts[0].receiver_type = Some("Math".into());
        assert!(!selected("Math", &types, &overridden));
        assert!(!selected("java.lang.Math", &types, &overridden));
    }
}
