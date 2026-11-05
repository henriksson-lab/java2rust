#[path = "common/mod.rs"]
mod common;
const SOURCE: &str = include_str!("fixtures/marker_namespace.java");
const ADAPTER: &str = r#"
mod marker_namespace_probe {
    use super::*;
    trait ResultValue { fn value(self) -> i32; }
    impl ResultValue for i32 { fn value(self) -> i32 { self } }
    impl<E: std::fmt::Debug> ResultValue for Result<i32, E> {
        fn value(self) -> i32 { self.unwrap() }
    }
    pub fn check() { assert_eq!(MarkerNamespaceProbe::run().value(), 0); }
}
"#;

#[test]
fn runtime_marker_names_preserve_standalone_semantics() {
    std::thread::Builder::new().stack_size(8 * 1024 * 1024).spawn(|| {
        let tests: &'static str = Box::leak(format!(
            "{ADAPTER}\n#[test] fn marker_namespace() {{ marker_namespace_probe::check(); }}\n"
        ).into_boxed_str());
        common::verify_java_fixture_zero_contract(
            "runtime_marker_names", "MarkerNamespaceProbe",
            "tests/fixtures/marker_namespace.java", SOURCE, tests,
        );
    }).unwrap().join().unwrap();
}

#[test]
fn runtime_marker_names_preserve_production_semantics() {
    common::verify_java_sources_zero_contract("MarkerNamespaceProbe",
        &[("tests/fixtures/marker_namespace.java", SOURCE)]);
    let harness = format!("use translated::*;\n{ADAPTER}\nfn main() {{ marker_namespace_probe::check(); println!(\"0\"); }}\n");
    let (observed, _) = common::cargo_observe_translated_batch_sources(
        "runtime_marker_names_production",
        &[new_java2rust::BatchSource::new("marker_namespace.java", SOURCE)], &harness,
    );
    assert_eq!(observed.stdout, "0\n");
}
