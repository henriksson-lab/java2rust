#[path = "common/mod.rs"]
mod common;

#[test]
fn bound_references_select_nominal_overloads_and_keep_null_check_timing() {
    // Match the production translator's worker stack for this unoptimized
    // compiler path; all Java and generated-code assertions run unchanged.
    std::thread::Builder::new().stack_size(8 * 1024 * 1024).spawn(|| {
    common::verify_java_fixture_zero_contract(
        "bound_sam_descriptor", "BoundSamDescriptorProbe",
        "tests/fixtures/BoundSamDescriptorProbe.java",
        include_str!("fixtures/BoundSamDescriptorProbe.java"),
        r#"
trait Value { fn value(self) -> i32; }
impl Value for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> Value for Result<i32,E> { fn value(self) -> i32 { self.unwrap() } }
#[test] fn original_java_bound_descriptor_contract() { assert_eq!(BoundSamDescriptorProbe::run().value(),0); }
"#,
    );
    }).unwrap().join().unwrap();
}

#[test]
fn bound_sam_descriptor_keep_their_contract_in_production_assembly() {
    let source = include_str!("fixtures/BoundSamDescriptorProbe.java");
    common::verify_java_sources_zero_contract("BoundSamDescriptorProbe",
        &[("tests/fixtures/BoundSamDescriptorProbe.java", source)]);
    common::cargo_run_translated_batch_sources("bound_sam_descriptor_production",
        &[new_java2rust::BatchSource::new("BoundSamDescriptorProbe.java",source)],
        r#"
trait Value { fn value(self) -> i32; }
impl Value for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> Value for Result<i32,E> { fn value(self) -> i32 { self.unwrap() } }
fn main() { assert_eq!(translated::BoundSamDescriptorProbe::run().value(),0); }
"#,
    );
}
