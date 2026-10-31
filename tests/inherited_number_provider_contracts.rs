#[path = "common/mod.rs"]
mod common;

#[test]
fn number_providers_keep_generic_payloads_and_inherited_virtual_dispatch() {
    use std::{
        fs,
        path::Path,
        process::Command,
        time::{SystemTime, UNIX_EPOCH},
    };
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"));
    let classes = std::env::temp_dir().join(format!(
        "java2rust-inherited-number-java-{}",
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(&classes).unwrap();
    let javac = Command::new("javac")
        .arg("-d")
        .arg(&classes)
        .arg(repo.join("tests/corpus/commons-sweep/InheritedNumberProviderProbe.java"))
        .arg(repo.join("tests/corpus/commons-sweep/InheritedNumberProviderOracle.java"))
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
        .arg("InheritedNumberProviderOracle")
        .output()
        .unwrap();
    assert!(
        java.status.success(),
        "{}",
        String::from_utf8_lossy(&java.stderr)
    );
    let expected = String::from_utf8(java.stdout).unwrap();
    assert_eq!(expected, "true\n".repeat(8));
    let source = include_str!("corpus/commons-sweep/InheritedNumberProviderProbe.java");
    let main = r#"use translated::*;
fn main() {
    let payload: Box<dyn std::any::Any> = Box::new(vec![1, 2, 3]);
    let generic = InheritedNumberProviderProbe::generic(payload);
    let g = JavaLocalNumber::from_source(generic.clone());
    println!("{}", g.java_reference_identity() == generic.java_reference_identity()
        && g.number_class().get_name() == "InheritedNumberProviderProbe$Generic"
        && g.int_value_result().unwrap() == 19 && g.long_value_result().unwrap() == 19);
    println!("{}", g.float_value_result().unwrap() == 19.0 && g.double_value_result().unwrap() == 19.0);
    println!("{}", g.byte_value_result().unwrap() == 19 && g.short_value_result().unwrap() == 19
        && InheritedNumberProviderProbe::generic_reads(generic.clone()) == 6);
    let leaf = InheritedNumberProviderProbe::leaf();
    let l = JavaLocalNumber::from_source(leaf.clone());
    println!("{}", l.java_reference_identity() == leaf.java_reference_identity()
        && l.number_class().get_name() == "InheritedNumberProviderProbe$Leaf");
    println!("{}", l.int_value_result().unwrap() == 10 && l.long_value_result().unwrap() == 10);
    println!("{}", l.float_value_result().unwrap() == 7.0 && l.double_value_result().unwrap() == 7.0);
    println!("{}", l.byte_value_result().unwrap() == 10 && l.short_value_result().unwrap() == 10);
    println!("{}", InheritedNumberProviderProbe::leaf_reads(leaf.clone()) == 6);
}"#;
    let (observed, fixture) = common::cargo_observe_translated_batch_sources(
        "inherited_number_provider",
        &[new_java2rust::BatchSource::new(
            "InheritedNumberProviderProbe.java",
            source,
        )],
        main,
    );
    assert_eq!(observed.stdout, expected, "{}", fixture.display());
    fs::remove_dir_all(classes).unwrap();
    fs::remove_dir_all(fixture).unwrap();
}
