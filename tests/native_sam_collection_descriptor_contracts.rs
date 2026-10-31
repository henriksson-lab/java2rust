#[path = "common/mod.rs"]
mod common;

#[test]
fn collection_views_keep_nominal_sam_descriptors_and_nullable_arguments() {
    // Match the production translator's worker stack for this unoptimized
    // compiler path; all Java and generated-code assertions run unchanged.
    std::thread::Builder::new().stack_size(8 * 1024 * 1024).spawn(|| {
    common::verify_java_fixture_zero_contract(
        "native_sam_collection_descriptor", "NativeSamCollectionDescriptorProbe",
        "tests/fixtures/NativeSamCollectionDescriptorProbe.java",
        include_str!("fixtures/NativeSamCollectionDescriptorProbe.java"),
        r#"
trait Value { fn value(self) -> i32; }
impl Value for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> Value for Result<i32,E> { fn value(self) -> i32 { self.unwrap() } }
#[test] fn original_java_collection_descriptor_contract() { assert_eq!(NativeSamCollectionDescriptorProbe::run().value(),0); }
"#,
    );
    }).unwrap().join().unwrap();
}

#[test]
fn native_sam_collection_descriptor_keep_their_contract_in_production_assembly() {
    let source = include_str!("fixtures/NativeSamCollectionDescriptorProbe.java");
    common::verify_java_sources_zero_contract("NativeSamCollectionDescriptorProbe",
        &[("tests/fixtures/NativeSamCollectionDescriptorProbe.java", source)]);
    common::cargo_run_translated_batch_sources("native_sam_collection_descriptor_production",
        &[new_java2rust::BatchSource::new("NativeSamCollectionDescriptorProbe.java",source)],
        r#"
trait Value { fn value(self) -> i32; }
impl Value for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> Value for Result<i32,E> { fn value(self) -> i32 { self.unwrap() } }
fn main() { assert_eq!(translated::NativeSamCollectionDescriptorProbe::run().value(),0); }
"#,
    );
}
