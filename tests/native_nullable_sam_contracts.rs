#[path = "common/mod.rs"]
mod common;

#[test]
fn returned_stored_and_unbound_native_callbacks_keep_nullable_results_and_receiver_timing() {
    let source = include_str!("corpus/commons-sweep/NativeNullableSamProbe.java");
    common::verify_java_sources_zero_contract("NativeNullableSamProbe", &[("tests/corpus/commons-sweep/NativeNullableSamProbe.java", source)]);
    common::cargo_run_translated_batch_sources("native_nullable_sam_matrix",
        &[new_java2rust::BatchSource::new("NativeNullableSamProbe.java", source)],
        "fn main() { assert_eq!(translated::NativeNullableSamProbe::run().unwrap(), 0); }");
}
