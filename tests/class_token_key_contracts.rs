#[path = "common/mod.rs"]
mod common;

#[test]
fn class_keys_use_metadata_without_marker_payload_bounds() {
    let source = include_str!("corpus/commons-sweep/ClassKeyProbe.java");
    common::verify_java_sources_zero_contract("ClassKeyProbe", &[("tests/corpus/commons-sweep/ClassKeyProbe.java", source)]);
    common::cargo_run_translated_batch_sources("class_metadata_keys",
        &[new_java2rust::BatchSource::new("ClassKeyProbe.java", source)],
        "fn main() { assert_eq!(translated::ClassKeyProbe::run().unwrap(), 0); }");
}
