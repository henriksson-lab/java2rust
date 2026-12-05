/// Operations over one original Java reference-array allocation. This local
/// view can retain either an Rc or an Arc owner; it does not change that owner's
/// domain or claim that an erased element is Send.
#[derive(Clone)]
pub struct JavaReferenceArrayView {
    operations: std::rc::Rc<JavaReferenceArrayOperations>,
    synchronized_original: Option<JavaSyncErasedReference>,
}

/// A transferable view retains only the original synchronized allocation and
/// its compiler-owned factories. Local operation closures are reconstructed
/// on the calling thread; they never become part of this stored carrier.
#[derive(Clone)]
pub struct JavaSyncReferenceArrayView {
    original: JavaSyncErasedReference,
    class: &'static str,
    length: i32,
}

impl std::fmt::Debug for JavaSyncReferenceArrayView {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("JavaSyncReferenceArrayView")
            .field("class", &self.class)
            .field("identity", &(self.java_reference_identity() as usize))
            .finish()
    }
}

impl JavaSyncReferenceArrayView {
    pub fn from_local_view(view: &JavaReferenceArrayView) -> Result<Self, JavaException> {
        let original = view.synchronized_original().ok_or_else(|| JavaException::new(
            "ClassCastException", "array lacks synchronized owner evidence".to_string(),
        ))?;
        Self::from_original(original)
    }

    pub fn from_original(original: JavaSyncErasedReference) -> Result<Self, JavaException> {
        let view = java_reference_array_non_null(java_reference_array_cast_result(Some(&original))?)?;
        Ok(Self { original, class: view.runtime_class(), length: view.length() })
    }

    pub fn local_view_result(&self) -> Result<JavaReferenceArrayView, JavaException> {
        java_reference_array_non_null(java_reference_array_cast_result(Some(&self.original))?)
    }

    pub fn original_reference(&self) -> JavaSyncErasedReference {
        self.original.clone()
    }

    pub fn synchronized_original(&self) -> Option<JavaSyncErasedReference> {
        Some(self.original_reference())
    }

    pub fn runtime_class(&self) -> &'static str { self.class }
    pub fn length(&self) -> i32 { self.length }
    pub fn get_result(&self, index: i32) -> Result<Option<Box<dyn std::any::Any>>, JavaException> {
        self.local_view_result()?.get_result(index)
    }
    pub fn set_result(&self, index: i32, value: Option<Box<dyn std::any::Any>>) -> Result<(), JavaException> {
        self.local_view_result()?.set_result(index, value)
    }
    pub fn get_sync_result(&self, index: i32) -> Result<Option<JavaSyncErasedReference>, JavaException> {
        self.local_view_result()?.get_sync_result(index)
    }
    pub fn set_sync_result(&self, index: i32, value: Option<JavaSyncErasedReference>) -> Result<(), JavaException> {
        self.local_view_result()?.set_sync_result(index, value)
    }
    /// Java array clone allocates a fresh typed owner. Clone on this view
    /// itself intentionally remains an alias to the original array.
    pub fn shallow_clone_result(&self) -> Result<Self, JavaException> {
        let copied = self.local_view_result()?.shallow_clone();
        Self::from_local_view(&copied)
    }
}

impl JavaReferenceIdentity for JavaSyncReferenceArrayView {
    fn java_reference_identity(&self) -> *const () { self.original.java_reference_identity() }
}

pub fn java_sync_reference_array_cast_result(
    value: Option<&dyn std::any::Any>,
) -> Result<Option<JavaSyncReferenceArrayView>, JavaException> {
    java_reference_array_cast_result(value)?.as_ref()
        .map(JavaSyncReferenceArrayView::from_local_view).transpose()
}


/// The two operation carriers share Java operations, while retaining distinct
/// physical owner domains. Implementations copy references, never array data.
pub trait JavaReferenceArrayAccess: JavaReferenceIdentity + Clone + 'static {
    fn length(&self) -> i32;
    fn get_result(&self, index: i32) -> Result<Option<Box<dyn std::any::Any>>, JavaException>;
    fn set_result(&self, index: i32, value: Option<Box<dyn std::any::Any>>) -> Result<(), JavaException>;
    fn synchronized_original(&self) -> Option<JavaSyncErasedReference>;
    fn erase_original(self) -> Box<dyn std::any::Any>;
}

impl JavaReferenceArrayAccess for JavaReferenceArrayView {
    fn length(&self) -> i32 { JavaReferenceArrayView::length(self) }
    fn get_result(&self, index: i32) -> Result<Option<Box<dyn std::any::Any>>, JavaException> {
        JavaReferenceArrayView::get_result(self, index)
    }
    fn set_result(&self, index: i32, value: Option<Box<dyn std::any::Any>>) -> Result<(), JavaException> {
        JavaReferenceArrayView::set_result(self, index, value)
    }
    fn synchronized_original(&self) -> Option<JavaSyncErasedReference> {
        JavaReferenceArrayView::synchronized_original(self)
    }
    fn erase_original(self) -> Box<dyn std::any::Any> {
        if let Some(original) = self.synchronized_original() {
            return Box::new(original.local_view());
        }
        Box::new(self.original_reference())
    }
}

impl JavaReferenceArrayAccess for JavaSyncReferenceArrayView {
    fn length(&self) -> i32 { JavaSyncReferenceArrayView::length(self) }
    fn get_result(&self, index: i32) -> Result<Option<Box<dyn std::any::Any>>, JavaException> {
        JavaSyncReferenceArrayView::get_result(self, index)
    }
    fn set_result(&self, index: i32, value: Option<Box<dyn std::any::Any>>) -> Result<(), JavaException> {
        JavaSyncReferenceArrayView::set_result(self, index, value)
    }
    fn synchronized_original(&self) -> Option<JavaSyncErasedReference> {
        JavaSyncReferenceArrayView::synchronized_original(self)
    }
    fn erase_original(self) -> Box<dyn std::any::Any> { Box::new(self.original.local_view()) }
}

pub fn java_reference_array_local_view_result(view: &JavaSyncReferenceArrayView) -> Result<JavaReferenceArrayView, JavaException> {
    view.local_view_result()
}

pub fn java_reference_array_sync_view_result(view: &JavaReferenceArrayView) -> Result<JavaSyncReferenceArrayView, JavaException> {
    JavaSyncReferenceArrayView::from_local_view(view)
}

struct JavaReferenceArrayOperations {
    identity: usize,
    class: &'static str,
    length: Box<dyn std::ops::Fn() -> usize>,
    get: Box<dyn std::ops::Fn(i32) -> Result<Option<Box<dyn std::any::Any>>, JavaException>>,
    set: Box<dyn std::ops::Fn(i32, Option<Box<dyn std::any::Any>>) -> Result<(), JavaException>>,
    shallow_clone: Box<dyn std::ops::Fn() -> JavaReferenceArrayView>,
    original: Box<dyn std::ops::Fn() -> JavaErasedValue>,
}

/// Immutable compiler-owned reference-copy codec. The copy operation is pure
/// header copying, not Java Clone/toString or an arbitrary user callback.
/// Codecs can be shared across fresh owners without retaining an old view.
struct JavaReferenceArrayCodec<T> {
    copy: fn(&T) -> T,
    encode: Box<dyn std::ops::Fn(T) -> Option<Box<dyn std::any::Any>>>,
    decode: Box<dyn std::ops::Fn(Option<Box<dyn std::any::Any>>) -> Result<T, JavaException>>,
}

impl std::fmt::Debug for JavaReferenceArrayView {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("JavaReferenceArrayView")
            .field("class", &self.operations.class)
            .field("identity", &self.operations.identity)
            .finish()
    }
}

impl JavaReferenceIdentity for JavaReferenceArrayView {
    fn java_reference_identity(&self) -> *const () {
        self.operations.identity as *const ()
    }
}

fn java_reference_array_index(index: i32, length: usize) -> Result<usize, JavaException> {
    if index < 0 || index as usize >= length {
        Err(JavaException::new(
            "ArrayIndexOutOfBoundsException",
            index.to_string(),
        ))
    } else {
        Ok(index as usize)
    }
}

fn java_reference_array_class(identity: usize) -> Result<Option<&'static str>, JavaException> {
    let Some(class) = java_array_runtime_class(identity) else {
        return Ok(None);
    };
    let Some(component) = java_runtime_class_component(class) else {
        return Err(JavaException::new(
            "ClassCastException",
            "not an array".to_string(),
        ));
    };
    if java_runtime_class_primitive_code(&component).is_some() {
        return Err(JavaException::new(
            "ClassCastException",
            "primitive array is not Object[]".to_string(),
        ));
    }
    Ok(Some(class))
}

fn java_reference_array_check_store(
    class: &str,
    value: Option<&dyn std::any::Any>,
) -> Result<(), JavaException> {
    if let Some(value) = value {
        let component =
            java_runtime_class_component(class).expect("reference array class evidence");
        // Every non-null Java reference is an Object. Its ancestry need not
        // be registered to prove this positive store check.
        if component == "java.lang.Object" {
            return Ok(());
        }
        let actual = java_erased_any_class(value).get_name();
        if !java_runtime_class_is_assignable(&component, &actual)? {
            return Err(JavaException::new("ArrayStoreException", actual));
        }
    }
    Ok(())
}

impl JavaReferenceArrayView {
    pub fn with_synchronized_original(mut self, original: JavaSyncErasedReference) -> Self {
        self.synchronized_original = Some(original);
        self
    }

    pub fn synchronized_original(&self) -> Option<JavaSyncErasedReference> {
        self.synchronized_original.clone()
    }
    pub fn get_sync_result(&self, index: i32) -> Result<Option<JavaSyncErasedReference>, JavaException> {
        self.get_result(index)?.map(|value| {
            JavaErasedValue::from_boxed_object(value).synchronized_reference()
                .ok_or_else(|| JavaException::new("ClassCastException", "array lacks synchronized element evidence".to_string()))
        }).transpose()
    }

    pub fn set_sync_result(&self, index: i32, value: Option<JavaSyncErasedReference>) -> Result<(), JavaException> {
        self.set_result(index, value.map(|value| Box::new(value) as Box<dyn std::any::Any>))
    }
    pub fn runtime_class(&self) -> &'static str {
        self.operations.class
    }
    pub fn length(&self) -> i32 {
        (self.operations.length)() as i32
    }
    pub fn shallow_clone(&self) -> Self {
        (self.operations.shallow_clone)()
    }
    pub fn original_reference(&self) -> JavaErasedValue {
        if let Some(original) = &self.synchronized_original { return original.local_view(); }
        // The operations retain only the unprojected typed owner factory.
        // Attach the view to this outward copy; never store it back in self.
        (self.operations.original)().with_reference_array_projection(
            JavaReferenceArrayProjection::Present(self.clone()),
        )
    }
    pub fn get_result(&self, index: i32) -> Result<Option<Box<dyn std::any::Any>>, JavaException> {
        (self.operations.get)(index)
    }
    pub fn set_result(
        &self,
        index: i32,
        value: Option<Box<dyn std::any::Any>>,
    ) -> Result<(), JavaException> {
        (self.operations.set)(index, value)
    }

    /// copy is the compiler's Java reference-copy operation, never a Java
    /// callback. It alone runs under the short payload loan. Codecs run after
    /// that loan has ended and may use ordinary checked carrier conversions.
    /// None means missing class evidence, not a failed Java type test.
    pub fn from_local_array<T: 'static, E, D>(
        owner: std::rc::Rc<std::cell::RefCell<Vec<T>>>,
        copy: fn(&T) -> T,
        encode: E,
        decode: D,
    ) -> Result<Option<Self>, JavaException>
    where
        E: std::ops::Fn(T) -> Option<Box<dyn std::any::Any>> + 'static,
        D: std::ops::Fn(Option<Box<dyn std::any::Any>>) -> Result<T, JavaException> + 'static,
    {
        let identity = std::rc::Rc::as_ptr(&owner) as usize;
        let Some(class) = java_reference_array_class(identity)? else {
            return Ok(None);
        };
        let codec = std::rc::Rc::new(JavaReferenceArrayCodec {
            copy, encode: Box::new(encode), decode: Box::new(decode),
        });
        Ok(Some(Self::local_with_class(owner, codec, class)))
    }

    fn local_with_class<T: 'static>(
        owner: std::rc::Rc<std::cell::RefCell<Vec<T>>>,
        codec: std::rc::Rc<JavaReferenceArrayCodec<T>>,
        class: &'static str,
    ) -> Self {
        let identity = std::rc::Rc::as_ptr(&owner) as usize;
        let read = owner.clone();
        let write = owner.clone();
        let copied = owner.clone();
        let original_owner = owner.clone();
        let read_codec = codec.clone();
        let write_codec = codec.clone();
        Self {
            synchronized_original: None,
            operations: std::rc::Rc::new(JavaReferenceArrayOperations {
                identity, class,
                original: Box::new(move || JavaErasedValue::from_unprojected_source_reference(original_owner.clone())),
                length: Box::new(move || owner.borrow().len()),
                get: Box::new(move |index| {
                    let value = {
                        let values = read.borrow();
                        let index = java_reference_array_index(index, values.len())?;
                        (read_codec.copy)(&values[index])
                    };
                    Ok((read_codec.encode)(value))
                }),
                set: Box::new(move |index, value| {
                    java_reference_array_index(index, write.borrow().len())?;
                    java_reference_array_check_store(class, value.as_deref())?;
                    let value = (write_codec.decode)(value)?;
                    let mut values = write.borrow_mut();
                    let index = java_reference_array_index(index, values.len())?;
                    values[index] = value;
                    Ok(())
                }),
                shallow_clone: Box::new(move || {
                    let values = {
                        let values = copied.borrow();
                        values.iter().map(codec.copy).collect::<Vec<T>>()
                    };
                    let fresh = java_register_local_array_class(
                        std::rc::Rc::new(std::cell::RefCell::new(values)), class,
                    );
                    Self::local_with_class(fresh, codec.clone(), class)
                }),
            }),
        }
    }

    /// Local operations over a shared owner do not by themselves certify a
    /// transferable element or original. Keep this existing unbounded API.
    pub fn from_shared_array<T: 'static, E, D>(
        owner: std::sync::Arc<std::sync::Mutex<Vec<T>>>,
        copy: fn(&T) -> T,
        encode: E,
        decode: D,
    ) -> Result<Option<Self>, JavaException>
    where
        E: std::ops::Fn(T) -> Option<Box<dyn std::any::Any>> + 'static,
        D: std::ops::Fn(Option<Box<dyn std::any::Any>>) -> Result<T, JavaException> + 'static,
    {
        let identity = std::sync::Arc::as_ptr(&owner) as usize;
        let Some(class) = java_reference_array_class(identity)? else { return Ok(None); };
        let codec = std::rc::Rc::new(JavaReferenceArrayCodec {
            copy, encode: Box::new(encode), decode: Box::new(decode),
        });
        Ok(Some(Self::shared_with_class(owner, codec, class, None, java_register_local_arc_array_class)))
    }

    /// The selected factory supplies a real synchronized original for the
    /// actual new typed owner. No Local value or codec is promoted to Send.
    pub fn from_sync_array<T: ::std::marker::Send + ::std::marker::Sync + 'static, E, D>(
        owner: std::sync::Arc<std::sync::Mutex<Vec<T>>>,
        copy: fn(&T) -> T,
        encode: E,
        decode: D,
        original: fn(std::sync::Arc<std::sync::Mutex<Vec<T>>>) -> JavaSyncErasedReference,
    ) -> Result<Option<Self>, JavaException>
    where
        E: std::ops::Fn(T) -> Option<Box<dyn std::any::Any>> + 'static,
        D: std::ops::Fn(Option<Box<dyn std::any::Any>>) -> Result<T, JavaException> + 'static,
    {
        let identity = std::sync::Arc::as_ptr(&owner) as usize;
        let Some(class) = java_reference_array_class(identity)? else { return Ok(None); };
        let codec = std::rc::Rc::new(JavaReferenceArrayCodec {
            copy, encode: Box::new(encode), decode: Box::new(decode),
        });
        Ok(Some(Self::shared_with_class(owner, codec, class, Some(original), java_register_sync_array_class)))
    }

    fn shared_with_class<T: 'static>(
        owner: std::sync::Arc<std::sync::Mutex<Vec<T>>>,
        codec: std::rc::Rc<JavaReferenceArrayCodec<T>>,
        class: &'static str,
        original: Option<fn(std::sync::Arc<std::sync::Mutex<Vec<T>>>) -> JavaSyncErasedReference>,
        register: fn(std::sync::Arc<std::sync::Mutex<Vec<T>>>, &str) -> std::sync::Arc<std::sync::Mutex<Vec<T>>>,
    ) -> Self {
        let identity = std::sync::Arc::as_ptr(&owner) as usize;
        let synchronized_original = original.map(|factory| factory(owner.clone()));
        let read = owner.clone();
        let write = owner.clone();
        let copied = owner.clone();
        let original_owner = owner.clone();
        let read_codec = codec.clone();
        let write_codec = codec.clone();
        Self {
            synchronized_original,
            operations: std::rc::Rc::new(JavaReferenceArrayOperations {
                identity, class,
                original: Box::new(move || JavaErasedValue::from_unprojected_source_reference(original_owner.clone())),
                length: Box::new(move || owner.lock().unwrap().len()),
                get: Box::new(move |index| {
                    let value = {
                        let values = read.lock().unwrap();
                        let index = java_reference_array_index(index, values.len())?;
                        (read_codec.copy)(&values[index])
                    };
                    Ok((read_codec.encode)(value))
                }),
                set: Box::new(move |index, value| {
                    java_reference_array_index(index, write.lock().unwrap().len())?;
                    java_reference_array_check_store(class, value.as_deref())?;
                    let value = (write_codec.decode)(value)?;
                    let mut values = write.lock().unwrap();
                    let index = java_reference_array_index(index, values.len())?;
                    values[index] = value;
                    Ok(())
                }),
                shallow_clone: Box::new(move || {
                    let values = {
                        let values = copied.lock().unwrap();
                        values.iter().map(codec.copy).collect::<Vec<T>>()
                    };
                    let fresh = register(
                        std::sync::Arc::new(std::sync::Mutex::new(values)), class,
                    );
                    Self::shared_with_class(fresh, codec.clone(), class, original, register)
                }),
            }),
        }
    }

}

#[derive(Clone, Debug)]
pub enum JavaReferenceArrayProjection {
    Unknown,
    Absent,
    Present(JavaReferenceArrayView),
    Synchronized(JavaSyncErasedProjection<JavaReferenceArrayView>),
}

impl JavaReferenceArrayProjection {
    pub fn type_test(&self) -> Option<bool> {
        match self {
            Self::Unknown => None,
            Self::Absent => Some(false),
            Self::Present(_) => Some(true),
            Self::Synchronized(projection) => projection.type_test(),
        }
    }
    pub fn try_cast(&self) -> Option<Result<JavaReferenceArrayView, JavaException>> {
        match self {
            Self::Unknown => None,
            Self::Absent => Some(Err(JavaException::new(
                "ClassCastException",
                "Object[]".to_string(),
            ))),
            Self::Present(view) => Some(Ok(view.clone())),
            Self::Synchronized(projection) => projection.try_cast("Object[]"),
        }
    }
}

/// A Java cast of null succeeds. Null checking belongs to the subsequent
/// array operation, after evaluation of its index (and simple-store RHS).
pub fn java_reference_array_cast_result(
    value: Option<&dyn std::any::Any>,
) -> Result<Option<JavaReferenceArrayView>, JavaException> {
    let Some(value) = value else {
        return Ok(None);
    };
    if let Some(value) = value.downcast_ref::<Box<dyn std::any::Any>>() {
        return java_reference_array_cast_result(Some(value.as_ref()));
    }
    if let Some(value) = value.downcast_ref::<JavaSyncErasedReference>() {
        return java_reference_array_cast_result(Some(&value.local_view()));
    }
    if let Some(value) = value.downcast_ref::<JavaSyncReferenceArrayView>() {
        return value.local_view_result().map(Some);
    }
    if let Some(value) = value.downcast_ref::<JavaErasedValue>() {
        if let Some(result) = value.reference_array_projection().try_cast() {
            return result.map(Some);
        }
    }
    if let Some(class) = java_erased_any_class_known(value) {
        let component = java_runtime_class_component(&class.get_name());
        if component.is_none()
            || component
                .as_ref()
                .is_some_and(|component| java_runtime_class_primitive_code(component).is_some())
        {
            return Err(JavaException::new(
                "ClassCastException",
                "Object[]".to_string(),
            ));
        }
    }
    Err(JavaException::new(
        "UnsupportedOperationException",
        "reference-array operations are not registered".to_string(),
    ))
}

pub fn java_reference_array_non_null<V>(
    value: Option<V>,
) -> Result<V, JavaException> {
    value.ok_or_else(|| JavaException::new("NullPointerException", "Java null array".to_string()))
}

pub fn java_reference_array_copy_value(
    value: &Option<Box<dyn std::any::Any>>,
) -> Option<Box<dyn std::any::Any>> {
    java_reference_array_copy_erased(value)
}

fn java_reference_array_payload(value: &dyn std::any::Any) -> &dyn std::any::Any {
    if let Some(value) = value.downcast_ref::<JavaSyncErasedReference>() {
        return java_reference_array_payload(value.as_any());
    }
    if let Some(value) = value.downcast_ref::<JavaErasedValue>() {
        java_reference_array_payload(value.as_any())
    } else if let Some(value) = value.downcast_ref::<Box<dyn std::any::Any>>() {
        java_reference_array_payload(value.as_ref())
    } else {
        value
    }
}

fn java_reference_array_encode_typed<T: std::any::Any>(
    value: Option<T>,
) -> Option<Box<dyn std::any::Any>> {
    value.map(|value| Box::new(value) as Box<dyn std::any::Any>)
}

fn java_reference_array_decode_typed<T: Clone + std::any::Any>(
    value: Option<Box<dyn std::any::Any>>,
) -> Result<Option<T>, JavaException> {
    value
        .map(|value| {
            java_reference_array_payload(value.as_ref())
                .downcast_ref::<T>()
                .cloned()
                .ok_or_else(|| {
                    JavaException::new(
                        "ArrayStoreException",
                        "invalid reference-array value carrier".to_string(),
                    )
                })
        })
        .transpose()
}

fn java_reference_array_copy_erased(
    value: &Option<Box<dyn std::any::Any>>,
) -> Option<Box<dyn std::any::Any>> {
    java_clone_optional_erased_object_ref(value)
}

fn java_reference_array_projection(
    view: Result<Option<JavaReferenceArrayView>, JavaException>,
) -> JavaReferenceArrayProjection {
    match view {
        Ok(Some(view)) => JavaReferenceArrayProjection::Present(view),
        Ok(None) => JavaReferenceArrayProjection::Unknown,
        Err(error) => panic!("invalid compiler reference-array capability: {error:?}"),
    }
}

pub fn java_erase_primitive_array_reference<T: JavaReferenceIdentity + std::any::Any>(
    value: T,
) -> Box<dyn std::any::Any> {
    Box::new(
        JavaErasedValue::from_native_reference(value)
            .with_reference_array_projection(JavaReferenceArrayProjection::Absent),
    )
}

pub fn java_erase_sync_primitive_array_reference<
    T: JavaReferenceIdentity + std::any::Any + ::std::marker::Send + ::std::marker::Sync,
>(value: T) -> JavaSyncErasedReference {
    JavaSyncErasedReference::from_native_reference(value)
        .with_reference_array_projection(JavaSyncErasedProjection::Absent)
}

/// Transfer only the original synchronized allocation and compiler factory.
/// Constructing the local operation view does not read or lock the array.
pub fn java_erase_sync_final_reference_array<T: Clone + std::any::Any + ::std::marker::Send + ::std::marker::Sync>(
    owner: std::sync::Arc<std::sync::Mutex<Vec<Option<T>>>>,
) -> JavaSyncErasedReference {
    let retained = owner.clone();
    JavaSyncErasedReference::from_native_reference(owner).with_reference_array_projection(
        JavaSyncErasedProjection::from_factory(move || {
            JavaReferenceArrayView::from_sync_array(
                retained.clone(), Clone::clone,
                |value| value.map(|value| Box::new(JavaSyncErasedReference::new(value)) as Box<dyn std::any::Any>),
                java_reference_array_decode_typed::<T>,
                java_erase_sync_final_reference_array::<T>,
            )?
                .ok_or_else(|| JavaException::new("ClassCastException", "missing array class".to_string()))
        }),
    )
}

pub fn java_erase_sync_object_array(
    owner: std::sync::Arc<std::sync::Mutex<Vec<Option<JavaSyncErasedReference>>>>,
) -> JavaSyncErasedReference {
    let retained = owner.clone();
    JavaSyncErasedReference::from_native_reference(owner).with_reference_array_projection(
        JavaSyncErasedProjection::from_factory(move || {
            JavaReferenceArrayView::from_sync_array(
                retained.clone(), Clone::clone,
                java_reference_array_encode_typed::<JavaSyncErasedReference>,
                |value| value.map(|value| {
                    let erased = JavaErasedValue::from_boxed_object(value);
                    erased.synchronized_reference().ok_or_else(|| JavaException::new(
                        "ArrayStoreException", "local erased value lacks synchronized owner".to_string(),
                    ))
                }).transpose(),
                java_erase_sync_object_array,
            )?
                .ok_or_else(|| JavaException::new("ClassCastException", "missing array class".to_string()))
        }),
    )
}

pub fn java_erase_sync_reference_array_view<V: JavaReferenceArrayAccess>(
    view: V,
) -> Result<JavaSyncErasedReference, JavaException> {
    view.synchronized_original().ok_or_else(|| JavaException::new(
        "ClassCastException", "reference array has no synchronized original owner".to_string(),
    ))
}

/// Typed codec for final reference components. Covariant/source hierarchy
/// components require their normal Java upcast/downcast adapter instead.
pub fn java_erase_local_final_reference_array<T: Clone + std::any::Any>(
    owner: std::rc::Rc<std::cell::RefCell<Vec<Option<T>>>>,
) -> Box<dyn std::any::Any> {
    let projection = java_reference_array_projection(JavaReferenceArrayView::from_local_array(
        owner.clone(),
        Clone::clone,
        java_reference_array_encode_typed::<T>,
        java_reference_array_decode_typed::<T>,
    ));
    Box::new(
        JavaErasedValue::from_native_reference(owner).with_reference_array_projection(projection),
    )
}

pub fn java_erase_shared_final_reference_array<T: Clone + std::any::Any>(
    owner: std::sync::Arc<std::sync::Mutex<Vec<Option<T>>>>,
) -> Box<dyn std::any::Any> {
    let projection = java_reference_array_projection(JavaReferenceArrayView::from_shared_array(
        owner.clone(),
        Clone::clone,
        java_reference_array_encode_typed::<T>,
        java_reference_array_decode_typed::<T>,
    ));
    Box::new(
        JavaErasedValue::from_native_reference(owner).with_reference_array_projection(projection),
    )
}

pub fn java_erase_local_object_array(
    owner: std::rc::Rc<std::cell::RefCell<Vec<Option<Box<dyn std::any::Any>>>>>,
) -> Box<dyn std::any::Any> {
    let projection = java_reference_array_projection(JavaReferenceArrayView::from_local_array(
        owner.clone(),
        java_reference_array_copy_erased,
        |value| value,
        Ok,
    ));
    Box::new(
        JavaErasedValue::from_native_reference(owner).with_reference_array_projection(projection),
    )
}

pub fn java_erase_shared_object_array(
    owner: std::sync::Arc<std::sync::Mutex<Vec<Option<Box<dyn std::any::Any>>>>>,
) -> Box<dyn std::any::Any> {
    let projection = java_reference_array_projection(JavaReferenceArrayView::from_shared_array(
        owner.clone(),
        java_reference_array_copy_erased,
        |value| value,
        Ok,
    ));
    Box::new(
        JavaErasedValue::from_native_reference(owner).with_reference_array_projection(projection),
    )
}

pub fn java_array_runtime_type_test_result(
    value: Option<&dyn std::any::Any>, target: &str,
) -> Result<bool, JavaException> {
    let Some(value) = value else { return Ok(false); };
    let actual = java_erased_any_class_known(value)
        .unwrap_or_else(|| panic!("unsupported native array type test: original runtime Class is unknown"));
    Ok(java_runtime_class_is_assignable(target, &actual.get_name())
        .unwrap_or_else(|error| panic!("unsupported native array type test: incomplete runtime Class ancestry: {error:?}")))
}

pub fn java_erased_array_cast_clone_result<T: Clone + std::any::Any>(
    value: Option<&dyn std::any::Any>, target: &str,
) -> Result<Option<T>, JavaException> {
    let Some(value) = value else { return Ok(None); };
    let actual = java_erased_any_class_known(value)
        .unwrap_or_else(|| panic!("unsupported native array cast: original runtime Class is unknown"));
    let actual = actual.get_name();
    let assignable = java_runtime_class_is_assignable(target, &actual)
        .unwrap_or_else(|error| panic!("unsupported native array cast: incomplete runtime Class ancestry: {error:?}"));
    if !assignable {
        let message = java_implicit_class_cast_message(&actual, target)
            .unwrap_or_else(|error| panic!("unsupported native implicit cast diagnostic: {error:?}"));
        return Err(JavaException::new("ClassCastException", message));
    }
    let payload = java_reference_array_payload(value).downcast_ref::<T>().cloned()
        .unwrap_or_else(|| panic!("native array cast invariant: positive Java subtype has no requested Rust carrier"));
    Ok(Some(payload))
}

pub fn java_reference_array_type_test_result(
    value: Option<&dyn std::any::Any>,
) -> Result<bool, JavaException> {
    let Some(value) = value else {
        return Ok(false);
    };
    if let Some(value) = value.downcast_ref::<Box<dyn std::any::Any>>() {
        return java_reference_array_type_test_result(Some(value.as_ref()));
    }
    if let Some(value) = value.downcast_ref::<JavaSyncErasedReference>() {
        return java_reference_array_type_test_result(Some(&value.local_view()));
    }
    if let Some(value) = value.downcast_ref::<JavaErasedValue>() {
        if let Some(result) = value.reference_array_projection().type_test() {
            return Ok(result);
        }
    }
    if let Some(class) = java_erased_any_class_known(value) {
        return Ok(java_runtime_class_component(&class.get_name())
            .is_some_and(|component| java_runtime_class_primitive_code(&component).is_none()));
    }
    Err(JavaException::new(
        "UnsupportedOperationException",
        "reference-array type evidence is not registered".to_string(),
    ))
}

/// Erasing an operation carrier retains its original array identity/class and
/// the same checked operations; the view's implementation allocation is private.
pub fn java_erase_reference_array_view<V: JavaReferenceArrayAccess>(view: V) -> Box<dyn std::any::Any> {
    view.erase_original()
}
