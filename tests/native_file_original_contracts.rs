#[path = "common/mod.rs"]
mod common;

#[test]
fn native_file_original_owner_preserves_object_string_and_constructor_reference_contracts() {
    let source = include_str!("fixtures/NativeFileOriginalProbe.java");
    common::verify_java_sources_zero_contract(
        "NativeFileOriginalProbe",
        &[("tests/fixtures/NativeFileOriginalProbe.java", source)],
    );
    common::cargo_run_translated_batch_sources(
        "native_file_original_owner",
        &[new_java2rust::BatchSource::new(
            "NativeFileOriginalProbe.java",
            source,
        )],
        r#"
mod native_file_probe {
    trait Exit { fn value(self) -> i32; }
    impl Exit for i32 { fn value(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Exit for Result<i32, E> {
        fn value(self) -> i32 { self.unwrap() }
    }
    pub fn run() { assert_eq!(translated::NativeFileOriginalProbe::run().value(), 0); }
}
fn main() { native_file_probe::run(); }
"#,
    );
}
