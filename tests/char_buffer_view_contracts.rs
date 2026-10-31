#[path = "common/mod.rs"]
mod common;

#[test]
fn char_buffer_views_keep_shared_units_independent_cursors_and_checked_append_order() {
    let source = include_str!("corpus/commons-sweep/CharBufferLiveViewProbe.java");
    common::verify_java_sources_zero_contract(
        "sweep.appendable.CharBufferLiveViewProbe",
        &[("tests/corpus/commons-sweep/CharBufferLiveViewProbe.java", source)],
    );
    common::cargo_run_translated_batch_sources(
        "sweep_char_buffer_views",
        &[new_java2rust::BatchSource::new("sweep/appendable/CharBufferLiveViewProbe.java", source)],
        "fn main() { assert_eq!(translated::CharBufferLiveViewProbe::run().unwrap(), 0); }",
    );
}
