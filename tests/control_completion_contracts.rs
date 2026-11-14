#[path = "common/mod.rs"]
mod common;

const SOURCE: &str = include_str!("fixtures/control_completion/TryLoopCompletionProbe.java");

#[test]
fn try_loop_completions_preserve_targets_cleanup_return_and_original_identity() {
    let sources = [(
        "tests/fixtures/control_completion/TryLoopCompletionProbe.java",
        SOURCE,
    )];
    common::verify_java_sources_zero_contract("TryLoopCompletionProbe", &sources);
    common::cargo_run_translated_batch_sources(
        "try_loop_completion_contracts",
        &sources
            .iter()
            .map(|(path, source)| new_java2rust::BatchSource::new(*path, *source))
            .collect::<Vec<_>>(),
        r#"
mod contract_probe {
    trait Exit { fn value(self) -> i32; }
    impl Exit for i32 { fn value(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Exit for Result<i32, E> {
        fn value(self) -> i32 { self.unwrap() }
    }
    pub fn check() { assert_eq!(translated::TryLoopCompletionProbe::run().value(), 0); }
}
fn main() { contract_probe::check(); }
"#,
    );
}
