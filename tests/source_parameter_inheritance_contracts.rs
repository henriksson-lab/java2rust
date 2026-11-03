#[path = "common/mod.rs"]
mod common;
const INHERITED: &str = include_str!("fixtures/SourceFormalInheritedProbe.java");
const SYNC: &str = include_str!("fixtures/SourceFormalSyncProbe.java");
const FULL_SYNC: &str = include_str!("fixtures/SourceFormalFullSyncProbe.java");
const MULTI: &[(&str, &str)] = &[
    ("SourceParameterMultiSource.java", include_str!("fixtures/source_parameter_multi/SourceParameterMultiSource.java")),
    ("SourceParameterMultiFactory.java", include_str!("fixtures/source_parameter_multi/SourceParameterMultiFactory.java")),
    ("SourceParameterMultiCounter.java", include_str!("fixtures/source_parameter_multi/SourceParameterMultiCounter.java")),
    ("SourceParameterMultiProbe.java", include_str!("fixtures/source_parameter_multi/SourceParameterMultiProbe.java")),
];
fn probe(owner: &str) -> String {
    let domain = if owner == "SourceFormalFullSyncProbe" {
        r#"let header = SourceFormalFullSyncProbe::__static_shared_source().unwrap();
            fn assert_send_sync<T: Send + Sync>(_: &T) {}
            assert_send_sync(&header);
            let identity = JavaReferenceIdentity::java_reference_identity(&header);
            let copy = header.clone();
            assert_eq!(identity, JavaReferenceIdentity::java_reference_identity(&copy));"#
    } else { "" };
    format!(r#"mod probe {{
        use super::*;
        trait Completion {{ fn value(self) -> i32; }}
        impl Completion for i32 {{ fn value(self) -> i32 {{ self }} }}
        impl<E: std::fmt::Debug> Completion for Result<i32, E> {{ fn value(self) -> i32 {{ self.unwrap() }} }}
        pub fn check() {{ assert_eq!({owner}::run().value(), 0); {domain} }}
    }}"#)
}
fn standalone(owner: &str, source: &str) {
    let translated = new_java2rust::translate_source(source);
    assert!(!translated.diagnostics.has_errors(), "{:?}", translated.diagnostics);
    if owner == "SourceFormalSyncProbe" {
        let source_owner = translated.rust.split("impl SourceFormalSyncProbe_Counter {")
            .skip(1).find(|body| body.contains("pub fn draw_with_outer"))
            .expect("actual source Counter implementation with companion");
        assert!(source_owner.contains("pub fn draw_with_outer(__java_self: std::sync::Arc<std::sync::Mutex<SourceFormalSyncProbe_Counter>>)"));
        assert!(source_owner.contains("pub fn make_with_outer(__java_self: std::sync::Arc<std::sync::Mutex<SourceFormalSyncProbe_Counter>>"));
    }
    if owner == "SourceFormalFullSyncProbe" {
        let trait_header = translated.rust.split("pub trait SourceFormalFullSyncProbe_Source")
            .nth(1).expect("actual full-sync source trait").split('{').next().unwrap();
        assert!(trait_header.contains("Send") && trait_header.contains("Sync"), "{trait_header}");
        let facade = translated.rust.split("pub struct __JavaReferenceSourceFormalFullSyncProbe_Source")
            .nth(1).expect("actual source reference facade").split(';').next().unwrap();
        assert!(facade.contains("std::sync::Arc<"), "{facade}");
    }
    common::verify_java_sources_zero_contract(owner, &[(
        Box::leak(format!("tests/fixtures/{owner}.java").into_boxed_str()), source,
    )]);
    let tests = format!("{}\n#[test] fn original_header_aliases_null_and_mutation() {{ probe::check(); }}", probe(owner));
    common::cargo_test_generated_modules(owner, vec![common::GeneratedCrateModule {
        name: "fixture", rust: translated.rust, tests: Box::leak(tests.into_boxed_str()),
    }]);
}
fn production(owner: &str, sources: &[(&str, &str)]) {
    use std::process::Command;
    let root = std::env::temp_dir().join(format!("java2rust-source-inheritance-{owner}-{}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir_all(root.join("java")).unwrap();
    for (name, source) in sources { std::fs::write(root.join("java").join(name), source).unwrap(); }
    let producer = std::env::var_os("JAVA2RUST_SOURCE_FORMAL_PRODUCER")
        .unwrap_or_else(|| env!("CARGO_BIN_EXE_new-java2rust").into());
    let mut command = Command::new(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("scripts/translate-focused-package.sh"));
    command.arg("--primary").arg(root.join("java")).arg("--out").arg(root.join("out"))
        .args(["--jobs", "1", "--skip-resolver-bench", "--offline-cargo"])
        .env("NEW_JAVA2RUST_BIN", producer);
    let result = common::run_with_watchdog(&mut command, common::generated_crate_verify_timeout());
    assert!(result.status.is_some_and(|status| status.success()), "{}\n{}\n{}", root.display(), result.stdout, result.stderr);
    std::fs::create_dir_all(root.join("probe/src")).unwrap();
    std::fs::write(root.join("probe/Cargo.toml"), format!("[package]\nname=\"source-parameter-inheritance-probe\"\nversion=\"0.0.0\"\nedition=\"2024\"\n[dependencies]\ntranslated={{package=\"new-java2rust-focused-output\",path={:?}}}\n", root.join("out/generated-crate"))).unwrap();
    std::fs::write(root.join("probe/src/main.rs"), format!("use translated::*;\n{}\nfn main() {{ probe::check(); println!(\"0\"); }}", probe(owner))).unwrap();
    let mut command = Command::new(env!("CARGO"));
    command.args(["run", "--quiet", "--offline"]).current_dir(root.join("probe"))
        .env("CARGO_TARGET_DIR", root.join("target")).env_remove("CARGO_MAKEFLAGS");
    let result = common::run_with_watchdog(&mut command, common::generated_crate_verify_timeout());
    assert!(result.status.is_some_and(|status| status.success()), "{}\n{}\n{}", root.display(), result.stdout, result.stderr);
    assert_eq!(result.stdout, "0\n");
}
#[test] fn inherited_generic_source_header_standalone() { standalone("SourceFormalInheritedProbe", INHERITED); }
#[test] fn inherited_generic_source_header_production() { production("SourceFormalInheritedProbe", &[("SourceFormalInheritedProbe.java", INHERITED)]); }
#[test] fn sync_owner_local_interface_view_standalone() { standalone("SourceFormalSyncProbe", SYNC); }
#[test] fn sync_owner_local_interface_view_production() { production("SourceFormalSyncProbe", &[("SourceFormalSyncProbe.java", SYNC)]); }
#[test] fn multifile_source_header_production() {
    let sources = MULTI.iter().map(|(name, source)| (
        Box::leak(format!("tests/fixtures/source_parameter_multi/{name}").into_boxed_str()) as &str, *source,
    )).collect::<Vec<_>>();
    common::verify_java_sources_zero_contract("SourceParameterMultiProbe", &sources);
    production("SourceParameterMultiProbe", MULTI);
}

#[test] fn full_sync_source_interface_standalone() { standalone("SourceFormalFullSyncProbe", FULL_SYNC); }
#[test] fn full_sync_source_interface_production() { production("SourceFormalFullSyncProbe", &[("SourceFormalFullSyncProbe.java", FULL_SYNC)]); }
