#[path = "common/mod.rs"]
mod common;

#[test]
fn array_constants_and_numeric_casts_preserve_java_code_units() {
    common::verify_java_fixture_zero_contract(
        "char_narrowing_contracts",
        "CharNarrowingProbe",
        "tests/corpus/commons-sweep/CharNarrowingProbe.java",
        include_str!("corpus/commons-sweep/CharNarrowingProbe.java"),
        r#"
#[test] fn source_char_conversions() { assert_eq!(CharNarrowingProbe::run().unwrap(), 0); }
"#,
    );
}
