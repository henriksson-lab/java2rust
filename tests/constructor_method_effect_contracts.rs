mod common;
use std::path::Path;
use std::process::Command;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

#[test]
fn constructor_effects_cross_factory_method_and_default_super_boundaries() {
    const SOURCE: &str =
        include_str!("fixtures/constructor_result_graph/ConstructorEffectProbe.java");
    let dir = std::env::temp_dir().join(format!(
        "constructor-method-effect-runtime-{}",
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/constructor_result_graph/ConstructorEffectProbe.java");
    assert_eq!(std::fs::read_to_string(&source).unwrap(), SOURCE);
    let java = common::run_with_watchdog(
        Command::new("javac")
            .args(["-encoding", "UTF-8", "-proc:none"])
            .arg("-d")
            .arg(&dir)
            .arg(&source),
        Duration::from_secs(30),
    );
    assert!(java.status.is_some_and(|s| s.success()), "{}", java.stderr);
    let java = common::run_with_watchdog(
        Command::new("java")
            .arg("-cp")
            .arg(&dir)
            .arg("ConstructorEffectProbe"),
        Duration::from_secs(30),
    );
    assert!(java.status.is_some_and(|s| s.success()), "{}", java.stderr);
    assert_eq!(java.stdout, "0\n0\n0\n");
    let sources = [new_java2rust::BatchSource::new(
        "ConstructorEffectProbe.java",
        SOURCE,
    )];
    let (rust, _) = common::cargo_observe_translated_batch_sources(
        "constructor_method_effect_closure",
        &sources,
        "mod probe_local_consumer { pub fn run(){ translated::ConstructorEffectProbe::main(&[]); } }\nfn main(){ probe_local_consumer::run(); }\n",
    );
    assert!(rust.status.is_some_and(|s| s.success()), "{}", rust.stderr);
    assert_eq!(rust.stdout, java.stdout);
    std::fs::remove_dir_all(dir).unwrap();
}
