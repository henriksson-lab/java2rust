#[path = "common/mod.rs"]
mod common;

#[test]
fn native_print_writer_original_owner_preserves_nested_output_and_stream_errors() {
    let source = include_str!("fixtures/NativePrintWriterOriginalProbe.java");
    common::verify_java_sources_zero_contract(
        "NativePrintWriterOriginalProbe",
        &[("tests/fixtures/NativePrintWriterOriginalProbe.java", source)],
    );
    common::cargo_run_translated_batch_sources(
        "native_print_writer_original_owner",
        &[new_java2rust::BatchSource::new("NativePrintWriterOriginalProbe.java", source)],
        r#"
mod native_print_writer_probe {
    trait Exit { fn value(self) -> i32; }
    impl Exit for i32 { fn value(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Exit for Result<i32, E> {
        fn value(self) -> i32 { self.unwrap() }
    }
    pub fn run() { assert_eq!(translated::NativePrintWriterOriginalProbe::run().value(), 0); }
}
fn main() { native_print_writer_probe::run(); }
"#,
    );
}
