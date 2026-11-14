#[path = "common/mod.rs"]
mod common;
use std::{path::PathBuf, sync::Arc};
#[test]
fn owned_initializer_types_and_parent_publication_share_one_child_header() {
    use new_java2rust::original_java_authority::{OriginalEncoding, OriginalTypeUnitRole, OwnedOriginalAnalysisRequest, VerifiedOriginalEnvironment};
    const PATH: &str = "tests/fixtures/initializer_construction_composition/p/InitializerConstructionCompositionProbe.java";
    let source = include_str!("fixtures/initializer_construction_composition/p/InitializerConstructionCompositionProbe.java");
    common::verify_java_sources_zero_contract("p.InitializerConstructionCompositionProbe", &[(PATH, source)]);
    let root = std::env::temp_dir().join(format!("initializer-construction-composition-{}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir_all(root.join("p")).unwrap();
    let path = root.join("p/InitializerConstructionCompositionProbe.java");
    std::fs::write(&path, source).unwrap();
    let parsed = new_java2rust::parser::parse_java_source(source);
    assert!(!parsed.diagnostics.has_errors());
    let environment = Arc::new(VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest {
        jdk_home: PathBuf::from(std::env::var_os("JAVA_HOME").expect("actual original JDK required")), source_files: vec![path.clone()], encoding: OriginalEncoding::Utf8, workspace: root.join("owned"),
    }).unwrap());
    let context = environment.type_selection_context(&[(path.clone(), OriginalTypeUnitRole::Primary, &parsed)]).unwrap();
    let identities = [(Some(path.as_path()), OriginalTypeUnitRole::Primary)];
    let translated = new_java2rust::translate_source_with_facts_and_original_type_context(source, &new_java2rust::facts::FactSet::default(), new_java2rust::OriginalTypeSelectionBinding { context: &context, units: &identities });
    assert!(!translated.diagnostics.has_errors(), "{:?}", translated.diagnostics);
    assert!(!translated.diagnostics.iter().any(|d| d.severity() == new_java2rust::diagnostics::Severity::Unsupported), "{:?}", translated.diagnostics);
    common::cargo_test_generated_modules("initializer_construction_composition", vec![common::GeneratedCrateModule {
        name: "translated", rust: translated.rust, tests: r#"
mod construction_composition_consumer {
    trait Exit { fn value(self) -> i32; }
    impl Exit for i32 { fn value(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Exit for Result<i32, E> { fn value(self) -> i32 { self.unwrap() } }
    #[test] fn original_alias_state_and_phase_order() { assert_eq!(super::InitializerConstructionCompositionProbe::run().value(), 0); }
}
"#,
    }]);
    environment.validate_unchanged().unwrap();
    std::fs::remove_dir_all(root).unwrap();
}
