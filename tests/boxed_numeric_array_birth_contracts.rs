#[path = "common/mod.rs"]
mod common;
const EFFECTS: &str = include_str!("fixtures/BoxedPrimitiveBirthEffectsProbe.java");
fn standalone(name: &str, source: &str, owner: &str) {
    let translated = new_java2rust::translate_source(source);
    assert!(
        !translated.diagnostics.has_errors(),
        "{:?}",
        translated.diagnostics
    );
    let effects = new_java2rust::translate_source(EFFECTS);
    assert!(
        !effects.diagnostics.has_errors(),
        "{:?}",
        effects.diagnostics
    );
    let tests = Box::leak(
        format!("#[test]fn original_boxed_array(){{{owner}::main(&[]).unwrap();}}\n")
            .into_boxed_str(),
    );
    common::cargo_verify_generated_modules_with_edition(
        name,
        vec![
            common::GeneratedCrateModule {
                name: "original",
                rust: translated.rust,
                tests,
            },
            common::GeneratedCrateModule {
                name: "effects",
                rust: effects.rust,
                tests: "#[test]fn primitive_effects(){assert_eq!(BoxedPrimitiveBirthEffectsProbe::run().unwrap(),0);}",
            },
        ],
        "test",
        "2021",
    );
}
fn production(name: &str, source: &str, owner: &str, expected: &str) {
    let harness = format!(
        "use translated::*;fn main(){{{owner}::main(&[]).unwrap();assert_eq!(BoxedPrimitiveBirthEffectsProbe::run().unwrap(),0);}}"
    );
    let (observed, _) = common::cargo_observe_translated_batch_sources(
        name,
        &[
            new_java2rust::BatchSource::new(format!("{owner}.java"), source),
            new_java2rust::BatchSource::new("BoxedPrimitiveBirthEffectsProbe.java", EFFECTS),
        ],
        &harness,
    );
    assert_eq!(observed.stdout, expected);
}
#[test]
fn boxed_numeric_array_local_standalone() {
    standalone(
        "boxed_numeric_local",
        include_str!("fixtures/LocalIntegerArrayProbe.java"),
        "LocalIntegerArrayProbe",
    );
}
#[test]
fn boxed_numeric_array_sync_standalone() {
    standalone(
        "boxed_numeric_sync",
        include_str!("fixtures/SyncIntegerArrayProbe.java"),
        "SyncIntegerArrayProbe",
    );
}
#[test]
fn boxed_numeric_array_local_production() {
    production(
        "boxed_numeric_local",
        include_str!("fixtures/LocalIntegerArrayProbe.java"),
        "LocalIntegerArrayProbe",
        include_str!("support/boxed_integer_local_reference.txt"),
    );
}
#[test]
fn boxed_numeric_array_sync_production() {
    production(
        "boxed_numeric_sync",
        include_str!("fixtures/SyncIntegerArrayProbe.java"),
        "SyncIntegerArrayProbe",
        include_str!("support/boxed_integer_sync_reference.txt"),
    );
}
