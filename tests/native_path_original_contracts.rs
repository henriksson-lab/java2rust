#[path = "common/mod.rs"]
mod common;

#[test]
fn native_path_original_owner_survives_source_sam_and_cached_file_conversion() {
    let source = include_str!("fixtures/NativePathOriginalProbe.java");
    common::verify_java_sources_zero_contract("NativePathOriginalProbe",
        &[("tests/fixtures/NativePathOriginalProbe.java", source)]);
    common::cargo_run_translated_batch_sources("native_path_original_owner",
        &[new_java2rust::BatchSource::new("NativePathOriginalProbe.java", source)],
        r#"
mod native_path_probe {
    trait Exit { fn value(self) -> i32; }
    impl Exit for i32 { fn value(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Exit for Result<i32, E> { fn value(self) -> i32 { self.unwrap() } }
    pub fn run() { assert_eq!(translated::NativePathOriginalProbe::run().value(), 0); }
}
fn main() { native_path_probe::run(); }
"#);
}
