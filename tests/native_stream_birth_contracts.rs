#[path = "common/mod.rs"]
mod common;

#[test]
fn source_collection_stream_birth_preserves_stored_null_items_and_lazy_identity() {
    const SOURCE: &str = include_str!(
        "fixtures/native_stream_birth/SourceCollectionStreamBirthProbe.java"
    );
    common::verify_java_sources_zero_contract(
        "SourceCollectionStreamBirthProbe",
        &[(
            "tests/fixtures/native_stream_birth/SourceCollectionStreamBirthProbe.java",
            SOURCE,
        )],
    );
    let (observed, _) = common::cargo_observe_translated_batch_sources_with_original_analysis(
        "native_source_collection_stream_birth",
        &[new_java2rust::BatchSource::new(
            "SourceCollectionStreamBirthProbe.java",
            SOURCE,
        )],
        r#"use translated::*;
mod collection_stream_probe {
    trait Exit { fn code(self) -> i32; }
    impl Exit for i32 { fn code(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Exit for Result<i32,E> { fn code(self) -> i32 { self.unwrap() } }
    pub fn check() {
        assert_eq!(std::env::var("RUST_MIN_STACK").as_deref(), Ok("8388608"));
        unsafe {
            std::env::set_var("PATH", "");
            std::env::set_var("JAVA_HOME", "/__native_collection_stream_no_jvm__");
        }
        assert_eq!(super::SourceCollectionStreamBirthProbe::run().code(), 0);
    }
}
fn main() { collection_stream_probe::check(); println!("0"); }
"#,
    );
    assert_eq!(observed.stdout, "0\n");
}
