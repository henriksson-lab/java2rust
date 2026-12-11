#[path = "common/mod.rs"]
mod common;

#[test]
fn character_case_preserves_native_char_and_code_point_overloads() {
    const PATH: &str = "tests/fixtures/native_character_case/NativeCharacterCaseProbe.java";
    const SOURCE: &str =
        include_str!("fixtures/native_character_case/NativeCharacterCaseProbe.java");
    common::verify_java_sources_zero_contract("NativeCharacterCaseProbe", &[(PATH, SOURCE)]);
    let (observed, _) = common::cargo_observe_translated_batch_sources_with_original_analysis(
        "native_character_case",
        &[new_java2rust::BatchSource::new(
            "NativeCharacterCaseProbe.java",
            SOURCE,
        )],
        r#"mod probe {
    trait Exit { fn code(self) -> i32; }
    impl Exit for i32 { fn code(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Exit for Result<i32, E> {
        fn code(self) -> i32 { self.unwrap() }
    }
    pub fn check() {
        assert_eq!(std::env::var("RUST_MIN_STACK").as_deref(), Ok("8388608"));
        unsafe {
            std::env::set_var("PATH", "");
            std::env::set_var("JAVA_HOME", "/__native_character_case_no_jvm__");
        }
        assert_eq!(translated::NativeCharacterCaseProbe::run().code(), 0);
    }
}
fn main() { probe::check(); println!("0"); }
"#,
    );
    assert_eq!(observed.stdout, "0\n");
}
