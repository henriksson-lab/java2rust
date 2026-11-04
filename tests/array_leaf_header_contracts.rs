#[path = "common/mod.rs"]
mod common;

use std::{
    fs,
    path::PathBuf,
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

const OWNER: &str = "TypedLeafArrayHeaderIdentityProbe";
const SOURCE: &str = include_str!("fixtures/TypedLeafArrayHeaderIdentityProbe.java");

fn temporary(label: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "java2rust-array-leaf-{label}-{}",
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos(),
    ));
    fs::create_dir_all(&path).unwrap();
    path
}

fn original() -> String {
    let root = temporary("java");
    fs::create_dir(root.join("empty")).unwrap();
    let source = root.join(format!("{OWNER}.java"));
    fs::write(&source, SOURCE).unwrap();
    let compiled = Command::new("javac")
        .args(["-proc:none", "-encoding", "UTF-8", "-classpath"])
        .arg(root.join("empty"))
        .arg("-sourcepath")
        .arg(root.join("empty"))
        .arg("-d")
        .arg(&root)
        .arg(&source)
        .output()
        .unwrap();
    assert!(
        compiled.status.success(),
        "{}",
        String::from_utf8_lossy(&compiled.stderr)
    );
    let mut outputs = Vec::new();
    for _ in 0..2 {
        let output = Command::new("java")
            .arg("-cp")
            .arg(&root)
            .arg(OWNER)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(output.stderr.is_empty());
        outputs.push(String::from_utf8(output.stdout).unwrap());
    }
    assert_eq!(outputs[0], outputs[1]);
    assert_eq!(outputs[0].lines().count(), 18);
    assert!(outputs[0].lines().all(|line| line.ends_with(":true")));
    fs::remove_dir_all(root).unwrap();
    outputs.remove(0)
}

#[test]
fn leaf_null_and_empty_headers_standalone() {
    let expected = original();
    let translation = new_java2rust::translate_source(SOURCE);
    assert!(
        !translation.diagnostics.has_errors(),
        "{:?}",
        translation.diagnostics
    );
    let root = temporary("rust");
    fs::write(root.join("generated.rs"), translation.rust).unwrap();
    // The observer calls only the translated main. Runtime assertions below
    // separately preserve the leaf helper's fresh-result and UTF16 contracts.
    fs::write(root.join("observer.rs"), r#"
#![allow(warnings)]
mod translated { include!("generated.rs"); }
mod leaf_runtime_probe {
    use super::translated::*;
    pub fn verify() {
        let array = vec![1_i32];
        let first = java_arrays_to_text_with_factories(&array, JavaString::intern_literal, JavaString::from_payload);
        let second = java_arrays_to_text_with_factories(&array, JavaString::intern_literal, JavaString::from_payload);
        assert!(first.java_equals(&JavaString::intern_literal("[1]")));
        assert!(!first.java_identity_eq(&second));
        let values = std::sync::Arc::new(std::sync::Mutex::new(vec![
            Some(JavaString::from_units(vec![0xd800])), None,
        ]));
        assert_eq!(java_arrays_to_text(&values).units(), &[91, 0xd800, 44, 32, 110, 117, 108, 108, 93]);
        let text = java_arrays_to_text_with_factories(&values, JavaString::intern_literal, JavaString::from_payload);
        assert_eq!(text.units(), &[91, 0xd800, 44, 32, 110, 117, 108, 108, 93]);
        assert!(values.try_lock().is_ok());
    }
}
fn main() {
    translated::TypedLeafArrayHeaderIdentityProbe::main(&[]);
    leaf_runtime_probe::verify();
}
"#).unwrap();
    let executable = root.join("observer");
    let compiled = Command::new(std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into()))
        .args([
            "--edition=2024",
            "--crate-name",
            "array_leaf_header_observer",
        ])
        .arg(root.join("observer.rs"))
        .arg("-o")
        .arg(&executable)
        .output()
        .unwrap();
    assert!(
        compiled.status.success(),
        "{}",
        String::from_utf8_lossy(&compiled.stderr)
    );
    let output = Command::new(executable).output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.stderr.is_empty());
    assert_eq!(String::from_utf8(output.stdout).unwrap(), expected);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn leaf_null_and_empty_headers_production() {
    let expected = original();
    let (output, _) = common::cargo_observe_translated_batch_sources(
        "array_leaf_header_production",
        &[new_java2rust::BatchSource::new(
            format!("{OWNER}.java"),
            SOURCE,
        )],
        &format!("fn main() {{ translated::{OWNER}::main(&[]); }}"),
    );
    assert_eq!(output.stdout, expected);
    assert!(output.stderr.is_empty());
}
