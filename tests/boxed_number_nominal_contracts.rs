#[path = "common/mod.rs"]
mod common;

#[test]
fn nominal_numeric_runtime_preserves_class_casts_cached_identity_and_value_keys() {
    use std::{fs, path::Path, process::Command, time::{SystemTime, UNIX_EPOCH}};
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"));
    let classes = std::env::temp_dir().join(format!("java2rust-boxed-nominal-java-{}", SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()));
    fs::create_dir_all(&classes).unwrap();
    let javac = Command::new("javac").arg("-d").arg(&classes)
        .arg(repo.join("tests/corpus/commons-sweep/BoxedNumberNominalOracle.java")).output().unwrap();
    assert!(javac.status.success(), "{}", String::from_utf8_lossy(&javac.stderr));
    let java = Command::new("java").arg("-cp").arg(&classes).arg("BoxedNumberNominalOracle").output().unwrap();
    assert!(java.status.success(), "{}", String::from_utf8_lossy(&java.stderr));
    let expected = String::from_utf8(java.stdout).unwrap();
    assert_eq!(expected.lines().count(), 102);
    // This validates the emitted runtime ABI. The caller replaces no translated
    // Java algorithm; complete wrapper factory/storage translation is a separate gate.
    let caller = include_str!("corpus/commons-sweep/boxed-number-nominal-oracle.rs");
    let (actual, fixture) = common::cargo_observe_translated_batch_sources("boxed_number_nominal",
        &[new_java2rust::BatchSource::new("NumberInventory.java", "class NumberInventory { Number value; }")],
        &format!("use translated::*;\n{caller}"));
    assert_eq!(actual.stdout, expected.repeat(2), "{}", fixture.display());
    fs::remove_dir_all(classes).unwrap(); fs::remove_dir_all(fixture).unwrap();
}
