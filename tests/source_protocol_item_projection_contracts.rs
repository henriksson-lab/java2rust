#[path = "common/mod.rs"]
mod common;
const SOURCE: &str = include_str!("fixtures/SourceProtocolItemProjectionProbe.java");
const CALLER: &str = include_str!("fixtures/SourceProtocolItemProjectionCaller.java");
const NULL_CALLER: &str = include_str!("fixtures/SourceProtocolNullableCaller.java");
const SUPPORT: &str = include_str!("support/source_protocol_item_projection.rs");
fn original() {
    use std::{
        process::Command,
        time::{Duration, SystemTime, UNIX_EPOCH},
    };
    let repo = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let classes = std::env::temp_dir().join(format!(
        "source-protocol-item-java-{}",
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&classes).unwrap();
    let paths = [
        repo.join("tests/fixtures/SourceProtocolItemProjectionProbe.java"),
        repo.join("tests/fixtures/SourceProtocolItemProjectionCaller.java"),
        repo.join("tests/fixtures/SourceProtocolNullableCaller.java"),
    ];
    assert_eq!(std::fs::read_to_string(&paths[0]).unwrap(), SOURCE);
    assert_eq!(std::fs::read_to_string(&paths[1]).unwrap(), CALLER);
    assert_eq!(std::fs::read_to_string(&paths[2]).unwrap(), NULL_CALLER);
    let compiled = common::run_with_watchdog(
        Command::new("javac").arg("-d").arg(&classes).args(&paths),
        Duration::from_secs(30),
    );
    assert!(compiled.status.unwrap().success(), "{}", compiled.stderr);
    for (class, expected) in [
        (
            "SourceProtocolItemProjectionCaller",
            "source-protocol-item=ok\n",
        ),
        ("SourceProtocolNullableCaller", "source-protocol-null=ok\n"),
    ] {
        let run = common::run_with_watchdog(
            Command::new("java").arg("-cp").arg(&classes).arg(class),
            Duration::from_secs(30),
        );
        assert!(run.status.unwrap().success(), "{}", run.stderr);
        assert_eq!(run.stdout, expected);
    }
}

#[test]
fn source_protocol_positive_item_standalone_external_implementation_roundtrip() {
    std::thread::Builder::new().stack_size(8*1024*1024).spawn(||{
        original();let t=new_java2rust::translate_source(SOURCE);
        assert!(!t.diagnostics.has_errors(),"{:?}",t.diagnostics);
        assert!(t.rust.contains("fn project_item_from_erased(&self, value:"),"real generated source provider must publish selected positive item projection");
        let checks=format!("mod protocol_item_check {{use super::*;{SUPPORT}\n#[test]fn original_contracts(){{check();}}}}");
        common::cargo_verify_generated_modules_with_edition("source_protocol_positive_item",vec![common::GeneratedCrateModule{name:"fixture",rust:t.rust,tests:Box::leak(checks.into_boxed_str())}],"test","2021");
    }).unwrap().join().unwrap();
}
#[test]
fn source_protocol_positive_item_production_external_implementation_roundtrip() {
    original();
    let main = format!(
        "mod protocol_item_check {{use translated::*;{SUPPORT}}}\nfn main(){{protocol_item_check::check();println!(\"source-protocol-item=ok\");}}"
    );
    let (observed, _) = common::cargo_observe_translated_batch_sources(
        "source_protocol_positive_item_production",
        &[new_java2rust::BatchSource::new(
            "SourceProtocolItemProjectionProbe.java",
            SOURCE,
        )],
        &main,
    );
    assert_eq!(observed.stdout, "source-protocol-item=ok\n");
}
