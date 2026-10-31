#[path = "common/mod.rs"]
mod common;

#[test]
fn native_optional_factories_distinguish_empty_objects_from_null_references() {
    std::thread::Builder::new().stack_size(8 * 1024 * 1024).spawn(|| {
        common::verify_java_fixture_zero_contract(
            "native_optional_factories", "NativeOptionalFactoryProbe",
            "tests/fixtures/NativeOptionalFactoryProbe.java",
            include_str!("fixtures/NativeOptionalFactoryProbe.java"),
            r#"
mod contract_probe {
use super::*;
trait ResultValue { fn value(self) -> i32; }
impl ResultValue for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> ResultValue for Result<i32,E> { fn value(self) -> i32 { self.unwrap() } }
#[test] fn original_java_factory_contract() { assert_eq!(NativeOptionalFactoryProbe::run().value(),0); }
}
"#,
        );
    }).unwrap().join().unwrap();
}

#[test]
fn native_optional_factories_preserve_container_and_null_contract_in_production_assembly() {
    let source = include_str!("fixtures/NativeOptionalFactoryProbe.java");
    common::verify_java_sources_zero_contract("NativeOptionalFactoryProbe",
        &[("tests/fixtures/NativeOptionalFactoryProbe.java", source)]);
    common::cargo_run_translated_batch_sources("native_optional_factories_production",
        &[new_java2rust::BatchSource::new("NativeOptionalFactoryProbe.java", source)],
        r#"
mod contract_probe {
use super::*;
trait ResultValue { fn value(self) -> i32; }
impl ResultValue for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> ResultValue for Result<i32,E> { fn value(self) -> i32 { self.unwrap() } }
pub fn check() { assert_eq!(translated::NativeOptionalFactoryProbe::run().value(),0); }
}
fn main() { contract_probe::check(); }
"#,
    );
}
