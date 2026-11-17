#[path = "common/mod.rs"]
mod common;
const SOURCE: &str = include_str!("fixtures/CliMapDefaultProbe.java");
#[test]
fn map_defaults_preserve_eager_arguments_null_entries_tokens_and_aliases() {
    common::verify_java_sources_zero_contract("CliMapDefaultProbe", &[("tests/fixtures/CliMapDefaultProbe.java", SOURCE)]);
    let harness = r#"
mod map_default_entry {
    trait Completion { fn value(self) -> i32; }
    impl Completion for i32 { fn value(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Completion for Result<i32, E> {
        fn value(self) -> i32 { self.expect("translated map default caller") }
    }
    pub fn run() { assert_eq!(translated::CliMapDefaultProbe::run().value(), 0); println!("0"); }
}
fn main() { map_default_entry::run(); }
"#;
    let (observed, _) = common::cargo_observe_translated_batch_sources_with_original_analysis(
        "cli_map_defaults", &[new_java2rust::BatchSource::new("CliMapDefaultProbe.java", SOURCE)], harness);
    assert_eq!(observed.stdout, "0\n");
}
