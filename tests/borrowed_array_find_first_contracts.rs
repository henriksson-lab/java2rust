#[path = "common/mod.rs"]
mod common;

#[test]
fn borrowed_array_find_first_distinguish_empty_objects_from_null_references() {
    std::thread::Builder::new().stack_size(8 * 1024 * 1024).spawn(|| {
        common::verify_java_fixture_zero_contract(
            "borrowed_array_find_first", "BorrowedArrayFindFirstProbe",
            "tests/fixtures/BorrowedArrayFindFirstProbe.java",
            include_str!("fixtures/BorrowedArrayFindFirstProbe.java"),
            r#"
mod contract_probe {
use super::*;
trait ResultValue { fn value(self) -> i32; }
impl ResultValue for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> ResultValue for Result<i32,E> { fn value(self) -> i32 { self.unwrap() } }
#[test] fn original_java_borrowed_array_first_contract() { assert_eq!(BorrowedArrayFindFirstProbe::run().value(),0); }
}
"#,
        );
    }).unwrap().join().unwrap();
}

#[test]
fn borrowed_array_find_first_preserve_container_and_null_contract_in_production_assembly() {
    let source = include_str!("fixtures/BorrowedArrayFindFirstProbe.java");
    common::verify_java_sources_zero_contract("BorrowedArrayFindFirstProbe",
        &[("tests/fixtures/BorrowedArrayFindFirstProbe.java", source)]);
    common::cargo_run_translated_batch_sources("borrowed_array_find_first_production",
        &[new_java2rust::BatchSource::new("BorrowedArrayFindFirstProbe.java", source)],
        r#"
mod contract_probe {
use super::*;
trait ResultValue { fn value(self) -> i32; }
impl ResultValue for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> ResultValue for Result<i32,E> { fn value(self) -> i32 { self.unwrap() } }
pub fn check() { assert_eq!(translated::BorrowedArrayFindFirstProbe::run().value(),0); }
}
fn main() { contract_probe::check(); }
"#,
    );
}
