#[path = "common/mod.rs"]
mod common;

#[test]
fn native_implicit_array_casts_require_origin_authority_and_preserve_java_failures() {
    const SOURCE: &str = include_str!("fixtures/NativeImplicitCastProbe.java");
    common::verify_java_sources_zero_contract(
        "castorigin.NativeImplicitCastProbe",
        &[("tests/fixtures/NativeImplicitCastProbe.java", SOURCE)],
    );
    let (observed, _) = common::cargo_observe_translated_batch_sources_with_original_analysis(
        "native_implicit_cast_origin",
        &[new_java2rust::BatchSource::new("castorigin/NativeImplicitCastProbe.java", SOURCE)],
        r#"use translated::*;
mod implicit_cast_origin_probe {
    use super::*;
    use std::sync::{Arc, Mutex};
    trait Exit { fn code(self) -> i32; }
    impl Exit for i32 { fn code(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Exit for Result<i32, E> {
        fn code(self) -> i32 { self.unwrap() }
    }
    fn native_failure(expected: &str, action: impl FnOnce()) {
        let hook = std::panic::take_hook();
        std::panic::set_hook(Box::new(|_| {}));
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(action));
        std::panic::set_hook(hook);
        let error = result.expect_err("native capability/invariant refusal must not become a Java CCE");
        let message = error.downcast_ref::<String>().map(String::as_str)
            .or_else(|| error.downcast_ref::<&str>().copied()).expect("native refusal message");
        assert!(message.contains(expected), "{message}");
    }
    pub fn check() {
        assert_eq!(std::env::var("RUST_MIN_STACK").as_deref(), Ok("8388608"));
        unsafe {
            std::env::set_var("PATH", "");
            std::env::set_var("JAVA_HOME", "/__native_implicit_cast_no_jvm__");
        }
        assert_eq!(java_implicit_class_cast_message("[C", "[B"),
            Err(JavaNativeClassOriginError::StartupProfileNotSelected));
        assert!(!java_array_runtime_type_test_result(None, "[B").unwrap());
        assert!(java_erased_array_cast_clone_result::<Arc<Mutex<Vec<i8>>>>(None, "[B").unwrap().is_none());
        let original = java_register_sync_array_class(Arc::new(Mutex::new(vec![3i8])), "[B");
        let alias = java_erased_array_cast_clone_result::<Arc<Mutex<Vec<i8>>>>(Some(&original), "[B").unwrap().unwrap();
        assert!(Arc::ptr_eq(&original, &alias), "valid cast needs no origin-formatting profile");
        struct Opaque;
        native_failure("original runtime Class is unknown", || {
            let _ = java_array_runtime_type_test_result(Some(&Opaque), "[B");
        });
        native_failure("original runtime Class is unknown", || {
            let _ = java_erased_array_cast_clone_result::<Arc<Mutex<Vec<i8>>>>(Some(&Opaque), "[B");
        });
        native_failure("positive Java subtype has no requested Rust carrier", || {
            let _ = java_erased_array_cast_clone_result::<Arc<Mutex<Vec<i32>>>>(Some(&original), "[B");
        });
        JavaNativeClassOriginProfile::Jdk19OrdinaryClasspath.install().expect("explicit JDK19 ordinary classpath deployment");
        JavaNativeClassOriginProfile::Jdk19OrdinaryClasspath.install().expect("same deployment selection is idempotent");
        assert!(matches!(java_runtime_class_origin("foreign.Unregistered"), Err(JavaNativeClassOriginError::UnknownClassOrigin(_))));
        assert!(matches!(java_runtime_class_origin("[V"), Err(JavaNativeClassOriginError::InvalidArrayDescriptor(_))));
        assert!(matches!(java_runtime_class_origin("[Lmissing.Type;"), Err(JavaNativeClassOriginError::UnknownClassOrigin(_))));
        java_class_initialization_register_current_thread_name("main".into());
        assert_eq!(NativeImplicitCastProbe::run().code(), 0);
    }
}
fn main() { implicit_cast_origin_probe::check(); println!("0"); }
"#,
    );
    assert_eq!(observed.stdout, "0\n");
    assert_eq!(observed.stderr, "");
}
