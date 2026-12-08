#[path = "common/mod.rs"]
mod common;

#[test]
fn native_coder_values_preserve_public_api_identity_text_and_coding_errors() {
    let source = include_str!("fixtures/native_coder_values/CoderValuesProbe.java");
    common::verify_java_sources_zero_contract("CoderValuesProbe",
        &[("tests/fixtures/native_coder_values/CoderValuesProbe.java", source)]);
    let harness = r#"use translated::*;
mod coder_values_probe {
    use super::*;
    trait Exit { fn code(self) -> i32; }
    impl Exit for i32 { fn code(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Exit for Result<i32, E> {
        fn code(self) -> i32 { self.unwrap() }
    }
    fn coding_exception_payloads() {
        for constructor in [
            JavaException::from_malformed_input as fn(i32) -> JavaException,
            JavaException::from_unmappable_character as fn(i32) -> JavaException,
        ] {
            for length in [-7, 0, 1, i32::MAX] {
                let error = constructor(length);
                let alias = error.clone();
                assert_eq!(error, alias);
                assert_eq!(alias.get_input_length(), length);
                for parent in ["java.io.IOException", "java.nio.charset.CharacterCodingException",
                    "java.lang.Exception", "java.lang.Throwable"] {
                    assert!(error.is_instance(&[parent]), "coding exception parent {parent}");
                }
                assert!(!error.is_instance(&["java.lang.RuntimeException"]));
                assert!(error.base_get_message_result().unwrap().is_none());
                let first = error.get_message_result().unwrap().unwrap();
                let second = alias.get_message_result().unwrap().unwrap();
                let expected: Vec<u16> = format!("Input length = {length}").encode_utf16().collect();
                assert_eq!(JavaTextView::java_text_view(&first).units(), expected.as_slice());
                assert_eq!(JavaTextView::java_text_view(&second).units(), expected.as_slice());
                assert!(!first.java_identity_eq(&second), "getMessage allocates fresh text");
                assert!(error.get_cause().is_none());
                let cause = JavaException::from_constructor("java.lang.Exception", None, None);
                assert_eq!(alias.init_cause_result(Some(cause.clone())).unwrap(), error);
                assert_eq!(error.get_cause(), Some(cause));
                let closed = error.init_cause_result(None).unwrap_err();
                assert!(closed.is_instance(&["java.lang.IllegalStateException"]));
                assert_eq!(closed.get_cause(), Some(error.clone()));
                let suppressed = JavaException::from_constructor("java.lang.Exception", None, None);
                alias.add_suppressed_result(suppressed.clone()).unwrap();
                assert_eq!(error.get_suppressed(), vec![Some(suppressed)]);
                assert!(error.base_get_message_result().unwrap().is_none());
            }
        }
    }
    pub fn check() {
        assert_eq!(std::env::var("RUST_MIN_STACK").as_deref(), Ok("8388608"));
        unsafe {
            std::env::set_var("PATH", "");
            std::env::set_var("JAVA_HOME", "/__native_coder_values_no_jvm__");
        }
        JavaNativeClassOriginProfile::Jdk19OrdinaryClasspath.install().unwrap();
        java_class_initialization_register_current_thread_name("main".into());
        assert_eq!(CoderValuesProbe::run().code(), 0);
        coding_exception_payloads();
    }
}
fn main() { coder_values_probe::check(); println!("0"); }
"#;
    let (observed, _) = common::cargo_observe_translated_batch_sources_with_original_analysis(
        "native_coder_values", &[new_java2rust::BatchSource::new("CoderValuesProbe.java", source)], harness);
    assert_eq!(observed.stdout, "0\n");
    assert_eq!(observed.stderr, "");
}
