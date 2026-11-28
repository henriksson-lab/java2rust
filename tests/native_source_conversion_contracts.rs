#[path = "common/mod.rs"]
mod common;

fn check_original_and_native(probe: &str, fixture: &str, source: &str) {
    common::verify_java_sources_zero_contract(probe, &[(fixture, source)]);
    let caller = r#"use translated::*;
mod native_conversion_probe {
    trait Exit { fn code(self) -> i32; }
    impl Exit for i32 { fn code(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Exit for Result<i32,E> { fn code(self) -> i32 { self.unwrap() } }
    pub fn check() {
        assert_eq!(std::env::var("RUST_MIN_STACK").as_deref(), Ok("8388608"));
        unsafe {
            std::env::set_var("PATH", "");
            std::env::set_var("JAVA_HOME", "/__native_conversion_no_jvm__");
        }
        assert_eq!(super::__PROBE__::run().code(), 0);
    }
}
fn main() { native_conversion_probe::check(); println!("0"); }
"#.replace("__PROBE__", probe);
    let (observed, _) = common::cargo_observe_translated_batch_sources_with_original_analysis(
        probe,
        &[new_java2rust::BatchSource::new(format!("{probe}.java"), source)],
        &caller,
    );
    assert_eq!(observed.stdout, "0\n");
}

#[test]
fn numeric_operands_check_wrappers_unbox_once_and_preserve_null_failure() {
    check_original_and_native(
        "NumericErasedOperandProbe",
        "tests/fixtures/native_source_conversion/NumericErasedOperandProbe.java",
        include_str!("fixtures/native_source_conversion/NumericErasedOperandProbe.java"),
    );
}

#[test]
fn source_block_erasure_keeps_capture_state_nulls_and_original_errors() {
    check_original_and_native(
        "NativeBlockErasureProbe",
        "tests/fixtures/native_source_conversion/NativeBlockErasureProbe.java",
        include_str!("fixtures/native_source_conversion/NativeBlockErasureProbe.java"),
    );
}
