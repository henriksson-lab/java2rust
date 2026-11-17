#[path = "common/mod.rs"]
mod common;

#[test]
fn generic_source_children_keep_snapshot_cursor_schema_and_callback_order() {
    const SOURCE: &str = include_str!("fixtures/InheritedPropertiesNamesProbe.java");
    common::verify_java_sources_zero_contract("InheritedPropertiesNamesProbe", &[
        ("tests/fixtures/InheritedPropertiesNamesProbe.java", SOURCE),
    ]);
    let harness = r#"
mod inherited_names_entry {
    trait Completion { fn value(self) -> i32; }
    impl Completion for i32 { fn value(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Completion for Result<i32,E> {
        fn value(self) -> i32 { self.expect("inherited names Java completion") }
    }
    pub fn run() { assert_eq!(translated::InheritedPropertiesNamesProbe::run().value(),0); println!("0"); }
}
fn main() { inherited_names_entry::run(); }
"#;
    let (observed, _) = common::cargo_observe_translated_batch_sources_with_original_analysis(
        "cli_inherited_properties_names", &[
            new_java2rust::BatchSource::new("InheritedPropertiesNamesProbe.java", SOURCE),
        ], harness);
    assert_eq!(observed.stdout, "0\n");
}
