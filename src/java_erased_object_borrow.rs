/// Borrow an erased Java reference without imposing a `'static` lifetime on
/// the borrow itself. The complete header remains available to capability
/// consumers; ordinary class casts may inspect its original payload.
pub trait JavaErasedObjectBorrow {
    fn java_erased_object_borrow(&self) -> &dyn std::any::Any;

    fn java_erased_object_downcast_ref<T: std::any::Any>(&self) -> Option<&T> {
        java_erased_object_downcast_ref::<T, Self>(self)
    }
}

impl JavaErasedObjectBorrow for dyn std::any::Any {
    fn java_erased_object_borrow(&self) -> &dyn std::any::Any { self }
}
impl JavaErasedObjectBorrow for dyn std::any::Any + Send + Sync {
    fn java_erased_object_borrow(&self) -> &dyn std::any::Any { self }
}
impl JavaErasedObjectBorrow for Box<dyn std::any::Any> {
    fn java_erased_object_borrow(&self) -> &dyn std::any::Any { self }
}
impl JavaErasedObjectBorrow for JavaErasedValue {
    fn java_erased_object_borrow(&self) -> &dyn std::any::Any { self }
}
impl JavaErasedObjectBorrow for JavaSyncErasedReference {
    fn java_erased_object_borrow(&self) -> &dyn std::any::Any { self }
}
impl JavaErasedObjectBorrow for std::rc::Rc<Box<dyn std::any::Any>> {
    fn java_erased_object_borrow(&self) -> &dyn std::any::Any { self }
}
impl JavaErasedObjectBorrow for std::sync::Arc<Box<dyn std::any::Any>> {
    fn java_erased_object_borrow(&self) -> &dyn std::any::Any { self }
}
impl<T: JavaErasedObjectBorrow + ?Sized> JavaErasedObjectBorrow for &T {
    fn java_erased_object_borrow(&self) -> &dyn std::any::Any {
        (**self).java_erased_object_borrow()
    }
}
impl<T: JavaErasedObjectBorrow + ?Sized> JavaErasedObjectBorrow for &mut T {
    fn java_erased_object_borrow(&self) -> &dyn std::any::Any {
        (**self).java_erased_object_borrow()
    }
}

pub fn java_erased_object_downcast_ref<T: std::any::Any, B: JavaErasedObjectBorrow + ?Sized>(
    value: &B,
) -> Option<&T> {
    let mut value = value.java_erased_object_borrow();
    loop {
        // A physical Object/header target must retain the whole carrier.
        // Inspect it before following wrappers to the Java class payload.
        if let Some(target) = value.downcast_ref::<T>() { return Some(target); }
        if let Some(header) = value.downcast_ref::<JavaErasedValue>() {
            value = header.as_any();
        } else if let Some(header) = value.downcast_ref::<JavaSyncErasedReference>() {
            value = header.as_any();
        } else if let Some(boxed) = value.downcast_ref::<Box<dyn std::any::Any>>() {
            value = boxed.as_ref();
        } else if let Some(shared) = value.downcast_ref::<std::rc::Rc<Box<dyn std::any::Any>>>() {
            value = shared.as_ref().as_ref();
        } else if let Some(shared) = value.downcast_ref::<std::sync::Arc<Box<dyn std::any::Any>>>() {
            value = shared.as_ref().as_ref();
        } else {
            return None;
        }
    }
}
