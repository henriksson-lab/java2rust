#[path = "common/mod.rs"]
mod common;

#[test]
fn shared_companion_calls_preserve_argument_effect_and_exception_order() {
    std::thread::Builder::new().stack_size(8 * 1024 * 1024).spawn(|| {
        common::verify_java_fixture_zero_contract(
            "shared_companion_scalar_order", "SharedCompanionScalarOrderProbe",
            "tests/fixtures/SharedCompanionScalarOrderProbe.java",
            include_str!("fixtures/SharedCompanionScalarOrderProbe.java"),
            r#"
mod contract_probe {
use super::*;
trait ResultValue { fn value(self) -> i32; }
impl ResultValue for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> ResultValue for Result<i32,E> { fn value(self) -> i32 { self.unwrap() } }
#[test] fn original_java_parent_call_contract() { assert_eq!(SharedCompanionScalarOrderProbe::run().value(),0); }
}
"#,
        );
    }).unwrap().join().unwrap();
}

#[test]
fn shared_companion_call_order_keeps_its_contract_in_production_assembly() {
    let source = include_str!("fixtures/SharedCompanionScalarOrderProbe.java");
    common::verify_java_sources_zero_contract("SharedCompanionScalarOrderProbe",
        &[("tests/fixtures/SharedCompanionScalarOrderProbe.java", source)]);
    common::cargo_run_translated_batch_sources("shared_companion_scalar_order_production",
        &[new_java2rust::BatchSource::new("SharedCompanionScalarOrderProbe.java", source)],
        r#"
mod contract_probe {
use super::*;
trait ResultValue { fn value(self) -> i32; }
impl ResultValue for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> ResultValue for Result<i32,E> { fn value(self) -> i32 { self.unwrap() } }
pub fn check() { assert_eq!(translated::SharedCompanionScalarOrderProbe::run().value(),0); }
}
fn main() { contract_probe::check(); }
"#,
    );
}
