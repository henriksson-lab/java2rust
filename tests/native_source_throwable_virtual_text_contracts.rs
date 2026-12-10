#[path = "common/mod.rs"]
mod common;

#[test]
fn exported_throwable_constructors_accept_nullable_forwarded_formals() {
    let source = r#"
public class NullThrowableBoundary extends RuntimeException {
    public NullThrowableBoundary(String message) { super(message); }
    public NullThrowableBoundary(Throwable cause) { super(cause); }
    public NullThrowableBoundary(String message, Throwable cause) { super(message, cause); }
    public static class Nested extends NullThrowableBoundary {
        public Nested(String message) { super(message); }
        public Nested(Throwable cause) { super(cause); }
        public Nested(String message, Throwable cause) { super(message, cause); }
        public Nested(int tag, String message, Throwable cause) { this(message, cause); }
    }
}
"#;
    let probe = r#"
use std::sync::Arc;
use translated::{JavaException, NullThrowableBoundary, NullThrowableBoundary_Nested};

fn check_null_state(error: impl Into<JavaException>, open: bool) {
    let error = error.into();
    assert!(error.get_message().is_none());
    assert!(error.get_cause().is_none());
    if open {
        error.init_cause_result(None).unwrap();
    } else {
        let closed = error.init_cause_result(None).unwrap_err();
        assert!(closed.is_instance(&["java.lang.IllegalStateException"]));
    }
}

fn main() {
    check_null_state(Arc::new(NullThrowableBoundary::new_string(None)), true);
    check_null_state(Arc::new(NullThrowableBoundary_Nested::new_string(None)), true);
    check_null_state(Arc::new(NullThrowableBoundary_Nested::new_throwable(None).unwrap()), false);
    check_null_state(Arc::new(NullThrowableBoundary_Nested::new_string_throwable(None, None)), false);
    check_null_state(Arc::new(NullThrowableBoundary_Nested::new_int_string_throwable(1, None, None)), false);
}
"#;
    let (observed, _) = common::cargo_observe_translated_batch_sources_with_original_analysis(
        "native_nullable_throwable_constructors",
        &[new_java2rust::BatchSource::new(
            "NullThrowableBoundary.java",
            source,
        )],
        probe,
    );
    assert!(observed.stdout.is_empty(), "{}", observed.stdout);
    assert!(observed.stderr.is_empty(), "{}", observed.stderr);
}

#[test]
fn original_source_cause_text_is_deferred_nullable_fallible_and_preserves_identity() {
    const SOURCE: &str = include_str!("fixtures/NativeThrowableCauseTextProbe.java");
    common::verify_java_sources_zero_contract("NativeThrowableCauseTextProbe", &[
        ("tests/fixtures/NativeThrowableCauseTextProbe.java", SOURCE),
    ]);
    let (observed, _) = common::cargo_observe_translated_batch_sources_with_original_analysis(
        "source_throwable_virtual_text",
        &[new_java2rust::BatchSource::new("NativeThrowableCauseTextProbe.java", SOURCE)],
        r#"use translated::*;
mod throwable_cause_probe {
    use super::*;
    trait Exit { fn code(self) -> i32; }
    impl Exit for i32 { fn code(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Exit for Result<i32, E> { fn code(self) -> i32 { self.unwrap() } }
    pub fn check() {
        assert_eq!(std::env::var("RUST_MIN_STACK").as_deref(), Ok("8388608"));
        unsafe {
            std::env::set_var("PATH", "");
            std::env::set_var("JAVA_HOME", "/__native_throwable_no_jvm__");
        }
        JavaNativeClassOriginProfile::Jdk19OrdinaryClasspath.install().unwrap();
        java_class_initialization_register_current_thread_name("main".into());
        assert_eq!(NativeThrowableCauseTextProbe::run().code(), 0);
    }
}
fn main() { throwable_cause_probe::check(); println!("0"); }
"#,
    );
    assert_eq!(observed.stdout, "0\n");
    assert_eq!(observed.stderr, "");
}
