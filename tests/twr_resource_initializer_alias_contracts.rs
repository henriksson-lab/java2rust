#[path = "common/mod.rs"]
mod common;

const SOURCE: &str = include_str!("fixtures/SourceWrapperAliasProbe.java");
const EXPECTED: &str = "source-wrapper-alias=ok\n";

fn original_java_observation() -> String {
    use std::process::Command;
    use std::time::{Duration, SystemTime, UNIX_EPOCH};
    let source = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/SourceWrapperAliasProbe.java");
    assert_eq!(std::fs::read_to_string(&source).unwrap(), SOURCE);
    let dir = std::env::temp_dir().join(format!(
        "java2rust_initializer_alias_{}_{}", std::process::id(),
        SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos(),
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let compiled = common::run_with_watchdog(
        Command::new("javac").arg("-d").arg(&dir).arg(source), Duration::from_secs(30),
    );
    assert!(compiled.status.is_some_and(|status| status.success()), "{}", compiled.stderr);
    let observed = common::run_with_watchdog(
        Command::new("java").arg("-Xmx128m").arg("-cp").arg(&dir).arg("SourceWrapperAliasProbe"),
        Duration::from_secs(30),
    );
    assert!(observed.status.is_some_and(|status| status.success()), "{}", observed.stderr);
    std::fs::remove_dir_all(dir).unwrap();
    observed.stdout
}

#[test]
fn twr_resource_initializer_alias_preserves_reference_in_standalone_assembly() {
    assert_eq!(original_java_observation(), EXPECTED);
    std::thread::Builder::new().stack_size(8 * 1024 * 1024).spawn(|| {
        let translated = new_java2rust::translate_source(SOURCE);
        assert!(!translated.diagnostics.has_errors(), "{:?}", translated.diagnostics);
        common::cargo_verify_generated_modules_with_edition(
            "twr_resource_initializer_alias", vec![common::GeneratedCrateModule {
                name: "fixture", rust: translated.rust,
                tests: r#"
mod initializer_alias_probe {
use super::*;
trait MainResult { fn require(self); }
impl MainResult for () { fn require(self) {} }
impl<E: std::fmt::Debug> MainResult for Result<(), E> { fn require(self) { self.unwrap(); } }
#[test] fn same_header_and_reverse_cleanup() { SourceWrapperAliasProbe::main(&[]).require(); }
}
"#,
            }], "test", "2021",
        );
    }).unwrap().join().unwrap();
}

#[test]
fn twr_resource_initializer_alias_preserves_reference_in_production_assembly() {
    let expected = original_java_observation();
    assert_eq!(expected, EXPECTED);
    let (observed, _) = common::cargo_observe_translated_batch_sources(
        "twr_resource_initializer_alias_production",
        &[new_java2rust::BatchSource::new("SourceWrapperAliasProbe.java", SOURCE)],
        r#"
mod initializer_alias_probe {
trait MainResult { fn require(self); }
impl MainResult for () { fn require(self) {} }
impl<E: std::fmt::Debug> MainResult for Result<(), E> { fn require(self) { self.unwrap(); } }
pub fn run() { translated::SourceWrapperAliasProbe::main(&[]).require(); }
}
fn main() { initializer_alias_probe::run(); }
"#,
    );
    assert_eq!(observed.stdout, expected);
}
