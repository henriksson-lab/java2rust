#[path = "common/mod.rs"]
mod common;

#[test]
fn native_fresh_array_factory_keeps_child_null_origin_order_and_utf16_identity() {
    const SOURCE: &str = include_str!("fixtures/NativeFreshArrayDiagnosticProbe.java");
    common::verify_java_sources_zero_contract(
        "NativeFreshArrayDiagnosticProbe",
        &[("tests/fixtures/NativeFreshArrayDiagnosticProbe.java", SOURCE)],
    );
    let (observed, _) = common::cargo_observe_translated_batch_sources_with_original_analysis(
        "native_fresh_array_diagnostic",
        &[new_java2rust::BatchSource::new("NativeFreshArrayDiagnosticProbe.java", SOURCE)],
        r#"use translated::*;
mod fresh_array_diagnostic_probe {
    trait Exit { fn code(self) -> i32; }
    impl Exit for i32 { fn code(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Exit for Result<i32, E> {
        fn code(self) -> i32 { self.unwrap() }
    }
    pub fn check() {
        assert_eq!(std::env::var("RUST_MIN_STACK").as_deref(), Ok("8388608"));
        unsafe {
            std::env::set_var("PATH", "");
            std::env::set_var("JAVA_HOME", "/__native_fresh_array_diagnostic_no_jvm__");
        }
        super::java_class_initialization_register_current_thread_name("main".into());
        assert_eq!(super::NativeFreshArrayDiagnosticProbe::run().code(), 0);
    }
}
fn main() { fresh_array_diagnostic_probe::check(); println!("0"); }
"#,
    );
    assert_eq!(observed.stdout, "0\n");
    assert_eq!(observed.stderr, "");
}
