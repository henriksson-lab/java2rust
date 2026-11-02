#[path = "common/mod.rs"]
mod common;
const SOURCE: &str = include_str!("fixtures/RefinedNativeStringEqualityProbe.java");
const ADAPTER: &str = r#"
mod refined_string_equals_probe {
    use super::*;
    trait ResultValue { fn value(self); }
    impl ResultValue for () { fn value(self) {} }
    impl<E: std::fmt::Debug> ResultValue for Result<(), E> {
        fn value(self) { self.unwrap() }
    }
    pub fn check() { RefinedNativeStringEqualityProbe::main(&[]).value(); }
}
"#;

#[test]
fn refined_native_string_equality_preserves_standalone_semantics() {
    std::thread::Builder::new().stack_size(8 * 1024 * 1024).spawn(|| {
        let tests: &'static str = Box::leak(format!(
            "{ADAPTER}\n#[test] fn refined_string_equals() {{ refined_string_equals_probe::check(); }}\n"
        ).into_boxed_str());
        common::verify_java_fixture_zero_contract(
            "refined_native_string_equality", "RefinedNativeStringEqualityProbe",
            "tests/fixtures/RefinedNativeStringEqualityProbe.java", SOURCE, tests,
        );
    }).unwrap().join().unwrap();
}

#[test]
fn refined_native_string_equality_preserves_production_semantics() {
    common::verify_java_sources_zero_contract("RefinedNativeStringEqualityProbe",
        &[("tests/fixtures/RefinedNativeStringEqualityProbe.java", SOURCE)]);
    let harness = format!("use translated::*;\n{ADAPTER}\nfn main() {{ refined_string_equals_probe::check(); }}\n");
    let (observed, _) = common::cargo_observe_translated_batch_sources(
        "refined_native_string_equality_production",
        &[new_java2rust::BatchSource::new("refined_native_string_equality.java", SOURCE)], &harness,
    );
    assert_eq!(observed.stdout, "0\n");
}
