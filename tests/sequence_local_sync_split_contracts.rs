#[path = "common/mod.rs"]
mod common;
const SOURCE: &str = include_str!("fixtures/SequenceLocalSyncSplitProbe.java");
const ADAPTER: &str = r#"
mod sequence_local_sync_split_probe {
    use super::*;
    trait RunValue { fn value(self) -> i32; }
    impl RunValue for i32 { fn value(self) -> i32 { self } }
    impl<E: std::fmt::Debug> RunValue for Result<i32, E> { fn value(self) -> i32 { self.unwrap() } }
    pub fn check() { assert_eq!(SequenceLocalSyncSplitProbe::run().value(), 0); }
}
"#;
#[test]
fn sequence_local_sync_split_standalone_contract() {
    std::thread::Builder::new()
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            let tests: &'static str = Box::leak(
                format!(
                    "{ADAPTER}\n#[test] fn checked_split() {{ sequence_local_sync_split_probe::check(); }}\n"
                )
                .into_boxed_str(),
            );
            common::verify_java_fixture_zero_contract(
                "sequence_local_sync_split",
                "SequenceLocalSyncSplitProbe",
                "tests/fixtures/SequenceLocalSyncSplitProbe.java",
                SOURCE,
                tests,
            );
        })
        .unwrap()
        .join()
        .unwrap();
}
#[test]
fn sequence_local_sync_split_production_contract() {
    common::verify_java_sources_zero_contract(
        "SequenceLocalSyncSplitProbe",
        &[("tests/fixtures/SequenceLocalSyncSplitProbe.java", SOURCE)],
    );
    let harness = format!(
        "use translated::*;\n{ADAPTER}\nfn main() {{ sequence_local_sync_split_probe::check(); println!(\"0\"); }}\n"
    );
    let (observed, _) = common::cargo_observe_translated_batch_sources(
        "sequence_local_sync_split_production",
        &[new_java2rust::BatchSource::new(
            "SequenceLocalSyncSplitProbe.java",
            SOURCE,
        )],
        &harness,
    );
    assert_eq!(observed.stdout, "0\n");
}
