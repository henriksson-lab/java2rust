/// Compiler-owned construction of a local operation view. The closure retains
/// a synchronized original owner; it must not invoke Java operations. In
/// particular, building an Iterable view must not call iterator().
pub enum JavaSyncErasedProjection<T> {
    Unknown,
    Absent,
    Present(std::sync::Arc<dyn std::ops::Fn() -> Result<T, JavaException> + ::std::marker::Send + ::std::marker::Sync>),
}
impl<T> Clone for JavaSyncErasedProjection<T> {
    fn clone(&self) -> Self {
        match self {
            Self::Unknown => Self::Unknown,
            Self::Absent => Self::Absent,
            Self::Present(factory) => Self::Present(factory.clone()),
        }
    }
}
impl<T> std::fmt::Debug for JavaSyncErasedProjection<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Unknown => "Unknown",
            Self::Absent => "Absent",
            Self::Present(_) => "Present",
        })
    }
}
impl<T> JavaSyncErasedProjection<T> {
    pub fn from_factory<F>(factory: F) -> Self
    where
        F: std::ops::Fn() -> Result<T, JavaException> + ::std::marker::Send + ::std::marker::Sync + 'static,
    {
        Self::Present(std::sync::Arc::new(factory))
    }
    pub fn type_test(&self) -> Option<bool> {
        match self {
            Self::Unknown => None,
            Self::Absent => Some(false),
            Self::Present(_) => Some(true),
        }
    }
    pub fn try_cast(&self, java_type: &str) -> Option<Result<T, JavaException>> {
        match self {
            Self::Unknown => None,
            Self::Absent => Some(Err(JavaException::new(
                "ClassCastException",
                java_type.to_string(),
            ))),
            Self::Present(factory) => Some(factory()),
        }
    }
}

/// Complete synchronized payload plus lazy local capability views. No Rc,
/// local cursor, or local callback is captured in this transferable carrier.
#[derive(Clone)]
pub struct JavaSyncErasedReference {
    storage: JavaSyncErasedStorage,
    reference_identity: Option<usize>,
    reference_array: JavaSyncErasedProjection<JavaReferenceArrayView>,
    iterable: JavaSyncErasedProjection<JavaErasedIterableView>,
    sequence: JavaSyncErasedProjection<Box<dyn std::any::Any>>,
    source_interfaces: JavaSyncSourceInterfaceProjections,
}
impl JavaSyncErasedReference {
    pub fn new<T: std::any::Any + ::std::marker::Send + ::std::marker::Sync>(value: T) -> Self {
        if let Some(header) = java_sync_erased_reference_header_from_transport(&value as &dyn std::any::Any) { return header; }
        if let Some(existing) = (&value as &dyn std::any::Any).downcast_ref::<Self>() {
            return existing.clone();
        }
        if let Some(view) = (&value as &dyn std::any::Any).downcast_ref::<JavaSyncReferenceArrayView>() {
            return view.original_reference();
        }
        Self::from_storage(JavaSyncErasedStorage::new(value))
    }
    /// Compiler-owned source factory base; never re-enter the source factory
    /// registry. Existing complete synchronized transports retain all facets.
    pub fn from_unprojected_source_reference<T: JavaReferenceIdentity + std::any::Any + ::std::marker::Send + ::std::marker::Sync>(value:T)->Self {
        if let Some(header)=java_sync_erased_reference_header_from_transport(&value as &dyn std::any::Any){return header;}
        if let Some(view)=(&value as &dyn std::any::Any).downcast_ref::<JavaSyncReferenceArrayView>(){return view.original_reference();}
        let reference_identity=Some(value.java_reference_identity() as usize);
        Self {storage:JavaSyncErasedStorage::new(value),reference_identity,reference_array:JavaSyncErasedProjection::Unknown,iterable:JavaSyncErasedProjection::Unknown,sequence:JavaSyncErasedProjection::Unknown,source_interfaces:JavaSyncSourceInterfaceProjections::default()}
    }
    pub fn from_storage(storage: JavaSyncErasedStorage) -> Self {
        if let Some(header) = java_sync_erased_reference_header_from_transport(storage.as_any()) { return header; }
        if let Some(existing) = storage.as_any().downcast_ref::<Self>() {
            return existing.clone();
        }
        if let Some(header) = java_sync_erased_known_reference_header(storage.as_any()) { return header; }
        if let Some(view) = storage.as_any().downcast_ref::<JavaSyncReferenceArrayView>() {
            return view.original_reference();
        }
        let reference_identity =
            java_erased_reference_identity(storage.as_any()).map(|identity| identity as usize);
        Self {
            storage,
            reference_identity,
            reference_array: JavaSyncErasedProjection::Unknown,
            iterable: JavaSyncErasedProjection::Unknown,
            sequence: JavaSyncErasedProjection::Unknown,
            source_interfaces: JavaSyncSourceInterfaceProjections::default(),
        }
    }
    pub fn from_native_reference<T: JavaReferenceIdentity + std::any::Any + ::std::marker::Send + ::std::marker::Sync>(
        value: T,
    ) -> Self {
        if let Some(header) = java_sync_erased_reference_header_from_transport(&value as &dyn std::any::Any) {
            return header;
        }
        let reference_identity = Some(value.java_reference_identity() as usize);
        let mut reference = Self::from_storage(JavaSyncErasedStorage::new(value));
        reference.reference_identity = reference_identity;
        reference
    }
    pub fn with_reference_array_projection(
        mut self,
        projection: JavaSyncErasedProjection<JavaReferenceArrayView>,
    ) -> Self {
        self.reference_array = projection;
        self
    }
    pub fn with_iterable_projection(
        mut self,
        projection: JavaSyncErasedProjection<JavaErasedIterableView>,
    ) -> Self {
        self.iterable = projection;
        self
    }
    pub fn with_sequence_projection(mut self, projection: JavaSyncErasedProjection<Box<dyn std::any::Any>>) -> Self {
        self.sequence = projection;
        self
    }
    pub fn sequence_projection(&self) -> &JavaSyncErasedProjection<Box<dyn std::any::Any>> { &self.sequence }
    pub fn as_any(&self) -> &dyn std::any::Any {
        self.storage.as_any()
    }
    pub fn local_view(&self) -> JavaErasedValue {
        JavaErasedValue {
            value: self.storage.clone().into_local(),
            reference_identity: self.reference_identity,
            reference_array: JavaReferenceArrayProjection::Synchronized(
                self.reference_array.clone(),
            ),
            iterable: JavaErasedIterableProjection::Synchronized(self.iterable.clone()),
            sequence: JavaErasedSequenceProjection::Synchronized(self.sequence.clone()),
            source_interfaces: JavaSourceInterfaceProjections::from_synchronized(self.source_interfaces.clone()),
        }
    }
}
impl JavaReferenceIdentity for JavaSyncErasedReference {
    fn java_reference_identity(&self) -> *const () {
        self.reference_identity.map_or_else(
            || self.storage.identity_ptr(),
            |identity| identity as *const (),
        )
    }
}

impl AsRef<dyn std::any::Any> for JavaSyncErasedReference {
    fn as_ref(&self) -> &(dyn std::any::Any + 'static) {
        // Preserve the header and its lazy capabilities at a local Any loan.
        self
    }
}

impl JavaErasedValue {
    /// Recover only original synchronized storage with transferable capability
    /// factories. A newly supplied local-only view cannot be promoted.
    pub fn synchronized_reference(&self) -> Option<JavaSyncErasedReference> {
        Some(JavaSyncErasedReference {
            storage: self.value.synchronized()?,
            reference_identity: self.reference_identity,
            source_interfaces: self.source_interfaces.synchronized()?,
            reference_array: match &self.reference_array {
                JavaReferenceArrayProjection::Unknown => JavaSyncErasedProjection::Unknown,
                JavaReferenceArrayProjection::Absent => JavaSyncErasedProjection::Absent,
                JavaReferenceArrayProjection::Synchronized(projection) => projection.clone(),
                JavaReferenceArrayProjection::Present(_) => return None,
            },
            sequence: match &self.sequence {
                JavaErasedSequenceProjection::Unknown => JavaSyncErasedProjection::Unknown,
                JavaErasedSequenceProjection::Absent => JavaSyncErasedProjection::Absent,
                JavaErasedSequenceProjection::Synchronized(factory) => factory.clone(),
                JavaErasedSequenceProjection::Local(_) => return None,
            },
            iterable: match &self.iterable {
                JavaErasedIterableProjection::Unknown => JavaSyncErasedProjection::Unknown,
                JavaErasedIterableProjection::Absent => JavaSyncErasedProjection::Absent,
                JavaErasedIterableProjection::Synchronized(projection) => projection.clone(),
                JavaErasedIterableProjection::Present(_) => return None,
            },
        })
    }
}
