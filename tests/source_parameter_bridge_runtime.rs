#[path = "common/mod.rs"]
mod common;
const SAM: &str = include_str!("fixtures/SourceFormalAliasProbe.java");
const MUTABLE: &str = include_str!("fixtures/SourceFormalMutableProbe.java");
fn probe(owner: &str) -> String {
    format!(r#"mod probe {{
        use super::*;
        trait Completion {{ fn value(self) -> i32; }}
        impl Completion for i32 {{ fn value(self) -> i32 {{ self }} }}
        impl<E: std::fmt::Debug> Completion for Result<i32, E> {{ fn value(self) -> i32 {{ self.unwrap() }} }}
        pub fn check() {{ assert_eq!({owner}::run().value(), 0); }}
    }}"#)
}
fn standalone(owner: &str, source: &str) {
    let tests = format!("{}\n#[test] fn original_alias_null_and_mutation() {{ probe::check(); }}", probe(owner));
    common::verify_java_fixture_zero_contract(owner, owner,
        &format!("tests/fixtures/{owner}.java"), source, Box::leak(tests.into_boxed_str()));
}
fn production(owner: &str, source: &str) {
    use std::process::Command;
    let root = std::env::temp_dir().join(format!("java2rust-source-parameter-{owner}-{}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir_all(root.join("java")).unwrap();
    std::fs::write(root.join(format!("java/{owner}.java")), source).unwrap();
    let producer = std::env::var_os("JAVA2RUST_SOURCE_FORMAL_PRODUCER")
        .unwrap_or_else(|| env!("CARGO_BIN_EXE_new-java2rust").into());
    let mut command = Command::new(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("scripts/translate-focused-package.sh"));
    command.arg("--primary").arg(root.join("java")).arg("--out").arg(root.join("out"))
        .args(["--jobs", "1", "--skip-resolver-bench", "--offline-cargo"])
        .env("NEW_JAVA2RUST_BIN", producer);
    let result = common::run_with_watchdog(&mut command, common::generated_crate_verify_timeout());
    assert!(result.status.is_some_and(|s| s.success()), "{}\n{}\n{}", root.display(), result.stdout, result.stderr);
    std::fs::create_dir_all(root.join("probe/src")).unwrap();
    std::fs::write(root.join("probe/Cargo.toml"), format!("[package]\nname=\"source-parameter-header-probe\"\nversion=\"0.0.0\"\nedition=\"2024\"\n[dependencies]\ntranslated={{package=\"new-java2rust-focused-output\",path={:?}}}\n", root.join("out/generated-crate"))).unwrap();
    std::fs::write(root.join("probe/src/main.rs"), format!("use translated::*;\n{}\nfn main() {{ probe::check(); println!(\"0\"); }}", probe(owner))).unwrap();
    let mut command = Command::new(env!("CARGO"));
    command.args(["run", "--quiet", "--offline"]).current_dir(root.join("probe"))
        .env("CARGO_TARGET_DIR", root.join("target")).env_remove("CARGO_MAKEFLAGS");
    let result = common::run_with_watchdog(&mut command, common::generated_crate_verify_timeout());
    assert!(result.status.is_some_and(|s| s.success()), "{}\n{}\n{}", root.display(), result.stdout, result.stderr);
    assert_eq!(result.stdout, "0\n");
}
#[test] fn sam_source_header_standalone() { standalone("SourceFormalAliasProbe", SAM); }
#[test] fn sam_source_header_production() { production("SourceFormalAliasProbe", SAM); }
#[test] fn mutable_source_header_standalone() { standalone("SourceFormalMutableProbe", MUTABLE); }
#[test] fn mutable_source_header_production() { production("SourceFormalMutableProbe", MUTABLE); }
