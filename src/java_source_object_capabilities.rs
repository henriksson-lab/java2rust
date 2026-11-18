// Concrete original SOURCE object operations layered on the generic
// positive projection map. Kept separate so map-only consumers need no
// Class, logical text or Java exception runtime.
/// A positive runtime Class witness attached by the actual SOURCE birth.
/// The wrapper prevents an arbitrary JavaClass payload from impersonating it.
struct JavaCanonicalRuntimeClass(JavaClass<()>);

/// Checked Java Object.toString remains nullable until a display consumer.
/// It is independent of Rust Display and never invokes a SAM implicitly.
pub trait JavaCanonicalObjectString {
    fn java_canonical_object_string_result(&self) -> Result<Option<JavaLogicalString>, JavaException>;
}
pub struct JavaCanonicalObjectStringOperation<F>(F);
impl<F: Fn() -> Result<Option<JavaLogicalString>, JavaException>> JavaCanonicalObjectStringOperation<F> {
    pub fn from_fn(operation: F) -> Self { Self(operation) }
}
impl<F: Fn() -> Result<Option<JavaLogicalString>, JavaException>> JavaCanonicalObjectString
    for JavaCanonicalObjectStringOperation<F>
{
    fn java_canonical_object_string_result(&self) -> Result<Option<JavaLogicalString>, JavaException> {
        (self.0)()
    }
}

/// Only callers holding the actual Class and selected virtual hash operation
/// may construct Object's inherited implementation. Hash effects happen at
/// invocation, not while an original reference or operation view is attached.
pub fn java_default_object_string_result<H>(class: &JavaClass<()>, hash: H)
    -> Result<Option<JavaLogicalString>, JavaException>
where H: FnOnce() -> Result<i32, JavaException>,
{
    let name = class.get_name();
    let hash = hash()?;
    Ok(Some(format!("{name}@{:x}", hash as u32).into()))
}

impl JavaErasedValue {
    pub fn with_java_runtime_class(self, class: JavaClass<()>) -> Self {
        // Class metadata has no owner state and is intrinsically transferable.
        // This does not upgrade the original payload's allocation domain.
        self.with_synchronized_source_interface_projection::<JavaCanonicalRuntimeClass, _>(
            move || JavaCanonicalRuntimeClass(class.clone()))
    }
    pub fn java_runtime_class(&self) -> Option<JavaClass<()>> {
        self.source_interface_projection::<JavaCanonicalRuntimeClass>().map(|value| value.0)
    }
    pub fn with_java_canonical_object_string_projection<F>(self, factory: F) -> Self
    where F: Fn() -> Box<dyn JavaCanonicalObjectString> + 'static,
    {
        self.with_source_interface_projection::<Box<dyn JavaCanonicalObjectString>, _>(factory)
    }
    pub fn with_synchronized_java_canonical_object_string_projection<F>(self, factory: F) -> Self
    where F: Fn() -> Box<dyn JavaCanonicalObjectString> + Send + Sync + 'static,
    {
        self.with_synchronized_source_interface_projection::<Box<dyn JavaCanonicalObjectString>, _>(factory)
    }
}
impl JavaSyncErasedReference {
    pub fn with_java_runtime_class(self, class: JavaClass<()>) -> Self {
        self.with_source_interface_projection::<JavaCanonicalRuntimeClass, _>(
            move || JavaCanonicalRuntimeClass(class.clone()))
    }
    pub fn java_runtime_class(&self) -> Option<JavaClass<()>> {
        self.source_interface_projection::<JavaCanonicalRuntimeClass>().map(|value| value.0)
    }
    pub fn with_java_canonical_object_string_projection<F>(self, factory: F) -> Self
    where F: Fn() -> Box<dyn JavaCanonicalObjectString> + Send + Sync + 'static,
    {
        self.with_source_interface_projection::<Box<dyn JavaCanonicalObjectString>, _>(factory)
    }
}
