#[path = "common/mod.rs"]
mod common;

#[test]
fn string_comparisons_preserve_null_arguments_utf16_and_evaluation_order() {
    common::verify_java_fixture_zero_contract(
        "string_comparison_contracts",
        "CliTextComparisonProbe",
        "tests/corpus/commons-sweep/CliTextComparisonProbe.java",
        include_str!("corpus/commons-sweep/CliTextComparisonProbe.java"),
        r#"
#[test] fn native_string_comparison_contracts() { assert_eq!(CliTextComparisonProbe::run().unwrap(), 0); }
"#,
    );
}
