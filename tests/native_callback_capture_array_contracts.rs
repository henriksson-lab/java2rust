#[path = "common/mod.rs"]
mod common;

#[test]
fn retained_method_argument_callback_preserves_array_child_identity_and_reentry() {
    const SOURCE: &str =
        include_str!("fixtures/native_callback_capture_array/NativeCallbackCaptureArrayProbe.java");
    common::verify_java_sources_zero_contract(
        "NativeCallbackCaptureArrayProbe",
        &[(
            "tests/fixtures/native_callback_capture_array/NativeCallbackCaptureArrayProbe.java",
            SOURCE,
        )],
    );
    let (observed, _) = common::cargo_observe_translated_batch_sources_with_original_analysis(
        "native_callback_capture_array",
        &[new_java2rust::BatchSource::new(
            "NativeCallbackCaptureArrayProbe.java",
            SOURCE,
        )],
        r#"use translated::*;
mod native_callback_capture_array_probe {
    trait Exit { fn code(self) -> i32; }
    impl Exit for i32 { fn code(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Exit for Result<i32, E> { fn code(self) -> i32 { self.unwrap() } }
    pub fn check() {
        assert_eq!(std::env::var("RUST_MIN_STACK").as_deref(), Ok("8388608"));
        unsafe {
            std::env::set_var("PATH", "");
            std::env::set_var("JAVA_HOME", "/__native_callback_capture_array_no_jvm__");
        }
        assert_eq!(super::NativeCallbackCaptureArrayProbe::run().code(), 0);
    }
}
fn main() { native_callback_capture_array_probe::check(); println!("0"); }
"#,
    );
    assert_eq!(observed.stdout, "0\n");
}
