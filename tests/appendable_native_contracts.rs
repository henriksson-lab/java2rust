#[path = "common/mod.rs"]
mod common;

#[test]
fn print_stream_suppresses_and_retains_failures_while_writer_throws() {
    let source = include_str!("corpus/commons-sweep/PrintStreamErrorProbe.java");
    common::verify_java_sources_zero_contract(
        "sweep.appendable.PrintStreamErrorProbe",
        &[(
            "tests/corpus/commons-sweep/PrintStreamErrorProbe.java",
            source,
        )],
    );
    common::cargo_run_translated_batch_sources(
        "sweep_print_stream_errors",
        &[new_java2rust::BatchSource::new(
            "sweep/appendable/PrintStreamErrorProbe.java",
            source,
        )],
        "fn main() { assert_eq!(translated::PrintStreamErrorProbe::run().unwrap(), 0); }",
    );
}
