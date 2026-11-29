#[path = "common/mod.rs"]
mod common;

#[test]
fn native_string_list_value_equality_preserves_storage_and_evaluation() {
    const SOURCE: &str = include_str!("fixtures/native_string_list_equals/NativeStringListEqualsProbe.java");
    common::verify_java_sources_zero_contract("NativeStringListEqualsProbe",
        &[("tests/fixtures/native_string_list_equals/NativeStringListEqualsProbe.java", SOURCE)]);
    let (observed, _) = common::cargo_observe_translated_batch_sources_with_original_analysis(
        "native_string_list_equals",
        &[new_java2rust::BatchSource::new("NativeStringListEqualsProbe.java", SOURCE)],
        r#"use translated::*;
mod string_list_equals_probe {
    trait Exit { fn code(self) -> i32; }
    impl Exit for i32 { fn code(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Exit for Result<i32, E> { fn code(self) -> i32 { self.unwrap() } }
    pub fn check() {
        assert_eq!(std::env::var("RUST_MIN_STACK").as_deref(), Ok("8388608"));
        unsafe {
            std::env::set_var("PATH", "");
            std::env::set_var("JAVA_HOME", "/__native_string_list_equals_no_jvm__");
        }
        assert_eq!(super::NativeStringListEqualsProbe::run().code(), 0);
    }
}
fn main() { string_list_equals_probe::check(); println!("0"); }
"#);
    assert_eq!(observed.stdout, "0\n");
}
