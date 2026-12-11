// Concrete original SOURCE object operations layered on the generic
// positive projection map. Kept separate so map-only consumers need no
// Class, logical text or Java exception runtime.

/// Recover an owning SOURCE class view proved by its exact generated factory.
/// A missing factory alone cannot disprove Java class membership.
pub fn java_checked_source_class_view<T, B>(value: &B, target: &'static str) -> Result<T, JavaException>
where
    T: std::any::Any,
    B: JavaErasedObjectBorrow + ?Sized,
{
    if let Some(view) = java_source_interface_projection::<T, B>(value) {
        return Ok(view);
    }

    let actual = java_erased_any_class_known(value.java_erased_object_borrow())
        .expect("unsupported SOURCE class view cast: original class metadata is unavailable");
    match JavaClass::<()>::literal(target).is_assignable_from(&actual) {
        Ok(false) => Err(JavaException::new(
            "ClassCastException",
            format!("cannot cast {} to {target}", actual.get_name()),
        )),
        Ok(true) => panic!("unsupported SOURCE class view cast: owning projection is unavailable"),
        Err(error) => panic!("unsupported SOURCE class view cast: {error:?}"),
    }
}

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
/// A generated, declaration-keyed operation on the original owning header.
/// The operation returns an owned snapshot and cannot leak a storage guard.
pub struct JavaSourceFieldView<Tag, Value> {
    read: std::rc::Rc<dyn Fn() -> Value>,
    declaration: std::marker::PhantomData<fn() -> Tag>,
}

impl<Tag, Value> JavaSourceFieldView<Tag, Value> {
    pub fn from_reader<F: Fn() -> Value + 'static>(read: F) -> Self {
        Self {
            read: std::rc::Rc::new(read),
            declaration: std::marker::PhantomData,
        }
    }

    pub fn read(&self) -> Value {
        (self.read)()
    }
}

/// A missing field facet does not determine Java class membership. This
/// predicate relies on the original runtime Class, even for an empty object
/// or for a subclass without an emitted field view.
pub fn java_original_source_class_matches<B>(
    input: &B,
    target: &'static str,
) -> bool
where
    B: JavaErasedObjectBorrow + ?Sized,
{
    let actual = java_erased_any_class_known(input.java_erased_object_borrow())
        .expect("unsupported SOURCE class check: original class metadata is unavailable");
    JavaClass::<()>::literal(target)
        .is_assignable_from(&actual)
        .unwrap_or_else(|error| panic!("unsupported SOURCE class check: {error:?}"))
}

/// Cast an Object header without rebuilding or invoking it. Null transports
/// through this cast; the enclosing field access still performs its null check.
pub fn java_check_original_source_field_class<B>(
    input: &B,
    target: &'static str,
) -> Result<(), JavaException>
where
    B: JavaErasedObjectBorrow + ?Sized,
{
    if java_original_source_class_matches(input, target) {
        Ok(())
    } else {
        Err(JavaException::new(
            "ClassCastException",
            format!("cannot cast to {target}"),
        ))
    }
}

/// Lowering provides the exact field declaration tag after the original
/// cast. An absent producer is an unsupported capability, not a Java error.
pub fn java_read_original_source_field<Tag: 'static, Value: 'static, B>(
    input: Option<&B>,
) -> Result<Value, JavaException>
where
    B: JavaErasedObjectBorrow + ?Sized,
{
    let input = input.ok_or_else(|| JavaException::new("NullPointerException", "Java null field receiver"))?;
    let field = java_source_interface_projection::<JavaSourceFieldView<Tag, Value>, B>(input)
        .expect("unsupported SOURCE field read: owning declaration projection is unavailable");
    Ok(field.read())
}
