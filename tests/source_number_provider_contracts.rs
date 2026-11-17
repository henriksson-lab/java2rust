#[path = "common/mod.rs"]
mod common;

#[test]
fn source_number_views_dispatch_generated_overrides_defaults_and_reentrant_callbacks() {
    use std::{
        fs,
        path::Path,
        process::Command,
        time::{SystemTime, UNIX_EPOCH},
    };
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"));
    let classes = std::env::temp_dir().join(format!(
        "java2rust-source-number-java-{}",
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(&classes).unwrap();
    let javac = Command::new("javac")
        .arg("-d")
        .arg(&classes)
        .arg(repo.join("tests/corpus/commons-sweep/SourceNumberProviderProbe.java"))
        .arg(repo.join("tests/corpus/commons-sweep/SourceNumberProviderOracle.java"))
        .output()
        .unwrap();
    assert!(
        javac.status.success(),
        "{}",
        String::from_utf8_lossy(&javac.stderr)
    );
    let java = Command::new("java")
        .arg("-cp")
        .arg(&classes)
        .arg("SourceNumberProviderOracle")
        .output()
        .unwrap();
    assert!(
        java.status.success(),
        "{}",
        String::from_utf8_lossy(&java.stderr)
    );
    let expected = String::from_utf8(java.stdout).unwrap();
    assert_eq!(expected.lines().count(), 12);
    let source = include_str!("corpus/commons-sweep/SourceNumberProviderProbe.java");
    let main = r#"mod caller_completion { pub trait Complete { fn complete(self); } impl Complete for () { fn complete(self) {} } impl<E: std::fmt::Debug> Complete for Result<(), E> { fn complete(self) { self.unwrap(); } } }
use translated::*;
fn main() {
    let owner = SourceNumberProviderProbe::make(7);
    let view = JavaLocalNumber::from_source(owner.clone());
    SourceNumberProviderProbe::assign(owner.clone(), 11);
    println!("{}", view.java_reference_identity() == owner.java_reference_identity()
        && view.number_class().get_name() == "SourceNumberProviderProbe$Mutable");
    println!("{}", view.int_value_result().unwrap());
    println!("{}", view.long_value_result().unwrap());
    println!("{:.1}", view.float_value_result().unwrap());
    println!("{:.1}", view.double_value_result().unwrap());
    println!("{}", view.byte_value_result().unwrap());
    println!("{}", view.short_value_result().unwrap());
    println!("{}", SourceNumberProviderProbe::reads(owner.clone()));
    let escaped = { let view = view.clone(); move || view.clone() };
    let later = escaped();
    SourceNumberProviderProbe::assign(owner.clone(), 13);
    println!("{}", later.java_reference_identity() == view.java_reference_identity()
        && later.long_value_result().unwrap() == 13);
    caller_completion::Complete::complete(SourceNumberProviderProbe::reenter(owner.clone()));
    println!("{}", later.byte_value_result().unwrap());
    println!("{}", SourceNumberProviderProbe::reads(owner.clone()));
    SourceNumberProviderProbe::fail(owner.clone());
    let caught = later.short_value_result().err().is_some_and(|e| e.is_instance(&["IllegalStateException"]));
    println!("{}", caught && SourceNumberProviderProbe::reads(owner.clone()) == 10);
    let recovered = later.number_original_reference();
    assert_eq!(recovered.downcast_ref::<std::rc::Rc<std::cell::RefCell<SourceNumberProviderProbe_Mutable>>>()
        .unwrap().java_reference_identity(), owner.java_reference_identity());
}"#;
    let (observed, fixture) = common::cargo_observe_translated_batch_sources(
        "source_number_provider",
        &[new_java2rust::BatchSource::new(
            "SourceNumberProviderProbe.java",
            source,
        )],
        main,
    );
    assert_eq!(observed.stdout, expected, "{}", fixture.display());
    fs::remove_dir_all(classes).unwrap();
    fs::remove_dir_all(fixture).unwrap();
}
