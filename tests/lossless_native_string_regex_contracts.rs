#[path = "common/mod.rs"]
mod common;
const SOURCE: &str = include_str!("fixtures/lossless_native_string_regex.java");
const ADAPTER: &str = r#"
mod native_regex_probe {
    use super::*;
    trait RunValue { fn value(self) -> i32; }
    impl RunValue for i32 { fn value(self) -> i32 { self } }
    impl<E: std::fmt::Debug> RunValue for Result<i32, E> { fn value(self) -> i32 { self.unwrap() } }
    pub fn check() { assert_eq!(LosslessNativeStringRegexProbe::run().value(), 0); }
}
"#;
#[test]
fn lossless_native_string_regex_standalone_contract() {
    std::thread::Builder::new()
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let tests: &'static str = Box::leak(
                format!(
                    "{ADAPTER}\n#[test] fn native_regex() {{ native_regex_probe::check(); }}\n"
                )
                .into_boxed_str(),
            );
            common::verify_java_fixture_zero_contract(
                "lossless_native_string_regex",
                "LosslessNativeStringRegexProbe",
                "tests/fixtures/lossless_native_string_regex.java",
                SOURCE,
                tests,
            );
        })
        .unwrap()
        .join()
        .unwrap();
}
#[test]
fn lossless_native_string_regex_production_contract() {
    common::verify_java_sources_zero_contract(
        "LosslessNativeStringRegexProbe",
        &[("tests/fixtures/lossless_native_string_regex.java", SOURCE)],
    );
    let harness = format!(
        "use translated::*;\n{ADAPTER}\nfn main() {{ native_regex_probe::check(); println!(\"0\"); }}\n"
    );
    let (observed, _) = common::cargo_observe_translated_batch_sources(
        "lossless_native_string_regex_production",
        &[new_java2rust::BatchSource::new(
            "lossless_native_string_regex.java",
            SOURCE,
        )],
        &harness,
    );
    assert_eq!(observed.stdout, "0\n");
}
#[test]
fn lossless_native_string_regex_emits_checked_reference_contract() {
    std::thread::Builder::new().stack_size(8 * 1024 * 1024).spawn(|| {
        let source = "class RegexEmissionProbe { static String change(String input, String regex, String replacement) { return input.replaceAll(regex, replacement); } static boolean test(String input, String regex) { return input.matches(regex); } }";
        let result = new_java2rust::translate_source(source);
        let owner = result.rust.split("impl RegexEmissionProbe {").nth(1).expect("source owner");
        assert!(owner.contains("java_string_replace_all_result"));
        assert!(owner.contains("java_string_matches_result"));
        assert!(owner.contains("__java_call_receiver"));
        assert!(owner.contains("__java_call_argument_0"));
        assert!(!owner.contains("JavaString::fresh(java_string_replace"));
    }).unwrap().join().unwrap();
}
