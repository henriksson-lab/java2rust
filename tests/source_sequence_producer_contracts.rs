#[path = "common/mod.rs"]
mod common;

#[test]
fn emitted_local_and_sync_sequence_operations_keep_real_source_owners() {
    use std::{
        fs,
        path::Path,
        process::Command,
        time::{SystemTime, UNIX_EPOCH},
    };
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"));
    let classes = std::env::temp_dir().join(format!(
        "java2rust-source-sequence-producer-{}",
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(&classes).unwrap();
    let javac = Command::new("javac")
        .arg("-d")
        .arg(&classes)
        .arg(repo.join("tests/corpus/commons-sweep/SourceSequenceProducerProbe.java"))
        .arg(repo.join("tests/corpus/commons-sweep/SourceSequenceProducerOracle.java"))
        .output()
        .unwrap();
    assert!(
        javac.status.success(),
        "{}",
        String::from_utf8_lossy(&javac.stderr)
    );
    let java = Command::new("java")
        .arg("-cp")
        .arg(&classes)
        .arg("SourceSequenceProducerOracle")
        .output()
        .unwrap();
    assert!(
        java.status.success(),
        "{}",
        String::from_utf8_lossy(&java.stderr)
    );
    let expected = String::from_utf8(java.stdout).unwrap();
    assert_eq!(expected.lines().count(), 26);
    let caller = include_str!("corpus/commons-sweep/source-sequence-producer-oracle.rs");
    let (observed, fixture) = common::cargo_observe_translated_batch_sources(
        "source_sequence_producer_assembly",
        &[new_java2rust::BatchSource::new(
            "SourceSequenceProducerProbe.java",
            include_str!("corpus/commons-sweep/SourceSequenceProducerProbe.java"),
        )],
        &format!("use translated::*;\n{caller}"),
    );
    assert_eq!(observed.stdout, expected, "fixture: {}", fixture.display());
    fs::remove_dir_all(classes).unwrap();
    fs::remove_dir_all(fixture).unwrap();
}
