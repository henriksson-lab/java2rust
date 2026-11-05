#[path = "common/mod.rs"]
mod common;
const SOURCE: &str = include_str!("fixtures/ReferenceArrayShorthandBirthProbe.java");
#[test]
fn reference_array_shorthand_birth_standalone() {
    let translated = new_java2rust::translate_source(SOURCE);
    assert!(
        !translated.diagnostics.has_errors(),
        "{:?}",
        translated.diagnostics
    );
    let owner = translated
        .rust
        .find("impl ReferenceArrayShorthandBirthProbe")
        .expect("source owner");
    assert!(translated.rust[owner..].contains("[Ljava.lang.Object;"));
    common::cargo_verify_generated_modules_with_edition(
        "reference_array_shorthand",
        vec![common::GeneratedCrateModule {
            name: "fixture",
            rust: translated.rust,
            tests: "#[test]fn shorthand(){assert_eq!(ReferenceArrayShorthandBirthProbe::run().unwrap(),0);}",
        }],
        "test",
        "2021",
    );
}
#[test]
fn reference_array_shorthand_birth_production() {
    let (observed, _) = common::cargo_observe_translated_batch_sources(
        "reference_array_shorthand",
        &[new_java2rust::BatchSource::new(
            "ReferenceArrayShorthandBirthProbe.java",
            SOURCE,
        )],
        "use translated::*;fn main(){ReferenceArrayShorthandBirthProbe::main(&[]).unwrap();}",
    );
    assert_eq!(observed.stdout, "0\n");
}
