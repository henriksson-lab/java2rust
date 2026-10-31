#[path = "common/mod.rs"]
mod common;

#[test]
fn generic_stream_supplier_domainss_preserve_lazy_nullable_checked_results() {
    // Match the production translator's worker stack for this unoptimized
    // compiler path; all Java and generated-code assertions run unchanged.
    std::thread::Builder::new().stack_size(8 * 1024 * 1024).spawn(|| {
    common::verify_java_fixture_zero_contract(
        "generic_stream_supplier_domains", "GenericStreamSupplierContractsProbe",
        "tests/fixtures/GenericStreamSupplierContractsProbe.java",
        include_str!("fixtures/GenericStreamSupplierContractsProbe.java"),
        r#"
mod contract_probe {
use super::*;
trait Value { fn value(self) -> i32; }
impl Value for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> Value for Result<i32,E> { fn value(self) -> i32 { self.unwrap() } }
#[test] fn original_java_collection_descriptor_contract() { assert_eq!(GenericStreamSupplierContractsProbe::run().value(),0); }
}
"#,
    );
    }).unwrap().join().unwrap();
}

#[test]
fn generic_stream_supplier_domains_keep_their_contract_in_production_assembly() {
    let source = include_str!("fixtures/GenericStreamSupplierContractsProbe.java");
    common::verify_java_sources_zero_contract("GenericStreamSupplierContractsProbe",
        &[("tests/fixtures/GenericStreamSupplierContractsProbe.java", source)]);
    common::cargo_run_translated_batch_sources("generic_stream_supplier_domains_production",
        &[new_java2rust::BatchSource::new("GenericStreamSupplierContractsProbe.java",source)],
        r#"
trait Value { fn value(self) -> i32; }
impl Value for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> Value for Result<i32,E> { fn value(self) -> i32 { self.unwrap() } }
fn main() { assert_eq!(translated::GenericStreamSupplierContractsProbe::run().value(),0); }
"#,
    );
}
