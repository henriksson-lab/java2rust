#[path = "common/mod.rs"]
mod common;
const SOURCE: &str = include_str!("fixtures/retained_array_unary.java");
const ADAPTER: &str = r#"
mod retained_array_unary_probe {
    use super::*;
    trait ResultValue { fn value(self) -> i32; }
    impl ResultValue for i32 { fn value(self) -> i32 { self } }
    impl<E: std::fmt::Debug> ResultValue for Result<i32, E> {
        fn value(self) -> i32 { self.unwrap() }
    }
    pub fn check() { assert_eq!(RetainedArrayUnaryProbe::run().value(), 0); }
}
"#;

#[test]
fn retained_array_unary_preserves_standalone_semantics() {
    std::thread::Builder::new().stack_size(8 * 1024 * 1024).spawn(|| {
        let tests: &'static str = Box::leak(format!(
            "{ADAPTER}\n#[test] fn retained_array_unary() {{ retained_array_unary_probe::check(); }}\n"
        ).into_boxed_str());
        common::verify_java_fixture_zero_contract(
            "retained_array_unary", "RetainedArrayUnaryProbe",
            "tests/fixtures/retained_array_unary.java", SOURCE, tests,
        );
    }).unwrap().join().unwrap();
}

#[test]
fn retained_array_unary_preserves_production_semantics() {
    common::verify_java_sources_zero_contract("RetainedArrayUnaryProbe",
        &[("tests/fixtures/retained_array_unary.java", SOURCE)]);
    let harness = format!("use translated::*;\n{ADAPTER}\nfn main() {{ retained_array_unary_probe::check(); println!(\"0\"); }}\n");
    let (observed, _) = common::cargo_observe_translated_batch_sources(
        "retained_array_unary_production",
        &[new_java2rust::BatchSource::new("retained_array_unary.java", SOURCE)], &harness,
    );
    assert_eq!(observed.stdout, "0\n");
}
