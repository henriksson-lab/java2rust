#[path = "common/mod.rs"]
mod common;

#[test]
fn native_charset_base_construction_preserves_validation_and_declaration_phases() {
    let source = include_str!("fixtures/NativeCharsetBaseConstructionProbe.java");
    common::verify_java_sources_zero_contract(
        "NativeCharsetBaseConstructionProbe",
        &[("tests/fixtures/NativeCharsetBaseConstructionProbe.java", source)],
    );
    let harness = r#"use translated::*;
mod charset_base_construction_probe {
    use super::*;
    trait Exit { fn code(self) -> i32; }
    impl Exit for i32 { fn code(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Exit for Result<i32, E> {
        fn code(self) -> i32 { self.unwrap() }
    }
    pub fn check() {
        assert_eq!(std::env::var("RUST_MIN_STACK").as_deref(), Ok("8388608"));
        unsafe {
            std::env::set_var("PATH", "");
            std::env::set_var("JAVA_HOME", "/__native_charset_base_no_jvm__");
        }
        JavaNativeClassOriginProfile::Jdk19OrdinaryClasspath.install().unwrap();
        java_class_initialization_register_current_thread_name("main".into());
        assert_eq!(NativeCharsetBaseConstructionProbe::run().code(), 0);
    }
}
fn main() { charset_base_construction_probe::check(); println!("0"); }
"#;
    let (observed, _) = common::cargo_observe_translated_batch_sources_with_original_analysis(
        "NativeCharsetBaseConstructionProbe",
        &[new_java2rust::BatchSource::new("NativeCharsetBaseConstructionProbe.java", source)],
        harness,
    );
    assert_eq!(observed.stdout, "0\n");
    assert_eq!(observed.stderr, "");
}
