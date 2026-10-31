#[path = "common/mod.rs"]
mod common;

#[test]
fn declared_number_values_retain_source_owner_through_fields_returns_and_escaped_callbacks() {
    let provider = include_str!("corpus/commons-sweep/SourceNumberProviderProbe.java");
    let source = include_str!("corpus/commons-sweep/NumberValueProbe.java");
    common::verify_java_sources_zero_contract(
        "NumberValueProbe",
        &[
            (
                "tests/corpus/commons-sweep/SourceNumberProviderProbe.java",
                provider,
            ),
            ("tests/corpus/commons-sweep/NumberValueProbe.java", source),
        ],
    );
    common::cargo_run_translated_batch_sources(
        "number_value_contracts",
        &[
            new_java2rust::BatchSource::new("SourceNumberProviderProbe.java", provider),
            new_java2rust::BatchSource::new("NumberValueProbe.java", source),
        ],
        "fn main() { assert_eq!(translated::NumberValueProbe::run().unwrap(), 0); }",
    );
}
