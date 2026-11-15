// A complete erased header proves reference identity/copying, not virtual
// equals dispatch. Only a positively selected original operation supplies this
// capability. Missing entries remain Unknown, including older COW aliases.
pub trait JavaCanonicalObjectEquals {
    fn java_canonical_object_equals_result(&self, other: Option<&JavaErasedValue>) -> Result<bool, JavaException>;
}
pub struct JavaObjectEqualsQuery {
    operation: Option<Box<dyn JavaCanonicalObjectEquals>>,
}
impl JavaObjectEqualsQuery {
    pub fn null() -> Self { Self { operation: None } }
    pub fn from_original_operation(operation: Box<dyn JavaCanonicalObjectEquals>) -> Self {
        Self { operation: Some(operation) }
    }
    pub fn try_from_erased(value: Option<&dyn std::any::Any>) -> Option<Self> {
        match value {
            None => Some(Self::null()),
            Some(value) => java_source_interface_projection::<Box<dyn JavaCanonicalObjectEquals>, dyn std::any::Any>(value)
                .map(Self::from_original_operation),
        }
    }
    pub fn matches_result(&self, stored: Option<&JavaErasedValue>) -> Result<bool, JavaException> {
        match &self.operation {
            None => Ok(stored.is_none()),
            // Source overrides must see same-identity and null arguments.
            Some(operation) => operation.java_canonical_object_equals_result(stored),
        }
    }
}

/// A compiler-selected native operation, retaining its original immutable
/// header. Constructing a factory must copy headers only, never run Java code.
pub struct JavaCanonicalObjectEqualsOperation<F>(F);
impl<F> JavaCanonicalObjectEqualsOperation<F>
where F: std::ops::Fn(Option<&JavaErasedValue>) -> Result<bool, JavaException>,
{
    pub fn from_fn(operation: F) -> Self { Self(operation) }
}
impl<F> JavaCanonicalObjectEquals for JavaCanonicalObjectEqualsOperation<F>
where F: std::ops::Fn(Option<&JavaErasedValue>) -> Result<bool, JavaException>,
{
    fn java_canonical_object_equals_result(&self, other: Option<&JavaErasedValue>) -> Result<bool, JavaException> { (self.0)(other) }
}

impl JavaErasedValue {
    pub fn with_java_canonical_object_equals_projection<F>(self, factory: F) -> Self
    where F: std::ops::Fn() -> Box<dyn JavaCanonicalObjectEquals> + 'static,
    {
        self.with_source_interface_projection::<Box<dyn JavaCanonicalObjectEquals>, _>(factory)
    }
    pub fn with_synchronized_java_canonical_object_equals_projection<F>(self, factory: F) -> Self
    where F: std::ops::Fn() -> Box<dyn JavaCanonicalObjectEquals> + ::std::marker::Send + ::std::marker::Sync + 'static,
    {
        self.with_synchronized_source_interface_projection::<Box<dyn JavaCanonicalObjectEquals>, _>(factory)
    }
}
impl JavaSyncErasedReference {
    pub fn with_java_canonical_object_equals_projection<F>(self, factory: F) -> Self
    where F: std::ops::Fn() -> Box<dyn JavaCanonicalObjectEquals> + ::std::marker::Send + ::std::marker::Sync + 'static,
    {
        self.with_source_interface_projection::<Box<dyn JavaCanonicalObjectEquals>, _>(factory)
    }
}
