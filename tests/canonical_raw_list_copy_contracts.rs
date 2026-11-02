#[path = "common/mod.rs"]
mod common;
const SOURCE: &str = include_str!("fixtures/CanonicalRawListCopyProbe.java");
#[test]
fn canonical_raw_copy_actual_owned_authority_translation_gate() {
    std::thread::Builder::new().stack_size(16 * 1024 * 1024).spawn(|| {
        let root=std::env::temp_dir().join(format!("java2rust-canonical-raw-copy-{}",std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir(&root).unwrap(); let file=root.join("CanonicalRawListCopyProbe.java");std::fs::write(&file,SOURCE).unwrap();
        let parsed=new_java2rust::parser::parse_java_source(SOURCE);
        let env=std::sync::Arc::new(new_java2rust::original_java_authority::VerifiedOriginalEnvironment::analyze(&new_java2rust::original_java_authority::OwnedOriginalAnalysisRequest{jdk_home:"/usr/lib/jvm/java-19-openjdk-amd64".into(),source_files:vec![file.clone()],encoding:new_java2rust::original_java_authority::OriginalEncoding::Utf8,workspace:root.join("owned")}).unwrap());
        let mut facts=new_java2rust::facts::FactSet::default();facts.original_raw_collection_context=Some(env.raw_collection_context(&[(file,&parsed)]).unwrap());
        let translated=new_java2rust::translate_source_with_facts(SOURCE,&facts);
        std::fs::write(root.join("generated.rs"),&translated.rust).unwrap();eprintln!("actual owned-authority translation evidence: {}",root.display());
        assert!(!translated.diagnostics.has_errors(),"{:?}",translated.diagnostics);
        common::cargo_test_generated_modules("canonical_raw_copy_owned_authority",vec![common::GeneratedCrateModule{name:"fixture",rust:translated.rust,tests:"#[test] fn canonical_raw_reference_copy_runtime() { assert_eq!(CanonicalRawListCopyProbe::run().unwrap(),0); }"}]);
    }).unwrap().join().unwrap();
}

#[test]
fn canonical_raw_copy_production_owned_authority_runtime() {
    use std::process::Command;
    let root = std::env::temp_dir().join(format!(
        "java2rust-canonical-raw-copy-production-{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(root.join("java")).unwrap();
    std::fs::write(root.join("java/CanonicalRawListCopyProbe.java"), SOURCE).unwrap();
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
    std::fs::write(root.join("probe/Cargo.toml"),format!("[package]\nname=\"canonical-raw-copy-probe\"\nversion=\"0.0.0\"\nedition=\"2024\"\n[dependencies]\ntranslated={{package=\"new-java2rust-focused-output\",path={:?}}}\n",root.join("out/generated-crate"))).unwrap();
    std::fs::write(root.join("probe/src/main.rs"),"fn main() { assert_eq!(translated::CanonicalRawListCopyProbe::run().unwrap(),0); println!(\"0\"); }").unwrap();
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
fn canonical_raw_copy_rejects_summary_only_original_authority() {
    use new_java2rust::original_java_authority::{
        OriginalEncoding, OwnedOriginalAnalysisRequest, VerifiedOriginalEnvironment,
    };
    use std::{path::PathBuf, process::Command, sync::Arc};
    let root = std::env::temp_dir().join(format!(
        "java2rust-summary-authority-{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    for name in ["original", "summary", "primary"] {
        std::fs::create_dir_all(root.join(name)).unwrap();
    }
    let parent = "package demo; class Parent { static class List {} }";
    let stub = "package demo; class Parent {}";
    let child = "package demo; import java.util.List; class Child extends Parent { List value; }";
    let original_parent = root.join("original/Parent.java");
    let summary_parent = root.join("summary/Parent.java");
    let primary = root.join("primary/Child.java");
    std::fs::write(&original_parent, parent).unwrap();
    std::fs::write(&summary_parent, stub).unwrap();
    std::fs::write(&primary, child).unwrap();
    let parsed = new_java2rust::parser::parse_java_source(child);
    let analyze = |parent: PathBuf, workspace: &str| {
        Arc::new(
            VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest {
                jdk_home: "/usr/lib/jvm/java-19-openjdk-amd64".into(),
                source_files: vec![parent, primary.clone()],
                encoding: OriginalEncoding::Utf8,
                workspace: root.join(workspace),
            })
            .unwrap(),
        )
    };
    let original = analyze(original_parent.clone(), "owned-original");
    assert!(
        original
            .bind_index(&primary, &parsed.original_syntax)
            .unwrap()
            .iter()
            .any(|binding| binding.selected_type()=="DECLARED[demo.Parent$List;module=;origin=SOURCE;args=[]]")
    );
    let diagnostic = analyze(summary_parent.clone(), "owned-summary-diagnostic");
    assert!(
        diagnostic
            .bind_index(&primary, &parsed.original_syntax)
            .unwrap()
            .iter()
            .any(|binding| binding.selected_type()=="DECLARED[java.util.List;module=java.base;origin=CLASS;args=[]]"),
        "omitting the inherited nested declaration changes actual Javac binding"
    );
    for (option, value) in [
        (
            "--context-source-summary-dir",
            root.join("summary").display().to_string(),
        ),
        (
            "--context-dir-package",
            format!("{}:demo", root.join("summary").display()),
        ),
    ] {
        let workspace = root.join(if option == "--context-source-summary-dir" {
            "refused-summary"
        } else {
            "refused-package"
        });
        let output = Command::new(env!("CARGO_BIN_EXE_new-java2rust"))
            .arg(option)
            .arg(value)
            .arg(&primary)
            .env(
                "JAVA2RUST_ORIGINAL_ANALYSIS_JDK",
                "/usr/lib/jvm/java-19-openjdk-amd64",
            )
            .env("JAVA2RUST_ORIGINAL_ANALYSIS_WORKSPACE", &workspace)
            .output()
            .unwrap();
        assert!(!output.status.success());
        assert!(
            String::from_utf8_lossy(&output.stderr)
                .contains("original_java_authority_summary_requires_original_mapping"),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(
            !workspace.exists(),
            "summary-only authority must be rejected before owned analysis"
        );
    }
    assert_eq!(std::fs::read_to_string(&original_parent).unwrap(), parent);
    assert_eq!(std::fs::read_to_string(&summary_parent).unwrap(), stub);
    assert_eq!(std::fs::read_to_string(&primary).unwrap(), child);
}
