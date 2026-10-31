#[path = "common/mod.rs"]
mod common;

#[test]
fn enumeration_runtime_retains_live_cursor_aliases_adapters_nulls_and_failures() {
    use std::{fs, path::Path, process::Command, time::{Duration, SystemTime, UNIX_EPOCH}};
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"));
    let classes = std::env::temp_dir().join(format!("java2rust-enumeration-oracle-{}",
        SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()));
    fs::create_dir_all(&classes).unwrap();
    let compiled = common::run_with_watchdog(Command::new("javac").arg("-encoding").arg("UTF-8")
        .arg("-d").arg(&classes).arg(repo.join("tests/corpus/commons-sweep/EnumerationCursorOracle.java")), Duration::from_secs(60));
    assert!(compiled.status.is_some_and(|s| s.success()), "{}", compiled.stderr);
    let expected = common::run_with_watchdog(Command::new("java").arg("-cp").arg(&classes)
        .arg("EnumerationCursorOracle"), Duration::from_secs(60));
    assert!(expected.status.is_some_and(|s| s.success()), "{}", expected.stderr);
    assert_eq!(expected.stdout.lines().count(), 17);
    let (actual, fixture) = common::cargo_observe_translated_batch_sources(
        "enumeration_checked_runtime",
        &[new_java2rust::BatchSource::new("EnumerationRuntimeInventory.java",
            "public class EnumerationRuntimeInventory { java.util.Enumeration<String> cursor; java.util.Iterator<String> adapter; java.lang.Iterable<String> source; static final java.util.List<String> values = new java.util.ArrayList<String>(); static java.util.Iterator<String> retained() { return values.iterator(); } }")],
        include_str!("corpus/commons-sweep/enumeration-cursor-runtime-oracle.rs"),
    );
    assert_eq!(actual.stdout, expected.stdout, "{}", fixture.display());
    fs::remove_dir_all(classes).unwrap();
    fs::remove_dir_all(fixture).unwrap();
}
