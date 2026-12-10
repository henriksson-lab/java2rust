pub fn java_native_iterator_object<T: 'static>(iterator: &JavaIterator<T>) -> JavaErasedValue {
    let Some(original) = iterator.original_reference() else {
        return JavaErasedValue::new(iterator.clone());
    };
    let owner = original.retained_owner();
    let identity = original.identity() as usize;
    if let Some(header) = java_erased_reference_header_from_transport(owner.as_ref())
        .or_else(|| java_source_capture_reference(owner.as_ref()))
        .or_else(|| java_erased_known_reference_header(owner.as_ref()))
    {
        assert_eq!(
            header.reference_identity,
            Some(identity),
            "retained Native Iterator Object identity changed"
        );
        return header;
    }
    JavaErasedValue {
        value: JavaErasedStorage::Local(owner.clone()),
        reference_identity: Some(identity),
        reference_array: JavaReferenceArrayProjection::Unknown,
        iterable: JavaErasedIterableProjection::Unknown,
        sequence: JavaErasedSequenceProjection::Unknown,
        source_interfaces: JavaSourceInterfaceProjections::default(),
    }
    .with_java_runtime_class(JavaClass::literal(original.binary()))
}
