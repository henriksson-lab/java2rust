#[path = "common/mod.rs"]
mod common;

#[test]
fn native_charset_exceptions_keep_qualified_identity_ancestry_and_source_shadows() {
    const SOURCE: &str = include_str!("fixtures/NativeCharsetExceptionProbe.java");
    common::verify_java_sources_zero_contract(
        "NativeCharsetExceptionProbe",
        &[("tests/fixtures/NativeCharsetExceptionProbe.java", SOURCE)],
    );
    let (observed, _) = common::cargo_observe_translated_batch_sources_with_original_analysis(
        "native_charset_exception",
        &[new_java2rust::BatchSource::new("NativeCharsetExceptionProbe.java", SOURCE)],
        r#"use translated::*;
mod charset_exception_probe {
    trait Exit { fn code(self) -> i32; }
    impl Exit for i32 { fn code(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Exit for Result<i32, E> {
        fn code(self) -> i32 { self.unwrap() }
    }
    pub fn check() {
        assert_eq!(std::env::var("RUST_MIN_STACK").as_deref(), Ok("8388608"));
        unsafe {
            std::env::set_var("PATH", "");
            std::env::set_var("JAVA_HOME", "/__native_charset_exception_no_jvm__");
        }
        super::java_class_initialization_register_current_thread_name("main".into());
        assert_eq!(super::NativeCharsetExceptionProbe::run().code(), 0);
    }
}
fn main() { charset_exception_probe::check(); println!("0"); }
"#,
    );
    assert_eq!(observed.stdout, "0\n");
    assert_eq!(observed.stderr, "");
}

#[test]
fn native_illegal_charset_name_constructor_preserves_nullable_input_and_message_identity() {
    const SOURCE: &str = include_str!("fixtures/NativeIllegalCharsetNameStateProbe.java");
    common::verify_java_sources_zero_contract(
        "NativeIllegalCharsetNameStateProbe",
        &[("tests/fixtures/NativeIllegalCharsetNameStateProbe.java", SOURCE)],
    );
    let (observed, _) = common::cargo_observe_translated_batch_sources_with_original_analysis(
        "native_illegal_charset_name_state",
        &[new_java2rust::BatchSource::new("NativeIllegalCharsetNameStateProbe.java", SOURCE)],
        r#"use translated::*;
mod illegal_charset_name_state_probe {
    trait Exit { fn code(self) -> i32; }
    impl Exit for i32 { fn code(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Exit for Result<i32, E> {
        fn code(self) -> i32 { self.unwrap() }
    }
    pub fn check() {
        assert_eq!(std::env::var("RUST_MIN_STACK").as_deref(), Ok("8388608"));
        unsafe {
            std::env::set_var("PATH", "");
            std::env::set_var("JAVA_HOME", "/__native_illegal_charset_name_no_jvm__");
        }
        super::java_class_initialization_register_current_thread_name("main".into());
        assert_eq!(super::NativeIllegalCharsetNameStateProbe::run().code(), 0);
    }
}
fn main() { illegal_charset_name_state_probe::check(); println!("0"); }
"#,
    );
    assert_eq!(observed.stdout, "0\n");
    assert_eq!(observed.stderr, "");
}
