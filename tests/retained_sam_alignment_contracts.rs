#[path = "common/mod.rs"]
mod common;
const SOURCE: &str = include_str!("fixtures/RetainedSamAlignmentProbe.java");
const ADAPTER: &str = r#"
mod retained_sam_probe {
    use super::*;
    trait Exit { fn value(self) -> i32; }
    impl Exit for i32 { fn value(self) -> i32 { self } }
    impl Exit for Result<i32, JavaException> { fn value(self) -> i32 { self.unwrap() } }
    pub fn run() { assert_eq!(RetainedSamAlignmentProbe::run().value(), 0); }
}
"#;

#[test]
fn retained_sam_alignment_preserves_standalone_semantics() {
    std::thread::Builder::new().stack_size(8 * 1024 * 1024).spawn(|| {
        let translated = new_java2rust::translate_source(SOURCE);
        assert!(!translated.diagnostics.has_errors(), "{:?}", translated.diagnostics);
        let tests: &'static str = Box::leak(format!(
            "{ADAPTER}\n#[test] fn retained_sam_alignment_semantics() {{ retained_sam_probe::run(); }}\n"
        ).into_boxed_str());
        common::cargo_verify_generated_modules_with_edition(
            "retained_sam_alignment", vec![common::GeneratedCrateModule { name: "fixture", rust: translated.rust, tests }], "test", "2021",
        );
    }).unwrap().join().unwrap();
}

#[test]
fn retained_sam_alignment_preserves_production_semantics() {
    let harness = format!(
        "use translated::*;\n{ADAPTER}\nfn main() {{ retained_sam_probe::run(); println!(\"0\"); }}\n"
    );
    let (observed, _) = common::cargo_observe_translated_batch_sources(
        "retained_sam_alignment_production",
        &[new_java2rust::BatchSource::new("RetainedSamAlignmentProbe.java", SOURCE)], &harness,
    );
    assert_eq!(observed.stdout, "0\n");
}
