#[path = "common/mod.rs"]
mod common;
const SOURCE: &str = include_str!("fixtures/RawIteratorIngressProbe.java");
fn verify_original() {
    common::verify_java_sources_zero_contract("RawIteratorIngressProbe", &[("tests/fixtures/RawIteratorIngressProbe.java", SOURCE)]);
}
#[test]
fn canonical_raw_iterator_actual_owned_authority_translation_gate() {
    verify_original();
    std::thread::Builder::new().stack_size(16 * 1024 * 1024).spawn(|| {
        let root=std::env::temp_dir().join(format!("java2rust-canonical-raw-iterator-{}",std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir(&root).unwrap(); let file=root.join("RawIteratorIngressProbe.java");std::fs::write(&file,SOURCE).unwrap();
        let parsed=new_java2rust::parser::parse_java_source(SOURCE);
        let env=std::sync::Arc::new(new_java2rust::original_java_authority::VerifiedOriginalEnvironment::analyze(&new_java2rust::original_java_authority::OwnedOriginalAnalysisRequest{jdk_home:"/usr/lib/jvm/java-19-openjdk-amd64".into(),source_files:vec![file.clone()],encoding:new_java2rust::original_java_authority::OriginalEncoding::Utf8,workspace:root.join("owned")}).unwrap());
        let mut facts=new_java2rust::facts::FactSet::default();facts.original_raw_collection_context=Some(env.raw_collection_context(&[(file,&parsed)]).unwrap());
        let translated=new_java2rust::translate_source_with_facts(SOURCE,&facts);
        std::fs::write(root.join("generated.rs"),&translated.rust).unwrap();eprintln!("actual owned-authority translation evidence: {}",root.display());
        assert!(!translated.diagnostics.has_errors(),"{:?}",translated.diagnostics);
        common::cargo_test_generated_modules("canonical_raw_iterator_owned_authority",vec![common::GeneratedCrateModule{name:"fixture",rust:translated.rust,tests:"#[test] fn canonical_raw_iterator_runtime() { assert_eq!(RawIteratorIngressProbe::run().unwrap(),0); }"}]);
    }).unwrap().join().unwrap();
}

#[test]
fn canonical_raw_iterator_production_owned_authority_runtime() {
    verify_original();
    use std::process::Command;
    let root = std::env::temp_dir().join(format!(
        "java2rust-canonical-raw-iterator-production-{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(root.join("java")).unwrap();
    std::fs::write(root.join("java/RawIteratorIngressProbe.java"), SOURCE).unwrap();
    let mut command = Command::new(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("scripts/translate-focused-package.sh"),
    );
    command
        .args(["--primary"])
        .arg(root.join("java"))
        .arg("--out")
        .arg(root.join("out"))
        .args(["--jobs", "1", "--skip-resolver-bench", "--offline-cargo"])
        .env("NEW_JAVA2RUST_BIN", env!("CARGO_BIN_EXE_new-java2rust"))
        .env(
            "JAVA2RUST_ORIGINAL_ANALYSIS_JDK",
            "/usr/lib/jvm/java-19-openjdk-amd64",
        )
        .env("JAVA2RUST_ORIGINAL_ANALYSIS_WORKSPACE", root.join("owned"));
    let output = common::run_with_watchdog(&mut command, common::generated_crate_verify_timeout());
    assert!(
        output.status.is_some_and(|status| status.success()),
        "{}\n{}\n{}",
        output.stdout,
        output.stderr,
        root.display()
    );
    std::fs::create_dir_all(root.join("probe/src")).unwrap();
    std::fs::write(root.join("probe/Cargo.toml"),format!("[package]\nname=\"canonical-raw-iterator-probe\"\nversion=\"0.0.0\"\nedition=\"2024\"\n[dependencies]\ntranslated={{package=\"new-java2rust-focused-output\",path={:?}}}\n",root.join("out/generated-crate"))).unwrap();
    std::fs::write(root.join("probe/src/main.rs"),"fn main() { assert_eq!(translated::RawIteratorIngressProbe::run().unwrap(),0); println!(\"0\"); }").unwrap();
    let mut command = Command::new(env!("CARGO"));
    command
        .args(["run", "--quiet", "--offline"])
        .current_dir(root.join("probe"))
        .env("CARGO_TARGET_DIR", root.join("target"));
    let output = common::run_with_watchdog(&mut command, common::generated_crate_verify_timeout());
    assert!(
        output.status.is_some_and(|status| status.success()),
        "{}\n{}\n{}",
        output.stdout,
        output.stderr,
        root.display()
    );
    assert_eq!(output.stdout, "0\n");
    eprintln!(
        "actual owned-authority production evidence: {}",
        root.display()
    );
}

#[test]
fn raw_iterator_keeps_the_nullable_object_callback_contract() {
    let source = include_str!("fixtures/RetainedRawIteratorCallbackProbe.java");
    let (observed, _) = common::cargo_observe_translated_batch_sources_with_original_analysis(
        "retained_raw_iterator_callback",
        &[new_java2rust::BatchSource::new("RetainedRawIteratorCallbackProbe.java", source)],
        r#"
trait Completion {
    fn finish(self);
}
impl Completion for () {
    fn finish(self) {}
}
impl Completion for Result<(), translated::JavaException> {
    fn finish(self) { self.unwrap(); }
}
fn main() {
    translated::RetainedRawIteratorCallbackProbe::main(&[]).finish();
}
"#,
    );
    assert_eq!(observed.stdout, "true|true|true\n1|2\ncursor-error-first\ncallback-null\n");
    assert!(observed.stderr.is_empty(), "{}", observed.stderr);
}
