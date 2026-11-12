#[path = "common/mod.rs"]
mod common;

fn owned_translation(class: &str, source: &str) -> new_java2rust::Translation {
    use new_java2rust::original_java_authority::{
        OriginalEncoding, OriginalTypeUnitRole, OwnedOriginalAnalysisRequest,
        VerifiedOriginalEnvironment,
    };
    let root = std::env::temp_dir().join(format!(
        "java2rust-anonymous-field-runtime-owned-{}-{}-{}",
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

fn verify(class: &str, path: &str, source: &str) {
    let observer = format!(
        r#"
mod anonymous_field_contract_observer {{
    use super::*;
    trait Exit {{ fn value(self) -> i32; }}
    impl Exit for i32 {{ fn value(self) -> i32 {{ self }} }}
    impl<E: std::fmt::Debug> Exit for Result<i32, E> {{ fn value(self) -> i32 {{ self.unwrap() }} }}
    #[test]
    fn original_fixture_contract() {{ assert_eq!({class}::run().value(), 0); }}
}}
"#
    );
    common::verify_java_sources_zero_contract(class, &[(path, source)]);
    let output = owned_translation(class, source);
    assert!(!output.diagnostics.has_errors(), "{:?}", output.diagnostics);
    common::cargo_verify_generated_modules_with_edition(
        "anonymous_field_owner_contract",
        vec![common::GeneratedCrateModule {
            name: "fixture",
            rust: output.rust,
            tests: Box::leak(observer.into_boxed_str()),
        }],
        "test",
        "2021",
    );
}

#[test]
fn anonymous_field_owner_local_probe() {
    verify(
        "AnonymousFieldOwnerLocalProbe",
        "tests/fixtures/AnonymousFieldOwnerLocalProbe.java",
        include_str!("fixtures/AnonymousFieldOwnerLocalProbe.java"),
    );
}

#[test]
fn anonymous_field_owner_sync_probe() {
    verify(
        "AnonymousFieldOwnerSyncProbe",
        "tests/fixtures/AnonymousFieldOwnerSyncProbe.java",
        include_str!("fixtures/AnonymousFieldOwnerSyncProbe.java"),
    );
}

#[test]
fn anonymous_escaped_field_helper_local_probe() {
    verify(
        "AnonymousEscapedFieldHelperLocalProbe",
        "tests/fixtures/AnonymousEscapedFieldHelperLocalProbe.java",
        include_str!("fixtures/AnonymousEscapedFieldHelperLocalProbe.java"),
    );
}

#[test]
fn anonymous_escaped_field_helper_sync_probe() {
    verify(
        "AnonymousEscapedFieldHelperSyncProbe",
        "tests/fixtures/AnonymousEscapedFieldHelperSyncProbe.java",
        include_str!("fixtures/AnonymousEscapedFieldHelperSyncProbe.java"),
    );
}

#[test]
fn anonymous_named_field_getter_local_probe() {
    verify(
        "AnonymousNamedFieldGetterLocalProbe",
        "tests/fixtures/AnonymousNamedFieldGetterLocalProbe.java",
        include_str!("fixtures/AnonymousNamedFieldGetterLocalProbe.java"),
    );
}

#[test]
fn anonymous_named_field_getter_sync_probe() {
    verify(
        "AnonymousNamedFieldGetterSyncProbe",
        "tests/fixtures/AnonymousNamedFieldGetterSyncProbe.java",
        include_str!("fixtures/AnonymousNamedFieldGetterSyncProbe.java"),
    );
}

#[test]
fn anonymous_source_constructor_protocol_probe() {
    verify(
        "AnonymousSourceConstructorProtocolProbe",
        "tests/fixtures/AnonymousSourceConstructorProtocolProbe.java",
        include_str!("fixtures/AnonymousSourceConstructorProtocolProbe.java"),
    );
}
