#[path = "common/mod.rs"]
mod common;

#[test]
fn native_character_identifier_char_matches_full_java19_domain_and_checked_unboxing() {
    const SOURCE: &str =
        include_str!("fixtures/native_character_identifier/NativeCharacterIdentifierProbe.java");
    common::verify_java_sources_zero_contract(
        "NativeCharacterIdentifierProbe",
        &[(
            "tests/fixtures/native_character_identifier/NativeCharacterIdentifierProbe.java",
            SOURCE,
        )],
    );
    let (observed, _) = common::cargo_observe_translated_batch_sources_with_original_analysis(
        "native_character_identifier_char",
        &[new_java2rust::BatchSource::new(
            "NativeCharacterIdentifierProbe.java",
            SOURCE,
        )],
        r#"use translated::*;
mod native_identifier_probe {
    trait Exit { fn code(self) -> i32; }
    impl Exit for i32 { fn code(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Exit for Result<i32,E> { fn code(self) -> i32 { self.unwrap() } }
    pub fn check() {
        assert_eq!(std::env::var("RUST_MIN_STACK").as_deref(), Ok("8388608"));
        unsafe {
            std::env::set_var("PATH", "");
            std::env::set_var("JAVA_HOME", "/__native_character_identifier_no_jvm__");
        }
        assert_eq!(super::NativeCharacterIdentifierProbe::run().code(), 0);
    }
}
fn main() { native_identifier_probe::check(); println!("0"); }
"#,
    );
    assert_eq!(observed.stdout, "0\n");
}
