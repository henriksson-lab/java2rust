#[path = "common/mod.rs"]
mod common;
const SOURCE: &str = include_str!("fixtures/source_spliterator_access.java");
const CONTRACT: &str = include_str!("support/source_spliterator_access_contract.rs");

#[test]
fn source_spliterator_access_matches_original_java_protocol() {
    use std::{process::Command, time::{Duration, SystemTime, UNIX_EPOCH}};
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let scratch = std::env::temp_dir().join(format!("java2rust-source-spliterator-java-{}",
        SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir_all(&scratch).unwrap();
    let compiled = common::run_with_watchdog(
        Command::new("javac").arg("-d").arg(&scratch)
            .arg(root.join("tests/fixtures/source_spliterator_access.java"))
            .arg(root.join("tests/fixtures/SourceSpliteratorAccessCaller.java")),
        Duration::from_secs(30),
    );
    assert!(compiled.status.is_some_and(|status| status.success()), "{}", compiled.stderr);
    let observed = common::run_with_watchdog(
        Command::new("java").arg("-Xmx128m").arg("-cp").arg(&scratch)
            .arg("SourceSpliteratorAccessCaller"), Duration::from_secs(30),
    );
    assert!(observed.status.is_some_and(|status| status.success()), "{}", observed.stderr);
    assert_eq!(observed.stdout, "source-int-access=ok\n");
    std::fs::remove_dir_all(scratch).unwrap();
}

// Direct native protocol ingress from Rust. Java interface-call dispatch and
// StreamSupport factory adaptation have separate acceptance gates.
#[test]
fn source_spliterator_access_preserves_standalone_protocol() {
    std::thread::Builder::new().stack_size(8 * 1024 * 1024).spawn(|| {
        let translated = new_java2rust::translate_source(SOURCE);
        assert!(!translated.diagnostics.has_errors(), "{:?}", translated.diagnostics);
        let tests: &'static str = Box::leak(format!(
            "{CONTRACT}\n#[test] fn source_spliterator_protocol() {{ source_int_access_probe::run(); }}\n"
        ).into_boxed_str());
        common::cargo_verify_generated_modules_with_edition(
            "source_spliterator_access", vec![common::GeneratedCrateModule { name: "fixture", rust: translated.rust, tests }], "test", "2021",
        );
    }).unwrap().join().unwrap();
}

#[test]
fn source_spliterator_access_preserves_production_protocol() {
    let harness = format!("use translated::*;\n{CONTRACT}\nfn main() {{ source_int_access_probe::run(); }}\n");
    let (observed, _) = common::cargo_observe_translated_batch_sources(
        "source_spliterator_access_production",
        &[new_java2rust::BatchSource::new("source_spliterator_access.java", SOURCE)], &harness,
    );
    assert_eq!(observed.stdout, "source-int-access=ok\n");
}
