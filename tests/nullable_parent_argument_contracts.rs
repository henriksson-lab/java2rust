#[path = "common/mod.rs"]
mod common;

#[test]
fn nullable_parent_arguments_preserve_null_and_shared_reference_identity() {
    std::thread::Builder::new().stack_size(8 * 1024 * 1024).spawn(|| {
        common::verify_java_fixture_zero_contract(
            "nullable_parent_arguments", "NullableParentArgumentProbe",
            "tests/fixtures/NullableParentArgumentProbe.java",
            include_str!("fixtures/NullableParentArgumentProbe.java"),
            r#"
mod contract_probe {
use super::*;
trait ResultValue { fn value(self) -> i32; }
impl ResultValue for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> ResultValue for Result<i32,E> { fn value(self) -> i32 { self.unwrap() } }
#[test] fn original_java_parent_call_contract() { assert_eq!(NullableParentArgumentProbe::run().value(),0); }
}
"#,
        );
    }).unwrap().join().unwrap();
}

#[test]
fn nullable_parent_arguments_keep_their_contract_in_production_assembly() {
    let source = include_str!("fixtures/NullableParentArgumentProbe.java");
    common::verify_java_sources_zero_contract("NullableParentArgumentProbe",
        &[("tests/fixtures/NullableParentArgumentProbe.java", source)]);
    common::cargo_run_translated_batch_sources("nullable_parent_arguments_production",
        &[new_java2rust::BatchSource::new("NullableParentArgumentProbe.java", source)],
        r#"
mod contract_probe {
use super::*;
trait ResultValue { fn value(self) -> i32; }
impl ResultValue for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> ResultValue for Result<i32,E> { fn value(self) -> i32 { self.unwrap() } }
pub fn check() { assert_eq!(translated::NullableParentArgumentProbe::run().value(),0); }
}
fn main() { contract_probe::check(); }
"#,
    );
}
