#[path = "common/mod.rs"]
mod common;
#[test]
fn adding_sequence_capability_preserves_plain_runtime_class_tests_and_casts() {
    common::verify_java_fixture_zero_contract(
        "erased_sequence_class_cast", "ErasedSequenceClassCastProbe",
        "tests/fixtures/ErasedSequenceClassCastProbe.java",
        include_str!("fixtures/ErasedSequenceClassCastProbe.java"),
        r#"
trait Value { fn value(self) -> i32; }
impl Value for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> Value for Result<i32, E> { fn value(self) -> i32 { self.unwrap() } }
#[test] fn original_java_plain_runtime_class_contract() {
    assert_eq!(ErasedSequenceClassCastProbe::run().value(), 0);
}
#[test] fn payload_borrows_preserve_complete_headers_and_need_no_payload_clone() {
    let text = JavaString::from("abc");
    let local = JavaErasedValue::from_native_reference(text.clone());
    let synchronized = JavaSyncErasedReference::from_native_reference(text.clone());
    let boxed: Box<dyn std::any::Any> = Box::new(local.clone());
    let nested: Box<dyn std::any::Any> = Box::new(boxed);
    let shared = std::rc::Rc::new(nested);
    for payload in [java_erased_object_downcast_ref::<JavaString, _>(&local),
        java_erased_object_downcast_ref::<JavaString, _>(&synchronized),
        java_erased_object_downcast_ref::<JavaString, _>(&shared)] {
        assert_eq!(payload.unwrap().java_reference_identity(), text.java_reference_identity());
    }
    let loan: &dyn std::any::Any = &synchronized;
    assert!(java_erased_object_downcast_ref::<JavaString, _>(&loan).is_some());
    assert!(std::ptr::eq(java_erased_object_downcast_ref::<JavaErasedValue, _>(&local).unwrap(), &local));
    assert!(std::ptr::eq(java_erased_object_downcast_ref::<JavaSyncErasedReference, _>(&loan).unwrap(), &synchronized));
    assert!(java_erased_object_downcast_ref::<Box<dyn std::any::Any>, _>(&shared).is_some());
    struct Token(std::rc::Rc<()>);
    let token = std::rc::Rc::new(());
    let opaque = JavaErasedValue::new(Token(token.clone()));
    assert!(std::rc::Rc::ptr_eq(&java_erased_object_downcast_ref::<Token, _>(&opaque).unwrap().0, &token));
    assert!(java_erased_object_downcast_ref::<JavaString, _>(&opaque).is_none());
    fn from_nullable_box(value: &Option<Box<dyn std::any::Any>>) -> Option<&JavaString> {
        value.as_ref().and_then(|value| value.java_erased_object_downcast_ref::<JavaString>())
    }
    fn from_nullable_sync(value: &Option<JavaSyncErasedReference>) -> Option<&JavaString> {
        value.as_ref().and_then(|value| value.java_erased_object_downcast_ref::<JavaString>())
    }
    fn from_any_loan(value: Option<&dyn std::any::Any>) -> Option<&JavaString> {
        value.and_then(|value| value.java_erased_object_downcast_ref::<JavaString>())
    }
    let nullable: Option<Box<dyn std::any::Any>> = Some(Box::new(local));
    assert_eq!(from_nullable_box(&nullable).unwrap().java_reference_identity(), text.java_reference_identity());
    assert_eq!(from_nullable_sync(&Some(synchronized.clone())).unwrap().java_reference_identity(), text.java_reference_identity());
    assert_eq!(from_any_loan(Some(&synchronized)).unwrap().java_reference_identity(), text.java_reference_identity());
    assert!(from_nullable_box(&None).is_none());
}
"#,
    );
}
