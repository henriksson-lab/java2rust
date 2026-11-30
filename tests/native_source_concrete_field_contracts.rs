#[path = "common/mod.rs"]
mod common;

#[test]
fn concrete_source_field_keeps_its_owner_across_nullable_interface_returns() {
    const SOURCE: &str =
        include_str!("fixtures/native_source_concrete_field/ConcreteFieldProbe.java");
    common::verify_java_sources_zero_contract(
        "ConcreteFieldProbe",
        &[(
            "tests/fixtures/native_source_concrete_field/ConcreteFieldProbe.java",
            SOURCE,
        )],
    );
    let (observed, _) = common::cargo_observe_translated_batch_sources_with_original_analysis(
        "native_source_concrete_field",
        &[new_java2rust::BatchSource::new(
            "ConcreteFieldProbe.java",
            SOURCE,
        )],
        r#"use translated::*;
mod concrete_source_field_probe {
    use super::*;
    trait Exit { fn code(self) -> i32; }
    impl Exit for i32 { fn code(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Exit for Result<i32, E> {
        fn code(self) -> i32 { self.expect("concrete SOURCE field contract") }
    }
    pub fn check() {
        assert_eq!(std::env::var("RUST_MIN_STACK").as_deref(), Ok("8388608"));
        unsafe {
            std::env::set_var("PATH", "");
            std::env::set_var("JAVA_HOME", "/__native_source_concrete_field_no_jvm__");
        }
        java_native_process_install_classpath_properties(vec![]).expect("native bootstrap");
        java_class_initialization_register_current_thread_name("main".into());
        assert_eq!(ConcreteFieldProbe::run().code(), 0);
    }
}
fn main() { concrete_source_field_probe::check(); println!("0"); }
"#,
    );
    assert_eq!(observed.stdout, "0\n");
}
