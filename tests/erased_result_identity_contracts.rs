#[path = "common/mod.rs"]
mod common;

#[test]
fn generic_result_erasure_preserves_reference_identity_and_is_idempotent() {
    common::verify_java_fixture_zero_contract(
        "sweep_erased_result_identity",
        "ErasedResultIdentityProbe",
        "tests/corpus/commons-sweep/ErasedResultIdentityProbe.java",
        include_str!("corpus/commons-sweep/ErasedResultIdentityProbe.java"),
        r#"
trait Exit { fn value(self) -> i32; }
impl Exit for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> Exit for Result<i32,E> { fn value(self) -> i32 { self.unwrap() } }
#[test] fn java_semantics() { assert_eq!(ErasedResultIdentityProbe::run().value(), 0); }
#[test] fn erased_generic_result_protocol() {
    fn erase<T: std::any::Any>(value: T) -> JavaErasedValue { JavaErasedValue::new(value) }
    let original = JavaString::from("same");
    let different = JavaString::from("same");
    let first = erase(original.clone());
    let second = erase(original.clone());
    let other = erase(different.clone());
    assert!(java_reference_equals(Some(&first), Some(&original)));
    assert!(java_reference_equals(Some(&first), Some(&second)));
    assert!(!java_reference_equals(Some(&first), Some(&other)));
    let nested = erase(first.clone());
    assert!(java_reference_equals(Some(&nested), Some(&original)));
    let recovered = nested.try_downcast_clone::<JavaString>().unwrap();
    assert!(java_reference_equals(Some(&recovered), Some(&original)));
    assert_eq!(first.try_downcast_clone::<i32>().unwrap_err().class_name(), "ClassCastException");
    assert_eq!(erase(17_i32).try_downcast_clone::<i32>().unwrap(), 17);
}
#[test] fn object_result_erasure_retains_the_payload_type() {
    // Object is already erased by the Java ABI. A producer returning Object
    // must not turn its Rust carrier into a new Java runtime type.
    let original = JavaString::from("object result");
    let boxed: Box<dyn std::any::Any> = Box::new(original.clone());
    let erased = JavaErasedValue::new(boxed);
    let recovered = erased.try_downcast_clone::<JavaString>().unwrap();
    assert!(java_reference_equals(Some(&recovered), Some(&original)));
    assert!(java_reference_equals(Some(&erased), Some(&original)));
    assert_eq!(erased.try_downcast_clone::<i32>().unwrap_err().class_name(), "ClassCastException");

    // Existing erased payloads may carry projections and an opaque reference
    // identity. Preserve that entire carrier when Object forwards it.
    struct NonClone(std::cell::Cell<i32>);
    let retained = JavaErasedValue::new(NonClone(std::cell::Cell::new(7)))
        .with_reference_array_projection(JavaReferenceArrayProjection::Absent)
        .with_iterable_projection(JavaErasedIterableProjection::Absent);
    let inner: Box<dyn std::any::Any> = Box::new(retained.clone());
    let boxed: Box<dyn std::any::Any> = Box::new(inner);
    let forwarded = JavaErasedValue::new(boxed);
    assert!(java_reference_equals(Some(&retained), Some(&forwarded)));
    assert_eq!(forwarded.reference_array_projection().type_test(), Some(false));
    assert_eq!(forwarded.iterable_projection().type_test(), Some(false));
    forwarded.as_any().downcast_ref::<NonClone>().unwrap().0.set(19);
    assert_eq!(retained.as_any().downcast_ref::<NonClone>().unwrap().0.get(), 19);
    // A genuinely non-Clone Object payload can be moved into the shared
    // carrier; erasure must not impose a new Java-level Clone requirement.
    let boxed: Box<dyn std::any::Any> = Box::new(NonClone(std::cell::Cell::new(23)));
    let owned = JavaErasedValue::new(boxed);
    assert_eq!(owned.as_any().downcast_ref::<NonClone>().unwrap().0.get(), 23);
}
"#,
    );
}
