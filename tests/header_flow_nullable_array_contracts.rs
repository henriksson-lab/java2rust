#[path = "common/mod.rs"]
mod common;

#[test]
fn nullable_array_assignment_keeps_null_and_shared_return_identity() {
    std::thread::Builder::new().stack_size(8 * 1024 * 1024).spawn(|| {
        common::verify_java_fixture_zero_contract(
            "header_flow_nullable_array", "HeaderFlowAliasProbe",
            "tests/fixtures/HeaderFlowAliasProbe.java",
            include_str!("fixtures/HeaderFlowAliasProbe.java"),
            r#"
mod contract_probe {
use super::*;
trait ResultValue { fn value(self) -> i32; }
impl ResultValue for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> ResultValue for Result<i32,E> { fn value(self) -> i32 { self.unwrap() } }
#[test] fn original_java_header_flow_contract() { assert_eq!(HeaderFlowAliasProbe::run().value(),0); }
}
"#,
        );
    }).unwrap().join().unwrap();
}

#[test]
fn nullable_array_assignment_keeps_its_contract_in_production_assembly() {
    let source = include_str!("fixtures/HeaderFlowAliasProbe.java");
    common::verify_java_sources_zero_contract("HeaderFlowAliasProbe",
        &[("tests/fixtures/HeaderFlowAliasProbe.java", source)]);
    common::cargo_run_translated_batch_sources("header_flow_nullable_array_production",
        &[new_java2rust::BatchSource::new("HeaderFlowAliasProbe.java", source)],
        r#"
trait ResultValue { fn value(self) -> i32; }
impl ResultValue for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> ResultValue for Result<i32,E> { fn value(self) -> i32 { self.unwrap() } }
fn main() { assert_eq!(translated::HeaderFlowAliasProbe::run().value(),0); }
"#,
    );
}
