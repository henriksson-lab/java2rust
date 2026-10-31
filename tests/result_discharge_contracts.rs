#[path = "common/mod.rs"]
mod common;

#[test]
fn result_discharge_keeps_static_fluent_and_nullable_erased_values() {
    std::thread::Builder::new().stack_size(8 * 1024 * 1024).spawn(|| {
        common::verify_java_fixture_zero_contract(
            "result_discharge", "ResultDischargeContractsProbe",
            "tests/fixtures/ResultDischargeContractsProbe.java",
            include_str!("fixtures/ResultDischargeContractsProbe.java"),
            r#"
mod contract_probe {
use super::*;
trait ResultValue { fn value(self) -> i32; }
impl ResultValue for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> ResultValue for Result<i32,E> { fn value(self) -> i32 { self.unwrap() } }
#[test] fn original_java_result_discharge_contract() { assert_eq!(ResultDischargeContractsProbe::run().value(),0); }
}
"#,
        );
    }).unwrap().join().unwrap();
}

#[test]
fn result_discharge_keeps_its_contract_in_production_assembly() {
    let source = include_str!("fixtures/ResultDischargeContractsProbe.java");
    common::verify_java_sources_zero_contract("ResultDischargeContractsProbe",
        &[("tests/fixtures/ResultDischargeContractsProbe.java", source)]);
    common::cargo_run_translated_batch_sources("result_discharge_production",
        &[new_java2rust::BatchSource::new("ResultDischargeContractsProbe.java", source)],
        r#"
mod contract_probe {
use super::*;
trait ResultValue { fn value(self) -> i32; }
impl ResultValue for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> ResultValue for Result<i32,E> { fn value(self) -> i32 { self.unwrap() } }
pub fn check() { assert_eq!(translated::ResultDischargeContractsProbe::run().value(),0); }
}
fn main() { contract_probe::check(); }
"#,
    );
}
