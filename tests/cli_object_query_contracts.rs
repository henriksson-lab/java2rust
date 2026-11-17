#[path = "common/mod.rs"]
mod common;
const SOURCE: &str=include_str!("fixtures/CliObjectQueryProbe.java");
const POLICY_SOURCE: &str=include_str!("fixtures/ThrowingCollectionPolicyProbe.java");

#[test]
fn mixed_object_queries_preserve_original_equals_headers_errors_and_argument_order() {
    common::verify_java_sources_zero_contract("CliObjectQueryProbe",
        &[("tests/fixtures/CliObjectQueryProbe.java",SOURCE)]);
    common::verify_java_sources_zero_contract("ThrowingCollectionPolicyProbe",
        &[("tests/fixtures/ThrowingCollectionPolicyProbe.java",POLICY_SOURCE)]);
    let harness=r#"
mod object_query_entry {
    trait Completion { fn value(self)->i32; }
    impl Completion for i32 { fn value(self)->i32 { self } }
    impl<E:std::fmt::Debug> Completion for Result<i32,E> {
        fn value(self)->i32 { self.expect("translated Object query caller") }
    }
    pub fn run() {
        assert_eq!(translated::CliObjectQueryProbe::run().value(),0);
        assert_eq!(translated::ThrowingCollectionPolicyProbe::run().value(),0);
        println!("0");
    }
}
fn main() { object_query_entry::run(); }
"#;
    let (observed,_)=common::cargo_observe_translated_batch_sources_with_original_analysis("cli_object_queries",
        &[new_java2rust::BatchSource::new("CliObjectQueryProbe.java",SOURCE),
          new_java2rust::BatchSource::new("ThrowingCollectionPolicyProbe.java",POLICY_SOURCE)],harness);
    assert_eq!(observed.stdout,"0\n");
}
