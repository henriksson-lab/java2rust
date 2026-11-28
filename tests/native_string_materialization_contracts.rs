#[path = "common/mod.rs"]
mod common;

fn original_and_native(probe: &str, fixture: &str, source: &str) {
    common::verify_java_sources_zero_contract(probe, &[(fixture, source)]);
    let caller = r#"use translated::*;
mod native_string_probe {
    trait Exit { fn code(self) -> i32; }
    impl Exit for i32 { fn code(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Exit for Result<i32,E> { fn code(self) -> i32 { self.unwrap() } }
    pub fn check() {
        assert_eq!(std::env::var("RUST_MIN_STACK").as_deref(), Ok("8388608"));
        unsafe {
            std::env::set_var("PATH", "");
            std::env::set_var("JAVA_HOME", "/__native_string_no_jvm__");
        }
        assert_eq!(super::__PROBE__::run().code(), 0);
    }
}
fn main() { native_string_probe::check(); println!("0"); }
"#
    .replace("__PROBE__", probe);
    let (observed, _) = common::cargo_observe_translated_batch_sources_with_original_analysis(
        probe,
        &[new_java2rust::BatchSource::new(
            format!("{probe}.java"),
            source,
        )],
        &caller,
    );
    assert_eq!(observed.stdout, "0\n");
}

#[test]
fn string_value_of_retains_identity_utf16_null_and_argument_completion() {
    original_and_native(
        "NativeStringValueOfProbe",
        "tests/fixtures/native_string_materialization/NativeStringValueOfProbe.java",
        include_str!("fixtures/native_string_materialization/NativeStringValueOfProbe.java"),
    );
}

#[test]
fn string_search_preserves_receiver_identity_rebinding_and_java_call_order() {
    original_and_native(
        "NativeStringSearchProbe",
        "tests/fixtures/native_string_materialization/NativeStringSearchProbe.java",
        include_str!("fixtures/native_string_materialization/NativeStringSearchProbe.java"),
    );
}
