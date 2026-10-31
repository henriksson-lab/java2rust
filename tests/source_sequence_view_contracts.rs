#[path = "common/mod.rs"]
mod common;

#[test]
fn covariant_source_views_keep_non_send_local_and_checked_sync_capabilities() {
    use std::{
        fs,
        path::Path,
        process::Command,
        time::{Duration, SystemTime, UNIX_EPOCH},
    };
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"));
    let classes = std::env::temp_dir().join(format!(
        "java2rust-sequence-views-{}",
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(&classes).unwrap();
    let java = common::run_with_watchdog(
        Command::new("javac")
            .arg("-d")
            .arg(&classes)
            .arg(repo.join("tests/corpus/commons-sweep/SourceSequenceViewProbe.java"))
            .arg(repo.join("tests/corpus/commons-sweep/SourceSequenceViewOracle.java")),
        Duration::from_secs(60),
    );
    assert!(java.status.is_some_and(|s| s.success()), "{}", java.stderr);
    let java = common::run_with_watchdog(
        Command::new("java")
            .arg("-cp")
            .arg(&classes)
            .arg("SourceSequenceViewOracle"),
        Duration::from_secs(60),
    );
    assert!(java.status.is_some_and(|s| s.success()), "{}", java.stderr);
    assert_eq!(java.stdout.lines().count(), 30);
    let caller = include_str!("corpus/commons-sweep/source-sequence-view-oracle.rs");
    let (rust, fixture) = common::cargo_observe_translated_batch_sources(
        "source_sequence_views",
        &[new_java2rust::BatchSource::new(
            "SourceSequenceViewProbe.java",
            include_str!("corpus/commons-sweep/SourceSequenceViewProbe.java"),
        )],
        &format!("use translated::*;\n{caller}"),
    );
    assert_eq!(rust.stdout, java.stdout, "fixture: {}", fixture.display());
    // The same actual emitted owner is not a Sync provider when its payload
    // is Rc. No unsafe auto-trait assertion or local-to-sync promotion exists.
    fs::write(fixture.join("probe/src/main.rs"), r#"
use translated::*;
struct Token(std::rc::Rc<()>);
fn main() {
    let owner = std::sync::Arc::new(std::sync::Mutex::new(SourceSequenceViewProbe_Sequence::new(Token(std::rc::Rc::new(())), JavaString::from("x"))));
    let _ = JavaSyncCharSequence::from_synchronized_provider(owner);
}
"#).unwrap();
    let rejected = common::run_with_watchdog(
        Command::new(env!("CARGO"))
            .args(["check", "--quiet", "--offline"])
            .current_dir(fixture.join("probe"))
            .env("CARGO_TARGET_DIR", fixture.join("probe/target")),
        Duration::from_secs(180),
    );
    assert!(
        rejected.status.is_some_and(|s| !s.success()),
        "{}",
        rejected.stderr
    );
    for expected in [
        "cannot be sent between threads safely",
        "from_synchronized_provider",
        "Rc<",
    ] {
        assert!(
            rejected.stderr.contains(expected),
            "{expected}: {}",
            rejected.stderr
        );
    }
    fs::remove_dir_all(classes).unwrap();
    fs::remove_dir_all(fixture).unwrap();
}
