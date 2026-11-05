// Typed factories live with the text runtime. The Object header only stores
// their erased operation result, so its core remains usable without text.
pub fn java_erase_local_sequence_provider<T>(owner: T) -> Box<dyn std::any::Any>
where T: JavaSequenceProvider<JavaLocalCharSequence> + Clone {
    let factory_owner = owner.clone();
    Box::new(JavaErasedValue::from_native_reference(owner).with_sequence_projection(
        JavaErasedSequenceProjection::from_local_factory(move ||
            Ok(Box::new(JavaLocalCharSequence::from_provider(factory_owner.clone()))))))
}
pub fn java_erase_sync_sequence_provider<T>(owner: T) -> JavaSyncErasedReference
where T: JavaSequenceProvider<JavaSyncCharSequence> + Clone + ::std::marker::Send + ::std::marker::Sync {
    let factory_owner = owner.clone();
    JavaSyncErasedReference::from_native_reference(owner).with_sequence_projection(
        JavaSyncErasedProjection::from_factory(move ||
            Ok(Box::new(JavaSyncCharSequence::from_synchronized_provider(factory_owner.clone())) as Box<dyn std::any::Any>)))
}
pub fn java_erase_local_native_sequence<T>(owner: T) -> Box<dyn std::any::Any>
where T: JavaReferenceIdentity + Into<CharSequence> + Clone + std::any::Any {
    let factory_owner = owner.clone();
    Box::new(JavaErasedValue::from_native_reference(owner).with_sequence_projection(
        JavaErasedSequenceProjection::from_local_factory(move ||
            Ok(Box::new(JavaLocalCharSequence::from_native(factory_owner.clone()))))))
}
pub fn java_erase_sync_native_sequence<T>(owner: T) -> JavaSyncErasedReference
where T: JavaReferenceIdentity + Into<CharSequence> + Clone + std::any::Any + ::std::marker::Send + ::std::marker::Sync {
    let factory_owner = owner.clone();
    JavaSyncErasedReference::from_native_reference(owner).with_sequence_projection(
        JavaSyncErasedProjection::from_factory(move ||
            Ok(Box::new(JavaSyncCharSequence::from_native(factory_owner.clone())) as Box<dyn std::any::Any>)))
}

pub fn java_local_sequence_reference_header(view: JavaLocalCharSequence) -> JavaErasedValue {
    if let Some(original) = view.java_sequence_erased_reference() {
        return JavaErasedValue::from_boxed_object(original);
    }
    if let JavaSequenceCarrier::Native(native) = &view {
        if let Some(owner) = native.as_string() { return JavaErasedValue::from_boxed_object(java_erase_local_native_sequence(owner.clone())); }
        if let Some(owner) = native.as_string_builder() { return JavaErasedValue::from_boxed_object(java_erase_local_native_sequence(owner.clone())); }
        if let Some(owner) = native.as_string_buffer() { return JavaErasedValue::from_boxed_object(java_erase_local_native_sequence(owner.clone())); }
        if let Some(owner) = native.as_char_buffer() { return JavaErasedValue::from_boxed_object(java_erase_local_native_sequence(owner.clone())); }
    }
    // External implementing providers may have no typed Object-origin hook.
    // Retain their complete operation view and identity; do not clone payload.
    let identity = view.java_reference_identity() as usize;
    let factory_view = view.clone();
    JavaErasedValue {
        value: JavaErasedStorage::local(view), reference_identity: Some(identity),
        reference_array: JavaReferenceArrayProjection::Absent,
        iterable: JavaErasedIterableProjection::Unknown,
        source_interfaces: JavaSourceInterfaceProjections::default(),
        sequence: JavaErasedSequenceProjection::from_local_factory(move || Ok(Box::new(factory_view.clone()))),
    }
}
pub fn java_sync_sequence_reference_header(view: JavaSyncCharSequence) -> JavaSyncErasedReference {
    if let Some(original) = view.java_sequence_erased_reference() {
        return *original.downcast::<JavaSyncErasedReference>()
            .expect("synchronized sequence provider retains its complete synchronized origin");
    }
    if let JavaSequenceCarrier::Native(native) = &view {
        if let Some(owner) = native.as_string() { return java_erase_sync_native_sequence(owner.clone()); }
        if let Some(owner) = native.as_string_builder() { return java_erase_sync_native_sequence(owner.clone()); }
        if let Some(owner) = native.as_string_buffer() { return java_erase_sync_native_sequence(owner.clone()); }
        if let Some(owner) = native.as_char_buffer() { return java_erase_sync_native_sequence(owner.clone()); }
    }
    let identity = view.java_reference_identity() as usize;
    let factory_view = view.clone();
    JavaSyncErasedReference {
        storage: JavaSyncErasedStorage::new(view), reference_identity: Some(identity),
        reference_array: JavaSyncErasedProjection::Absent,
        iterable: JavaSyncErasedProjection::Unknown,
        source_interfaces: JavaSyncSourceInterfaceProjections::default(),
        sequence: JavaSyncErasedProjection::from_factory(move || Ok(Box::new(factory_view.clone()) as Box<dyn std::any::Any>)),
    }
}
pub fn java_erase_local_sequence_view(view: JavaLocalCharSequence) -> Box<dyn std::any::Any> {
    Box::new(java_local_sequence_reference_header(view))
}
pub fn java_erase_local_sync_sequence_view(view: JavaSyncCharSequence) -> Box<dyn std::any::Any> {
    Box::new(java_sync_sequence_reference_header(view).local_view())
}
pub fn java_erase_sync_sequence_view(view: JavaSyncCharSequence) -> JavaSyncErasedReference {
    java_sync_sequence_reference_header(view)
}

fn java_sequence_class_type_test(class: &str) -> Result<bool, JavaException> {
    if class == "java.lang.String" { return Ok(true); }
    if class.starts_with('[') || matches!(class,
        "java.lang.Object" | "java.lang.Boolean" | "java.lang.Character" |
        "java.lang.Byte" | "java.lang.Short" | "java.lang.Integer" | "java.lang.Long" |
        "java.lang.Float" | "java.lang.Double") { return Ok(false); }
    java_runtime_class_is_assignable("java.lang.CharSequence", class)
}
pub fn java_erased_sequence_type_test_result(value: Option<&dyn std::any::Any>) -> Result<bool, JavaException> {
    let Some(value) = value else { return Ok(false); };
    if let Some(value) = value.downcast_ref::<Box<dyn std::any::Any>>() { return java_erased_sequence_type_test_result(Some(value.as_ref())); }
    if let Some(value) = value.downcast_ref::<JavaSyncErasedReference>() {
        if let Some(result) = value.sequence_projection().type_test() { return Ok(result); }
        return java_erased_sequence_type_test_result(Some(value.as_any()));
    }
    if let Some(value) = value.downcast_ref::<JavaErasedValue>() {
        if let Some(result) = value.sequence_projection().type_test() { return Ok(result); }
        if let Some(class) = java_erased_any_class_known(value) {
            return java_sequence_class_type_test(&class.get_name());
        }
        return java_erased_sequence_type_test_result(Some(value.as_any()));
    }
    if value.is::<JavaLocalCharSequence>() || value.is::<JavaSyncCharSequence>()
        || value.is::<CharSequence>() || value.is::<JavaString>() || value.is::<StringBuilder>()
        || value.is::<StringBuffer>() || value.is::<CharBuffer>() { return Ok(true); }
    if let Some(class) = java_erased_any_class_known(value) { return java_sequence_class_type_test(&class.get_name()); }
    Err(JavaException::new("UnsupportedOperationException", "CharSequence capability is not registered"))
}
fn java_local_sequence_factory_result(value: Box<dyn std::any::Any>) -> Result<JavaLocalCharSequence, JavaException> {
    if let Some(view) = value.downcast_ref::<JavaLocalCharSequence>() { return Ok(view.clone()); }
    if let Some(view) = value.downcast_ref::<JavaSyncCharSequence>() { return Ok(JavaLocalCharSequence::from(view.clone())); }
    Err(JavaException::new("UnsupportedOperationException", "invalid typed CharSequence factory result"))
}
fn java_sync_sequence_factory_result(value: Box<dyn std::any::Any>) -> Result<JavaSyncCharSequence, JavaException> {
    value.downcast::<JavaSyncCharSequence>().map(|view| *view)
        .map_err(|_| JavaException::new("UnsupportedOperationException", "synchronized CharSequence factory did not retain a synchronized view"))
}
pub fn java_erased_sequence_cast_result(value: Option<&dyn std::any::Any>) -> Result<Option<JavaLocalCharSequence>, JavaException> {
    let Some(value) = value else { return Ok(None); };
    if let Some(value) = value.downcast_ref::<Box<dyn std::any::Any>>() { return java_erased_sequence_cast_result(Some(value.as_ref())); }
    if let Some(value) = value.downcast_ref::<JavaSyncErasedReference>() { return java_erased_sequence_cast_result(Some(&value.local_view())); }
    if let Some(value) = value.downcast_ref::<JavaErasedValue>() {
        if let Some(result) = value.sequence_projection().try_cast() { return result.and_then(java_local_sequence_factory_result).map(Some); }
        if let Some(class) = java_erased_any_class_known(value) {
            if !java_sequence_class_type_test(&class.get_name())? { return Err(JavaException::new("ClassCastException", "java.lang.CharSequence")); }
        }
        return java_erased_sequence_cast_result(Some(value.as_any()));
    }
    if let Some(view) = value.downcast_ref::<JavaLocalCharSequence>() { return Ok(Some(view.clone())); }
    if let Some(view) = value.downcast_ref::<JavaSyncCharSequence>() { return Ok(Some(JavaLocalCharSequence::from(view.clone()))); }
    macro_rules! native { ($ty:ty) => { if let Some(value) = value.downcast_ref::<$ty>() { return Ok(Some(JavaLocalCharSequence::from_native(value.clone()))); } }; }
    native!(JavaString); native!(StringBuilder); native!(StringBuffer); native!(CharBuffer); native!(CharSequence);
    if !java_erased_sequence_type_test_result(Some(value))? { return Err(JavaException::new("ClassCastException", "java.lang.CharSequence")); }
    Err(JavaException::new("UnsupportedOperationException", "CharSequence operations are not registered"))
}
pub fn java_sync_erased_sequence_cast_result(value: Option<&dyn std::any::Any>) -> Result<Option<JavaSyncCharSequence>, JavaException> {
    let Some(value) = value else { return Ok(None); };
    if let Some(value) = value.downcast_ref::<Box<dyn std::any::Any>>() { return java_sync_erased_sequence_cast_result(Some(value.as_ref())); }
    if let Some(value) = value.downcast_ref::<JavaErasedValue>() {
        if let Some(original) = value.synchronized_reference() { return java_sync_erased_sequence_cast_result(Some(&original)); }
        return Err(JavaException::new("ClassCastException", "CharSequence requires a synchronized original reference"));
    }
    if let Some(value) = value.downcast_ref::<JavaSyncErasedReference>() {
        if let Some(result) = value.sequence_projection().try_cast("java.lang.CharSequence") { return result.and_then(java_sync_sequence_factory_result).map(Some); }
        // Only known concrete native values inside retained Sync storage may
        // construct a Sync view. No arbitrary Any value gains Send/Sync.
        let value = value.as_any();
        if let Some(view) = value.downcast_ref::<JavaSyncCharSequence>() { return Ok(Some(view.clone())); }
        macro_rules! native { ($ty:ty) => { if let Some(value) = value.downcast_ref::<$ty>() { return Ok(Some(JavaSyncCharSequence::from_native(value.clone()))); } }; }
        native!(JavaString); native!(StringBuilder); native!(StringBuffer); native!(CharBuffer); native!(CharSequence);
        if !java_erased_sequence_type_test_result(Some(value))? { return Err(JavaException::new("ClassCastException", "java.lang.CharSequence")); }
        return Err(JavaException::new("UnsupportedOperationException", "synchronized CharSequence operations are not registered"));
    }
    Err(JavaException::new("ClassCastException", "CharSequence requires a synchronized original reference"))
}
pub fn java_erased_sequence_non_null_cast_result(value: &dyn std::any::Any) -> Result<JavaLocalCharSequence, JavaException> {
    java_erased_sequence_cast_result(Some(value)).map(|view| view.expect("non-null sequence cast"))
}
pub fn java_sync_erased_sequence_non_null_cast_result(value: &dyn std::any::Any) -> Result<JavaSyncCharSequence, JavaException> {
    java_sync_erased_sequence_cast_result(Some(value)).map(|view| view.expect("non-null sequence cast"))
}
