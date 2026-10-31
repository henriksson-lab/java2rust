#[path = "common/mod.rs"]
mod common;

#[test]
fn native_optional_or_else_joins_nullable_fallback_and_preserves_argument_order() {
    std::thread::Builder::new().stack_size(8 * 1024 * 1024).spawn(|| {
        common::verify_java_fixture_zero_contract(
            "native_optional_or_else", "NativeOptionalOrElseProbe",
            "tests/fixtures/NativeOptionalOrElseProbe.java",
            include_str!("fixtures/NativeOptionalOrElseProbe.java"),
            r#"
mod contract_probe {
use super::*;
trait ResultValue { fn value(self) -> i32; }
impl ResultValue for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> ResultValue for Result<i32,E> { fn value(self) -> i32 { self.unwrap() } }
#[test] fn original_java_or_else_contract() { assert_eq!(NativeOptionalOrElseProbe::run().value(),0); }
}
"#,
        );
    }).unwrap().join().unwrap();
}

#[test]
fn native_optional_or_else_joins_nullable_fallback_in_production_assembly() {
    let source = include_str!("fixtures/NativeOptionalOrElseProbe.java");
    common::verify_java_sources_zero_contract("NativeOptionalOrElseProbe",
        &[("tests/fixtures/NativeOptionalOrElseProbe.java", source)]);
    common::cargo_run_translated_batch_sources("native_optional_or_else_production",
        &[new_java2rust::BatchSource::new("NativeOptionalOrElseProbe.java", source)],
        r#"
trait ResultValue { fn value(self) -> i32; }
impl ResultValue for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> ResultValue for Result<i32,E> { fn value(self) -> i32 { self.unwrap() } }
fn main() { assert_eq!(translated::NativeOptionalOrElseProbe::run().value(),0); }
"#,
    );
}
