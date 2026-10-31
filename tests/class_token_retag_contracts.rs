#[path = "common/mod.rs"]
mod common;

#[test]
fn checked_class_metadata_retagging_recovers_result_once() {
    let source = include_str!("corpus/commons-sweep/ClassRetagProbe.java");
    common::verify_java_sources_zero_contract(
        "ClassRetagProbe",
        &[("tests/corpus/commons-sweep/ClassRetagProbe.java", source)],
    );
    common::cargo_run_translated_batch_sources(
        "class_metadata_retag",
        &[new_java2rust::BatchSource::new(
            "ClassRetagProbe.java",
            source,
        )],
        "fn main() { assert_eq!(translated::ClassRetagProbe::run().unwrap(), 0); }",
    );
}
