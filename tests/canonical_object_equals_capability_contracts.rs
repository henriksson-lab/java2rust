#[path = "common/mod.rs"]
mod common;
use std::{
    path::{Path, PathBuf},
    process::Command,
    sync::Arc,
};
const CASES: &[(&str, &str)] = &[
    (
        "ObjectEqualsBirthProbe",
        include_str!("fixtures/object_equals_birth_probe.java"),
    ),
    (
        "DirectionalCanonicalEqualsProbe",
        include_str!("fixtures/directional_canonical_equals_probe.java"),
    ),
    (
        "CanonicalEqualsArgumentOrderProbe",
        include_str!("fixtures/canonical_equals_argument_order_probe.java"),
    ),
];
fn scratch(label: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!(
        "java2rust-canonical-equals-{label}-{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&root).unwrap();
    root
}
fn owned_translation(root: &Path, name: &str, source: &str) -> new_java2rust::Translation {
    let file = root.join(format!("{name}.java"));
    std::fs::write(&file, source).unwrap();
    let parsed = new_java2rust::parser::parse_java_source(source);
    let environment = Arc::new(
        new_java2rust::original_java_authority::VerifiedOriginalEnvironment::analyze(
            &new_java2rust::original_java_authority::OwnedOriginalAnalysisRequest {
                jdk_home: "/usr/lib/jvm/java-19-openjdk-amd64".into(),
                source_files: vec![file.clone()],
                encoding: new_java2rust::original_java_authority::OriginalEncoding::Utf8,
                workspace: root.join("owned"),
            },
        )
        .unwrap(),
    );
    let mut facts = new_java2rust::facts::FactSet::default();
    facts.java_string_identity_representation = true;
    facts.original_raw_collection_context = Some(
        environment
            .raw_collection_context(&[(file.clone(), &parsed)])
            .unwrap(),
    );
    facts.original_object_equals_context = Some(
        environment
            .object_equals_context(&[(file, &parsed)])
            .unwrap(),
    );
    new_java2rust::translate_source_with_facts(source, &facts)
}
#[test]
fn canonical_equals_originals_execute_through_owned_standalone_translation() {
    std::thread::Builder::new().stack_size(16*1024*1024).spawn(||{for(name,source)in CASES{
        let root=scratch(name);let translated=owned_translation(&root,name,source);assert!(!translated.diagnostics.has_errors(),"{:?}",translated.diagnostics);std::fs::write(root.join("generated-original.rs"),&translated.rust).unwrap();
        common::cargo_test_generated_modules(&format!("canonical_equals_{name}"),vec![common::GeneratedCrateModule{name:"source",rust:translated.rust,tests:Box::leak(format!("mod probe {{ #[test] fn original_main() {{ super::{name}::main(&[]).unwrap(); }} }}").into_boxed_str())}]);eprintln!("owned standalone evidence: {}",root.display());
    }}).unwrap().join().unwrap();
}
#[test]
fn canonical_equals_originals_execute_through_owned_production_assembly() {
    let root = scratch("production");
    std::fs::create_dir(root.join("java")).unwrap();
    for (name, source) in CASES {
        std::fs::write(root.join(format!("java/{name}.java")), source).unwrap();
    }
    let producer = std::env::var_os("JAVA2RUST_EQUALS_TEST_PRODUCER")
        .map(PathBuf::from)
        .unwrap_or_else(|| env!("CARGO_BIN_EXE_new-java2rust").into());
    let mut command = Command::new(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("scripts/translate-focused-package.sh"),
    );
    command
        .arg("--primary")
        .arg(root.join("java"))
        .arg("--out")
        .arg(root.join("out"))
        .args(["--jobs", "1", "--skip-resolver-bench", "--offline-cargo"])
        .env("NEW_JAVA2RUST_BIN", &producer)
        .env(
            "JAVA2RUST_ORIGINAL_ANALYSIS_JDK",
            "/usr/lib/jvm/java-19-openjdk-amd64",
        )
        .env("JAVA2RUST_ORIGINAL_ANALYSIS_WORKSPACE", root.join("owned"));
    let result = common::run_with_watchdog(&mut command, common::generated_crate_verify_timeout());
    assert!(
        result.status.is_some_and(|status| status.success()),
        "{}\n{}\n{}",
        result.stdout,
        result.stderr,
        root.display()
    );
    std::fs::create_dir_all(root.join("probe/src")).unwrap();
    std::fs::write(root.join("probe/Cargo.toml"),format!("[package]\nname=\"canonical-equals-probe\"\nversion=\"0.0.0\"\nedition=\"2024\"\n[dependencies]\ntranslated={{package=\"new-java2rust-focused-output\",path={:?}}}\n",root.join("out/generated-crate"))).unwrap();
    let mut body = String::from("fn main(){");
    for (name, _) in CASES {
        body.push_str(&format!("translated::{name}::main(&[]).unwrap();"));
    }
    body.push_str("println!(\"0\");}");
    std::fs::write(root.join("probe/src/main.rs"), body).unwrap();
    let mut command = Command::new(env!("CARGO"));
    command
        .args(["run", "--quiet", "--offline"])
        .current_dir(root.join("probe"))
        .env("CARGO_TARGET_DIR", root.join("target"));
    let result = common::run_with_watchdog(&mut command, common::generated_crate_verify_timeout());
    assert!(
        result.status.is_some_and(|status| status.success()),
        "{}\n{}\n{}",
        result.stdout,
        result.stderr,
        root.display()
    );
    assert_eq!(result.stdout, "0\n");
    eprintln!("owned production evidence: {}", root.display());
}

#[test]
fn original_foreign_object_overload_never_becomes_virtual_equals() {
    std::thread::Builder::new().stack_size(16*1024*1024).spawn(|| {
        let source=include_str!("fixtures/marker_equals_authority_probe.java");let marker=include_str!("fixtures/marker_equals_authority_marker.java");let root=scratch("foreign-overload");std::fs::create_dir(root.join("ext")).unwrap();let file=root.join("MarkerEqualsAuthorityProbe.java");let context=root.join("ext/Marker.java");std::fs::write(&file,source).unwrap();std::fs::write(&context,marker).unwrap();let parsed=new_java2rust::parser::parse_java_source(source);let parsed_context=new_java2rust::parser::parse_java_source(marker);
        let environment=Arc::new(new_java2rust::original_java_authority::VerifiedOriginalEnvironment::analyze(&new_java2rust::original_java_authority::OwnedOriginalAnalysisRequest{jdk_home:"/usr/lib/jvm/java-19-openjdk-amd64".into(),source_files:vec![file.clone(),context.clone()],encoding:new_java2rust::original_java_authority::OriginalEncoding::Utf8,workspace:root.join("owned")}).unwrap());let units=[(file,&parsed),(context,&parsed_context)];let mut facts=new_java2rust::facts::FactSet::default();facts.java_string_identity_representation=true;facts.original_raw_collection_context=Some(environment.raw_collection_context(&units).unwrap());facts.original_object_equals_context=Some(environment.object_equals_context(&units).unwrap());
        let translated=new_java2rust::translate_source_with_context_sources_and_summary_sources(source,&[marker.to_string()],&[],true,&facts);assert!(!translated.diagnostics.has_errors(),"{:?}",translated.diagnostics);std::fs::write(root.join("generated-original.rs"),&translated.rust).unwrap();
        // Both original units must actually be emitted. The context-emitted
        // library API above intentionally returns only the primary unit.
        std::fs::create_dir_all(root.join("primary/ext")).unwrap();std::fs::write(root.join("primary/MarkerEqualsAuthorityProbe.java"),source).unwrap();std::fs::write(root.join("primary/ext/Marker.java"),marker).unwrap();
        let producer=std::env::var_os("JAVA2RUST_EQUALS_TEST_PRODUCER").map(PathBuf::from).unwrap_or_else(||env!("CARGO_BIN_EXE_new-java2rust").into());
        let mut command=Command::new(Path::new(env!("CARGO_MANIFEST_DIR")).join("scripts/translate-focused-package.sh"));command.arg("--primary").arg(root.join("primary")).arg("--out").arg(root.join("out")).args(["--jobs","1","--skip-resolver-bench","--offline-cargo"]).env("NEW_JAVA2RUST_BIN",producer).env("JAVA2RUST_ORIGINAL_ANALYSIS_JDK","/usr/lib/jvm/java-19-openjdk-amd64").env("JAVA2RUST_ORIGINAL_ANALYSIS_WORKSPACE",root.join("owned-cli"));
        let result=common::run_with_watchdog(&mut command,common::generated_crate_verify_timeout());assert!(result.status.is_some_and(|s|s.success()),"{}\n{}\n{}",result.stdout,result.stderr,root.display());
        std::fs::create_dir_all(root.join("probe/src")).unwrap();std::fs::write(root.join("probe/Cargo.toml"),format!("[package]\nname=\"foreign-equals-probe\"\nversion=\"0.0.0\"\nedition=\"2024\"\n[dependencies]\ntranslated={{package=\"new-java2rust-focused-output\",path={:?}}}\n",root.join("out/generated-crate"))).unwrap();std::fs::write(root.join("probe/src/main.rs"),"fn main(){translated::MarkerEqualsAuthorityProbe::main(&[]).unwrap();println!(\"0\");}").unwrap();
        let mut command=Command::new(env!("CARGO"));command.args(["run","--quiet","--offline"]).current_dir(root.join("probe")).env("CARGO_TARGET_DIR",root.join("target"));let result=common::run_with_watchdog(&mut command,common::generated_crate_verify_timeout());assert!(result.status.is_some_and(|s|s.success()),"{}\n{}\n{}",result.stdout,result.stderr,root.display());assert_eq!(result.stdout,"0\n");eprintln!("owned foreign overload evidence: {}",root.display());

    }).unwrap().join().unwrap();
}
