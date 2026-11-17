#[path="common/mod.rs"]
mod common;
const SOURCE: &str = include_str!("fixtures/CliPropertiesProbe.java");
#[test]
fn properties_principal_contract_matches_original_java() {
    let path = "tests/fixtures/CliPropertiesProbe.java";
    common::verify_java_sources_zero_contract("CliPropertiesProbe", &[(path, SOURCE)]);
    let harness = r#"
mod properties_entry {
    trait Completion { fn value(self) -> i32; }
    impl Completion for i32 { fn value(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Completion for Result<i32, E> {
        fn value(self) -> i32 { self.expect("translated Properties caller") }
    }
    pub fn run() { assert_eq!(translated::CliPropertiesProbe::run().value(), 0); println!("0"); }
}
fn main() { properties_entry::run(); }
"#;
    let (observed, _) = common::cargo_observe_translated_batch_sources_with_original_analysis(
        "cli_properties_principal", &[new_java2rust::BatchSource::new("CliPropertiesProbe.java", SOURCE)], harness);
    assert_eq!(observed.stdout, "0\n");
}

#[test]
fn native_object_constructor_keeps_original_identity_through_properties_owned_analysis() {
    const SOURCE: &str = include_str!("fixtures/ObjectConstructorPropertiesProbe.java");
    common::verify_java_sources_zero_contract("ObjectConstructorPropertiesProbe", &[
        ("tests/fixtures/ObjectConstructorPropertiesProbe.java", SOURCE),
    ]);
    let harness = r#"
mod object_constructor_properties_entry {
    trait Completion { fn value(self) -> i32; }
    impl Completion for i32 { fn value(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Completion for Result<i32, E> {
        fn value(self) -> i32 { self.expect("translated original Object identity") }
    }
    pub fn run() {
        assert_eq!(translated::ObjectConstructorPropertiesProbe::run().value(), 0);
        println!("0");
    }
}
fn main() { object_constructor_properties_entry::run(); }
"#;
    let (observed, _) = common::cargo_observe_translated_batch_sources_with_original_analysis(
        "cli_properties_object_constructor", &[new_java2rust::BatchSource::new("ObjectConstructorPropertiesProbe.java", SOURCE)], harness);
    assert_eq!(observed.stdout, "0\n");
}
