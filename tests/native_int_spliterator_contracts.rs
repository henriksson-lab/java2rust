#[path = "common/mod.rs"]
mod common;

#[test]
fn native_int_spliterator_preserves_split_actions_reentry_and_argument_order() {
    const SOURCE: &str =
        include_str!("fixtures/native_int_spliterator/NativeIntSpliteratorProbe.java");
    common::verify_java_sources_zero_contract(
        "NativeIntSpliteratorProbe",
        &[(
            "tests/fixtures/native_int_spliterator/NativeIntSpliteratorProbe.java",
            SOURCE,
        )],
    );
    let (observed, _) = common::cargo_observe_translated_batch_sources_with_original_analysis(
        "native_int_spliterator",
        &[new_java2rust::BatchSource::new(
            "NativeIntSpliteratorProbe.java",
            SOURCE,
        )],
        r#"use translated::*;
mod native_int_spliterator_probe {
    use super::*;
    trait Exit { fn code(self) -> i32; }
    impl Exit for i32 { fn code(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Exit for Result<i32, E> {
        fn code(self) -> i32 { self.expect("native SOURCE Int spliterator contract") }
    }
    pub fn check() {
        assert_eq!(std::env::var("RUST_MIN_STACK").as_deref(), Ok("8388608"));
        unsafe {
            std::env::set_var("PATH", "");
            std::env::set_var("JAVA_HOME", "/__native_int_spliterator_no_jvm__");
        }
        java_native_process_install_classpath_properties(vec![]).expect("native bootstrap");
        java_class_initialization_register_current_thread_name("main".into());
        assert_eq!(NativeIntSpliteratorProbe::run().code(), 0);
    }
}
fn main() { native_int_spliterator_probe::check(); println!("0"); }
"#,
    );
    assert_eq!(observed.stdout, "0\n");
}
