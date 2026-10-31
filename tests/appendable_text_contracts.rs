#[path = "common/mod.rs"]
mod common;

#[test]
fn escaping_appendable_text_keeps_nullable_supplier_results() {
    let source = include_str!("corpus/commons-sweep/AppendableNullableCallbackProbe.java");
    common::verify_java_sources_zero_contract("AppendableNullableCallbackProbe", &[("tests/corpus/commons-sweep/AppendableNullableCallbackProbe.java", source)]);
    common::cargo_run_translated_batch_sources("appendable_nullable_callback",
        &[new_java2rust::BatchSource::new("AppendableNullableCallbackProbe.java", source)],
        "fn main() { assert_eq!(translated::AppendableNullableCallbackProbe::run().unwrap(), 0); }");
}

#[test]
fn checked_appendable_object_text_retains_owner_nulls_errors_and_escaping_calls() {
    let source = include_str!("corpus/commons-sweep/AppendableTextProbe.java");
    common::verify_java_sources_zero_contract("AppendableTextProbe", &[("tests/corpus/commons-sweep/AppendableTextProbe.java", source)]);
    common::cargo_run_translated_batch_sources("appendable_checked_text",
        &[new_java2rust::BatchSource::new("AppendableTextProbe.java", source)],
        "fn main() { assert_eq!(translated::AppendableTextProbe::run().unwrap(), 0); }");
}

#[test]
fn concrete_builder_arguments_retain_source_owner_reads_and_checked_failures() {
    let source = include_str!("corpus/commons-sweep/NativeSequenceArgumentProbe.java");
    common::verify_java_sources_zero_contract("NativeSequenceArgumentProbe", &[("tests/corpus/commons-sweep/NativeSequenceArgumentProbe.java", source)]);
    common::cargo_run_translated_batch_sources("native_sequence_arguments",
        &[new_java2rust::BatchSource::new("NativeSequenceArgumentProbe.java", source)],
        "fn main() { assert_eq!(translated::NativeSequenceArgumentProbe::run().unwrap(), 0); }");
}
