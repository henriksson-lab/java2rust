#[path = "common/mod.rs"]
mod common;

#[test]
fn numeric_wrapper_aliases_and_source_number_views_survive_full_translation() {
    use std::{fs, path::Path, process::Command, time::{SystemTime, UNIX_EPOCH}};
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"));
    let classes = std::env::temp_dir().join(format!("java2rust-numeric-reference-java-{}", SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()));
    fs::create_dir_all(&classes).unwrap();
    let javac = Command::new("javac").arg("-d").arg(&classes)
        .arg(repo.join("tests/corpus/commons-sweep/NumericReferenceProbe.java")).output().unwrap();
    assert!(javac.status.success(), "{}", String::from_utf8_lossy(&javac.stderr));
    let java = Command::new("java").arg("-cp").arg(&classes).arg("NumericReferenceProbe").output().unwrap();
    assert!(java.status.success(), "{}", String::from_utf8_lossy(&java.stderr));
    let expected = String::from_utf8(java.stdout).unwrap(); assert_eq!(expected, "0\n");
    let source = include_str!("corpus/commons-sweep/NumericReferenceProbe.java");
    let (actual, fixture) = common::cargo_observe_translated_batch_sources("numeric_reference",
        &[new_java2rust::BatchSource::new("NumericReferenceProbe.java", source)],
        "use translated::*; fn main() { println!(\"{}\", NumericReferenceProbe::run().unwrap()); }");
    assert_eq!(actual.stdout, expected, "{}", fixture.display());
    fs::remove_dir_all(classes).unwrap(); fs::remove_dir_all(fixture).unwrap();
}
