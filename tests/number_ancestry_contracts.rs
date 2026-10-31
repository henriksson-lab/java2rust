#[path = "common/mod.rs"]
mod common;

#[test]
fn qualified_native_number_keeps_its_protocol_alongside_source_number() {
    use std::{
        fs,
        path::Path,
        process::Command,
        time::{SystemTime, UNIX_EPOCH},
    };
    let source = include_str!("corpus/commons-sweep/NumberShadowProbe.java");
    let classes = std::env::temp_dir().join(format!(
        "java2rust-number-shadow-java-{}",
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(&classes).unwrap();
    let javac = Command::new("javac")
        .arg("-d")
        .arg(&classes)
        .arg(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("tests/corpus/commons-sweep/NumberShadowProbe.java"),
        )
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
        .arg("NumberShadowProbe")
        .output()
        .unwrap();
    assert!(
        java.status.success(),
        "{}",
        String::from_utf8_lossy(&java.stderr)
    );
    assert_eq!(java.stdout, b"3\n");
    let translation = new_java2rust::translate_source(source);
    assert!(translation.rust.contains(
        "JavaNumberAccess for std::rc::Rc<std::cell::RefCell<NumberShadowProbe_Native>>"
    ));
    assert!(
        !translation
            .rust
            .contains("JavaNumberAccess for std::rc::Rc<std::cell::RefCell<Number>>")
    );
    let (observed, fixture) = common::cargo_observe_translated_batch_sources(
        "number_ancestry",
        &[new_java2rust::BatchSource::new(
            "NumberShadowProbe.java",
            source,
        )],
        r#"use translated::*;
fn main() {
    let owner = NumberShadowProbe::make();
    let view = JavaLocalNumber::from_source(owner.clone());
    assert_eq!(view.java_reference_identity(), owner.java_reference_identity());
    assert_eq!(view.number_class().get_name(), "NumberShadowProbe$Native");
    println!("{}", view.int_value_result().unwrap());
}"#,
    );
    assert_eq!(
        observed.stdout.as_bytes(),
        java.stdout,
        "{}",
        fixture.display()
    );
    fs::remove_dir_all(classes).unwrap();
    std::fs::remove_dir_all(fixture).unwrap();
}
