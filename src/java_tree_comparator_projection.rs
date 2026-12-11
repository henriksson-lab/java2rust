pub(crate) type JavaErasedTreeComparator = std::rc::Rc<
    dyn Fn(Option<&JavaErasedValue>, Option<&JavaErasedValue>) -> Result<i32, JavaException>,
>;

/// The checked argument operation belongs to the original Comparator<C>
/// producer. Its target is the selected Java SAM/bridge domain C.
pub(crate) fn java_tree_comparator_with_erased_projection<T: 'static>(
    comparator: Comparator<T>,
    checked_argument: fn(Option<&JavaErasedValue>) -> Result<T, JavaException>,
) -> Comparator<T> {
    if comparator
        .java_comparator_projection::<JavaErasedTreeComparator>()
        .is_some()
    {
        return comparator;
    }
    // Capture before publishing to avoid a cycle from this operation back to
    // itself. Both headers clone the same JavaLocalCallback allocation.
    let original = comparator.clone();
    let projection: JavaErasedTreeComparator = std::rc::Rc::new(move |left, right| {
        let left = checked_argument(left)?;
        let right = checked_argument(right)?;
        original.compare_result(left, right)
    });
    comparator.with_java_comparator_projection(projection)
}

pub(crate) fn java_tree_retype_comparator<T: 'static, K: 'static>(
    comparator: Comparator<T>,
    checked_argument: fn(Option<&JavaErasedValue>) -> Result<T, JavaException>,
    key_header: fn(&K) -> JavaErasedValue,
) -> Comparator<Option<K>> {
    let source = java_tree_comparator_with_erased_projection(comparator, checked_argument);
    java_tree_retype_projected_comparator(source, key_header)
}

/// Only a proven producer or forwarding receipt may call this entry.
pub(crate) fn java_tree_retype_projected_comparator<T: 'static, K: 'static>(
    source: Comparator<T>,
    key_header: fn(&K) -> JavaErasedValue,
) -> Comparator<Option<K>> {
    let identity = source.java_reference_identity();
    let projection = source
        .java_comparator_projection::<JavaErasedTreeComparator>()
        .expect("checked Comparator producer must publish its erased operation")
        .clone();
    java_tree_typed_comparator(projection, identity, key_header)
}

/// Stock factories have a Comparable/Comparable erased bridge independent of K.
pub(crate) fn java_tree_stock_comparator<K: 'static>(
    reverse: bool,
    key_header: fn(&K) -> JavaErasedValue,
) -> Comparator<Option<K>> {
    let identity = Comparator::<Option<K>>::java_stock_order_identity(reverse);
    let projection: JavaErasedTreeComparator = std::rc::Rc::new(move |left, right| {
        // Java's bridge checks the original left and right in order, even
        // for the reverse singleton. Null passes both interface casts.
        java_check_retained_comparable_argument(left)?;
        java_check_retained_comparable_argument(right)?;
        let (receiver, argument) = if reverse {
            (right, left)
        } else {
            (left, right)
        };
        let receiver = java_prepare_natural_order_receiver(receiver)?;
        java_invoke_prepared_comparable(&receiver, argument)
    });
    java_tree_typed_comparator(projection, identity, key_header)
}

/// A named value can retain a projected callback by cloning the facade.
/// Stock compatibility producers also carry the canonical singleton token.
pub(crate) fn java_tree_admit_stock_comparator<K: 'static>(
    comparator: Option<Comparator<Option<K>>>,
    key_header: fn(&K) -> JavaErasedValue,
) -> Option<Comparator<Option<K>>> {
    comparator.map(|comparator| {
        if comparator
            .java_comparator_projection::<JavaErasedTreeComparator>()
            .is_some()
        {
            return comparator;
        }
        let identity = comparator.java_reference_identity();
        if identity == Comparator::<Option<K>>::java_stock_order_identity(false) {
            java_tree_stock_comparator(false, key_header)
        } else if identity == Comparator::<Option<K>>::java_stock_order_identity(true) {
            java_tree_stock_comparator(true, key_header)
        } else {
            comparator
        }
    })
}

fn java_tree_typed_comparator<K: 'static>(
    projection: JavaErasedTreeComparator,
    identity: *const (),
    key_header: fn(&K) -> JavaErasedValue,
) -> Comparator<Option<K>> {
    let compare = projection.clone();
    Comparator::from_shared_fallible_fn(move |left: Option<K>, right: Option<K>| {
        let left = left.as_ref().map(key_header);
        let right = right.as_ref().map(key_header);
        compare(left.as_ref(), right.as_ref())
    })
    .with_java_reference_identity(identity)
    .with_java_comparator_projection(projection)
}

pub(crate) fn java_tree_comparator_object_argument(
    value: Option<&JavaErasedValue>,
) -> Result<Option<JavaErasedValue>, JavaException> {
    Ok(value.cloned())
}

pub(crate) fn java_tree_comparator_legacy_object_argument(
    value: Option<&JavaErasedValue>,
) -> Result<Option<Box<dyn std::any::Any>>, JavaException> {
    Ok(value.map(|value| Box::new(value.clone()) as Box<dyn std::any::Any>))
}

pub(crate) fn java_tree_comparator_reference_argument<T: Clone + std::any::Any>(
    value: Option<&JavaErasedValue>,
) -> Result<Option<T>, JavaException> {
    value
        .map(|value| {
            java_erased_object_downcast_ref::<T, _>(value)
                .cloned()
                .ok_or_else(|| JavaException::new("ClassCastException", "Comparator argument"))
        })
        .transpose()
}
