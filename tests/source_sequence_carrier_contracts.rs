#[path = "common/mod.rs"]
mod common;

#[test]
fn live_source_sequence_flows_through_native_matcher() {
    common::verify_java_fixture_zero_contract(
        "source_sequence_carrier_live",
        "RegexLiveSequenceAudit",
        "tests/corpus/commons-sweep/RegexLiveSequenceAudit.java",
        include_str!("corpus/commons-sweep/RegexLiveSequenceAudit.java"),
        r#"
trait Exit { fn value(self) -> i32; }
impl Exit for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> Exit for Result<i32, E> { fn value(self) -> i32 { self.unwrap() } }
#[test] fn actual_java_calls() { assert_eq!(RegexLiveSequenceAudit::run().value(), 0); }
"#,
    );
}

#[test]
fn live_source_sequence_survives_production_assembly() {
    common::cargo_run_translated_batch_sources(
        "source_sequence_carrier_live_production",
        &[new_java2rust::BatchSource::new("RegexLiveSequenceAudit.java",
            include_str!("corpus/commons-sweep/RegexLiveSequenceAudit.java"))],
        r#"
trait Exit { fn value(self) -> i32; }
impl Exit for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> Exit for Result<i32, E> { fn value(self) -> i32 { self.unwrap() } }
fn main() { assert_eq!(translated::RegexLiveSequenceAudit::run().value(), 0); }
"#,
    );
}

fn original_main(class: &str, sources: &[&str]) -> (String, std::path::PathBuf) {
    use std::{fs, path::Path, process::Command, time::{Duration, SystemTime, UNIX_EPOCH}};
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"));
    let classes = std::env::temp_dir().join(format!("java2rust-source-sequence-carrier-{}", SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()));
    fs::create_dir_all(&classes).unwrap();
    let mut javac = Command::new("javac"); javac.arg("-d").arg(&classes);
    for source in sources { javac.arg(repo.join("tests/corpus/commons-sweep").join(source)); }
    let output = common::run_with_watchdog(&mut javac, Duration::from_secs(60));
    assert!(output.status.is_some_and(|s| s.success()), "{}", output.stderr);
    let output = common::run_with_watchdog(Command::new("java").arg("-cp").arg(&classes).arg(class), Duration::from_secs(60));
    assert!(output.status.is_some_and(|s| s.success()), "{}", output.stderr);
    (output.stdout, classes)
}

#[test]
fn generic_covariant_callback_erases_into_a_local_view() {
    let (expected, classes) = original_main("GenericSequenceSliceAudit", &["GenericSequenceSliceAudit.java"]);
    assert_eq!(expected.lines().count(), 6);
    let (actual, fixture) = common::cargo_observe_translated_batch_sources(
        "source_sequence_carrier_covariant",
        &[new_java2rust::BatchSource::new("GenericSequenceSliceAudit.java",
            include_str!("corpus/commons-sweep/GenericSequenceSliceAudit.java"))],
        "fn main() { translated::GenericSequenceSliceAudit::main(&[]).unwrap(); }",
    );
    assert_eq!(actual.stdout, expected, "{}", fixture.display());
    std::fs::remove_dir_all(classes).unwrap(); std::fs::remove_dir_all(fixture).unwrap();
}

#[test]
fn generic_storage_and_published_matcher_preserve_aliases() {
    let (expected, classes) = original_main("GenericSequenceStorageOracle", &["GenericSequenceStorage.java", "GenericSequenceStorageOracle.java"]);
    assert_eq!(expected.lines().count(), 12);
    let (actual, fixture) = common::cargo_observe_translated_batch_sources(
        "source_sequence_carrier_storage",
        &[
            new_java2rust::BatchSource::new("GenericSequenceStorage.java", include_str!("corpus/commons-sweep/GenericSequenceStorage.java")),
            new_java2rust::BatchSource::new("GenericSequenceStorageOracle.java", include_str!("corpus/commons-sweep/GenericSequenceStorageOracle.java")),
        ],
        "fn main() { translated::GenericSequenceStorageOracle::main(&[]).unwrap(); }",
    );
    assert_eq!(actual.stdout, expected, "{}", fixture.display());
    std::fs::remove_dir_all(classes).unwrap(); std::fs::remove_dir_all(fixture).unwrap();
}
