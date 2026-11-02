#[path = "common/mod.rs"]
mod common;
const SOURCE: &str = include_str!("fixtures/MappedNumericOperandProbe.java");
fn verify_original() {
    common::verify_java_sources_zero_contract(
        "MappedNumericOperandProbe",
        &[("tests/fixtures/MappedNumericOperandProbe.java", SOURCE)],
    );
}
#[test]
fn mapped_numeric_operand_standalone_preserves_operands_aliases_and_order() {
    std::thread::Builder::new()
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            verify_original();
            let pack = new_java2rust::external_packs::parse_external_pack_manifest(include_str!(
                "../runtime/java-math/manifests/big-integer.facts"
            ));
            assert!(!pack.diagnostics().has_errors(), "{:?}", pack.diagnostics());
            let translated = new_java2rust::translate_source_with_facts(SOURCE, pack.facts());
            assert!(
                !translated.diagnostics.has_errors(),
                "{:?}",
                translated.diagnostics
            );
            let runtime =
                std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("runtime/java-math");
            common::cargo_verify_generated_modules_with_dependencies(
                "mapped_numeric_operand",
                vec![common::GeneratedCrateModule {
                    name: "fixture",
                    rust: translated.rust,
                    tests: r#"mod probe_check { use super::*;
trait Value { fn value(self)->i32; }
impl Value for i32 { fn value(self)->i32 { self } }
impl<E: std::fmt::Debug> Value for Result<i32,E> { fn value(self)->i32 { self.unwrap() } }
#[test] fn original_contracts() { assert_eq!(MappedNumericOperandProbe::run().value(),0); }
}"#,
                }],
                "test",
                "2021",
                &[("java-math-runtime", runtime.as_path())],
            );
        })
        .unwrap()
        .join()
        .unwrap();
}
#[test]
fn mapped_numeric_operand_production_binding_preserves_original_contracts() {
    verify_original();
    let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("runtime/java-math/manifests/big-integer.facts");
    let (observed, _) = common::cargo_observe_translated_batch_sources_with_external_pack(
        "mapped_numeric_operand_production",
        &[new_java2rust::BatchSource::new(
            "MappedNumericOperandProbe.java",
            SOURCE,
        )],
        r#"mod probe_check { trait Value { fn value(self)->i32; }
impl Value for i32 { fn value(self)->i32 { self } }
impl<E: std::fmt::Debug> Value for Result<i32,E> { fn value(self)->i32 { self.unwrap() } }
pub fn run() { println!("{}",translated::MappedNumericOperandProbe::run().value()); } }
fn main() { probe_check::run(); }"#,
        &manifest,
    );
    assert_eq!(observed.stdout, "0\n");
}
