mod common;
use std::path::Path;
use std::process::Command;
use std::time::{Duration,SystemTime,UNIX_EPOCH};

fn original_95(files:&[(&str,&str)]){
    let dir=std::env::temp_dir().join(format!("source-abi-java-{}",SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir_all(&dir).unwrap();
    let paths=files.iter().map(|(rel,source)|{
        let path=Path::new(env!("CARGO_MANIFEST_DIR")).join(rel);
        assert_eq!(std::fs::read_to_string(&path).unwrap(),*source);path
    }).collect::<Vec<_>>();
    let compiled=common::run_with_watchdog(Command::new("javac").arg("-proc:none").arg("-encoding").arg("UTF-8").arg("-d").arg(&dir).args(paths),Duration::from_secs(30));
    assert!(compiled.status.is_some_and(|s|s.success()),"{}",compiled.stderr);
    let output=common::run_with_watchdog(Command::new("java").arg("-cp").arg(&dir).arg("p.Probe"),Duration::from_secs(30));
    assert!(output.status.is_some_and(|s|s.success()),"{}",output.stderr);assert_eq!(output.stdout.trim(),"95");
    std::fs::remove_dir_all(dir).unwrap();
}
#[test]
fn original_member_abi_copy_constructor_delegation_retains_alias_behavior(){
    let files=[
        ("tests/fixtures/source_abi/delegating/Thing.java",include_str!("fixtures/source_abi/delegating/Thing.java")),
        ("tests/fixtures/source_abi/delegating/Peer.java",include_str!("fixtures/source_abi/delegating/Peer.java")),
        ("tests/fixtures/source_abi/delegating/Probe.java",include_str!("fixtures/source_abi/delegating/Probe.java")),
    ];
    original_95(&files);
    let sources=files.iter().map(|(p,s)|new_java2rust::BatchSource::new(*p,*s)).collect::<Vec<_>>();
    common::cargo_run_translated_batch_sources("source_abi_copy_delegation",&sources,r#"
mod probe_local_consumer { pub fn check(){assert_eq!(translated::Probe::run(),95);} }
fn main(){probe_local_consumer::check();}
"#);
}
#[test]
fn original_member_abi_nested_metadata_retains_source_reference_identity(){
    let files=[("tests/fixtures/source_abi/nested/Probe.java",include_str!("fixtures/source_abi/nested/Probe.java"))];
    original_95(&files);
    let sources=files.iter().map(|(p,s)|new_java2rust::BatchSource::new(*p,*s)).collect::<Vec<_>>();
    common::cargo_run_translated_batch_sources("source_abi_nested_identity",&sources,r#"
mod probe_local_consumer { pub fn check(){assert_eq!(translated::Probe::run(),95);} }
fn main(){probe_local_consumer::check();}
"#);
}
