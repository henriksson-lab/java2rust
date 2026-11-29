#[path = "common/mod.rs"]
mod common;

#[test]
fn original_qualified_paths_sam_preserves_native_path_behavior() {
    let source = include_str!("fixtures/NativePathOriginalProbe.java");
    common::verify_java_sources_zero_contract("NativePathOriginalProbe",
        &[("tests/fixtures/NativePathOriginalProbe.java", source)]);
    let (observed, _) = common::cargo_observe_translated_batch_sources_with_original_analysis(
        "native_path_qualified_original_owner",
        &[new_java2rust::BatchSource::new("NativePathOriginalProbe.java", source)],
        r#"use translated::*;
mod qualified_path_probe {
    trait Exit { fn code(self) -> i32; }
    impl Exit for i32 { fn code(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Exit for Result<i32,E> { fn code(self) -> i32 { self.unwrap() } }
    pub fn check() {
        assert_eq!(std::env::var("RUST_MIN_STACK").as_deref(), Ok("8388608"));
        unsafe {
            std::env::set_var("PATH", "");
            std::env::set_var("JAVA_HOME", "/__native_qualified_path_no_jvm__");
        }
        assert_eq!(super::NativePathOriginalProbe::run().code(), 0);
    }
}
fn main() { qualified_path_probe::check(); println!("0"); }
"#,
    );
    assert_eq!(observed.stdout, "0\n");
}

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
