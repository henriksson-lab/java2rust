#[path = "common/mod.rs"]
mod common;

#[test]
fn native_optional_references_preserve_lazy_nullable_checked_results() {
    // Match the production translator's worker stack for this unoptimized
    // compiler path; all Java and generated-code assertions run unchanged.
    std::thread::Builder::new().stack_size(8 * 1024 * 1024).spawn(|| {
    common::verify_java_fixture_zero_contract(
        "native_optional_reference", "NativeOptionalReferenceProbe",
        "tests/fixtures/NativeOptionalReferenceProbe.java",
        include_str!("fixtures/NativeOptionalReferenceProbe.java"),
        r#"
mod contract_probe {
use super::*;
trait Value { fn value(self) -> i32; }
impl Value for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> Value for Result<i32,E> { fn value(self) -> i32 { self.unwrap() } }
#[test] fn original_java_collection_descriptor_contract() { assert_eq!(NativeOptionalReferenceProbe::run().value(),0); }
}
"#,
    );
    }).unwrap().join().unwrap();
}

#[test]
fn native_optional_reference_keep_their_contract_in_production_assembly() {
    let source = include_str!("fixtures/NativeOptionalReferenceProbe.java");
    common::verify_java_sources_zero_contract("NativeOptionalReferenceProbe",
        &[("tests/fixtures/NativeOptionalReferenceProbe.java", source)]);
    common::cargo_run_translated_batch_sources("native_optional_reference_production",
        &[new_java2rust::BatchSource::new("NativeOptionalReferenceProbe.java",source)],
        r#"
trait Value { fn value(self) -> i32; }
impl Value for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> Value for Result<i32,E> { fn value(self) -> i32 { self.unwrap() } }
fn main() { assert_eq!(translated::NativeOptionalReferenceProbe::run().value(),0); }
"#,
    );
}
