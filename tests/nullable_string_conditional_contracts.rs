#[path = "common/mod.rs"]
mod common;
const SOURCE: &str = include_str!("fixtures/CliStringNullableStagingProbe.java");
const ADAPTER: &str = r#"
mod nullable_string_probe {
    use super::*;
    trait ResultValue { fn value(self); }
    impl ResultValue for () { fn value(self) {} }
    impl<E: std::fmt::Debug> ResultValue for Result<(), E> {
        fn value(self) { self.unwrap() }
    }
    pub fn check() { CliStringNullableStagingProbe::main(&[]).value(); }
}
"#;

#[test]
fn nullable_string_conditional_preserves_standalone_semantics() {
    std::thread::Builder::new().stack_size(8 * 1024 * 1024).spawn(|| {
        let tests: &'static str = Box::leak(format!(
            "{ADAPTER}\n#[test] fn nullable_conditional() {{ nullable_string_probe::check(); }}\n"
        ).into_boxed_str());
        common::verify_java_fixture_zero_contract(
            "nullable_string_conditional", "CliStringNullableStagingProbe",
            "tests/fixtures/CliStringNullableStagingProbe.java", SOURCE, tests,
        );
    }).unwrap().join().unwrap();
}

#[test]
fn nullable_string_conditional_preserves_production_semantics() {
    common::verify_java_sources_zero_contract("CliStringNullableStagingProbe",
        &[("tests/fixtures/CliStringNullableStagingProbe.java", SOURCE)]);
    let harness = format!("use translated::*;\n{ADAPTER}\nfn main() {{ nullable_string_probe::check(); }}\n");
    let (observed, _) = common::cargo_observe_translated_batch_sources(
        "nullable_string_conditional_production",
        &[new_java2rust::BatchSource::new("nullable_string_conditional.java", SOURCE)], &harness,
    );
    assert_eq!(observed.stdout, "0\n");
}
