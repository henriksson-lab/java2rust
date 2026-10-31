#[path = "common/mod.rs"]
mod common;

#[test]
fn method_reference_adapters_preserve_result_unboxing_and_invocation_timing() {
    // Match the production translator's worker stack for this unoptimized
    // compiler path; all Java and generated-code assertions run unchanged.
    std::thread::Builder::new().stack_size(8 * 1024 * 1024).spawn(|| {
    common::verify_java_fixture_zero_contract(
        "reference_adapter_runtime", "ReferenceAdapterRuntimeProbe",
        "tests/fixtures/ReferenceAdapterRuntimeProbe.java",
        include_str!("fixtures/ReferenceAdapterRuntimeProbe.java"),
        r#"
trait Value { fn value(self) -> i32; }
impl Value for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> Value for Result<i32,E> { fn value(self) -> i32 { self.unwrap() } }
#[test] fn original_java_reference_adapter_contract() { assert_eq!(ReferenceAdapterRuntimeProbe::run().value(),0); }
"#,
    );
    }).unwrap().join().unwrap();
}

#[test]
fn reference_adapter_runtime_keep_their_contract_in_production_assembly() {
    let source = include_str!("fixtures/ReferenceAdapterRuntimeProbe.java");
    common::verify_java_sources_zero_contract("ReferenceAdapterRuntimeProbe",
        &[("tests/fixtures/ReferenceAdapterRuntimeProbe.java", source)]);
    common::cargo_run_translated_batch_sources("reference_adapter_runtime_production",
        &[new_java2rust::BatchSource::new("ReferenceAdapterRuntimeProbe.java",source)],
        r#"
trait Value { fn value(self) -> i32; }
impl Value for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> Value for Result<i32,E> { fn value(self) -> i32 { self.unwrap() } }
fn main() { assert_eq!(translated::ReferenceAdapterRuntimeProbe::run().value(),0); }
"#,
    );
}
