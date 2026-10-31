#[path = "common/mod.rs"]
mod common;

#[test]
fn class_token_markers_preserve_identity_without_instance_allocations() {
    let source = include_str!("corpus/commons-sweep/ClassMetadataProbe.java");
    common::verify_java_sources_zero_contract("ClassMetadataProbe", &[("tests/corpus/commons-sweep/ClassMetadataProbe.java", source)]);
    common::cargo_run_translated_batch_sources("class_metadata_storage",
        &[new_java2rust::BatchSource::new("ClassMetadataProbe.java", source)],
        "fn main() { assert_eq!(translated::ClassMetadataProbe::run(), 0); }");
}
