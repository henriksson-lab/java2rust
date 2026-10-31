#[path = "common/mod.rs"]
mod common;

#[test]
fn erased_numeric_ancestry_uses_original_class_without_numeric_callbacks() {
    std::thread::Builder::new().stack_size(8 * 1024 * 1024).spawn(|| {
        common::verify_java_fixture_zero_contract(
            "erased_number_type_test", "ErasedNumberTypeTestProbe",
            "tests/fixtures/ErasedNumberTypeTestProbe.java",
            include_str!("fixtures/ErasedNumberTypeTestProbe.java"),
            r#"
trait Value { fn value(self) -> i32; }
impl Value for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> Value for Result<i32, E> { fn value(self) -> i32 { self.unwrap() } }
#[test] fn original_java_numeric_type_tests() {
    assert_eq!(ErasedNumberTypeTestProbe::run().value(), 0);
}
"#,
        );
    }).unwrap().join().unwrap();
}
