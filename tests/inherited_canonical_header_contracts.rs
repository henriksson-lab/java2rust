#[path = "common/mod.rs"]
mod common;
const SOURCE: &str = include_str!("fixtures/InheritedCanonicalHeaderProbe.java");
const CONTRACT: &str = include_str!("support/inherited_canonical_header_contract.rs");

#[test]
fn inherited_canonical_header_preserves_standalone_state_and_capabilities() {
    std::thread::Builder::new().stack_size(8 * 1024 * 1024).spawn(|| {
        let translated = new_java2rust::translate_source(SOURCE);
        assert!(!translated.diagnostics.has_errors(), "{:?}", translated.diagnostics);
        let tests: &'static str = Box::leak(format!(
            "mod inherited_probe {{ use super::*; {CONTRACT} }}\n#[test] fn inherited_capabilities() {{ inherited_probe::run_all(); }}\n"
        ).into_boxed_str());
        common::cargo_verify_generated_modules_with_edition(
            "inherited_canonical_header", vec![common::GeneratedCrateModule { name: "fixture", rust: translated.rust, tests }], "test", "2021",
        );
    }).unwrap().join().unwrap();
}

#[test]
fn inherited_canonical_header_preserves_production_state_and_capabilities() {
    let harness = format!("mod inherited_probe {{ use translated::*; {CONTRACT} }}\nfn main() {{ inherited_probe::run_all(); }}\n");
    let (observed, _) = common::cargo_observe_translated_batch_sources(
        "inherited_canonical_header_production",
        &[new_java2rust::BatchSource::new("InheritedCanonicalHeaderProbe.java", SOURCE)], &harness,
    );
    assert_eq!(observed.stdout, "inherited-header=ok\n");
}
