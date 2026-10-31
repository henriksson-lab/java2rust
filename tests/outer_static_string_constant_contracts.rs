#[path = "common/mod.rs"]
mod common;

#[test]
fn outer_string_constants_keep_message_content_and_interned_identity() {
    // Match the production translator's worker stack for this unoptimized
    // compiler path; all Java and generated-code assertions run unchanged.
    std::thread::Builder::new().stack_size(8 * 1024 * 1024).spawn(|| {
    common::verify_java_fixture_zero_contract(
        "outer_static_string_constant", "OuterStaticStringConstantProbe",
        "tests/fixtures/OuterStaticStringConstantProbe.java",
        include_str!("fixtures/OuterStaticStringConstantProbe.java"),
        r#"
trait Value { fn value(self) -> i32; }
impl Value for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> Value for Result<i32,E> { fn value(self) -> i32 { self.unwrap() } }
#[test] fn original_java_outer_constant_contract() { assert_eq!(OuterStaticStringConstantProbe::run().value(),0); }
"#,
    );
    }).unwrap().join().unwrap();
}

#[test]
fn outer_static_string_constant_keep_their_contract_in_production_assembly() {
    let source = include_str!("fixtures/OuterStaticStringConstantProbe.java");
    common::verify_java_sources_zero_contract("OuterStaticStringConstantProbe",
        &[("tests/fixtures/OuterStaticStringConstantProbe.java", source)]);
    common::cargo_run_translated_batch_sources("outer_static_string_constant_production",
        &[new_java2rust::BatchSource::new("OuterStaticStringConstantProbe.java",source)],
        r#"
trait Value { fn value(self) -> i32; }
impl Value for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> Value for Result<i32,E> { fn value(self) -> i32 { self.unwrap() } }
fn main() { assert_eq!(translated::OuterStaticStringConstantProbe::run().value(),0); }
"#,
    );
}
