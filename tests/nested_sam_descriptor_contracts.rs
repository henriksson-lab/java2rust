#[path = "common/mod.rs"]
mod common;

#[test]
fn nested_callbacks_keep_their_own_nominal_descriptor_and_physical_nulls() {
    common::verify_java_fixture_zero_contract(
        "nested_sam_descriptor", "NestedSamDescriptorProbe",
        "tests/fixtures/NestedSamDescriptorProbe.java",
        include_str!("fixtures/NestedSamDescriptorProbe.java"),
        r#"
trait Value { fn value(self) -> i32; }
impl Value for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> Value for Result<i32,E> { fn value(self) -> i32 { self.unwrap() } }
#[test] fn original_java_nested_contract() { assert_eq!(NestedSamDescriptorProbe::run().value(),0); }
"#,
    );
}

#[test]
fn nested_descriptors_survive_production_assembly() {
    let source = include_str!("fixtures/NestedSamDescriptorProbe.java");
    common::verify_java_sources_zero_contract("NestedSamDescriptorProbe",
        &[("tests/fixtures/NestedSamDescriptorProbe.java", source)]);
    common::cargo_run_translated_batch_sources("nested_sam_descriptor_production",
        &[new_java2rust::BatchSource::new("NestedSamDescriptorProbe.java", source)],
        r#"
trait Value { fn value(self) -> i32; }
impl Value for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> Value for Result<i32,E> { fn value(self) -> i32 { self.unwrap() } }
fn main() { assert_eq!(translated::NestedSamDescriptorProbe::run().value(),0); }
"#,
    );
}
