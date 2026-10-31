#[path = "common/mod.rs"]
mod common;

const SOURCE: &str = include_str!("fixtures/MappedRoundingModeProbe.java");

fn verify_original() {
    common::verify_java_sources_zero_contract(
        "MappedRoundingModeProbe",
        &[("tests/fixtures/MappedRoundingModeProbe.java", SOURCE)],
    );
}

#[test]
fn nullable_mapped_rounding_mode_keeps_enum_and_exception_contracts() {
    std::thread::Builder::new().stack_size(8 * 1024 * 1024).spawn(|| {
        verify_original();
        let pack = new_java2rust::external_packs::parse_external_pack_manifest(include_str!(
            "../runtime/java-math/manifests/big-integer.facts"
        ));
        assert!(!pack.diagnostics().has_errors(), "{:?}", pack.diagnostics());
        let translated = new_java2rust::translate_source_with_facts(SOURCE, pack.facts());
        assert!(!translated.diagnostics.has_errors(), "{:?}", translated.diagnostics);
        let runtime = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("runtime/java-math");
        common::cargo_verify_generated_modules_with_dependencies(
            "nullable_mapped_rounding_mode",
            vec![common::GeneratedCrateModule {
                name: "fixture",
                rust: translated.rust,
                tests: r#"
mod contract_probe {
use super::*;
trait ResultValue { fn value(self) -> i32; }
impl ResultValue for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> ResultValue for Result<i32, E> { fn value(self) -> i32 { self.unwrap() } }
#[test] fn original_mapped_enum_contracts() { assert_eq!(MappedRoundingModeProbe::run().value(), 0); }
}
"#,
            }],
            "test",
            "2021",
            &[("java-math-runtime", runtime.as_path())],
        );
    }).unwrap().join().unwrap();
}

#[test]
fn nullable_mapped_rounding_mode_matches_java_in_production_assembly() {
    verify_original();
    let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("runtime/java-math/manifests/big-integer.facts");
    let (observed, _) = common::cargo_observe_translated_batch_sources_with_external_pack(
        "nullable_mapped_rounding_mode_production",
        &[new_java2rust::BatchSource::new("MappedRoundingModeProbe.java", SOURCE)],
        r#"
mod contract_probe {
trait ResultValue { fn value(self) -> i32; }
impl ResultValue for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> ResultValue for Result<i32, E> { fn value(self) -> i32 { self.unwrap() } }
pub fn check() { println!("{}", translated::MappedRoundingModeProbe::run().value()); }
}
fn main() { contract_probe::check(); }
"#,
        &manifest,
    );
    assert_eq!(observed.stdout, "0\n");
}
