#[path="common/mod.rs"]
mod common;

/// This fourth F7 draft executes the original source algorithm, not a Rust
/// stand-in marker/state. Java identity hashes need alias stability only.
#[test]
fn escaping_lambda_marker_identity_equals_hash_and_wrong_state_are_original() {
    use new_java2rust::original_java_authority::*;
    const SOURCE:&str=include_str!("fixtures/LambdaMarkerIdentityProbe.java");
    common::verify_java_sources_zero_contract("LambdaMarkerIdentityProbe",&[
        ("tests/fixtures/LambdaMarkerIdentityProbe.java",SOURCE),
    ]);
    let root=std::env::temp_dir().join(format!("java2rust-lambda-marker-{}-{}",std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir(&root).unwrap();let file=root.join("LambdaMarkerIdentityProbe.java");
    std::fs::write(&file,SOURCE).unwrap();let parsed=new_java2rust::parser::parse_java_source(SOURCE);
    assert!(!parsed.diagnostics.has_errors(),"{:?}",parsed.diagnostics);
    let environment=std::sync::Arc::new(VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest {
        jdk_home:"/usr/lib/jvm/java-19-openjdk-amd64".into(),source_files:vec![file.clone()],
        encoding:OriginalEncoding::Utf8,workspace:root.join("owned"),
    }).unwrap());
    let units=[(file.clone(),&parsed)];let mut facts=new_java2rust::facts::FactSet::default();
    facts.java_string_identity_representation=true;
    facts.original_anonymous_class_context=Some(environment.anonymous_class_context(&units).unwrap());
    facts.original_object_equals_context=Some(environment.object_equals_context(&units).unwrap());
    facts.original_raw_collection_context=Some(environment.raw_collection_context(&units).unwrap());
    let types=environment.type_selection_context(&[(file.clone(),OriginalTypeUnitRole::Primary,&parsed)]).unwrap();
    let identities=[(Some(file.as_path()),OriginalTypeUnitRole::Primary)];
    let output=new_java2rust::translate_source_with_facts_and_original_type_context(SOURCE,&facts,
        new_java2rust::OriginalTypeSelectionBinding{context:&types,units:&identities});
    assert!(!output.diagnostics.has_errors(),"{}: {:?}",root.display(),output.diagnostics);
    std::fs::write(root.join("generated.rs"),&output.rust).unwrap();
    assert!(!output.rust.contains("anonymous class construction for Marker needs"));
    for edition in ["2021","2024"] {
        common::cargo_verify_generated_modules_with_edition(&format!("lambda_marker_identity_{edition}"),
            vec![common::GeneratedCrateModule{name:"fixture",rust:output.rust.clone(),tests:r#"
mod lambda_marker_observer {
    use super::*;
    trait Code {fn code(self)->i32;}
    impl Code for i32 {fn code(self)->i32{self}}
    impl<T:Code,E:std::fmt::Debug> Code for Result<T,E> {fn code(self)->i32{self.unwrap().code()}}
    #[test] fn actual_generated_java_identity_state_flow(){assert_eq!(LambdaMarkerIdentityProbe::run().code(),0);}
}
"#}],"test",edition);
    }
    std::fs::remove_dir_all(root).unwrap();
}
