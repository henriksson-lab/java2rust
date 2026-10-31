#[path = "common/mod.rs"]
mod common;

#[test]
fn generic_interface_statics_retain_callbacks_and_declared_field_types() {
    let source = include_str!("corpus/commons-sweep/InterfaceStaticsProbe.java");
    common::verify_java_sources_zero_contract(
        "InterfaceStaticsProbe",
        &[(
            "tests/corpus/commons-sweep/InterfaceStaticsProbe.java",
            source,
        )],
    );
    common::cargo_run_translated_batch_sources(
        "interface_statics",
        &[new_java2rust::BatchSource::new(
            "InterfaceStaticsProbe.java",
            source,
        )],
        "fn main() { assert_eq!(translated::InterfaceStaticsProbe::run().unwrap(), 0); }",
    );
}
