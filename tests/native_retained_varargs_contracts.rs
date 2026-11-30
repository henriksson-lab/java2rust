#[path = "common/mod.rs"]
mod common;

#[test]
fn retained_primitive_varargs_preserve_packs_aliases_null_and_argument_completion() {
    const SOURCE: &str = include_str!("fixtures/native_retained_varargs/RetainedVarargsProbe.java");
    common::verify_java_sources_zero_contract(
        "RetainedVarargsProbe",
        &[(
            "tests/fixtures/native_retained_varargs/RetainedVarargsProbe.java",
            SOURCE,
        )],
    );
    let (observed, _) = common::cargo_observe_translated_batch_sources_with_original_analysis(
        "native_retained_varargs",
        &[new_java2rust::BatchSource::new(
            "RetainedVarargsProbe.java",
            SOURCE,
        )],
        r#"use translated::*;
mod retained_varargs_probe {
    use super::*;
    trait Exit { fn code(self) -> i32; }
    impl Exit for i32 { fn code(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Exit for Result<i32, E> {
        fn code(self) -> i32 { self.expect("retained varargs SOURCE contract") }
    }
    pub fn check() {
        assert_eq!(std::env::var("RUST_MIN_STACK").as_deref(), Ok("8388608"));
        unsafe {
            std::env::set_var("PATH", "");
            std::env::set_var("JAVA_HOME", "/__native_retained_varargs_no_jvm__");
        }
        java_class_initialization_register_current_thread_name("main".into());
        assert_eq!(RetainedVarargsProbe::run().code(), 0);
    }
}
fn main() { retained_varargs_probe::check(); println!("0"); }
"#,
    );
    assert_eq!(observed.stdout, "0\n");
}
