#[path = "common/mod.rs"]
mod common;

#[test]
fn public_final_source_sequence_parameters_preserve_null_until_dereference() {
    let output = new_java2rust::translate_source(r#"
final class BoundaryReader {
    public int count(CharSequence value, boolean useValue) {
        return useValue ? value.length() : -1;
    }
}
final class BoundarySequence implements CharSequence {
    public int length() { return 7; }
    public char charAt(int index) { return 'z'; }
    public CharSequence subSequence(int start, int end) { return this; }
}
class BoundaryProbe {
    static int fromJava() {
        BoundaryReader reader = new BoundaryReader();
        return reader.count("abc", true) + reader.count(new BoundarySequence(), true);
    }
}
"#);
    assert!(!output.diagnostics.has_errors(), "{:?}", output.diagnostics);
    common::cargo_test_generated_modules(
        "nullable_sequence_ingress",
        vec![common::GeneratedCrateModule {
            name: "fixture",
            rust: output.rust,
            tests: r#"
#[test]
fn checked_sequence_ingress() {
    let reader = BoundaryReader::new();
    assert_eq!(reader.count(None, false).unwrap(), -1);
    assert!(reader.count(None, true).unwrap_err()
        .is_instance(&["java.lang.NullPointerException"]));
    assert_eq!(BoundaryProbe::from_java().unwrap(), 10);
}
"#,
        }],
    );
}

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
