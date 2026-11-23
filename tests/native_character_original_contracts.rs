#[path = "common/mod.rs"]
mod common;

#[test]
fn native_character_original_owner_preserves_boxing_sam_and_utf16_contracts() {
    let source = include_str!("fixtures/NativeCharacterOriginalProbe.java");
    common::verify_java_sources_zero_contract(
        "NativeCharacterOriginalProbe",
        &[("tests/fixtures/NativeCharacterOriginalProbe.java", source)],
    );
    common::cargo_run_translated_batch_sources(
        "native_character_original_owner",
        &[new_java2rust::BatchSource::new(
            "NativeCharacterOriginalProbe.java",
            source,
        )],
        r#"
mod native_character_probe {
    trait Exit { fn value(self) -> i32; }
    impl Exit for i32 { fn value(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Exit for Result<i32, E> {
        fn value(self) -> i32 { self.unwrap() }
    }
    pub fn run() { assert_eq!(translated::NativeCharacterOriginalProbe::run().value(), 0); }
}
fn main() { native_character_probe::run(); }
"#,
    );
}
