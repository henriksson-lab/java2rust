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

// Each child gets its own decoding plan and owned-analysis workspace. These
// tests never change process-global environment or transcode the Java inputs.
mod mixed_manifest_contracts {
    use super::*;
    use std::path::PathBuf;

    struct Inputs(PathBuf);
    impl Inputs {
        fn new() -> Self {
            let root = std::env::temp_dir().join(format!("java2rust-mixed-executable-{}-{}",
                std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
            std::fs::create_dir_all(&root).unwrap(); Self(root)
        }
        fn path(&self, name: &str) -> PathBuf { self.0.join(name) }
        fn write(&self, name: &str, bytes: &[u8]) -> PathBuf {
            let path = self.path(name); std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, bytes).unwrap(); path
        }
        fn manifest(&self, name: &str, rows: &[(&str, &str)]) -> PathBuf {
            let rows = rows.iter().map(|(path, codec)| serde_json::json!([path,codec,null])).collect::<Vec<_>>();
            self.write(name, &serde_json::to_vec(&serde_json::json!(["java2rust-source-encodings",2,rows])).unwrap())
        }
        fn command(&self, name: &str, general: bool, types: bool) -> Command {
            let mut command = Command::new(env!("CARGO_BIN_EXE_new-java2rust"));
            for (key,_) in std::env::vars_os() {
                if key.to_string_lossy().starts_with("JAVA2RUST_ORIGINAL_") { command.env_remove(key); }
            }
            for key in ["JAVA_TOOL_OPTIONS","JDK_JAVA_OPTIONS","JDK_JAVAC_OPTIONS","_JAVA_OPTIONS","CLASSPATH"] { command.env_remove(key); }
            let tmp = self.path(&format!("tmp-{name}")); std::fs::create_dir_all(&tmp).unwrap(); command.env("TMPDIR",tmp);
            let workspace = self.path(&format!("owned-{name}"));
            if general { command.env("JAVA2RUST_ORIGINAL_ANALYSIS_JDK","/usr/lib/jvm/java-19-openjdk-amd64").env("JAVA2RUST_ORIGINAL_ANALYSIS_WORKSPACE",&workspace); }
            if types { command.env("JAVA2RUST_ORIGINAL_TYPE_ANALYSIS_JDK","/usr/lib/jvm/java-19-openjdk-amd64").env("JAVA2RUST_ORIGINAL_TYPE_ANALYSIS_WORKSPACE",workspace); }
            command
        }
    }
    impl Drop for Inputs { fn drop(&mut self) { let _=std::fs::remove_dir_all(&self.0); } }
    fn verify_run(name: &'static str, owner: &str, rust: String) {
        let tests = format!(r#"
mod executable_probe {{
    use super::*;
    trait Exit {{fn value(self)->i32;}}
    impl Exit for i32 {{fn value(self)->i32{{self}}}}
    impl<E:std::fmt::Debug> Exit for Result<i32,E> {{fn value(self)->i32{{self.unwrap()}}}}
    #[test] fn literals_from_original_bytes() {{assert_eq!({owner}::run().value(),0);}}
}}
"#);
        common::cargo_test_generated_modules(name,vec![common::GeneratedCrateModule {name:"translated",rust,tests:Box::leak(tests.into_boxed_str())}]);
    }
    const UTF: &str = "public class UtfProbe { /* 😀 before TYPE span */ public static int run(){ String s=\"😀é\"; return s.length()==3 && s.charAt(2)==233 ? 0 : 1; } }";
    const LATIN: &[u8] = b"public class LatinProbe { public static int run(){ String s=\"caf\xe9\x80\xff\"; return s.length()==6 && s.charAt(3)==233 && s.charAt(4)==128 && s.charAt(5)==255 ? 0 : 1; } }";

    #[test]
    fn single_mixed_manifest_preserves_both_literals_and_shared_owned_ingress() {
        let files=Inputs::new();
        let utf=files.write("utf/UtfProbe.java",UTF.as_bytes());
        let latin=files.write("latin/LatinProbe.java",LATIN);
        let manifest=files.manifest("inputs.json",&[("utf/UtfProbe.java","UTF-8"),("latin/LatinProbe.java","ISO-8859-1")]);
        // Each source is primary once, and the other codec is a genuine context
        // source. GENERAL and TYPE must accept the same actual environment.
        let rust=successful(files.command("utf",true,true).arg("--source-encodings-manifest").arg(&manifest).arg("--context-dir").arg(&latin).arg(&utf).output().unwrap());
        verify_run("mixed_manifest_utf","UtfProbe",rust);
        let rust=successful(files.command("latin",false,true).arg("--source-encodings-manifest").arg(&manifest).arg("--context-dir").arg(&utf).arg(&latin).output().unwrap());
        verify_run("mixed_manifest_latin","LatinProbe",rust);
        assert_eq!(std::fs::read(&utf).unwrap(),UTF.as_bytes()); assert_eq!(std::fs::read(&latin).unwrap(),LATIN);
        let mut mismatch=files.command("wrong-workspace",true,true);
        mismatch.env("JAVA2RUST_ORIGINAL_TYPE_ANALYSIS_WORKSPACE",files.path("different-workspace"));
        assert!(!mismatch.arg("--source-encodings-manifest").arg(&manifest).arg("--context-dir").arg(&latin).arg(&utf).output().unwrap().status.success());
    }

    #[test]
    fn batch_manifest_joins_discovery_but_emits_only_cached_selected_primary() {
        let files=Inputs::new(); let root=files.path("primary");
        files.write("primary/UtfProbe.java",UTF.as_bytes()); files.write("primary/LatinProbe.java",LATIN);
        files.write("primary/Unselected.java",b"class Unselected {} ");
        let manifest=files.manifest("inputs.json",&[("primary/UtfProbe.java","UTF-8"),("primary/LatinProbe.java","ISO-8859-1"),("primary/Unselected.java","UTF-8")]);
        let mut emissions=Vec::new();
        for jobs in [1,2] {
            let out=files.path(&format!("out-{jobs}"));
            successful(files.command(&format!("batch-{jobs}"),true,true).arg("translate-batch").arg("--primary").arg(&root)
                .args(["--primary-file","UtfProbe.java","--primary-file","LatinProbe.java","--emit-primary-file","LatinProbe.java"])
                .arg("--source-encodings-manifest").arg(&manifest).arg("--out-dir").arg(&out).args(["--jobs",&jobs.to_string()]).output().unwrap());
            let profile=std::fs::read_to_string(out.join("analysis-profile.tsv")).unwrap(); assert!(profile.contains("primary_files\t2\n"),"{profile}");
            let generated=std::fs::read_dir(out.join("generated")).unwrap().map(|p|p.unwrap().path()).filter(|p|p.extension().is_some_and(|e|e=="rs")).collect::<Vec<_>>();
            assert_eq!(generated.len(),1); assert!(generated[0].file_name().unwrap().to_string_lossy().contains("LatinProbe"));
            emissions.push(std::fs::read_to_string(&generated[0]).unwrap());
        }
        assert_eq!(emissions[0],emissions[1],"parallelism must not change cached selected input");
        verify_run("mixed_manifest_batch","LatinProbe",emissions.remove(0));
        let incomplete=files.manifest("missing.json",&[("primary/UtfProbe.java","UTF-8"),("primary/LatinProbe.java","ISO-8859-1")]);
        assert!(!files.command("missing",false,false).arg("translate-batch").arg("--primary").arg(&root).args(["--primary-file","UtfProbe.java"])
            .arg("--source-encodings-manifest").arg(incomplete).arg("--out-dir").arg(files.path("missing-out")).output().unwrap().status.success());
        // An existing discovery candidate cannot become an emission merely
        // because its descriptor is present: it was not a compiled primary.
        assert!(!files.command("outside",false,false).arg("translate-batch").arg("--primary").arg(root).args(["--primary-file","UtfProbe.java","--emit-primary-file","Unselected.java"])
            .arg("--source-encodings-manifest").arg(manifest).arg("--out-dir").arg(files.path("outside-out")).output().unwrap().status.success());
    }

    #[test]
    fn manifest_summary_and_resolver_reject_invalid_excluded_before_prefix() {
        let files=Inputs::new(); let utf=files.write("primary/UtfProbe.java",UTF.as_bytes());
        files.write("summary/chosen/Latin.java",b"package chosen;\npublic class Latin { String s=\"caf\xe9\"; }");
        let excluded=files.write("summary/outside/Excluded.java",b"package outside; class Excluded {} ");
        let rows=[("primary/UtfProbe.java","UTF-8"),("summary/chosen/Latin.java","ISO-8859-1"),("summary/outside/Excluded.java","UTF-8")];
        let manifest=files.manifest("inputs.json",&rows); let prefix=format!("{}:chosen",files.path("summary").display());
        for (name,flag,value) in [("summary","--context-source-summary-dir",files.path("summary").to_string_lossy().into_owned()),("prefix","--context-dir-package",prefix.clone())] {
            successful(files.command(name,false,true).arg("--source-encodings-manifest").arg(&manifest).arg(flag).arg(value).arg(&utf).output().unwrap());
        }
        let source_root=format!("source-summary:{}:chosen",files.path("summary").display());
        let resolver=successful(files.command("resolver",false,false).arg("resolver-bench").arg(files.path("primary")).arg("--source-root-package").arg(&source_root).arg("--source-encodings-manifest").arg(&manifest).output().unwrap());
        assert!(resolver.contains("files_seen\t2\n"),"{resolver}");
        // The chosen directory exists. The excluded file is never selected by
        // the old prefix path optimization, yet must decode before selection.
        std::fs::write(&excluded,b"package outside; class Excluded {} // \xe9").unwrap();
        assert!(!files.command("bad-prefix",false,false).arg("--source-encodings-manifest").arg(&manifest).arg("--context-dir-package").arg(prefix).arg(&utf).output().unwrap().status.success());
        assert!(!files.command("bad-resolver",false,false).arg("resolver-bench").arg(files.path("primary")).arg("--source-root-package").arg(source_root).arg("--source-encodings-manifest").arg(&manifest).output().unwrap().status.success());
        assert_eq!(files.command("conflicting",false,false).args(["--source-encoding","UTF-8","--source-encodings-manifest"]).arg(&manifest).arg(&utf).output().unwrap().status.code(),Some(2));
        // Restore bytes before testing manifest membership, not invalid codec.
        std::fs::write(&excluded,b"package outside; class Excluded {} ").unwrap();
        let missing=files.manifest("missing.json",&rows[..2]);
        assert!(!files.command("excluded-missing",false,false).arg("--source-encodings-manifest").arg(missing).arg("--context-dir-package").arg(format!("{}:chosen",files.path("summary").display())).arg(&utf).output().unwrap().status.success());
        let alias=files.manifest("alias.json",&[("primary/UtfProbe.java","UTF-8"),("primary/./UtfProbe.java","UTF-8"),("summary/chosen/Latin.java","ISO-8859-1"),("summary/outside/Excluded.java","UTF-8")]);
        assert!(!files.command("alias",false,false).arg("--source-encodings-manifest").arg(alias).arg("--context-dir-package").arg(format!("{}:chosen",files.path("summary").display())).arg(&utf).output().unwrap().status.success());
        // Caller-supplied summaries still cannot certify GENERAL inherited scope.
        assert!(!files.command("general-summary",true,true).arg("--source-encodings-manifest").arg(manifest).arg("--context-source-summary-dir").arg(files.path("summary")).arg(utf).output().unwrap().status.success());
    }
}
