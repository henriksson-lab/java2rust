// Payload domain is selected while the original typed value is available.
// Local erasure cannot recover Send/Sync from a runtime type tag afterwards.
#[derive(Clone)]
pub enum JavaErasedStorage {
    Local(std::rc::Rc<dyn std::any::Any>),
    Synchronized(JavaSyncErasedStorage),
}

#[derive(Clone)]
pub struct JavaSyncErasedStorage {
    value: std::sync::Arc<dyn std::any::Any + ::std::marker::Send + ::std::marker::Sync>,
}

impl JavaSyncErasedStorage {
    pub fn new<T: std::any::Any + ::std::marker::Send + ::std::marker::Sync>(value: T) -> Self {
        Self {
            value: std::sync::Arc::new(value),
        }
    }
    pub fn from_boxed(value: Box<dyn std::any::Any + ::std::marker::Send + ::std::marker::Sync>) -> Self {
        Self {
            value: std::sync::Arc::from(value),
        }
    }
    pub fn as_any(&self) -> &dyn std::any::Any {
        self.value.as_ref()
    }
    pub fn identity_ptr(&self) -> *const () {
        std::sync::Arc::as_ptr(&self.value) as *const ()
    }
    pub fn into_local(self) -> JavaErasedStorage {
        JavaErasedStorage::Synchronized(self)
    }
}

impl JavaErasedStorage {
    pub fn local<T: std::any::Any>(value: T) -> Self {
        Self::Local(std::rc::Rc::new(value))
    }
    pub fn from_boxed_local(value: Box<dyn std::any::Any>) -> Self {
        Self::Local(std::rc::Rc::from(value))
    }
    pub fn as_any(&self) -> &dyn std::any::Any {
        match self {
            Self::Local(value) => value.as_ref(),
            Self::Synchronized(value) => value.as_any(),
        }
    }
    pub fn get_mut(&mut self) -> Option<&mut dyn std::any::Any> {
        match self {
            Self::Local(value) => std::rc::Rc::get_mut(value),
            Self::Synchronized(value) => std::sync::Arc::get_mut(&mut value.value)
                .map(|value| value as &mut dyn std::any::Any),
        }
    }
    pub fn identity_ptr(&self) -> *const () {
        match self {
            Self::Local(value) => std::rc::Rc::as_ptr(value) as *const (),
            Self::Synchronized(value) => value.identity_ptr(),
        }
    }
    /// Only already-synchronized storage can produce this typed capability.
    /// This operation neither upgrades local storage nor clones a payload.
    pub fn synchronized(&self) -> Option<JavaSyncErasedStorage> {
        match self {
            Self::Synchronized(value) => Some(value.clone()),
            Self::Local(_) => None,
        }
    }
}
