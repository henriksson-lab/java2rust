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
impl JavaErasedObjectBorrow for dyn std::any::Any + ::std::marker::Send + ::std::marker::Sync {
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
impl JavaErasedObjectBorrow for JavaLocalNumber {
    fn java_erased_object_borrow(&self) -> &dyn std::any::Any { self }
}
impl JavaErasedObjectBorrow for JavaSyncNumber {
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
        } else if let Some(number) = value.downcast_ref::<JavaLocalNumber>() {
            value = number.number_original_reference_borrow();
        } else if let Some(number) = value.downcast_ref::<JavaSyncNumber>() {
            value = number.number_original_reference_borrow();
        } else {
            value = java_erased_reference_transport_inner(value)?;
        }
    }
}

/// A Number view is an owned projection of the original reference, and need
/// not itself be stored as the erased Rust payload. Missing projection proof
/// is distinct from a certified Java nonmember.
pub fn java_checked_number_reference_cast<N: Clone + std::any::Any, B: JavaErasedObjectBorrow + ?Sized>(value: &B) -> Result<N, JavaException> {
    if let Some(number) = java_erased_object_downcast_ref::<N, B>(value) {
        return Ok(number.clone());
    }
    match java_managed_number_projection::<N>(value.java_erased_object_borrow()) {
        JavaNumberProjection::Number(number) => Ok(number),
        JavaNumberProjection::CertifiedNonNumber => Err(JavaException::new("ClassCastException", "invalid Java Number cast")),
        JavaNumberProjection::Unknown(reason) => {
            if reason == JavaNumberProjectionUnknown::Unregistered {
                if let Some(class) = java_erased_any_class_known(value.java_erased_object_borrow()) {
                    if !java_runtime_class_is_assignable("java.lang.Number", &class.get_name())? {
                        return Err(JavaException::new("ClassCastException", "invalid Java Number cast"));
                    }
                }
            }
            Err(JavaException::new("UnsupportedOperationException", format!("Java Number cast has no original reference projection: {reason:?}")))
        }
    }
}
fn java_known_number_membership(value: &dyn std::any::Any) -> Option<bool> {
    let class = java_erased_any_class_known(value)?;
    let name = class.get_name();
    if matches!(
        name.as_str(),
        "java.lang.String" | "java.lang.Boolean" | "java.lang.Character"
    ) {
        return Some(false);
    }
    java_runtime_class_is_assignable("java.lang.Number", &name).ok()
}

fn java_project_generic_number(value: &dyn std::any::Any) -> JavaNumberProjection<JavaLocalNumber> {
    let projected = java_managed_number_projection::<JavaLocalNumber>(value);
    if !matches!(
        projected,
        JavaNumberProjection::Unknown(JavaNumberProjectionUnknown::Unregistered)
    ) {
        return projected;
    }

    if let Some(number) = java_compiled_source_number_projection(value) {
        return JavaNumberProjection::Number(number);
    }

    // Builtin canonical headers are independently owned reference evidence.
    // Clone the original wrapper; an unboxed scalar would fabricate identity.
    macro_rules! canonical {
        ($($ty:ty),+ $(,)?) => {
            $(
                if let Some(header) = java_erased_object_downcast_ref::<$ty, _>(value) {
                    return JavaNumberProjection::Number(JavaLocalNumber::from(header.clone()));
                }
            )+
        };
    }
    canonical!(
        JavaLocalNumber,
        JavaSyncNumber,
        JavaBoxedNumber,
        JavaBoxedByte,
        JavaBoxedShort,
        JavaBoxedInteger,
        JavaBoxedLong,
        JavaBoxedFloat,
        JavaBoxedDouble,
    );
    if java_known_number_membership(value) == Some(false) {
        JavaNumberProjection::CertifiedNonNumber
    } else {
        projected
    }
}

pub fn java_native_generic_number_instanceof(value: Option<&dyn std::any::Any>) -> bool {
    let Some(value) = value else { return false };
    match java_project_generic_number(value) {
        JavaNumberProjection::Number(_) => true,
        JavaNumberProjection::CertifiedNonNumber => false,
        JavaNumberProjection::Unknown(JavaNumberProjectionUnknown::Unregistered) => {
            java_known_number_membership(value)
                .expect("unsupported Native Number membership: original class ancestry unavailable")
        }
        JavaNumberProjection::Unknown(reason) => {
            panic!("unsupported Native Number membership: {reason:?}")
        }
    }
}

/// Keep null through the cast. The subsequent virtual call is the NPE site.
pub fn java_native_generic_number_cast(
    value: Option<&dyn std::any::Any>,
) -> Result<Option<JavaLocalNumber>, JavaException> {
    let Some(value) = value else { return Ok(None) };
    match java_project_generic_number(value) {
        JavaNumberProjection::Number(number) => Ok(Some(number)),
        JavaNumberProjection::CertifiedNonNumber => Err(JavaException::new(
            "ClassCastException",
            "invalid Java Number cast",
        )),
        JavaNumberProjection::Unknown(reason) => {
            panic!("unsupported Native Number cast: original executable projection unavailable: {reason:?}")
        }
    }
}
