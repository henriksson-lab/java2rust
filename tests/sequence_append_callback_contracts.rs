#[path = "common/mod.rs"]
mod common;

#[test]
fn source_sequence_append_uses_actual_sink_protocol_and_reentrant_storage() {
    compare_append_oracle(true);
}

#[test]
fn emitted_runtime_append_uses_actual_sink_protocol_and_reentrant_storage() {
    compare_append_oracle(false);
}

#[test]
fn emitted_runtime_append_preserves_compact_backing_capacity_and_inflation_callbacks() {
    use std::{fs, path::Path, process::Command, time::{Duration, SystemTime, UNIX_EPOCH}};
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"));
    let classes = std::env::temp_dir().join(format!("java2rust-builder-storage-{}", SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()));
    fs::create_dir_all(&classes).unwrap();
    let compiled = common::run_with_watchdog(Command::new("javac").arg("-d").arg(&classes)
        .arg(repo.join("tests/corpus/commons-sweep/BuilderAppendStorageOracle.java")), Duration::from_secs(60));
    assert!(compiled.status.is_some_and(|status| status.success()), "{}", compiled.stderr);
    let expected = common::run_with_watchdog(Command::new("java").arg("-cp").arg(&classes).arg("BuilderAppendStorageOracle"), Duration::from_secs(60));
    assert!(expected.status.is_some_and(|status| status.success()), "{}", expected.stderr);
    assert_eq!(expected.stdout.lines().count(), 240);
    let caller = format!("use translated::*;\n{}", include_str!("corpus/commons-sweep/builder-append-storage-oracle.rs"));
    let (actual, fixture) = common::cargo_observe_translated_batch_sources(
        "builder_append_storage", &[new_java2rust::BatchSource::new("AppendInventory.java", "import java.lang.Appendable; class AppendInventory { Appendable sink; }")], &caller,
    );
    fs::write(fixture.join("original-java.stdout"), &expected.stdout).unwrap();
    fs::write(fixture.join("emitted-runtime.stdout"), &actual.stdout).unwrap();
    let mismatch = actual.stdout.lines().zip(expected.stdout.lines()).enumerate().find(|(_, (left, right))| left != right);
    assert!(actual.stdout == expected.stdout, "first mismatching observation: {mismatch:?}; fixture: {}", fixture.display());
    fs::remove_dir_all(classes).unwrap(); fs::remove_dir_all(fixture).unwrap();
}

fn compare_append_oracle(translated_source: bool) {
    use std::{fs, path::Path, process::Command, time::{Duration, SystemTime, UNIX_EPOCH}};
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"));
    let classes = std::env::temp_dir().join(format!("java2rust-append-callback-{}", SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()));
    fs::create_dir_all(&classes).unwrap();
    let output = common::run_with_watchdog(Command::new("javac").arg("-d").arg(&classes)
        .arg(repo.join("tests/corpus/commons-sweep/SequenceAppendOracle.java")), Duration::from_secs(60));
    assert!(output.status.is_some_and(|s| s.success()), "{}", output.stderr);
    let expected = common::run_with_watchdog(Command::new("java").arg("-cp").arg(&classes).arg("SequenceAppendOracle"), Duration::from_secs(60));
    assert!(expected.status.is_some_and(|s| s.success()), "{}", expected.stderr);
    assert_eq!(expected.stdout.lines().count(), 48);
    let sources = if translated_source {
        vec![new_java2rust::BatchSource::new("SequenceAppendOracle.java", include_str!("corpus/commons-sweep/SequenceAppendOracle.java"))]
    } else {
        vec![new_java2rust::BatchSource::new("AppendInventory.java", "import java.lang.Appendable; class AppendInventory { Appendable sink; }")]
    };
    let caller = if translated_source { "fn main() { translated::SequenceAppendOracle::main(&[]).unwrap(); }".to_string() }
        else { format!("use translated::*;\n{}", include_str!("corpus/commons-sweep/sequence-append-oracle.rs")) };
    let (actual, fixture) = common::cargo_observe_translated_batch_sources(
        if translated_source { "sequence_append_callbacks" } else { "sequence_append_runtime" }, &sources, &caller,
    );
    assert_eq!(actual.stdout, expected.stdout, "fixture: {}", fixture.display());
    fs::remove_dir_all(classes).unwrap(); fs::remove_dir_all(fixture).unwrap();
}
