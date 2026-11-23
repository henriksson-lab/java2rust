#[path = "common/mod.rs"]
mod common;

#[test]
fn native_file_input_stream_original_owner_preserves_constructor_sam_and_base_aliases() {
    let source = include_str!("fixtures/NativeFileInputStreamOriginalProbe.java");
    common::verify_java_sources_zero_contract(
        "NativeFileInputStreamOriginalProbe",
        &[("tests/fixtures/NativeFileInputStreamOriginalProbe.java", source)],
    );
    common::cargo_run_translated_batch_sources(
        "native_file_input_stream_original_owner",
        &[new_java2rust::BatchSource::new(
            "NativeFileInputStreamOriginalProbe.java",
            source,
        )],
        r#"
mod native_file_input_stream_probe {
    trait Exit { fn value(self) -> i32; }
    impl Exit for i32 { fn value(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Exit for Result<i32, E> {
        fn value(self) -> i32 { self.unwrap() }
    }
    pub fn run() { assert_eq!(translated::NativeFileInputStreamOriginalProbe::run().value(), 0); }
}
fn main() { native_file_input_stream_probe::run(); }
"#,
    );
}
