#[path = "common/mod.rs"]
mod common;

#[test]
fn source_throwable_birth_preserves_most_derived_class_during_super_construction() {
    const SOURCE: &str =
        include_str!("fixtures/native_source_throwable_birth/NativeSourceThrowableBirthProbe.java");
    common::verify_java_sources_zero_contract(
        "NativeSourceThrowableBirthProbe",
        &[(
            "tests/fixtures/native_source_throwable_birth/NativeSourceThrowableBirthProbe.java",
            SOURCE,
        )],
    );
    let (observed, _) = common::cargo_observe_translated_batch_sources_with_original_analysis(
        "native_source_throwable_birth",
        &[new_java2rust::BatchSource::new(
            "NativeSourceThrowableBirthProbe.java",
            SOURCE,
        )],
        r#"use translated::*;
mod throwable_birth_probe {
    use super::*;
    trait Exit { fn code(self) -> i32; }
    impl Exit for i32 { fn code(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Exit for Result<i32,E> { fn code(self) -> i32 { self.unwrap() } }
    pub fn check() {
        assert_eq!(std::env::var("RUST_MIN_STACK").as_deref(), Ok("8388608"));
        unsafe {
            std::env::set_var("PATH", "");
            std::env::set_var("JAVA_HOME", "/__native_source_throwable_birth_no_jvm__");
        }
        java_class_initialization_register_current_thread_name("main".into());
        assert_eq!(NativeSourceThrowableBirthProbe::run().code(), 0);
    }
}
fn main() { throwable_birth_probe::check(); println!("0"); }
"#,
    );
    assert_eq!(observed.stdout, "0\n");
}
