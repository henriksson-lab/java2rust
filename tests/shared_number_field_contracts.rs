#[path = "common/mod.rs"]
mod common;

#[test]
fn shared_number_fields_distinguish_empty_objects_from_null_references() {
    std::thread::Builder::new().stack_size(8 * 1024 * 1024).spawn(|| {
        common::verify_java_fixture_zero_contract(
            "shared_number_fields", "SharedNumberFieldProbe",
            "tests/fixtures/SharedNumberFieldProbe.java",
            include_str!("fixtures/SharedNumberFieldProbe.java"),
            r#"
mod contract_probe {
use super::*;
trait ResultValue { fn value(self) -> i32; }
impl ResultValue for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> ResultValue for Result<i32,E> { fn value(self) -> i32 { self.unwrap() } }
#[test] fn original_java_shared_number_fields_contract() { assert_eq!(SharedNumberFieldProbe::run().value(),0); }
}
"#,
        );
    }).unwrap().join().unwrap();
}

#[test]
fn shared_number_fields_preserve_container_and_null_contract_in_production_assembly() {
    let source = include_str!("fixtures/SharedNumberFieldProbe.java");
    common::verify_java_sources_zero_contract("SharedNumberFieldProbe",
        &[("tests/fixtures/SharedNumberFieldProbe.java", source)]);
    common::cargo_run_translated_batch_sources("shared_number_fields_production",
        &[new_java2rust::BatchSource::new("SharedNumberFieldProbe.java", source)],
        r#"
mod contract_probe {
use super::*;
trait ResultValue { fn value(self) -> i32; }
impl ResultValue for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> ResultValue for Result<i32,E> { fn value(self) -> i32 { self.unwrap() } }
pub fn check() { assert_eq!(translated::SharedNumberFieldProbe::run().value(),0); }
}
fn main() { contract_probe::check(); }
"#,
    );
}
