mod common;

#[test]
fn source_number_call_results_retain_headers_aliases_null_and_exceptions() {
    let fixture = "tests/fixtures/source_result_header/SourceNumberHeaderProbe.java";
    let source = include_str!("fixtures/source_result_header/SourceNumberHeaderProbe.java");
    common::verify_java_sources_zero_contract("p.SourceNumberHeaderProbe", &[(fixture, source)]);
    let sources = [new_java2rust::BatchSource::new(fixture, source)];
    common::cargo_run_translated_batch_sources(
        "source_number_result_headers", &sources,
        r#"
mod result_header_probe {
    trait Exit { fn value(self) -> i32; }
    impl Exit for i32 { fn value(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Exit for Result<i32, E> {
        fn value(self) -> i32 { self.unwrap() }
    }
    pub fn check() { assert_eq!(translated::SourceNumberHeaderProbe::run().value(), 0); }
}
fn main() { result_header_probe::check(); }
"#,
    );
}
