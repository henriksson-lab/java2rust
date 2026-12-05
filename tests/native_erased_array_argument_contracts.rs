#[path = "common/mod.rs"]
mod common;

const SOURCE: &str =
    include_str!("fixtures/native_erased_array_argument/ErasedArrayArgumentProbe.java");

#[test]
fn checked_erased_array_arguments_preserve_owner_null_and_evaluation_order() {
    common::verify_java_sources_zero_contract(
        "ErasedArrayArgumentOracle",
        &[
            ("tests/fixtures/native_erased_array_argument/ErasedArrayArgumentProbe.java", SOURCE),
            (
                "tests/fixtures/native_erased_array_argument/ErasedArrayArgumentOracle.java",
                include_str!(
                    "fixtures/native_erased_array_argument/ErasedArrayArgumentOracle.java"
                ),
            ),
        ],
    );
    let (observed, directory) =
        common::cargo_observe_translated_batch_sources_with_original_analysis(
            "native_erased_array_argument",
            &[new_java2rust::BatchSource::new(
                "ErasedArrayArgumentProbe.java",
                SOURCE,
            )],
            r#"use translated::*;
mod erased_array_argument_probe {
    use super::*;
    trait Exit { fn value(self) -> i32; }
    impl Exit for i32 { fn value(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Exit for Result<i32, E> { fn value(self) -> i32 { self.unwrap() } }
    pub fn check() {
        assert_eq!(std::env::var("RUST_MIN_STACK").as_deref(), Ok("8388608"));
        unsafe { std::env::set_var("PATH", ""); std::env::set_var("JAVA_HOME", "/__native_array_argument_no_jvm__"); }
        JavaNativeClassOriginProfile::Jdk19OrdinaryClasspath.install().expect("explicit JDK19 classpath origin profile");
        java_class_initialization_register_current_thread_name("main".into());
        assert_eq!(ErasedArrayArgumentProbe::run().value(), 0);
    }
}
fn main() { erased_array_argument_probe::check(); println!("0"); }
"#,
        );
    assert_eq!(observed.stdout, "0\n");
    assert!(observed.stderr.is_empty(), "{}", observed.stderr);
    let emitted = std::fs::read_to_string(
        directory.join("out/generated-crate/src/generated/00001_ErasedArrayArgumentProbe.rs"),
    )
    .expect("actual source fixture module");
    assert!(!emitted.contains("java2rust_jvm::"));
    assert!(
        !emitted.contains("native allocation conversion requires an identity-preserving adapter")
    );
}
