#[path = "common/mod.rs"]
mod common;

const SOURCE: &str = include_str!("fixtures/SourceWrapperAliasProbe.java");
const CONTRACT: &str = include_str!("support/source_interface_projection_runtime_contract.rs");
const EXPECTED: &str = "source-wrapper-alias=ok\n";

// Explicit Rust runtime witnesses exercise the header transport protocol.
// This target does not claim compiler-created interface caps or RNG parity.
#[test]
fn source_interface_projection_runtime_preserves_standalone_header_contract() {
    std::thread::Builder::new().stack_size(8 * 1024 * 1024).spawn(|| {
        let translated = new_java2rust::translate_source(SOURCE);
        assert!(!translated.diagnostics.has_errors(), "{:?}", translated.diagnostics);
        let tests: &'static str = Box::leak(format!(
            "mod projection_runtime_probe {{ use super::*; {CONTRACT} }}\n\
             #[test] fn source_projection_header_contract() {{ projection_runtime_probe::run_all(); }}\n",
        ).into_boxed_str());
        common::cargo_verify_generated_modules_with_edition(
            "source_interface_projection_runtime",
            vec![common::GeneratedCrateModule { name: "fixture", rust: translated.rust, tests }],
            "test", "2021",
        );
    }).unwrap().join().unwrap();
}

#[test]
fn source_interface_projection_runtime_preserves_production_header_contract() {
    let harness = format!(
        "mod projection_runtime_probe {{ use translated::*; {CONTRACT} }}\n\
         fn main() {{ projection_runtime_probe::run_all(); }}\n",
    );
    let (observed, _) = common::cargo_observe_translated_batch_sources(
        "source_interface_projection_runtime_production",
        &[new_java2rust::BatchSource::new(
            "SourceWrapperAliasProbe.java",
            SOURCE,
        )],
        &harness,
    );
    assert_eq!(observed.stdout, EXPECTED);
}
