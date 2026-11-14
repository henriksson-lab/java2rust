mod common;
#[test]
fn generic_field_arguments_retain_headers_identity_nulls_and_source_object_dispatch() {
    let path = "tests/fixtures/field_header/SourceFieldHeaderProbe.java";
    let source = include_str!("fixtures/field_header/SourceFieldHeaderProbe.java");
    common::verify_java_sources_zero_contract("p.SourceFieldHeaderProbe", &[(path, source)]);
    common::cargo_run_translated_batch_sources("field_source_header_contracts",
        &[new_java2rust::BatchSource::new(path, source)], r#"
mod field_header_probe {
    trait Exit { fn code(self) -> i32; }
    impl Exit for i32 { fn code(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Exit for Result<i32,E> { fn code(self) -> i32 { self.unwrap() } }
    pub fn check() { assert_eq!(translated::SourceFieldHeaderProbe::run().code(), 0); }
}
fn main() { field_header_probe::check(); }
"#);
}
