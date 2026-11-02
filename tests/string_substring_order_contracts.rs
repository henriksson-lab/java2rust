#[path = "common/mod.rs"]
mod common;
const SOURCE: &str = include_str!("fixtures/StringSubstringOrderProbe.java");
const ADAPTER: &str = r#"
mod substring_order_probe {
    use super::*;
    trait Completed { fn completed(self); }
    impl Completed for () { fn completed(self) {} }
    impl<E: std::fmt::Debug> Completed for Result<(), E> {
        fn completed(self) { self.unwrap(); }
    }
    pub fn check() { StringSubstringOrderProbe::main(&[]).completed(); }
}
"#;
#[test]
fn string_substring_order_standalone() {
    std::thread::Builder::new().stack_size(8 * 1024 * 1024).spawn(|| {
        let tests: &'static str = Box::leak(format!(
            "{ADAPTER}\n#[test] fn substring_order() {{ substring_order_probe::check(); }}\n"
        ).into_boxed_str());
        common::verify_java_fixture_zero_contract("string_substring_order", "StringSubstringOrderProbe",
            "tests/fixtures/StringSubstringOrderProbe.java", SOURCE, tests);
    }).unwrap().join().unwrap();
}
#[test]
fn string_substring_order_production() {
    common::verify_java_sources_zero_contract("StringSubstringOrderProbe",
        &[("tests/fixtures/StringSubstringOrderProbe.java", SOURCE)]);
    let harness = format!("use translated::*;\n{ADAPTER}\nfn main() {{ substring_order_probe::check(); }}\n");
    let (observed, _) = common::cargo_observe_translated_batch_sources("string_substring_order_production",
        &[new_java2rust::BatchSource::new("StringSubstringOrderProbe.java", SOURCE)], &harness);
    assert_eq!(observed.stdout, "0\n");
}
