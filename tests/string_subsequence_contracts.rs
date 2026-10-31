#[path = "common/mod.rs"]
mod common;

#[test]
fn string_subsequence_preserves_identity_utf16_and_checked_bounds() {
    common::verify_java_fixture_zero_contract(
        "string_subsequence_contracts",
        "StringSubSequenceProbe",
        "tests/corpus/commons-sweep/StringSubSequenceProbe.java",
        include_str!("corpus/commons-sweep/StringSubSequenceProbe.java"),
        r#"
trait Exit { fn value(self) -> i32; }
impl Exit for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> Exit for Result<i32, E> { fn value(self) -> i32 { self.unwrap() } }
#[test] fn java_semantics() { assert_eq!(StringSubSequenceProbe::run().value(), 0); }
"#,
    );
}

#[test]
fn string_subsequence_survives_production_crate_assembly() {
    common::cargo_run_translated_batch_sources(
        "string_subsequence_production",
        &[new_java2rust::BatchSource::new(
            "StringSubSequenceProbe.java",
            include_str!("corpus/commons-sweep/StringSubSequenceProbe.java"),
        )],
        r#"
trait Exit { fn value(self) -> i32; }
impl Exit for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> Exit for Result<i32, E> { fn value(self) -> i32 { self.unwrap() } }
fn main() { assert_eq!(translated::StringSubSequenceProbe::run().value(), 0); }
"#,
    );
}
