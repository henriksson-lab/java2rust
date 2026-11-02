#[path = "common/mod.rs"]
mod common;
const INVENTORY: &str = r#"import java.util.stream.Stream;import java.util.*;import java.util.function.*;
public class OwnedStreamInventory {Stream<Integer> stream;Spliterator<Integer> cursor;Consumer<Integer> action;Comparator<Integer> comparator;List<Integer> values;Iterable<Integer> iterable;}"#;
const CONTRACT: &str = include_str!("support/owned_stream_traversal.rs");
const LIFECYCLE: &str = "factory=0:C\ncount-alias=3:CE\nfilter-count=2:CEBFFFF\nmap-bulk=4:CEBMXMXMXMX\nlimit=2:CEAXAX\nshort=true:CEAP\nshort-position=1:\nsorted-factory=0:CG\nbulk-failure=4:BX\nadvance-failure=1:CEAX\n";
const RETAINED: &str = "before=[1]\nafter=[1, 2]\nmapped=[11, 12]\nsum=3\n";
#[test]
fn owned_stream_a_original_java_reference() {
    use std::{
        process::Command,
        time::{Duration, SystemTime, UNIX_EPOCH},
    };
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let scratch = std::env::temp_dir().join(format!(
        "owned-stream-original-{}",
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&scratch).unwrap();
    let compiled = common::run_with_watchdog(
        Command::new("javac")
            .arg("-d")
            .arg(&scratch)
            .arg(root.join("tests/fixtures/StreamFactoryLifecycleProbe.java"))
            .arg(root.join("tests/fixtures/StreamRetainedSinkProbe.java")),
        Duration::from_secs(30),
    );
    assert!(compiled.status.unwrap().success(), "{}", compiled.stderr);
    for (name, expected) in [
        ("StreamFactoryLifecycleProbe", LIFECYCLE),
        ("StreamRetainedSinkProbe", RETAINED),
    ] {
        for _ in 0..2 {
            let output = common::run_with_watchdog(
                Command::new("java").arg("-cp").arg(&scratch).arg(name),
                Duration::from_secs(30),
            );
            assert!(output.status.unwrap().success(), "{}", output.stderr);
            assert_eq!(output.stdout, expected);
        }
    }
}
#[test]
fn owned_stream_b_emitted_support_matches_reference() {
    std::thread::Builder::new().stack_size(8*1024*1024).spawn(||{let translated=new_java2rust::translate_source(INVENTORY);assert!(!translated.diagnostics.has_errors(),"{:?}",translated.diagnostics);assert!(translated.rust.contains("pub struct JavaLocalStreamSink"));assert!(translated.rust.contains("pub struct JavaListView"));let tests=Box::leak(format!("{CONTRACT}\n#[test] fn owned_runtime_reference(){{assert_eq!(owned_stream_foundation_probe::lifecycle(),{LIFECYCLE:?});assert_eq!(owned_stream_foundation_probe::retained(),{RETAINED:?});owned_stream_foundation_probe::edges();}}\n").into_boxed_str());common::cargo_verify_generated_modules_with_edition("owned_stream_foundation",vec![common::GeneratedCrateModule{name:"fixture",rust:translated.rust,tests}],"test","2021");}).unwrap().join().unwrap();
}
#[test]
fn owned_stream_c_production_library_matches_reference() {
    let harness = format!(
        "use translated::*;\n{CONTRACT}\nfn main(){{assert_eq!(owned_stream_foundation_probe::lifecycle(),{LIFECYCLE:?});assert_eq!(owned_stream_foundation_probe::retained(),{RETAINED:?});owned_stream_foundation_probe::edges();println!(\"owned-stream-foundation=ok\");}}"
    );
    let (observed, _) = common::cargo_observe_translated_batch_sources(
        "owned_stream_foundation_production",
        &[new_java2rust::BatchSource::new(
            "OwnedStreamInventory.java",
            INVENTORY,
        )],
        &harness,
    );
    assert_eq!(observed.stdout, "owned-stream-foundation=ok\n");
}
#[test]
fn owned_stream_z_rejects_local_sync_upgrade_and_borrowed_lifetime() {
    use std::{
        process::Command,
        time::{Duration, SystemTime, UNIX_EPOCH},
    };
    let translated = new_java2rust::translate_source(INVENTORY);
    assert!(!translated.diagnostics.has_errors());
    let root = std::env::temp_dir().join(format!(
        "owned-stream-negative-{}",
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&root).unwrap();
    let controls = [
        (
            "local_send",
            "fn transfer<T:Send+Sync>(_:T){} fn negative(){transfer(JavaLocalStreamSink::<i32>::new(|_|Ok(())));}",
            "cannot be sent",
        ),
        (
            "sync_capture",
            "fn negative(){let value=std::rc::Rc::new(std::cell::Cell::new(0));let _sink=JavaSyncStreamSink::new(move|v:i32|{value.set(v);Ok(())});}",
            "cannot be sent",
        ),
        (
            "borrow_lifetime",
            "fn negative(){let value=std::cell::Cell::new(0);let _sink=JavaLocalStreamSink::new(|v:i32|{value.set(v);Ok(())});}",
            "may outlive",
        ),
    ];
    for (name, body, expected) in controls {
        let source = root.join(format!("{name}.rs"));
        std::fs::write(&source, format!("{}\n{body}\n", translated.rust)).unwrap();
        let output = common::run_with_watchdog(
            Command::new("rustc")
                .arg("--edition=2021")
                .arg("--crate-type=lib")
                .arg(&source)
                .arg("--out-dir")
                .arg(&root),
            Duration::from_secs(60),
        );
        assert!(
            output.status.is_some_and(|s| !s.success()),
            "negative unexpectedly compiled {name}"
        );
        assert!(
            output.stderr.contains(expected),
            "wrong failure {name}: {}",
            output.stderr
        );
    }
}
