#[path = "common/mod.rs"]
mod common;

#[test]
fn owned_constants_preserve_active_use_runtime_aliases_prepared_null_and_utf16() {
    const SOURCE: &str = include_str!("fixtures/NativeConstantInitializationProbe.java");
    common::verify_java_sources_zero_contract("NativeConstantInitializationProbe", &[("tests/fixtures/NativeConstantInitializationProbe.java", SOURCE)]);
    let (observed, _) = common::cargo_observe_translated_batch_sources_with_original_analysis(
        "constant_initialization",
        &[new_java2rust::BatchSource::new("NativeConstantInitializationProbe.java", SOURCE)],
        r#"use translated::*;
mod constant_probe {
    trait Exit { fn code(self) -> i32; }
    impl Exit for i32 { fn code(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Exit for Result<i32, E> { fn code(self) -> i32 { self.unwrap() } }
    pub fn check() {
        assert_eq!(std::env::var("RUST_MIN_STACK").as_deref(), Ok("8388608"));
        unsafe {
            std::env::set_var("PATH", "");
            std::env::set_var("JAVA_HOME", "/__native_constant_initialization_no_jvm__");
        }
        super::java_class_initialization_register_current_thread_name("main".into());
        assert_eq!(super::NativeConstantInitializationProbe::run().code(), 0);
    }
}
fn main() { constant_probe::check(); println!("0"); }
"#,
    );
    assert_eq!(observed.stdout, "0\n");
    assert_eq!(observed.stderr, "");
}
