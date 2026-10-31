#[path = "common/mod.rs"]
mod common;

use std::process::{Command, Output};

fn translate(arguments: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_new-java2rust"))
        .args(arguments)
        .output()
        .expect("run translator")
}

fn successful(output: Output) -> String {
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn declared_latin1_preserves_java_literals_in_primary_batch_context_and_preflight() {
    let root = std::env::temp_dir().join(format!(
        "java2rust_source_encoding_{}_{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos(),
    ));
    let primary = root.join("primary");
    std::fs::create_dir_all(&primary).unwrap();
    let file = primary.join("EncodingProbe.java");
    let bytes = b"public class EncodingProbe { public static int run() { String text = \"caf\xe9\"; String bytes = \"\x80\xff\"; return text.length() == 4 && text.charAt(3) == 233 && bytes.charAt(0) == 128 && bytes.charAt(1) == 255 ? 0 : 1; } public static void main(String[] args) { System.out.println(run()); } }";
    std::fs::write(&file, bytes).unwrap();
    let path = file.to_str().unwrap();
    assert!(!translate(&[path]).status.success(), "UTF-8 must reject malformed bytes");
    assert_eq!(translate(&["--source-encoding", "windows-1252", path]).status.code(), Some(2));
    assert_eq!(translate(&["--source-encoding", "latin1", "--source-encoding", "UTF-8", path]).status.code(), Some(2));
    let classes = root.join("classes");
    let javac = Command::new("javac").args(["-encoding", "ISO-8859-1", "-d"])
        .arg(&classes).arg(&file).output().unwrap();
    assert!(javac.status.success(), "{}", String::from_utf8_lossy(&javac.stderr));
    let java = Command::new("java").arg("-cp").arg(&classes).arg("EncodingProbe").output().unwrap();
    assert!(java.status.success());
    assert_eq!(String::from_utf8(java.stdout).unwrap().trim(), "0");
    let rust = successful(translate(&["--source-encoding", "ISO-8859-1", path]));
    common::cargo_test_generated_modules("source_latin1", vec![common::GeneratedCrateModule {
        name: "probe",
        rust,
        tests: r#"
trait Exit { fn value(self) -> i32; }
impl Exit for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> Exit for Result<i32,E> { fn value(self) -> i32 { self.unwrap() } }
#[test] fn original_java_literals() { assert_eq!(EncodingProbe::run().value(), 0); }
"#,
    }]);
    let batch = root.join("batch");
    successful(translate(&["translate-batch", "--source-encoding", "latin1", "--primary", primary.to_str().unwrap(), "--primary-file", "EncodingProbe.java", "--out-dir", batch.to_str().unwrap(), "--jobs", "1"]));
    successful(translate(&["resolver-bench", "--source-encoding", "ISO-8859-1", "--no-builtin-external-packs", primary.to_str().unwrap()]));
    let context = root.join("context/latin");
    std::fs::create_dir_all(&context).unwrap();
    std::fs::write(context.join("EncodedContext.java"), b"package latin; class EncodedContext { static String value = \"caf\xe9\"; }").unwrap();
    let ascii = root.join("AsciiProbe.java");
    std::fs::write(&ascii, "class AsciiProbe { static int value() { return 1; } }").unwrap();
    let context_root = root.join("context");
    let package = format!("{}:latin", context_root.display());
    for (flag, value) in [("--context-dir", context_root.to_str().unwrap()), ("--context-source-summary-dir", context_root.to_str().unwrap()), ("--context-dir-package", package.as_str())] {
        assert!(!translate(&[flag, value, ascii.to_str().unwrap()]).status.success());
        successful(translate(&["--source-encoding", "ISO-8859-1", flag, value, ascii.to_str().unwrap()]));
    }
    // Encoding applies to Java only: malformed UTF-8 facts remain an error.
    let facts = root.join("facts.txt");
    std::fs::write(&facts, b"\xe9").unwrap();
    assert!(!translate(&["--source-encoding", "ISO-8859-1", "--facts", facts.to_str().unwrap(), path]).status.success());
    assert_eq!(std::fs::read(&file).unwrap(), bytes);
    std::fs::remove_dir_all(root).unwrap();
}
