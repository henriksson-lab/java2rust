#[path = "common/mod.rs"]
mod common;
use std::{path::PathBuf,sync::Arc};
#[test]
fn initializer_original_type_roles_preserve_native_value_aliases_and_constructor_order() {
    use new_java2rust::original_java_authority::{OwnedOriginalAnalysisRequest,OriginalEncoding,OriginalTypeUnitRole,VerifiedOriginalEnvironment};
    const PATH:&str="tests/fixtures/initializer_original_types/InitializerTypeProbe.java";
    let source=include_str!("fixtures/initializer_original_types/InitializerTypeProbe.java");
    common::verify_java_sources_zero_contract("InitializerTypeProbe",&[(PATH,source)]);
    let root=std::env::temp_dir().join(format!("java2rust-initializer-types-runtime-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir_all(&root).unwrap();let path=root.join("InitializerTypeProbe.java");std::fs::write(&path,source).unwrap();
    let parsed=new_java2rust::parser::parse_java_source(source);assert!(!parsed.diagnostics.has_errors());
    let environment=Arc::new(VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest{jdk_home:PathBuf::from("/usr/lib/jvm/java-19-openjdk-amd64"),source_files:vec![path.clone()],encoding:OriginalEncoding::Utf8,workspace:root.join("owned")}).unwrap());
    let context=environment.type_selection_context(&[(path.clone(),OriginalTypeUnitRole::Primary,&parsed)]).unwrap();
    let identities=[(Some(path.as_path()),OriginalTypeUnitRole::Primary)];
    let translation=new_java2rust::translate_source_with_facts_and_original_type_context(source,&new_java2rust::facts::FactSet::default(),new_java2rust::OriginalTypeSelectionBinding{context:&context,units:&identities});
    assert!(!translation.diagnostics.has_errors(),"{:?}",translation.diagnostics);
    assert!(!translation.diagnostics.iter().any(|d|d.severity()==new_java2rust::diagnostics::Severity::Unsupported),"{:?}",translation.diagnostics);
    common::cargo_test_generated_modules("initializer_original_type_roles",vec![common::GeneratedCrateModule{
        name:"translated",rust:translation.rust,tests:r#"
mod initializer_type_probe {
    trait Exit { fn value(self)->i32; }
    impl Exit for i32 {fn value(self)->i32{self}}
    impl<E:std::fmt::Debug> Exit for Result<i32,E>{fn value(self)->i32{self.unwrap()}}
    #[test] fn real_initializer_type_behavior(){assert_eq!(super::InitializerTypeProbe::run().value(),0);}
}
"#,
    }]);
    environment.validate_unchanged().unwrap();std::fs::remove_dir_all(root).unwrap();
}
