#[path = "common/mod.rs"]
mod common;

#[test]
fn builtin_default_and_local_source_number_preserve_identity_mutation_and_null() {
    use std::{fs, path::Path, process::Command, time::{SystemTime, UNIX_EPOCH}};
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"));
    let classes = std::env::temp_dir().join(format!("java2rust-number-local-default-{}-{}",
        std::process::id(), SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()));
    fs::create_dir_all(&classes).unwrap();
    let javac = Command::new("javac").arg("-d").arg(&classes)
        .arg(repo.join("tests/corpus/commons-sweep/NumberLocalDefaultProbe.java"))
        .arg(repo.join("tests/corpus/commons-sweep/NumberLocalDefaultOracle.java"))
        .output().unwrap();
    assert!(javac.status.success(), "{}", String::from_utf8_lossy(&javac.stderr));
    let java = Command::new("java").arg("-cp").arg(&classes)
        .arg("NumberLocalDefaultOracle").output().unwrap();
    assert!(java.status.success(), "{}", String::from_utf8_lossy(&java.stderr));
    let expected = String::from_utf8(java.stdout).unwrap();
    assert_eq!(expected, "90\n");
    let main = r#"
mod probe_completion {
    pub trait IntCompletion { fn finish(self) -> i32; }
    impl IntCompletion for i32 { fn finish(self) -> i32 { self } }
    impl IntCompletion for Result<i32, translated::JavaException> {
        fn finish(self) -> i32 { self.unwrap() }
    }
}
use translated::*;
fn main() {
    println!("{}", probe_completion::IntCompletion::finish(NumberLocalDefaultProbe::exercise()));
}
"#;
    let (observed, fixture) = common::cargo_observe_translated_batch_sources(
        "number_local_default",
        &[new_java2rust::BatchSource::new("NumberLocalDefaultProbe.java",
            include_str!("corpus/commons-sweep/NumberLocalDefaultProbe.java"))], main);
    assert_eq!(observed.stdout, expected, "{}", fixture.display());
    fs::remove_dir_all(classes).unwrap();
    fs::remove_dir_all(fixture).unwrap();
}
