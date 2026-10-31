#[path = "common/mod.rs"]
mod common;

#[test]
fn source_callbacks_keep_the_instantiated_result_domain_and_original_values() {
    common::verify_java_fixture_zero_contract(
        "source_sam_result_domain",
        "SourceSamResultDomainProbe",
        "tests/fixtures/SourceSamResultDomainProbe.java",
        include_str!("fixtures/SourceSamResultDomainProbe.java"),
        r#"
trait Value { fn value(self) -> i32; }
impl Value for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> Value for Result<i32, E> { fn value(self) -> i32 { self.unwrap() } }
#[test] fn original_java_result_contracts() {
    assert_eq!(SourceSamResultDomainProbe::run().value(), 0);
}
"#,
    );
}
