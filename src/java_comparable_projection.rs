/// Original erased entry of the selected Java Comparable implementation.
/// The caller performs the interface cast before evaluating its right operand.
pub trait JavaCanonicalComparable {
    fn java_compare_to_object(&self, right: Option<&JavaErasedValue>)
    -> Result<i32, JavaException>;
}

/// Exact Comparable<C> on the original runtime class C, as required by HashMap.
pub struct JavaHashMapComparableClass;

pub struct JavaCanonicalComparableOperation<F>(F);

impl<F> JavaCanonicalComparableOperation<F>
where
    F: Fn(Option<&JavaErasedValue>) -> Result<i32, JavaException>,
{
    pub fn from_fn(operation: F) -> Self {
        Self(operation)
    }
}

impl<F> JavaCanonicalComparable for JavaCanonicalComparableOperation<F>
where
    F: Fn(Option<&JavaErasedValue>) -> Result<i32, JavaException>,
{
    fn java_compare_to_object(
        &self,
        right: Option<&JavaErasedValue>,
    ) -> Result<i32, JavaException> {
        (self.0)(right)
    }
}

impl JavaErasedValue {
    pub fn with_java_canonical_comparable_projection<F>(self, factory: F) -> Self
    where
        F: Fn() -> Box<dyn JavaCanonicalComparable> + 'static,
    {
        self.with_source_interface_projection::<Box<dyn JavaCanonicalComparable>, _>(factory)
    }

    pub fn with_hash_map_comparable_class(self) -> Self {
        self.with_source_interface_projection::<JavaHashMapComparableClass, _>(|| JavaHashMapComparableClass)
    }
}

/// Recover the exact final-class argument of an authenticated erased bridge.
/// A null argument is passed through to the source implementation.
pub fn java_source_comparable_argument<T: Clone + std::any::Any>(
    right: Option<&JavaErasedValue>,
    expected: &'static str,
) -> Result<Option<T>, JavaException> {
    let Some(right) = right else {
        return Ok(None);
    };
    let actual = java_erased_any_class_known(right)
        .expect("unsupported Comparable bridge: missing original argument class");
    let target = JavaClass::<()>::literal(expected);
    if !target.is_assignable_from(&actual)
        .expect("unsupported Comparable bridge: missing original class relation")
    {
        return Err(JavaException::new(
            "ClassCastException",
            format!("{} cannot be cast to {}", actual.get_name(), target.get_name()),
        ));
    }
    let original = java_erased_object_downcast_ref::<T, _>(right)
        .expect("unsupported Comparable bridge: missing owning source argument");
    Ok(Some(original.clone()))
}
