#[path = "common/mod.rs"]
mod common;

const SOURCE: &str = include_str!("fixtures/StreamComparatorExtremumProbe.java");

#[test]
fn cli_reference_extrema_preserve_callbacks_nulls_identity_and_stream_lifecycle() {
    common::verify_java_sources_zero_contract("StreamComparatorExtremumProbe",
        &[("tests/fixtures/StreamComparatorExtremumProbe.java", SOURCE)]);
    let harness = r#"
use translated::*;
fn main() { assert_eq!(StreamComparatorExtremumProbe::run().unwrap(), 0); println!("0"); }
"#;
    let (observed, _) = common::cargo_observe_translated_batch_sources(
        "cli_reference_comparator_extrema",
        &[new_java2rust::BatchSource::new("StreamComparatorExtremumProbe.java", SOURCE)], harness,
    );
    assert_eq!(observed.stdout, "0\n");
}
