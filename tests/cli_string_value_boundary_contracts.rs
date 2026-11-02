#[path = "common/mod.rs"]
mod common;
const SOURCE: &str = include_str!("fixtures/CliStringBoundaryProbe.java");
const ADAPTER: &str = r#"
mod cli_string_boundary_probe {
    use super::*;
    trait ResultValue { fn value(self); }
    impl ResultValue for () { fn value(self) {} }
    impl<E: std::fmt::Debug> ResultValue for Result<(), E> {
        fn value(self) { self.unwrap() }
    }
    pub fn check() { CliStringBoundaryProbe::main(&[]).value(); }
}
"#;

#[test]
fn cli_string_value_boundaries_preserves_standalone_semantics() {
    std::thread::Builder::new().stack_size(8 * 1024 * 1024).spawn(|| {
        let tests: &'static str = Box::leak(format!(
            "{ADAPTER}\n#[test] fn cli_string_boundaries() {{ cli_string_boundary_probe::check(); }}\n"
        ).into_boxed_str());
        common::verify_java_fixture_zero_contract(
            "cli_string_value_boundaries", "CliStringBoundaryProbe",
            "tests/fixtures/CliStringBoundaryProbe.java", SOURCE, tests,
        );
    }).unwrap().join().unwrap();
}

#[test]
fn cli_string_value_boundaries_preserves_production_semantics() {
    common::verify_java_sources_zero_contract("CliStringBoundaryProbe",
        &[("tests/fixtures/CliStringBoundaryProbe.java", SOURCE)]);
    let harness = format!("use translated::*;\n{ADAPTER}\nfn main() {{ cli_string_boundary_probe::check(); }}\n");
    let (observed, _) = common::cargo_observe_translated_batch_sources(
        "cli_string_value_boundaries_production",
        &[new_java2rust::BatchSource::new("cli_string_value_boundaries.java", SOURCE)], &harness,
    );
    assert_eq!(observed.stdout, "0\n");
}
