#[path = "common/mod.rs"]
mod common;
const SOURCE: &str = include_str!("fixtures/SourceInterfaceCompilerProducerProbe.java");
const CONTRACT: &str = include_str!("support/source_interface_compiler_producer_contract.rs");
const EXPECTED: &str = "source-interface-compiler=ok\n";

#[test]
fn source_interface_compiler_producer_preserves_standalone_capabilities() {
    std::thread::Builder::new().stack_size(8 * 1024 * 1024).spawn(|| {
        let translated = new_java2rust::translate_source(SOURCE);
        assert!(!translated.diagnostics.has_errors(), "{:?}", translated.diagnostics);
        let tests: &'static str = Box::leak(format!(
            "mod compiler_cap_probe {{ use super::*; {CONTRACT} }}\n#[test] fn compiler_positive_capabilities() {{ compiler_cap_probe::run_all(); }}\n"
        ).into_boxed_str());
        common::cargo_verify_generated_modules_with_edition(
            "source_interface_compiler_producer", vec![common::GeneratedCrateModule { name: "fixture", rust: translated.rust, tests }], "test", "2021",
        );
    }).unwrap().join().unwrap();
}

#[test]
fn source_interface_compiler_producer_preserves_production_capabilities() {
    let harness = format!("mod compiler_cap_probe {{ use translated::*; {CONTRACT} }}\nfn main() {{ compiler_cap_probe::run_all(); }}\n");
    let (observed, _) = common::cargo_observe_translated_batch_sources(
        "source_interface_compiler_producer_production",
        &[new_java2rust::BatchSource::new("SourceInterfaceCompilerProducerProbe.java", SOURCE)], &harness,
    );
    assert_eq!(observed.stdout, EXPECTED);
}

#[test]
fn source_interface_compiler_producer_open_library_needs_no_named_implementor() {
    const LIBRARY: &str = r#"
public class SourceInterfaceOpenProducerLibrary {
    public interface Parent { int touch(int delta); }
    public interface Child extends Parent { }
    public static Object erase(Child value) { return value; }
}
"#;
    let translated = new_java2rust::translate_source(LIBRARY);
    assert!(!translated.diagnostics.has_errors(), "{:?}", translated.diagnostics);
    let owner = translated.rust.find("impl SourceInterfaceOpenProducerLibrary {").expect("source owner implementation");
    let body = &translated.rust[owner..];
    assert!(body.contains("with_source_interface_projection::<"), "{body}");
    assert!(body.contains("SourceInterfaceOpenProducerLibrary_Child"), "{body}");
    assert!(body.contains("SourceInterfaceOpenProducerLibrary_Parent"), "{body}");
    assert!(body.contains("Into::<std::boxed::Box<dyn SourceInterfaceOpenProducerLibrary_Parent>>::into"), "{body}");
    assert_eq!(body.matches(".clone_any()").count(), 1, "{body}");
}
