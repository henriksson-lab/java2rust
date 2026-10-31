#[path = "common/mod.rs"]
mod common;

#[test]
fn generic_stream_suppliers_preserve_lazy_nullable_checked_results() {
    // Match the production translator's worker stack for this unoptimized
    // compiler path; all Java and generated-code assertions run unchanged.
    std::thread::Builder::new().stack_size(8 * 1024 * 1024).spawn(|| {
    common::verify_java_fixture_zero_contract(
        "generic_stream_supplier", "GenericStreamSupplierProbe",
        "tests/fixtures/GenericStreamSupplierProbe.java",
        include_str!("fixtures/GenericStreamSupplierProbe.java"),
        r#"
mod contract_probe {
use super::*;
trait Value { fn value(self) -> i32; }
impl Value for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> Value for Result<i32,E> { fn value(self) -> i32 { self.unwrap() } }
#[test] fn original_java_collection_descriptor_contract() { assert_eq!(GenericStreamSupplierProbe::run().value(),0); }
}
"#,
    );
    }).unwrap().join().unwrap();
}

#[test]
fn generic_stream_supplier_keep_their_contract_in_production_assembly() {
    let source = include_str!("fixtures/GenericStreamSupplierProbe.java");
    common::verify_java_sources_zero_contract("GenericStreamSupplierProbe",
        &[("tests/fixtures/GenericStreamSupplierProbe.java", source)]);
    common::cargo_run_translated_batch_sources("generic_stream_supplier_production",
        &[new_java2rust::BatchSource::new("GenericStreamSupplierProbe.java",source)],
        r#"
trait Value { fn value(self) -> i32; }
impl Value for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> Value for Result<i32,E> { fn value(self) -> i32 { self.unwrap() } }
fn main() { assert_eq!(translated::GenericStreamSupplierProbe::run().value(),0); }
"#,
    );
}
