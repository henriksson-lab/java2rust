#[path = "common/mod.rs"]
mod common;

const SOURCE: &str = include_str!(
    "fixtures/native_primitive_array_policy/CanonicalPrimitiveArrayFactoryProbe.java"
);

#[test]
fn canonical_primitive_array_factories_copy_once_and_preserve_stored_child_owners() {
    common::verify_java_sources_zero_contract(
        "CanonicalPrimitiveArrayFactoryOracle",
        &[
            ("tests/fixtures/native_primitive_array_policy/CanonicalPrimitiveArrayFactoryProbe.java", SOURCE),
            (
                "tests/fixtures/native_primitive_array_policy/CanonicalPrimitiveArrayFactoryOracle.java",
                include_str!(
                    "fixtures/native_primitive_array_policy/CanonicalPrimitiveArrayFactoryOracle.java"
                ),
            ),
        ],
    );
    let (observed, directory) =
        common::cargo_observe_translated_batch_sources_with_original_analysis(
            "native_canonical_primitive_array_factories",
            &[new_java2rust::BatchSource::new(
                "CanonicalPrimitiveArrayFactoryProbe.java",
                SOURCE,
            )],
            r#"use translated::*;
mod primitive_array_factory_probe {
    use super::*;
    trait Exit { fn value(self) -> i32; }
    impl Exit for i32 { fn value(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Exit for Result<i32, E> { fn value(self) -> i32 { self.unwrap() } }
    pub fn check() {
        assert_eq!(std::env::var("RUST_MIN_STACK").as_deref(), Ok("8388608"));
        unsafe {
            std::env::set_var("PATH", "");
            std::env::set_var("JAVA_HOME", "/__native_canonical_array_factory_no_jvm__");
        }
        java_class_initialization_register_current_thread_name("main".into());
        assert_eq!(CanonicalPrimitiveArrayFactoryProbe::run().value(), 0);
    }
}
fn main() { primitive_array_factory_probe::check(); println!("0"); }
"#,
        );
    assert_eq!(observed.stdout, "0\n");
    assert!(observed.stderr.is_empty(), "{}", observed.stderr);
    let emitted = std::fs::read_to_string(directory.join(
        "out/generated-crate/src/generated/00001_CanonicalPrimitiveArrayFactoryProbe.rs",
    ))
    .expect("actual SOURCE fixture module");
    assert!(!emitted.contains("java2rust_jvm::"));
    assert!(!emitted.contains("native allocation conversion requires an identity-preserving adapter"));
}
