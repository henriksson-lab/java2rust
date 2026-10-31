#[path = "common/mod.rs"]
mod common;

#[test]
fn matcher_native_abi_retains_aliases_callbacks_captures_errors_and_live_input() {
    common::verify_java_fixture_zero_contract(
        "regex_matcher_state_contracts",
        "MatcherStateProbe",
        "tests/corpus/commons-sweep/MatcherStateProbe.java",
        include_str!("corpus/commons-sweep/MatcherStateProbe.java"),
        r#"
trait Exit{fn value(self)->i32;}
impl Exit for i32{fn value(self)->i32{self}}
impl<E:std::fmt::Debug> Exit for Result<i32,E>{fn value(self)->i32{self.unwrap()}}
#[test]fn java_semantics(){assert_eq!(MatcherStateProbe::run().value(),0);}
"#,
    );
}

#[test]
fn matcher_runtime_survives_production_crate_assembly() {
    common::cargo_run_translated_batch_sources(
        "regex_matcher_state_batch",
        &[new_java2rust::BatchSource::new(
            "MatcherStateProbe.java",
            include_str!("corpus/commons-sweep/MatcherStateProbe.java"),
        )],
        r#"
trait Exit{fn value(self)->i32;}
impl Exit for i32{fn value(self)->i32{self}}
impl<E:std::fmt::Debug> Exit for Result<i32,E>{fn value(self)->i32{self.unwrap()}}
fn main(){assert_eq!(translated::MatcherStateProbe::run().value(),0);}
"#,
    );
}
