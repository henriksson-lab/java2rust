#[path = "common/mod.rs"]
mod common;

#[test]
fn native_text_arguments_keep_typed_overloads_owned_aliases_and_guard_lifetimes() {
    let source = include_str!("corpus/commons-sweep/NativeTextArgumentProbe.java");
    common::verify_java_sources_zero_contract(
        "sweep.appendable.NativeTextArgumentProbe",
        &[("tests/corpus/commons-sweep/NativeTextArgumentProbe.java", source)],
    );
    common::cargo_run_translated_batch_sources(
        "sweep_native_text_arguments",
        &[new_java2rust::BatchSource::new("sweep/appendable/NativeTextArgumentProbe.java", source)],
        "fn main() { assert_eq!(translated::NativeTextArgumentProbe::run().unwrap(), 0); }",
    );
}
