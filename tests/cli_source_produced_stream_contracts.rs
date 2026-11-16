#[path = "common/mod.rs"]
mod common;
const SOURCE: &str = include_str!("fixtures/CliSourceProducedStreamProbe.java");

#[test]
fn source_collection_getter_executes_normally_before_native_stream_extremum() {
    common::verify_java_sources_zero_contract("CliSourceProducedStreamProbe",
        &[("tests/fixtures/CliSourceProducedStreamProbe.java", SOURCE)]);
    let harness = r#"
use translated::*;
fn main() { assert_eq!(CliSourceProducedStreamProbe::run().unwrap(), 0); println!("0"); }
"#;
    let (observed, _) = common::cargo_observe_translated_batch_sources(
        "cli_source_produced_stream", &[new_java2rust::BatchSource::new("CliSourceProducedStreamProbe.java", SOURCE)], harness,
    );
    assert_eq!(observed.stdout, "0\n");
}
