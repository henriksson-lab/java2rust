// Original checked Object.hashCode dispatch is independent of erased payload
// membership, Rust Hash, and the existence of a complete reference header.
pub trait JavaCanonicalObjectHash {
    fn java_canonical_object_hash_result(&self) -> Result<i32, JavaException>;
}

pub struct JavaObjectHashQuery {
    operation: Option<Box<dyn JavaCanonicalObjectHash>>,
}
impl JavaObjectHashQuery {
    pub fn from_original_operation(operation: Box<dyn JavaCanonicalObjectHash>) -> Self {
        Self { operation: Some(operation) }
    }
    pub fn try_from_erased(value: Option<&dyn std::any::Any>) -> Option<Self> {
        match value {
            None => Some(Self { operation: None }),
            Some(value) => java_source_interface_projection::<Box<dyn JavaCanonicalObjectHash>, dyn std::any::Any>(value)
                .map(|operation| Self { operation: Some(operation) }),
        }
    }
    // Generic null hashing is zero; null-forbidding containers must enforce
    // their own operation's null policy before requesting this generic view.
    pub fn hash_result(&self) -> Result<i32, JavaException> {
        self.operation.as_ref().map_or(Ok(0), |operation| operation.java_canonical_object_hash_result())
    }
}

pub struct JavaCanonicalObjectHashOperation<F>(F);
impl<F: Fn() -> Result<i32, JavaException>> JavaCanonicalObjectHashOperation<F> {
    pub fn from_fn(operation: F) -> Self { Self(operation) }
}
impl<F: Fn() -> Result<i32, JavaException>> JavaCanonicalObjectHash for JavaCanonicalObjectHashOperation<F> {
    fn java_canonical_object_hash_result(&self) -> Result<i32, JavaException> { (self.0)() }
}

impl JavaErasedValue {
    pub fn with_java_canonical_object_hash_projection<F>(self, factory: F) -> Self
    where F: Fn() -> Box<dyn JavaCanonicalObjectHash> + 'static,
    {
        self.with_source_interface_projection::<Box<dyn JavaCanonicalObjectHash>, _>(factory)
    }
    pub fn with_synchronized_java_canonical_object_hash_projection<F>(self, factory: F) -> Self
    where F: Fn() -> Box<dyn JavaCanonicalObjectHash> + Send + Sync + 'static,
    {
        self.with_synchronized_source_interface_projection::<Box<dyn JavaCanonicalObjectHash>, _>(factory)
    }
}
impl JavaSyncErasedReference {
    pub fn with_java_canonical_object_hash_projection<F>(self, factory: F) -> Self
    where F: Fn() -> Box<dyn JavaCanonicalObjectHash> + Send + Sync + 'static,
    {
        self.with_source_interface_projection::<Box<dyn JavaCanonicalObjectHash>, _>(factory)
    }
}
