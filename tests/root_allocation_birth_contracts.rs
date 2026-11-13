#[path = "common/mod.rs"]
mod common;

fn owned_translation(class: &str, source: &str) -> new_java2rust::Translation {
    use new_java2rust::original_java_authority::{
        OriginalEncoding, OriginalTypeUnitRole, OwnedOriginalAnalysisRequest,
        VerifiedOriginalEnvironment,
    };
    let root = std::env::temp_dir().join(format!(
        "java2rust-nullable-root-birth-owned-{}-{}-{}",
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
fn nullable_root_constructor_birth_and_raw_subclass_projection_keep_actual_aliases() {
    const SOURCE: &str = include_str!("fixtures/RootAllocationBirthProbe.java");
    const ORACLE: &str = include_str!("fixtures/RootAllocationBirthOracle.java");
    common::verify_java_sources_zero_contract("RootAllocationBirthOracle", &[
        ("tests/fixtures/RootAllocationBirthProbe.java", SOURCE),
        ("tests/fixtures/RootAllocationBirthOracle.java", ORACLE),
    ]);
    let output = owned_translation("RootAllocationBirthProbe", SOURCE);
    assert!(!output.diagnostics.has_errors(), "{:?}", output.diagnostics);
    for edition in ["2021", "2024"] {
        common::cargo_verify_generated_modules_with_edition(
            &format!("nullable_root_birth_{edition}"),
            vec![common::GeneratedCrateModule {
                name: "fixture", rust: output.rust.clone(),
                tests: r#"
mod nullable_root_observer {
    use super::*;
    trait IntValue { fn number(self) -> i32; }
    impl IntValue for i32 { fn number(self) -> i32 { self } }
    impl<T: IntValue, E: std::fmt::Debug> IntValue for Result<T,E> { fn number(self) -> i32 { self.unwrap().number() } }
    #[test] fn actual_constructor_and_alias_mutation() {
        assert_eq!(RootAllocationBirthProbe::run(false).number(),3);
        assert_eq!(RootAllocationBirthProbe::run(true).number(),2);
        assert_eq!(RootAllocationBirthProbe::nonnullable().number(),2);
    }
}
"#,
            }], "test", edition,
        );
    }
}
