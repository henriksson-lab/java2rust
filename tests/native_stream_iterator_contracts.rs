#[path = "common/mod.rs"]
mod common;

#[test]
fn native_stream_iterator_source_helpers_preserve_lazy_aliases_and_supplier_failure() {
    const SOURCE: &str =
        include_str!("fixtures/native_stream_iterator/NativeStreamIteratorProbe.java");
    common::verify_java_sources_zero_contract(
        "NativeStreamIteratorProbe",
        &[(
            "tests/fixtures/native_stream_iterator/NativeStreamIteratorProbe.java",
            SOURCE,
        )],
    );
    let (observed, _) = common::cargo_observe_translated_batch_sources_with_original_analysis(
        "native_stream_iterator_helpers",
        &[new_java2rust::BatchSource::new(
            "NativeStreamIteratorProbe.java",
            SOURCE,
        )],
        r#"use translated::*;
mod native_stream_iterator_probe {
    use super::*;
    trait Exit { fn code(self) -> i32; }
    impl Exit for i32 { fn code(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Exit for Result<i32, E> {
        fn code(self) -> i32 { self.expect("native SOURCE iterator helper/exception contract") }
    }
    pub fn check() {
        assert_eq!(std::env::var("RUST_MIN_STACK").as_deref(), Ok("8388608"));
        unsafe {
            std::env::set_var("PATH", "");
            std::env::set_var("JAVA_HOME", "/__native_stream_iterator_no_jvm__");
        }
        java_native_process_install_classpath_properties(vec![]).expect("native bootstrap");
        java_class_initialization_register_current_thread_name("main".into());
        assert_eq!(NativeStreamIteratorProbe::run().code(), 0);
    }
}
fn main() { native_stream_iterator_probe::check(); println!("0"); }
"#,
    );
    assert_eq!(observed.stdout, "0\n");
}
