#[path = "common/mod.rs"]
mod common;

#[test]
fn checked_local_and_sync_sequence_protocols_survive_production_assembly() {
    use std::{
        fs,
        path::Path,
        process::Command,
        time::{SystemTime, UNIX_EPOCH},
    };
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"));
    let classes = std::env::temp_dir().join(format!(
        "java2rust-checked-sequence-jvm-{}",
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(&classes).unwrap();
    let javac = Command::new("javac")
        .arg("-d")
        .arg(&classes)
        .arg(repo.join("tests/corpus/commons-sweep/RegexSequenceProtocolOracle.java"))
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
        .arg("RegexSequenceProtocolOracle")
        .output()
        .unwrap();
    assert!(
        java.status.success(),
        "{}",
        String::from_utf8_lossy(&java.stderr)
    );
    let expected = String::from_utf8(java.stdout).unwrap();
    assert_eq!(expected.lines().count(), 41);
    let caller = include_str!("corpus/commons-sweep/regex-sequence-protocol-oracle.rs");
    assert_eq!(caller.matches("fn main()").count(), 1);
    let main = format!("use translated::*;\n{}\nfn main() {{ protocol_native_entry(); std::thread::spawn(protocol_run::<SyncSequence>).join().unwrap(); }}\n",
        caller.replacen("fn main()", "fn protocol_native_entry()", 1));
    let (observed, fixture) = common::cargo_observe_translated_batch_sources(
        "checked_sequence_runtime_assembly",
        &[new_java2rust::BatchSource::new("CheckedSequenceInventory.java",
            "import java.util.regex.Pattern; public class CheckedSequenceInventory { Pattern pattern; }")],
        &main,
    );
    assert_eq!(
        observed.stdout,
        expected.repeat(2),
        "fixture: {}",
        fixture.display()
    );
    fs::remove_dir_all(classes).unwrap();
    fs::remove_dir_all(fixture).unwrap();
}
