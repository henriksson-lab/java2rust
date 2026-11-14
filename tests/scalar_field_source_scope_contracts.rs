mod common;
use std::path::Path;
use std::process::Command;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
fn verify(name: &str, expected: &str) {
    let root =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/scalar_field_source_scope/p");
    let directory = std::env::temp_dir().join(format!(
        "scalar-field-scope-{}-{}",
        name,
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&directory).unwrap();
    let input = root.join(format!("{name}.java"));
    let java = common::run_with_watchdog(
        Command::new("javac")
            .args(["-proc:none", "-encoding", "UTF-8"])
            .arg("-d")
            .arg(&directory)
            .arg(root.join("Constants.java"))
            .arg(&input),
        Duration::from_secs(30),
    );
    assert!(java.status.is_some_and(|s| s.success()), "{}", java.stderr);
    let java = common::run_with_watchdog(
        Command::new("java")
            .arg("-cp")
            .arg(&directory)
            .arg(format!("p.{name}")),
        Duration::from_secs(30),
    );
    assert!(java.status.is_some_and(|s| s.success()), "{}", java.stderr);
    assert_eq!(java.stdout, expected);
    let constant = std::fs::read_to_string(root.join("Constants.java")).unwrap();
    let source = std::fs::read_to_string(input).unwrap();
    let sources = [
        new_java2rust::BatchSource::new("p/Constants.java", constant),
        new_java2rust::BatchSource::new(format!("p/{name}.java"), source),
    ];
    let main=format!("mod scalar_scope_consumer {{ trait Output {{ fn value(self)->i32; }} impl Output for i32 {{fn value(self)->i32{{self}}}} impl<E:std::fmt::Debug> Output for Result<i32,E> {{fn value(self)->i32{{self.unwrap()}}}} pub fn run() {{ println!(\"{{}}\",Output::value(translated::{name}::run())); }} }} fn main() {{scalar_scope_consumer::run();}}" );
    let (rust, _) = common::cargo_observe_translated_batch_sources(
        &format!("scalar_field_scope_{name}"),
        &sources,
        &main,
    );
    assert!(rust.status.is_some_and(|s| s.success()), "{}", rust.stderr);
    assert_eq!(rust.stdout, java.stdout);
    std::fs::remove_dir_all(directory).unwrap();
}
#[test]
fn scalar_static_import_keeps_its_original_unit_in_plain_constructors() {
    verify("PlainReaders", "-2\n");
}
#[test]
fn scalar_field_scope_excludes_constructor_parameters() {
    verify("ParamScope", "0\n");
}
