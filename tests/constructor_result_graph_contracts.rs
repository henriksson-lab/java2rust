mod common;
use std::path::Path;
use std::process::Command;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

#[test]
fn original_valid_three_constructor_chain_finishes_at_eight_mib_stack() {
    let source_root =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/constructor_result_graph");
    let dir = std::env::temp_dir().join(format!(
        "constructor-result-graph-{}",
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let java = dir.join("java");
    let classes = dir.join("classes");
    let empty = dir.join("empty");
    for path in [&java, &classes, &empty] {
        std::fs::create_dir_all(path).unwrap();
    }
    let sources = [
        (
            "AcceptCycle.java",
            include_str!("fixtures/constructor_result_graph/AcceptCycle.java"),
        ),
        (
            "AcceptProbe.java",
            include_str!("fixtures/constructor_result_graph/AcceptProbe.java"),
        ),
    ];
    for (name, source) in sources {
        assert_eq!(
            std::fs::read_to_string(source_root.join(name)).unwrap(),
            source
        );
        std::fs::write(java.join(name), source).unwrap();
    }
    let original = common::run_with_watchdog(
        Command::new("javac")
            .args(["-encoding", "UTF-8", "-proc:none"])
            .arg("--class-path")
            .arg(&empty)
            .arg("--source-path")
            .arg(&empty)
            .arg("-d")
            .arg(&classes)
            .arg(java.join("AcceptCycle.java"))
            .arg(java.join("AcceptProbe.java")),
        Duration::from_secs(30),
    );
    assert!(
        original.status.is_some_and(|s| s.success()),
        "{}",
        original.stderr
    );
    let original = common::run_with_watchdog(
        Command::new("java")
            .arg("-cp")
            .arg(&classes)
            .arg("AcceptProbe"),
        Duration::from_secs(30),
    );
    assert!(
        original.status.is_some_and(|s| s.success()),
        "{}",
        original.stderr
    );
    assert_eq!(original.stdout, "true\n");
    // The regression is a compiler abort, independent of Date/Instant runtime
    // backend coverage. Keep every native operation and generated diagnostic;
    // this test does not claim generated Rust compilation/parity for that API.
    let translated = common::run_with_watchdog(
        Command::new(env!("CARGO_BIN_EXE_new-java2rust"))
            .args([
                "translate-batch",
                "--source-encoding",
                "UTF-8",
                "--jobs",
                "2",
            ])
            .arg("--primary")
            .arg(&java)
            .arg("--out-dir")
            .arg(dir.join("translation"))
            .env("RUST_MIN_STACK", "8388608"),
        Duration::from_secs(90),
    );
    assert!(
        translated.status.is_some_and(|s| s.success()),
        "no abort/timeout for original-valid source: {}",
        translated.stderr
    );
    for (index, owner) in [(1, "AcceptCycle"), (2, "AcceptProbe")] {
        assert!(
            dir.join(format!("translation/generated/{index:05}_{owner}.rs"))
                .is_file()
        );
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn selected_throwing_constructor_chain_keeps_java_exception_and_once_only_body() {
    const SOURCE: &str = include_str!("fixtures/constructor_result_graph/ThrowingProbe.java");
    let dir = std::env::temp_dir().join(format!(
        "constructor-result-runtime-{}",
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/constructor_result_graph/ThrowingProbe.java");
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
            .arg("ThrowingProbe"),
        Duration::from_secs(30),
    );
    assert!(java.status.is_some_and(|s| s.success()), "{}", java.stderr);
    assert_eq!(java.stdout, "1\n");
    let sources = [new_java2rust::BatchSource::new(
        "ThrowingProbe.java",
        SOURCE,
    )];
    let (rust, _) = common::cargo_observe_translated_batch_sources(
        "constructor_result_throwing_chain",
        &sources,
        "mod probe_local_consumer { pub fn run(){ translated::ThrowingProbe::main(&[]); } }\nfn main(){ probe_local_consumer::run(); }\n",
    );
    assert!(rust.status.is_some_and(|s| s.success()), "{}", rust.stderr);
    assert_eq!(rust.stdout, java.stdout);
    std::fs::remove_dir_all(dir).unwrap();
}
