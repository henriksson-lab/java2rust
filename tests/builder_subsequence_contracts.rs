#[path = "common/mod.rs"]
mod common;

#[test]
fn builder_subsequences_are_string_snapshots_with_java_identity_and_bounds() {
    common::verify_java_fixture_zero_contract(
        "builder_subsequence_contracts",
        "BuilderSubSequenceProbe",
        "tests/corpus/commons-sweep/BuilderSubSequenceProbe.java",
        include_str!("corpus/commons-sweep/BuilderSubSequenceProbe.java"),
        r#"
trait Exit{fn value(self)->i32;}
impl Exit for i32{fn value(self)->i32{self}}
impl<E:std::fmt::Debug> Exit for Result<i32,E>{fn value(self)->i32{self.unwrap()}}
#[test]fn java_semantics(){assert_eq!(BuilderSubSequenceProbe::run().value(),0);}
"#,
    );
}

#[test]
fn builder_subsequence_runtime_survives_production_crate_assembly() {
    common::cargo_run_translated_batch_sources(
        "builder_subsequence_batch",
        &[new_java2rust::BatchSource::new(
            "BuilderSubSequenceProbe.java",
            include_str!("corpus/commons-sweep/BuilderSubSequenceProbe.java"),
        )],
        r#"
trait Exit{fn value(self)->i32;}
impl Exit for i32{fn value(self)->i32{self}}
impl<E:std::fmt::Debug> Exit for Result<i32,E>{fn value(self)->i32{self.unwrap()}}
fn main(){assert_eq!(translated::BuilderSubSequenceProbe::run().value(),0);}
"#,
    );
}
