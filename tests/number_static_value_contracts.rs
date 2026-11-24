#[path = "common/mod.rs"]
mod common;

#[test]
fn static_number_retention_selects_sync_source_owners_and_releases_guards_before_callbacks() {
    use std::{
        fs,
        path::Path,
        process::Command,
        time::{SystemTime, UNIX_EPOCH},
    };
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"));
    let classes = std::env::temp_dir().join(format!(
        "java2rust-static-number-java-{}",
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(&classes).unwrap();
    let mut javac = Command::new("javac");
    javac.arg("-d").arg(&classes);
    for name in [
        "SourceNumberProviderProbe.java",
        "NumberStaticValueProbe.java",
        "NumberStaticValueOracle.java",
    ] {
        javac.arg(repo.join("tests/corpus/commons-sweep").join(name));
    }
    let javac = javac.output().unwrap();
    assert!(
        javac.status.success(),
        "{}",
        String::from_utf8_lossy(&javac.stderr)
    );
    let java = Command::new("java")
        .arg("-cp")
        .arg(&classes)
        .arg("NumberStaticValueOracle")
        .output()
        .unwrap();
    assert!(
        java.status.success(),
        "{}",
        String::from_utf8_lossy(&java.stderr)
    );
    let expected = String::from_utf8(java.stdout).unwrap();
    assert_eq!(expected, "true\n17\n1\ntrue\n18\n3\ntrue\n4\n");
    let main = r#"use translated::*;
mod probe {
    pub trait Complete { fn complete(self); }
    impl Complete for () { fn complete(self) {} }
    impl<E: std::fmt::Debug> Complete for Result<(), E> {
        fn complete(self) { self.unwrap(); }
    }
}
use probe::Complete;
fn main() {
    let owner = SourceNumberProviderProbe::make(7);
    NumberStaticValueProbe::publish(owner.clone()).unwrap();
    println!("{}", NumberStaticValueProbe::same(owner.clone()));
    SourceNumberProviderProbe::assign(owner.clone(), 17);
    let result = std::thread::spawn(|| NumberStaticValueProbe::consume().unwrap()).join().unwrap();
    println!("{}", result);
    println!("{}", SourceNumberProviderProbe::reads(owner.clone()));
    SourceNumberProviderProbe::reenter(owner.clone()).complete();
    let taken = NumberStaticValueProbe::take().unwrap();
    println!("{}", taken.java_reference_identity() == owner.java_reference_identity() && NumberStaticValueProbe::peek().is_none());
    println!("{}", taken.byte_value_result().unwrap());
    println!("{}", SourceNumberProviderProbe::reads(owner.clone()));
    SourceNumberProviderProbe::fail(owner.clone());
    println!("{}", taken.int_value_result().err().is_some_and(|e| e.is_instance(&["IllegalStateException"])));
    println!("{}", SourceNumberProviderProbe::reads(owner.clone()));
}"#;
    let provider = include_str!("corpus/commons-sweep/SourceNumberProviderProbe.java");
    let source = include_str!("corpus/commons-sweep/NumberStaticValueProbe.java");
    let (observed, fixture) = common::cargo_observe_translated_batch_sources(
        "number_static_value",
        &[
            new_java2rust::BatchSource::new("SourceNumberProviderProbe.java", provider),
            new_java2rust::BatchSource::new("NumberStaticValueProbe.java", source),
        ],
        main,
    );
    assert_eq!(observed.stdout, expected, "{}", fixture.display());
    fs::remove_dir_all(classes).unwrap();
    fs::remove_dir_all(fixture).unwrap();
}
