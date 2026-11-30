#[path = "common/mod.rs"]
mod common;

#[test]
fn native_source_spliterator_public_read_preserves_nullable_items_state_and_actions() {
    // Local managed-to-public-READ transport only; implicit callback payloads
    // remain unused, so this does not claim typed SOURCE Item entry recovery.
    const SOURCE: &str = include_str!(
        "fixtures/native_source_spliterator_read/NativeSourceSpliteratorLocalReadProbe.java"
    );
    common::verify_java_sources_zero_contract(
        "NativeSourceSpliteratorLocalReadProbe",
        &[(
            "tests/fixtures/native_source_spliterator_read/NativeSourceSpliteratorLocalReadProbe.java",
            SOURCE,
        )],
    );
    let (observed, _) = common::cargo_observe_translated_batch_sources_with_original_analysis(
        "native_source_spliterator_local_read",
        &[new_java2rust::BatchSource::new(
            "NativeSourceSpliteratorLocalReadProbe.java",
            SOURCE,
        )],
        r#"use translated::*;
mod native_source_spliterator_read_probe {
    use super::*;
    trait Exit { fn code(self) -> i32; }
    impl Exit for i32 { fn code(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Exit for Result<i32, E> {
        fn code(self) -> i32 { self.expect("native SOURCE public READ spliterator contract") }
    }
    pub fn check() {
        assert_eq!(std::env::var("RUST_MIN_STACK").as_deref(), Ok("8388608"));
        unsafe {
            std::env::set_var("PATH", "");
            std::env::set_var("JAVA_HOME", "/__native_source_spliterator_read_no_jvm__");
        }
        java_native_process_install_classpath_properties(vec![]).expect("native bootstrap");
        java_class_initialization_register_current_thread_name("main".into());
        assert_eq!(NativeSourceSpliteratorLocalReadProbe::run().code(), 0);
    }
}
fn main() { native_source_spliterator_read_probe::check(); println!("0"); }
"#,
    );
    assert_eq!(observed.stdout, "0\n");
}
