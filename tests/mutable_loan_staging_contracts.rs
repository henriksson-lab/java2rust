#[path = "common/mod.rs"]
mod common;
const SOURCE: &str = include_str!("fixtures/mutable_loan_staging.java");
const ADAPTER: &str = r#"
mod mutable_loan_probe {
    use super::*;
    trait RunValue { fn value(self) -> i32; }
    impl RunValue for i32 { fn value(self) -> i32 { self } }
    impl<E: std::fmt::Debug> RunValue for Result<i32, E> { fn value(self) -> i32 { self.unwrap() } }
    pub fn check() { assert_eq!(MutableLoanStagingProbe::run().value(), 0); }
}
"#;
#[test]
fn mutable_loan_staging_standalone_contract() {
    std::thread::Builder::new()
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let tests: &'static str = Box::leak(
                format!("{ADAPTER}\n#[test] fn loan() {{ mutable_loan_probe::check(); }}\n")
                    .into_boxed_str(),
            );
            common::verify_java_fixture_zero_contract(
                "mutable_loan_staging",
                "MutableLoanStagingProbe",
                "tests/fixtures/mutable_loan_staging.java",
                SOURCE,
                tests,
            );
        })
        .unwrap()
        .join()
        .unwrap();
}
#[test]
fn mutable_loan_staging_production_contract() {
    common::verify_java_sources_zero_contract(
        "MutableLoanStagingProbe",
        &[("tests/fixtures/mutable_loan_staging.java", SOURCE)],
    );
    let harness = format!(
        "use translated::*;\n{ADAPTER}\nfn main() {{ mutable_loan_probe::check(); println!(\"0\"); }}\n"
    );
    let (observed, _) = common::cargo_observe_translated_batch_sources(
        "mutable_loan_staging_production",
        &[new_java2rust::BatchSource::new(
            "mutable_loan_staging.java",
            SOURCE,
        )],
        &harness,
    );
    assert_eq!(observed.stdout, "0\n");
}
