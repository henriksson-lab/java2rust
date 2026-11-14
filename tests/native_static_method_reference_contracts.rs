mod common;
use std::path::Path;
use std::process::Command;
use std::time::{Duration,SystemTime,UNIX_EPOCH};

#[test]
fn math_floor_ceil_static_references_match_original_java_bits() {
    const SOURCE:&str=include_str!("fixtures/native_math_static/Probe.java");
    let source_path=Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/native_math_static/Probe.java");
    assert_eq!(std::fs::read_to_string(&source_path).unwrap(),SOURCE);
    let dir=std::env::temp_dir().join(format!("native-math-reference-java-{}",SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir_all(&dir).unwrap();
    let compiled=common::run_with_watchdog(Command::new("javac").arg("-proc:none").arg("-encoding").arg("UTF-8").arg("-d").arg(&dir).arg(&source_path),Duration::from_secs(30));
    assert!(compiled.status.is_some_and(|s|s.success()),"{}",compiled.stderr);
    let original=common::run_with_watchdog(Command::new("java").arg("-Xmx128m").arg("-cp").arg(&dir).arg("p.Probe"),Duration::from_secs(30));
    assert!(original.status.is_some_and(|s|s.success()),"{}",original.stderr);
    assert_eq!(original.stdout.lines().count(),9);
    let sources=[new_java2rust::BatchSource::new("p/Probe.java",SOURCE)];
    // Call the unchanged translated main; all floor/ceil operations and bit
    // conversion remain in the generated program, including signed zero.
    let (translated,_)=common::cargo_observe_translated_batch_sources("native_math_static_reference_bits",&sources,
        "mod probe_local_consumer { pub fn run(){ translated::Probe::main(&[]); } }\nfn main(){ probe_local_consumer::run(); }\n");
    assert!(translated.status.is_some_and(|s|s.success()),"{}",translated.stderr);
    assert_eq!(translated.stdout,original.stdout);
    std::fs::remove_dir_all(&dir).unwrap();
}
