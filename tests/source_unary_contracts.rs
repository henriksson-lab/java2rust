mod common;
#[test]
fn source_unary_fields_promote_without_repeating_evaluation_or_losing_updates() {
    let path = "tests/fixtures/source_unary/SourceUnaryProbe.java";
    let source = include_str!("fixtures/source_unary/SourceUnaryProbe.java");
    common::verify_java_sources_zero_contract("p.SourceUnaryProbe", &[(path, source)]);
    let sources = [new_java2rust::BatchSource::new(path, source)];
    common::cargo_run_translated_batch_sources("source_unary_fields", &sources, r#"
mod unary_probe {
    trait Exit { fn code(self) -> i32; }
    impl Exit for i32 { fn code(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Exit for Result<i32,E> { fn code(self) -> i32 { self.unwrap() } }
    pub fn check() { assert_eq!(translated::SourceUnaryProbe::run().code(), 0); }
}
fn main() { unary_probe::check(); }
"#);
}
