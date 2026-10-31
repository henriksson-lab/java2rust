#[path = "common/mod.rs"]
mod common;

#[test]
fn nullable_string_fields_follow_the_selected_sequence_storage_domain() {
    std::thread::Builder::new().stack_size(8 * 1024 * 1024).spawn(|| {
        common::verify_java_fixture_zero_contract(
            "sequence_field_adapter", "SequenceFieldAdapterProbe",
            "tests/fixtures/SequenceFieldAdapterProbe.java",
            include_str!("fixtures/SequenceFieldAdapterProbe.java"),
            r#"
trait Value { fn value(self) -> i32; }
impl Value for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> Value for Result<i32, E> { fn value(self) -> i32 { self.unwrap() } }
#[test] fn original_java_field_null_and_utf16_behavior() {
    assert_eq!(SequenceFieldAdapterProbe::run().value(), 0);
}
"#,
        );
    }).unwrap().join().unwrap();
}
