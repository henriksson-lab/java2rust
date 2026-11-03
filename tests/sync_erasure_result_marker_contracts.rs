#[path = "common/mod.rs"]
mod common;
const SOURCE: &str = include_str!("fixtures/SyncErasedNativeConditionalProbe.java");
const PROBE: &str = r#"
mod probe {
    use super::*;
    trait Value { fn value(self) -> i32; }
    impl Value for i32 { fn value(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Value for Result<i32,E> { fn value(self) -> i32 { self.unwrap() } }
    pub fn check() { assert_eq!(SyncErasedNativeConditionalProbe::run().value(), 0); }
}
"#;
#[test]
fn sync_erasure_result_marker_standalone() {
    let probe = format!("{PROBE}\n#[test] fn checked_native_branch() {{ probe::check(); }}\n");
    common::verify_java_fixture_zero_contract("sync-erasure-result-marker", "SyncErasedNativeConditionalProbe",
        "tests/fixtures/SyncErasedNativeConditionalProbe.java", SOURCE, Box::leak(probe.into_boxed_str()));
}
#[test]
fn sync_erasure_result_marker_production() {
    use std::process::Command;
    let root = std::env::temp_dir().join(format!("java2rust-sync-erasure-result-marker-{}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir_all(root.join("java")).unwrap();
    std::fs::write(root.join("java/SyncErasedNativeConditionalProbe.java"), SOURCE).unwrap();
    let mut command=Command::new(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("scripts/translate-focused-package.sh"));
    command.arg("--primary").arg(root.join("java")).arg("--out").arg(root.join("out")).args(["--jobs","1","--skip-resolver-bench","--offline-cargo"])
        .env("NEW_JAVA2RUST_BIN",env!("CARGO_BIN_EXE_new-java2rust"));
    let result=common::run_with_watchdog(&mut command,common::generated_crate_verify_timeout());
    assert!(result.status.is_some_and(|s|s.success()),"{}\n{}\n{}",root.display(),result.stdout,result.stderr);
    std::fs::create_dir_all(root.join("probe/src")).unwrap();
    std::fs::write(root.join("probe/Cargo.toml"),format!("[package]\nname=\"sync-erasure-result-marker\"\nversion=\"0.0.0\"\nedition=\"2024\"\n[dependencies]\ntranslated={{package=\"new-java2rust-focused-output\",path={:?}}}\n",root.join("out/generated-crate"))).unwrap();
    std::fs::write(root.join("probe/src/main.rs"),format!("use translated::*;\n{PROBE}\nfn main() {{ probe::check(); println!(\"0\"); }}\n")).unwrap();
    let mut command=Command::new(env!("CARGO"));command.args(["run","--quiet","--offline"]).current_dir(root.join("probe")).env("CARGO_TARGET_DIR",root.join("target")).env_remove("CARGO_MAKEFLAGS");
    let result=common::run_with_watchdog(&mut command,common::generated_crate_verify_timeout());
    assert!(result.status.is_some_and(|s|s.success()),"{}\n{}\n{}",root.display(),result.stdout,result.stderr);assert_eq!(result.stdout,"0\n");
}
