#[path = "common/mod.rs"]
mod common;

use std::process::Command;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

#[test]
fn stored_output_callbacks_and_reader_conversions_match_original_java() {
    let source = include_str!("corpus/commons-sweep/SinkBoundaryProbe.java");
    let scratch = std::env::temp_dir().join(format!(
        "sweep-sink-java-{}",
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&scratch).unwrap();
    let compiled = common::run_with_watchdog(
        Command::new("javac").arg("-d").arg(&scratch).arg(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/corpus/commons-sweep/SinkBoundaryProbe.java"
        )),
        Duration::from_secs(30),
    );
    assert!(
        compiled.status.is_some_and(|status| status.success()),
        "{}",
        compiled.stderr
    );
    let java = common::run_with_watchdog(
        Command::new("java")
            .arg("-Xmx128m")
            .arg("-cp")
            .arg(&scratch)
            .arg("sweep.sinks.SinkBoundaryProbe"),
        Duration::from_secs(30),
    );
    assert!(
        java.status.is_some_and(|status| status.success()),
        "{}",
        java.stderr
    );
    assert_eq!(java.stdout, "café\nnull\nFor input string: \"bad\"\n0\n");
    assert_eq!(java.stderr, "error\n");
    let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("runtime/java-math/manifests/big-integer.facts");
    let (rust, artifacts) = common::cargo_observe_translated_batch_sources_with_external_pack(
        "sweep_sink_boundaries",
        &[new_java2rust::BatchSource::new(
            "sweep/sinks/SinkBoundaryProbe.java",
            source,
        )],
        "fn main() { translated::SinkBoundaryProbe::main(&[]).unwrap(); }",
        &manifest,
    );
    assert_eq!(
        rust.stdout,
        java.stdout,
        "artifacts: {}",
        artifacts.display()
    );
    assert_eq!(
        rust.stderr,
        java.stderr,
        "artifacts: {}",
        artifacts.display()
    );
    std::fs::remove_dir_all(artifacts).unwrap();
    std::fs::remove_dir_all(scratch).unwrap();
}
