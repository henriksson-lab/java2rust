#[path = "common/mod.rs"]
mod common;

const SOURCE: &str = include_str!("fixtures/NativeNumericProducerProbe.java");
const ADAPTER: &str = r#"
mod native_numeric_parity_probe {
    use super::*;
    trait ResultValue { fn value(self) -> i32; }
    impl ResultValue for i32 { fn value(self) -> i32 { self } }
    impl<E: std::fmt::Debug> ResultValue for Result<i32, E> {
        fn value(self) -> i32 { self.unwrap() }
    }
    pub fn check() { assert_eq!(NativeNumericProducerProbe::run().value(), 0); }
}
"#;

#[test]
fn native_numeric_producer_results_preserve_original_java_contract_standalone() {
    std::thread::Builder::new()
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let tests: &'static str = Box::leak(format!(
                "{ADAPTER}\n#[test] fn numeric_result_parity() {{ native_numeric_parity_probe::check(); }}\n"
            ).into_boxed_str());
            common::verify_java_fixture_zero_contract(
                "native_numeric_producer_results",
                "NativeNumericProducerProbe",
                "tests/fixtures/NativeNumericProducerProbe.java",
                SOURCE,
                tests,
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn native_numeric_producer_results_preserve_original_java_contract_production() {
    common::verify_java_sources_zero_contract(
        "NativeNumericProducerProbe",
        &[("tests/fixtures/NativeNumericProducerProbe.java", SOURCE)],
    );
    let harness = format!(
        "use translated::*;\n{ADAPTER}\nfn main() {{ native_numeric_parity_probe::check(); println!(\"0\"); }}\n"
    );
    let (observed, _) = common::cargo_observe_translated_batch_sources(
        "native_numeric_producer_results_production",
        &[new_java2rust::BatchSource::new("NativeNumericProducerProbe.java", SOURCE)],
        &harness,
    );
    assert_eq!(observed.stdout, "0\n");
}
