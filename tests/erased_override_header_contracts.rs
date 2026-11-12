#[path = "common/mod.rs"]
mod common;

fn owned_translation(class: &str, source: &str) -> new_java2rust::Translation {
    use new_java2rust::original_java_authority::{
        OriginalEncoding, OriginalTypeUnitRole, OwnedOriginalAnalysisRequest,
        VerifiedOriginalEnvironment,
    };
    let root = std::env::temp_dir().join(format!(
        "java2rust-erased-override-runtime-owned-{}-{}-{}",
        class,
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&root).unwrap();
    let path = root.join(format!("{class}.java"));
    std::fs::write(&path, source).unwrap();
    let parsed = new_java2rust::parser::parse_java_source(source);
    assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
    let environment = std::sync::Arc::new(
        VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest {
            jdk_home: "/usr/lib/jvm/java-19-openjdk-amd64".into(),
            source_files: vec![path.clone()],
            encoding: OriginalEncoding::Utf8,
            workspace: root.join("owned"),
        })
        .unwrap(),
    );
    let context = environment
        .type_selection_context(&[(path.clone(), OriginalTypeUnitRole::Primary, &parsed)])
        .unwrap();
    let identities = [(Some(path.as_path()), OriginalTypeUnitRole::Primary)];
    let output = new_java2rust::translate_source_with_facts_and_original_type_context(
        source,
        &new_java2rust::facts::FactSet::default(),
        new_java2rust::OriginalTypeSelectionBinding {
            context: &context,
            units: &identities,
        },
    );
    std::fs::remove_dir_all(root).unwrap();
    output
}


#[test]
fn erased_object_override_headers_preserve_inherited_identity_null_and_exceptions() {
    const CLASS: &str = "ErasedOverrideHeaderProbe";
    const SOURCE: &str = include_str!("fixtures/ErasedOverrideHeaderProbe.java");
    common::verify_java_sources_zero_contract(CLASS, &[("tests/fixtures/ErasedOverrideHeaderProbe.java", SOURCE)]);
    let output = owned_translation(CLASS, SOURCE);
    assert!(!output.diagnostics.has_errors(), "{:?}", output.diagnostics);
    for owner in ["ErasedParent", "ErasedChild"] {
        let declaration = format!("pub trait {owner} {{");
        let body = output.rust.split_once(&declaration).unwrap_or_else(|| panic!("missing actual source owner {owner}"))
            .1.split_once("\n}").expect("complete source trait").0;
        assert!(body.contains("fn encode(&self, value: Option<JavaSyncErasedReference>)"), "{owner}: {body}");
        assert!(body.contains("Result<Option<JavaSyncErasedReference>, JavaException>"), "{owner}: {body}");
    }
    for implementation in ["RetainingCodec", "PlainCodec"] {
        let declaration = format!("impl ErasedParent for {implementation} {{");
        let body = output.rust.split_once(&declaration).expect("actual source implementation")
            .1.split_once("\n}").expect("complete source implementation").0;
        assert!(body.contains("fn encode(&self, value: Option<JavaSyncErasedReference>)"), "{body}");
        assert!(body.contains("Result<Option<JavaSyncErasedReference>, JavaException>"), "{body}");
        assert!(!body.contains("Box::new(value) as Box<dyn std::any::Any>"), "canonical header must not be reboxed: {body}");
    }
    common::cargo_verify_generated_modules_with_edition(
        "erased_override_header_contract",
        vec![common::GeneratedCrateModule {
            name: "fixture",
            rust: output.rust,
            tests: r#"
mod erased_override_observer {
    use super::*;
    trait Exit { fn value(self) -> i32; }
    impl Exit for i32 { fn value(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Exit for Result<i32, E> { fn value(self) -> i32 { self.unwrap() } }
    #[test]
    fn actual_java_identity_null_and_exception_contract() {
        assert_eq!(ErasedOverrideHeaderProbe::run().value(), 0);
    }
}
"#,
        }],
        "test",
        "2021",
    );
}
