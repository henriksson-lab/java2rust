#[path = "common/mod.rs"]
mod common;

const SCALAR: &str = include_str!("fixtures/TypedBulkSourceReturnProbe.java");
const REFERENCES: &str = include_str!("fixtures/TypedBulkReferenceAliasingProbe.java");

fn original(owner: &str, source: &str) -> String {
    use std::{fs, process::Command, time::{SystemTime, UNIX_EPOCH}};
    let root = std::env::temp_dir().join(format!("java2rust-native-bulk-{owner}-{}", SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()));
    fs::create_dir_all(&root).unwrap();
    fs::create_dir(root.join("empty")).unwrap();
    fs::write(root.join(format!("{owner}.java")), source).unwrap();
    let compiled = Command::new("javac").args(["-proc:none", "-encoding", "UTF-8", "-classpath"]).arg(root.join("empty"))
        .arg("-sourcepath").arg(root.join("empty")).arg("-d").arg(&root).arg(root.join(format!("{owner}.java"))).output().unwrap();
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    let mut previous = None;
    for _ in 0..2 {
        let output = Command::new("java").arg("-cp").arg(&root).arg(owner).output().unwrap();
        assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
        let stdout = String::from_utf8(output.stdout).unwrap();
        if let Some(previous) = &previous { assert_eq!(previous, &stdout); }
        previous = Some(stdout);
    }
    previous.unwrap()
}

fn standalone(owner: &str, source: &str) {
    let expected = original(owner, source);
    assert!(expected.ends_with(":ok\n"));
    let translation = new_java2rust::translate_source(source);
    assert!(!translation.diagnostics.has_errors(), "{:?}", translation.diagnostics);
    let tests = format!("#[test] fn original_main_checks_null_order_and_aliases() {{ {owner}::main(&[]).unwrap(); }}");
    common::cargo_test_generated_modules("native_bulk_standalone", vec![common::GeneratedCrateModule {
        name: "fixture", rust: translation.rust, tests: Box::leak(tests.into_boxed_str()),
    }]);
}

fn production(owner: &str, source: &str) {
    let expected = original(owner, source);
    let (output, _) = common::cargo_observe_translated_batch_sources(
        "native_bulk_production",
        &[new_java2rust::BatchSource::new(format!("{owner}.java"), source)],
        &format!("fn main() {{ translated::{owner}::main(&[]).unwrap(); }}"),
    );
    assert_eq!(output.stdout, expected);
}

#[test] fn source_return_standalone() { standalone("TypedBulkSourceReturnProbe", SCALAR); }
#[test] fn source_return_production() { production("TypedBulkSourceReturnProbe", SCALAR); }
#[test] fn reference_aliases_standalone() { standalone("TypedBulkReferenceAliasingProbe", REFERENCES); }
#[test] fn reference_aliases_production() { production("TypedBulkReferenceAliasingProbe", REFERENCES); }
