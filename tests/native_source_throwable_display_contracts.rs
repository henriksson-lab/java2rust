#[path = "common/mod.rs"]
mod common;

#[test]
fn source_throwable_display_preserves_inherited_text_and_explicit_override_effects() {
    const SOURCE: &str = include_str!(
        "fixtures/native_source_throwable_display/NativeSourceThrowableDisplayProbe.java"
    );
    common::verify_java_sources_zero_contract(
        "NativeSourceThrowableDisplayProbe",
        &[(
            "tests/fixtures/native_source_throwable_display/NativeSourceThrowableDisplayProbe.java",
            SOURCE,
        )],
    );
    let (observed, _) = common::cargo_observe_translated_batch_sources_with_original_analysis(
        "native_source_throwable_display",
        &[new_java2rust::BatchSource::new(
            "NativeSourceThrowableDisplayProbe.java",
            SOURCE,
        )],
        r#"use translated::*;
mod throwable_display_probe {
    use super::*;
    trait Exit { fn code(self) -> i32; }
    impl Exit for i32 { fn code(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Exit for Result<i32,E> { fn code(self) -> i32 { self.unwrap() } }
    pub fn check() {
        assert_eq!(std::env::var("RUST_MIN_STACK").as_deref(), Ok("8388608"));
        unsafe {
            std::env::set_var("PATH", "");
            std::env::set_var("JAVA_HOME", "/__native_source_throwable_display_no_jvm__");
        }
        java_class_initialization_register_current_thread_name("main".into());
        assert_eq!(NativeSourceThrowableDisplayProbe::run().code(), 0);
    }
}
fn main() { throwable_display_probe::check(); println!("0"); }
"#,
    );
    assert_eq!(observed.stdout, "0\n");
    assert_eq!(observed.stderr, "");
}
