#[path = "common/mod.rs"]
mod common;

#[test]
fn erased_sequences_keep_original_identity_live_state_callbacks_and_domains() {
    std::thread::Builder::new().stack_size(12 * 1024 * 1024).spawn(|| {
        common::verify_java_fixture_zero_contract(
            "erased_sequence_cast", "ErasedSequenceCastProbe",
            "tests/fixtures/ErasedSequenceCastProbe.java",
            include_str!("fixtures/ErasedSequenceCastProbe.java"),
            r#"
trait Value { fn value(self) -> i32; }
impl Value for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> Value for Result<i32, E> { fn value(self) -> i32 { self.unwrap() } }
#[test] fn original_java_sequence_cast_identity_and_callbacks() {
    assert_eq!(ErasedSequenceCastProbe::run().value(), 0);
}
#[test] fn opaque_local_token_needs_no_clone_default_or_send_and_keeps_header_capability() {
    struct Token(std::rc::Rc<()>);
    let owner = std::sync::Arc::new(std::sync::Mutex::new(
        ErasedSequenceCastProbe_Sequence::new(Token(std::rc::Rc::new(())), JavaString::from("abc")).unwrap()));
    let view = ErasedSequenceCastProbe::local_cast(owner.clone()).unwrap();
    assert_eq!(view.java_reference_identity(), owner.java_reference_identity());
    let original = JavaErasedValue::new(view.clone());
    let aliases = [JavaErasedValue::new(original.clone()),
        JavaErasedValue::from_native_reference(original.clone()),
        JavaErasedValue::from_boxed_object(Box::new(original.clone()))];
    for header in aliases {
        assert!(java_erased_sequence_type_test_result(Some(&header)).unwrap());
        let cast = java_erased_sequence_cast_result(Some(&header)).unwrap().unwrap();
        assert_eq!(cast.java_reference_identity(), owner.java_reference_identity());
        assert!(header.synchronized_reference().is_none());
        assert_eq!(java_sync_erased_sequence_cast_result(Some(&header)).unwrap_err().class_name(), "ClassCastException");
    }
    assert_eq!(owner.lock().unwrap().reads, 0);
    assert_eq!(owner.lock().unwrap().slices, 0);
    assert_eq!(view.java_sequence_char_at_result(0).unwrap().as_u16(), b'a' as u16);
    assert_eq!(owner.lock().unwrap().reads, 1);
    let slice = view.java_sequence_sub_sequence_result(0, 1).unwrap().unwrap();
    assert_eq!(slice.java_reference_identity(), owner.java_reference_identity());
}
"#,
        );
    }).unwrap().join().unwrap();
}
