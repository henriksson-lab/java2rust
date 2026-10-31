#[path = "common/mod.rs"]
mod common;

#[test]
fn boxed_and_source_numeric_references_preserve_payload_owner_and_virtual_conversions() {
    use std::{
        fs,
        path::Path,
        process::Command,
        time::{SystemTime, UNIX_EPOCH},
    };
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"));
    let classes = std::env::temp_dir().join(format!(
        "java2rust-number-reference-java-{}",
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(&classes).unwrap();
    let javac = Command::new("javac")
        .arg("-d")
        .arg(&classes)
        .arg(repo.join("tests/corpus/commons-sweep/NumberReferenceRuntimeOracle.java"))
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
        .arg("NumberReferenceRuntimeOracle")
        .output()
        .unwrap();
    assert!(
        java.status.success(),
        "{}",
        String::from_utf8_lossy(&java.stderr)
    );
    let expected = String::from_utf8(java.stdout).unwrap();
    assert_eq!(expected.lines().count(), 19);
    let caller = include_str!("corpus/commons-sweep/number-reference-runtime-oracle.rs");
    let (observed, fixture) = common::cargo_observe_translated_batch_sources(
        "number_reference_runtime",
        &[new_java2rust::BatchSource::new(
            "NumberInventory.java",
            "class NumberInventory { Number value; }",
        )],
        &format!("use translated::*;\n{caller}"),
    );
    assert_eq!(observed.stdout, expected.repeat(2), "{}", fixture.display());
    fs::remove_dir_all(classes).unwrap();
    fs::remove_dir_all(fixture).unwrap();
}
