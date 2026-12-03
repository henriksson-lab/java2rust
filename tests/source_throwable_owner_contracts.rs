#[path = "common/mod.rs"]
mod common;

#[test]
fn original_source_throwable_closure_keeps_identity_subtypes_causes_and_live_aliases() {
    use std::{fs, process::Command};
    const SOURCE: &str = include_str!("fixtures/ThrowableClosureProbe.java");
    let root = std::env::temp_dir().join(format!(
        "java2rust-source-throwable-original-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&root).unwrap();
    let file = root.join("ThrowableClosureProbe.java");
    fs::write(&file, SOURCE).unwrap();
    let jdk = std::path::Path::new("/usr/lib/jvm/java-19-openjdk-amd64");
    let compile = Command::new(jdk.join("bin/javac"))
        .args(["-encoding", "UTF-8", "-d"])
        .arg(&root)
        .arg(&file)
        .output()
        .unwrap();
    assert!(
        compile.status.success(),
        "{}",
        String::from_utf8_lossy(&compile.stderr)
    );
    let java = Command::new(jdk.join("bin/java"))
        .args(["-ea", "-cp"])
        .arg(&root)
        .arg("ThrowableClosureProbe")
        .output()
        .unwrap();
    assert!(
        java.status.success(),
        "{}",
        String::from_utf8_lossy(&java.stderr)
    );
    assert_eq!(java.stdout, b"throwable-closure: OK\n");
    fs::remove_dir_all(root).unwrap();
    let (observed, _) = common::cargo_observe_translated_batch_sources_with_original_analysis(
        "source_throwable_closure",
        &[new_java2rust::BatchSource::new(
            "ThrowableClosureProbe.java",
            SOURCE,
        )],
        r#"
use translated::*;
mod source_throwable_closure_probe {
 use super::*;
 trait Finish { fn finish(self); }
 impl Finish for () { fn finish(self){} }
 impl<E:std::fmt::Debug> Finish for Result<(),E> { fn finish(self){self.unwrap()} }
 pub fn check(){ThrowableClosureProbe::main(&[]).finish();}
}
fn main(){source_throwable_closure_probe::check();}
"#,
    );
    assert_eq!(observed.stdout, "throwable-closure: OK\n");
}

#[test]
fn source_throw_this_inherited_owner_cause_and_finally_match_original() {
    const SOURCE: &str = include_str!("fixtures/SourceThrowableOwnerProbe.java");
    common::verify_java_sources_zero_contract(
        "SourceThrowableOwnerProbe",
        &[("tests/fixtures/SourceThrowableOwnerProbe.java", SOURCE)],
    );
    let (observed, _) = common::cargo_observe_translated_batch_sources_with_original_analysis(
        "source_throwable_owner",
        &[new_java2rust::BatchSource::new(
            "SourceThrowableOwnerProbe.java",
            SOURCE,
        )],
        r#"
use translated::*;
mod source_throwable_owner_probe {
 use super::*;
 trait Value { fn value(self)->i32; }
 impl Value for i32 { fn value(self)->i32{self} }
 impl<E:std::fmt::Debug> Value for Result<i32,E> { fn value(self)->i32{self.unwrap()} }
 pub fn check(){assert_eq!(SourceThrowableOwnerProbe::run().value(),0);}
}
fn main(){source_throwable_owner_probe::check();println!("0");}
"#,
    );
    assert_eq!(observed.stdout, "0\n");
}
