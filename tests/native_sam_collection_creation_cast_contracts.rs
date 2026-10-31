#[path = "common/mod.rs"]
mod common;

#[test]
fn exact_creation_casts_at_storage_writers_preserve_callback_contracts() {
    // Match the production translator's worker stack for this unoptimized
    // compiler path; all Java and generated-code assertions run unchanged.
    std::thread::Builder::new().stack_size(8 * 1024 * 1024).spawn(|| {
    common::verify_java_fixture_zero_contract(
        "native_sam_collection_creation_cast", "NativeSamCollectionCreationCastProbe",
        "tests/fixtures/NativeSamCollectionCreationCastProbe.java",
        include_str!("fixtures/NativeSamCollectionCreationCastProbe.java"),
        r#"
trait Value { fn value(self) -> i32; }
impl Value for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> Value for Result<i32,E> { fn value(self) -> i32 { self.unwrap() } }
#[test] fn original_java_collection_descriptor_contract() { assert_eq!(NativeSamCollectionCreationCastProbe::run().value(),0); }
"#,
    );
    }).unwrap().join().unwrap();
}

#[test]
fn native_sam_collection_creation_cast_keep_their_contract_in_production_assembly() {
    let source = include_str!("fixtures/NativeSamCollectionCreationCastProbe.java");
    common::verify_java_sources_zero_contract("NativeSamCollectionCreationCastProbe",
        &[("tests/fixtures/NativeSamCollectionCreationCastProbe.java", source)]);
    common::cargo_run_translated_batch_sources("native_sam_collection_creation_cast_production",
        &[new_java2rust::BatchSource::new("NativeSamCollectionCreationCastProbe.java",source)],
        r#"
trait Value { fn value(self) -> i32; }
impl Value for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> Value for Result<i32,E> { fn value(self) -> i32 { self.unwrap() } }
fn main() { assert_eq!(translated::NativeSamCollectionCreationCastProbe::run().value(),0); }
"#,
    );
}
