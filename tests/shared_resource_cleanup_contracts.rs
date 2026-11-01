#[path = "common/mod.rs"]
mod common;

fn java_observation(class: &str, source: &str) -> String {
    use std::process::Command;
    use std::time::{Duration, SystemTime, UNIX_EPOCH};
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures").join(format!("{class}.java"));
    assert_eq!(std::fs::read_to_string(&path).unwrap(), source);
    let temp = std::env::temp_dir().join(format!("java2rust_resource_cleanup_java_{}",
        SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir_all(&temp).unwrap();
    let compiled = common::run_with_watchdog(Command::new("javac").arg("-d").arg(&temp).arg(&path), Duration::from_secs(30));
    assert!(compiled.status.is_some_and(|s| s.success()), "{}", compiled.stderr);
    let observed = common::run_with_watchdog(Command::new("java").arg("-Xmx128m").arg("-cp").arg(&temp).arg(class), Duration::from_secs(30));
    assert!(observed.status.is_some_and(|s| s.success()), "{}", observed.stderr);
    std::fs::remove_dir_all(temp).unwrap();
    observed.stdout
}

const SOURCE: &str = include_str!("fixtures/SharedResourceCleanupProbe.java");
const EXPECTED: &str = "canonical-close=ok\nreentrant-close=ok\nnull-resource=ok\nreverse-close=ok\nbody-primary-suppression=ok\nclose-primary-suppression=ok\ninitializer-failure-cleanup=ok\nclose-overrides-return=ok\n";

#[test]
fn shared_resource_cleanup_preserves_java_completion() {
    assert_eq!(java_observation("SharedResourceCleanupProbe", SOURCE), EXPECTED);
    std::thread::Builder::new().stack_size(8 * 1024 * 1024).spawn(|| {
        let translated = new_java2rust::translate_source(SOURCE);
        assert!(!translated.diagnostics.has_errors(), "{:?}", translated.diagnostics);
        common::cargo_verify_generated_modules_with_edition(
            "shared_resource_cleanup", vec![common::GeneratedCrateModule {
                name: "fixture", rust: translated.rust,
                tests: r#"
mod cleanup_probe {
use super::*;
trait MainResult { fn require(self); }
impl MainResult for () { fn require(self) {} }
impl<E: std::fmt::Debug> MainResult for Result<(), E> { fn require(self) { self.unwrap(); } }
#[test] fn all_original_java_cleanup_cases() { SharedResourceCleanupProbe::main(&[]).require(); }
}
"#,
            }], "test", "2021");
    }).unwrap().join().unwrap();
}

#[test]
fn shared_resource_cleanup_preserves_java_completion_in_production() {
    let expected = java_observation("SharedResourceCleanupProbe", SOURCE);
    assert_eq!(expected, EXPECTED);
    let (observed, _) = common::cargo_observe_translated_batch_sources(
        "shared_resource_cleanup_production",
        &[new_java2rust::BatchSource::new("SharedResourceCleanupProbe.java", SOURCE)],
        r#"
mod cleanup_probe {
trait MainResult { fn require(self); }
impl MainResult for () { fn require(self) {} }
impl<E: std::fmt::Debug> MainResult for Result<(), E> { fn require(self) { self.unwrap(); } }
pub fn run() { translated::SharedResourceCleanupProbe::main(&[]).require(); }
}
fn main() { cleanup_probe::run(); }
"#);
    assert_eq!(observed.stdout, expected);
}

#[test]
fn nullable_resource_cleanup_preserves_java_completion() {
    assert_eq!(java_observation("NullableResourceCompletionProbe", NULLABLE_SOURCE), NULLABLE_EXPECTED);
    std::thread::Builder::new().stack_size(8 * 1024 * 1024).spawn(|| {
        let translated = new_java2rust::translate_source(NULLABLE_SOURCE);
        assert!(!translated.diagnostics.has_errors(), "{:?}", translated.diagnostics);
        common::cargo_verify_generated_modules_with_edition(
            "nullable_resource_cleanup", vec![common::GeneratedCrateModule {
                name: "fixture", rust: translated.rust,
                tests: r#"
mod cleanup_probe {
use super::*;
trait MainResult { fn require(self); }
impl MainResult for () { fn require(self) {} }
impl<E: std::fmt::Debug> MainResult for Result<(), E> { fn require(self) { self.unwrap(); } }
#[test] fn all_original_java_cleanup_cases() { NullableResourceCompletionProbe::main(&[]).require(); }
}
"#,
            }], "test", "2021");
    }).unwrap().join().unwrap();
}

#[test]
fn nullable_resource_cleanup_preserves_java_completion_in_production() {
    let expected = java_observation("NullableResourceCompletionProbe", NULLABLE_SOURCE);
    assert_eq!(expected, NULLABLE_EXPECTED);
    let (observed, _) = common::cargo_observe_translated_batch_sources(
        "nullable_resource_cleanup_production",
        &[new_java2rust::BatchSource::new("NullableResourceCompletionProbe.java", NULLABLE_SOURCE)],
        r#"
mod cleanup_probe {
trait MainResult { fn require(self); }
impl MainResult for () { fn require(self) {} }
impl<E: std::fmt::Debug> MainResult for Result<(), E> { fn require(self) { self.unwrap(); } }
pub fn run() { translated::NullableResourceCompletionProbe::main(&[]).require(); }
}
fn main() { cleanup_probe::run(); }
"#);
    assert_eq!(observed.stdout, expected);
}

const NULLABLE_SOURCE: &str = include_str!("fixtures/NullableResourceCompletionProbe.java");
const NULLABLE_EXPECTED: &str = "some-preserves-return=ok\nnone-preserves-return=ok\nsome-close-overrides-return=ok\nsome-preserves-body-primary=ok\nsome-suppresses-close=ok\nnone-preserves-body-primary=ok\n";

#[test]
fn twr_throw_completion_preserves_java_completion() {
    assert_eq!(java_observation("TwrThrowCompletionProbe", THROW_SOURCE), THROW_EXPECTED);
    std::thread::Builder::new().stack_size(8 * 1024 * 1024).spawn(|| {
        let translated = new_java2rust::translate_source(THROW_SOURCE);
        assert!(!translated.diagnostics.has_errors(), "{:?}", translated.diagnostics);
        common::cargo_verify_generated_modules_with_edition(
            "twr_throw_completion", vec![common::GeneratedCrateModule {
                name: "fixture", rust: translated.rust,
                tests: r#"
mod cleanup_probe {
use super::*;
trait MainResult { fn require(self); }
impl MainResult for () { fn require(self) {} }
impl<E: std::fmt::Debug> MainResult for Result<(), E> { fn require(self) { self.unwrap(); } }
#[test] fn all_original_java_cleanup_cases() { TwrThrowCompletionProbe::main(&[]).require(); }
}
"#,
            }], "test", "2021");
    }).unwrap().join().unwrap();
}

#[test]
fn twr_throw_completion_preserves_java_completion_in_production() {
    let expected = java_observation("TwrThrowCompletionProbe", THROW_SOURCE);
    assert_eq!(expected, THROW_EXPECTED);
    let (observed, _) = common::cargo_observe_translated_batch_sources(
        "twr_throw_completion_production",
        &[new_java2rust::BatchSource::new("TwrThrowCompletionProbe.java", THROW_SOURCE)],
        r#"
mod cleanup_probe {
trait MainResult { fn require(self); }
impl MainResult for () { fn require(self) {} }
impl<E: std::fmt::Debug> MainResult for Result<(), E> { fn require(self) { self.unwrap(); } }
pub fn run() { translated::TwrThrowCompletionProbe::main(&[]).require(); }
}
fn main() { cleanup_probe::run(); }
"#);
    assert_eq!(observed.stdout, expected);
}

const THROW_SOURCE: &str = include_str!("fixtures/TwrThrowCompletionProbe.java");
const THROW_EXPECTED: &str = "throw-completion=ok\n";
