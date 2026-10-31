#[path = "common/mod.rs"]
mod common;

fn java_observation(class: &str, source: &str) -> String {
    use std::process::Command;
    use std::time::{Duration, SystemTime, UNIX_EPOCH};
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures").join(format!("{class}.java"));
    assert_eq!(std::fs::read_to_string(&path).unwrap(), source);
    let temp = std::env::temp_dir().join(format!("java2rust_construction_java_{}",
        SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir_all(&temp).unwrap();
    let compiled = common::run_with_watchdog(Command::new("javac").arg("-d").arg(&temp).arg(&path), Duration::from_secs(30));
    assert!(compiled.status.is_some_and(|s| s.success()), "{}", compiled.stderr);
    let observed = common::run_with_watchdog(Command::new("java").arg("-Xmx128m").arg("-cp").arg(&temp).arg(class), Duration::from_secs(30));
    assert!(observed.status.is_some_and(|s| s.success()), "{}", observed.stderr);
    std::fs::remove_dir_all(temp).unwrap();
    observed.stdout
}

macro_rules! construction_contract {
    ($standalone:ident, $production:ident, $class:ident, $expected:literal) => {
        #[test]
        fn $standalone() {
            std::thread::Builder::new().stack_size(8 * 1024 * 1024).spawn(|| {
                let source = include_str!(concat!("fixtures/", stringify!($class), ".java"));
                assert_eq!(java_observation(stringify!($class), source), $expected);
                let translated = new_java2rust::translate_source(source);
                assert!(!translated.diagnostics.has_errors(), "{:?}", translated.diagnostics);
                common::cargo_verify_generated_modules_with_edition(
                    stringify!($standalone),
                    vec![common::GeneratedCrateModule {
                        name: "fixture",
                        rust: translated.rust,
                        tests: concat!(r#"
mod contract_probe {
use super::*;
trait MainResult { fn require(self); }
impl MainResult for () { fn require(self) {} }
impl<E: std::fmt::Debug> MainResult for Result<(), E> { fn require(self) { self.unwrap(); } }
#[test] fn original_constructor_contract() { "#,
                            stringify!($class), r#"::main(&[]).require(); }
}
"#),
                    }], "test", "2021",
                );
            }).unwrap().join().unwrap();
        }

        #[test]
        fn $production() {
            let source = include_str!(concat!("fixtures/", stringify!($class), ".java"));
            let expected = java_observation(stringify!($class), source);
            assert_eq!(expected, $expected);
            let (observed, _) = common::cargo_observe_translated_batch_sources(
                stringify!($production),
                &[new_java2rust::BatchSource::new(concat!(stringify!($class), ".java"), source)],
                concat!(r#"
mod contract_probe {
trait MainResult { fn require(self); }
impl MainResult for () { fn require(self) {} }
impl<E: std::fmt::Debug> MainResult for Result<(), E> { fn require(self) { self.unwrap(); } }
pub fn check() { translated::"#, stringify!($class), r#"::main(&[]).require(); }
}
fn main() { contract_probe::check(); }
"#),
            );
            assert_eq!(observed.stdout, expected);
        }
    };
}

construction_contract!(construction_getters_keep_partial_nulls,
    construction_getters_keep_partial_nulls_in_production, ConstructionGetterDefaultsProbe,
    "construction-getter-defaults=0\n");
construction_contract!(construction_rhs_reentry_releases_guards,
    construction_rhs_reentry_releases_guards_in_production, ConstructionPublishedAliasRhsProbe,
    "published-alias-rhs=0\n");
