#[path = "common/mod.rs"]
mod common;
const SOURCE: &str = include_str!("fixtures/source_producer_result_order.java");
const ADAPTER: &str = r#"
mod producer_order_probe {
    use super::*;
    trait ResultValue { fn value(self) -> i32; }
    impl ResultValue for i32 { fn value(self) -> i32 { self } }
    impl<E: std::fmt::Debug> ResultValue for Result<i32, E> {
        fn value(self) -> i32 { self.unwrap() }
    }
    pub fn check() { assert_eq!(ProducerResultManagedProbe::run().value(), 0); }
}
"#;

#[test]
fn source_producer_result_order_preserves_standalone_semantics() {
    std::thread::Builder::new().stack_size(8 * 1024 * 1024).spawn(|| {
        let tests: &'static str = Box::leak(format!(
            "{ADAPTER}\n#[test] fn producer_order() {{ producer_order_probe::check(); }}\n"
        ).into_boxed_str());
        common::verify_java_fixture_zero_contract(
            "source_producer_result_order", "ProducerResultManagedProbe",
            "tests/fixtures/source_producer_result_order.java", SOURCE, tests,
        );
    }).unwrap().join().unwrap();
}

#[test]
fn source_producer_result_order_preserves_production_semantics() {
    common::verify_java_sources_zero_contract("ProducerResultManagedProbe",
        &[("tests/fixtures/source_producer_result_order.java", SOURCE)]);
    let harness = format!("use translated::*;\n{ADAPTER}\nfn main() {{ producer_order_probe::check(); println!(\"0\"); }}\n");
    let (observed, _) = common::cargo_observe_translated_batch_sources(
        "source_producer_result_order_production",
        &[new_java2rust::BatchSource::new("source_producer_result_order.java", SOURCE)], &harness,
    );
    assert_eq!(observed.stdout, "0\n");
}
