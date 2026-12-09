// Positive compiler-owned source-interface witnesses. This registry never
// interprets a missing entry as Java nonmembership. Keys are the exact owned
// physical interface carrier selected by the compiler, initially nongeneric.
#[derive(Clone, Default)]
pub struct JavaSyncSourceInterfaceProjections {
    factories:
        std::sync::Arc<std::collections::HashMap<std::any::TypeId, std::sync::Arc<dyn std::ops::Fn() -> Box<dyn std::any::Any> + ::std::marker::Send + ::std::marker::Sync>>>,
}
impl std::fmt::Debug for JavaSyncSourceInterfaceProjections {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("JavaSyncSourceInterfaceProjections")
            .field("positive_count", &self.factories.len())
            .finish()
    }
}
impl JavaSyncSourceInterfaceProjections {
    pub fn contains<T: std::any::Any>(&self) -> bool {
        self.factories.contains_key(&std::any::TypeId::of::<T>())
    }
    pub fn with_factory<T, F>(mut self, factory: F) -> Self
    where
        T: std::any::Any,
        F: std::ops::Fn() -> T + ::std::marker::Send + ::std::marker::Sync + 'static,
    {
        let key = std::any::TypeId::of::<T>();
        if !self.factories.contains_key(&key) {
            // Only the captured factory is transferable. Its ephemeral output
            // may be a local Box<dyn Trait>/Rc view created on the querying thread.
            let erased: std::sync::Arc<dyn std::ops::Fn() -> Box<dyn std::any::Any> + ::std::marker::Send + ::std::marker::Sync> =
                std::sync::Arc::new(move || Box::new(factory()));
            std::sync::Arc::make_mut(&mut self.factories).insert(key, erased);
        }
        self
    }
    pub fn project<T: std::any::Any>(&self) -> Option<T> {
        let factory = self.factories.get(&std::any::TypeId::of::<T>())?;
        Some(
            *factory()
                .downcast::<T>()
                .unwrap_or_else(|_| panic!("compiler source-interface projection TypeId mismatch")),
        )
    }
}

#[derive(Clone, Default)]
pub struct JavaSourceInterfaceProjections {
    local:
        std::rc::Rc<std::collections::HashMap<std::any::TypeId, std::rc::Rc<dyn std::ops::Fn() -> Box<dyn std::any::Any>>>>,
    synchronized: JavaSyncSourceInterfaceProjections,
}
impl std::fmt::Debug for JavaSourceInterfaceProjections {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("JavaSourceInterfaceProjections")
            .field("local_positive_count", &self.local.len())
            .field("synchronized", &self.synchronized)
            .finish()
    }
}
impl JavaSourceInterfaceProjections {
    pub fn from_synchronized(synchronized: JavaSyncSourceInterfaceProjections) -> Self {
        Self {
            local: Default::default(),
            synchronized,
        }
    }
    pub fn synchronized(&self) -> Option<JavaSyncSourceInterfaceProjections> {
        // A local witness cannot be inspected for Send/Sync after type erasure,
        // and dropping it to obtain a synchronized header would lose capability.
        self.local.is_empty().then(|| self.synchronized.clone())
    }
    pub fn contains<T: std::any::Any>(&self) -> bool {
        self.local.contains_key(&std::any::TypeId::of::<T>()) || self.synchronized.contains::<T>()
    }
    pub fn with_factory<T, F>(mut self, factory: F) -> Self
    where
        T: std::any::Any,
        F: std::ops::Fn() -> T + 'static,
    {
        let key = std::any::TypeId::of::<T>();
        if !self.contains::<T>() {
            let erased: std::rc::Rc<dyn std::ops::Fn() -> Box<dyn std::any::Any>> =
                std::rc::Rc::new(move || Box::new(factory()));
            std::rc::Rc::make_mut(&mut self.local).insert(key, erased);
        }
        self
    }
    pub fn with_synchronized_factory<T, F>(mut self, factory: F) -> Self
    where
        T: std::any::Any,
        F: std::ops::Fn() -> T + ::std::marker::Send + ::std::marker::Sync + 'static,
    {
        if !self.contains::<T>() {
            self.synchronized = self.synchronized.with_factory(factory);
        }
        self
    }
    pub fn project<T: std::any::Any>(&self) -> Option<T> {
        if let Some(factory) = self.local.get(&std::any::TypeId::of::<T>()) {
            return Some(*factory().downcast::<T>().unwrap_or_else(|_| {
                panic!("compiler source-interface projection TypeId mismatch")
            }));
        }
        self.synchronized.project::<T>()
    }
}

// These helpers follow Rust Object wrappers while retaining complete Java
// headers. They never unwrap an original typed source payload into a new
// Java object or construct a wrapper whose runtime class hides that payload.
fn java_erased_reference_transport_inner(value: &dyn std::any::Any) -> Option<&dyn std::any::Any> {
    if let Some(boxed) = value.downcast_ref::<Box<dyn std::any::Any>>() {
        Some(boxed.as_ref())
    } else if let Some(boxed) = value.downcast_ref::<Box<dyn std::any::Any + ::std::marker::Send + ::std::marker::Sync>>() {
        Some(boxed.as_ref())
    } else if let Some(shared) = value.downcast_ref::<std::rc::Rc<Box<dyn std::any::Any>>>() {
        Some(shared.as_ref().as_ref())
    } else if let Some(shared) = value.downcast_ref::<std::sync::Arc<Box<dyn std::any::Any>>>() {
        Some(shared.as_ref().as_ref())
    } else if let Some(shared) =
        value.downcast_ref::<std::sync::Arc<Box<dyn std::any::Any + ::std::marker::Send + ::std::marker::Sync>>>()
    {
        Some(shared.as_ref().as_ref())
    } else {
        None
    }
}

pub fn java_erased_reference_header_from_transport(
    value: &dyn std::any::Any,
) -> Option<JavaErasedValue> {
    let mut value = value;
    loop {
        if let Some(header) = value.downcast_ref::<JavaErasedValue>() {
            return Some(header.clone());
        }
        if let Some(header) = value.downcast_ref::<JavaSyncErasedReference>() {
            return Some(header.local_view());
        }
        value = java_erased_reference_transport_inner(value)?;
    }
}
pub fn java_sync_erased_reference_header_from_transport(
    value: &dyn std::any::Any,
) -> Option<JavaSyncErasedReference> {
    let mut value = value;
    loop {
        if let Some(header) = value.downcast_ref::<JavaSyncErasedReference>() {
            return Some(header.clone());
        }
        if let Some(header) = value.downcast_ref::<JavaErasedValue>() {
            return header.synchronized_reference();
        }
        value = java_erased_reference_transport_inner(value)?;
    }
}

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

pub fn java_source_interface_projection<T: std::any::Any, B: JavaErasedObjectBorrow + ?Sized>(
    value: &B,
) -> Option<T> {
    let mut value = value.java_erased_object_borrow();
    loop {
        if let Some(header) = value.downcast_ref::<JavaErasedValue>() {
            if let Some(projected) = header.source_interfaces.project::<T>() {
                return Some(projected);
            }
            value = header.as_any();
        } else if let Some(header) = value.downcast_ref::<JavaSyncErasedReference>() {
            if let Some(projected) = header.source_interfaces.project::<T>() {
                return Some(projected);
            }
            value = header.as_any();
        } else {
            value = java_erased_reference_transport_inner(value)?;
        }
    }
}

pub fn java_source_interface_projection_type_test<
    T: std::any::Any,
    B: JavaErasedObjectBorrow + ?Sized,
>(
    value: &B,
) -> Option<bool> {
    let mut value = value.java_erased_object_borrow();
    loop {
        if let Some(header) = value.downcast_ref::<JavaErasedValue>() {
            if header.source_interfaces.contains::<T>() {
                return Some(true);
            }
            value = header.as_any();
        } else if let Some(header) = value.downcast_ref::<JavaSyncErasedReference>() {
            if header.source_interfaces.contains::<T>() {
                return Some(true);
            }
            value = header.as_any();
        } else {
            value = java_erased_reference_transport_inner(value)?;
        }
    }
}

impl JavaErasedValue {
    pub fn with_source_interface_projection<T, F>(mut self, factory: F) -> Self
    where
        T: std::any::Any,
        F: std::ops::Fn() -> T + 'static,
    {
        if java_source_interface_projection_type_test::<T, Self>(&self).is_none() {
            self.source_interfaces = self.source_interfaces.with_factory(factory);
        }
        self
    }
    pub fn with_synchronized_source_interface_projection<T, F>(mut self, factory: F) -> Self
    where
        T: std::any::Any,
        F: std::ops::Fn() -> T + ::std::marker::Send + ::std::marker::Sync + 'static,
    {
        if java_source_interface_projection_type_test::<T, Self>(&self).is_none() {
            self.source_interfaces = self.source_interfaces.with_synchronized_factory(factory);
        }
        self
    }
    pub fn source_interface_projection<T: std::any::Any>(&self) -> Option<T> {
        java_source_interface_projection::<T, Self>(self)
    }
    pub fn has_source_interface_projection<T: std::any::Any>(&self) -> bool {
        java_source_interface_projection_type_test::<T, Self>(self) == Some(true)
    }
}
impl JavaSyncErasedReference {
    pub fn with_source_interface_projection<T, F>(mut self, factory: F) -> Self
    where
        T: std::any::Any,
        F: std::ops::Fn() -> T + ::std::marker::Send + ::std::marker::Sync + 'static,
    {
        if java_source_interface_projection_type_test::<T, Self>(&self).is_none() {
            self.source_interfaces = self.source_interfaces.with_factory(factory);
        }
        self
    }
    pub fn source_interface_projection<T: std::any::Any>(&self) -> Option<T> {
        java_source_interface_projection::<T, Self>(self)
    }
    pub fn has_source_interface_projection<T: std::any::Any>(&self) -> bool {
        java_source_interface_projection_type_test::<T, Self>(self) == Some(true)
    }
}
impl JavaErasedObjectBorrow for Box<dyn std::any::Any + ::std::marker::Send + ::std::marker::Sync> {
    fn java_erased_object_borrow(&self) -> &dyn std::any::Any {
        self
    }
}
impl JavaErasedObjectBorrow for std::sync::Arc<Box<dyn std::any::Any + ::std::marker::Send + ::std::marker::Sync>> {
    fn java_erased_object_borrow(&self) -> &dyn std::any::Any {
        self
    }
}

/// Implemented only by an actual emitted anonymous header factory. The
/// operation inventory, not a nominal type spelling, supplies this witness.
pub trait JavaAnonymousOriginalReference {
    fn java_anonymous_original_reference(&self) -> JavaErasedValue;
}
pub trait JavaSyncAnonymousOriginalReference: ::std::marker::Send + ::std::marker::Sync {
    fn java_sync_anonymous_original_reference(&self) -> JavaSyncErasedReference;
}
