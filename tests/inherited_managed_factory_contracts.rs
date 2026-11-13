#[path = "common/mod.rs"]
mod common;

#[test]
fn inherited_default_factory_replays_original_scope_and_retains_live_source_headers() {
    use new_java2rust::original_java_authority::{
        OriginalEncoding, OriginalTypeUnitRole, OwnedOriginalAnalysisRequest,
        VerifiedOriginalEnvironment,
    };
    const SOURCE:&str=include_str!("fixtures/InheritedManagedFactoryProbe.java");
    const ORACLE:&str=include_str!("fixtures/InheritedManagedFactoryOracle.java");
    common::verify_java_sources_zero_contract("InheritedManagedFactoryOracle",&[
        ("tests/fixtures/InheritedManagedFactoryProbe.java",SOURCE),
        ("tests/fixtures/InheritedManagedFactoryOracle.java",ORACLE),
    ]);
    let root=std::env::temp_dir().join(format!("inherited-managed-factory-owned-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir(&root).unwrap();
    let path=root.join("InheritedManagedFactoryProbe.java");std::fs::write(&path,SOURCE).unwrap();
    let parsed=new_java2rust::parser::parse_java_source(SOURCE);assert!(!parsed.diagnostics.has_errors());
    let environment=std::sync::Arc::new(VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest{
        jdk_home:"/usr/lib/jvm/java-19-openjdk-amd64".into(),source_files:vec![path.clone()],encoding:OriginalEncoding::Utf8,workspace:root.join("analysis"),
    }).unwrap());
    let mut facts=new_java2rust::facts::FactSet::default();
    facts.original_anonymous_class_context=Some(environment.anonymous_class_context(&[(path.clone(),&parsed)]).unwrap());
    facts.original_object_equals_context=Some(environment.object_equals_context(&[(path.clone(),&parsed)]).unwrap());
    let context=environment.type_selection_context(&[(path.clone(),OriginalTypeUnitRole::Primary,&parsed)]).unwrap();
    let units=[(Some(path.as_path()),OriginalTypeUnitRole::Primary)];
    let output=new_java2rust::translate_source_with_facts_and_original_type_context(SOURCE,&facts,new_java2rust::OriginalTypeSelectionBinding{context:&context,units:&units});
    assert!(!output.diagnostics.has_errors(),"{:?}",output.diagnostics);
    std::fs::write(root.join("generated.rs"),&output.rust).unwrap();
    assert!(!output.rust.contains("compile_error!"),"{}",output.rust);
    // Do not select make() by its first global name: runtime support and the
    // declaring Api can share it. Runtime calls the source run(), which invokes
    // the actual Child/default method and checks both pointer/stream aliases.
    let marker="impl InheritedManagedFactoryProbe_Child {";
    let start=output.rust.find(marker).expect("physical Child implementation");
    let child_impl=output.rust[start..].split("\n}\n").next().unwrap();
    assert!(child_impl.contains("fn make"),"selected inherited make callable missing from Child: {child_impl}");
    assert!(child_impl.contains("from_provider")&&child_impl.contains("project_action")
        &&child_impl.contains("JavaStream::from_owned_traversal"),
        "Child's actual factory must retain the managed traversal adapter: {child_impl}");
    for edition in ["2021","2024"] {
        common::cargo_verify_generated_modules_with_edition(&format!("inherited_managed_factory_{edition}"),vec![common::GeneratedCrateModule{
            name:"fixture",rust:output.rust.clone(),tests:r#"
mod inherited_factory_observer {
    use super::*;
    trait Exit {fn value(self)->i32;}
    impl Exit for i32 {fn value(self)->i32 {self}}
    impl<T:Exit,E:std::fmt::Debug> Exit for Result<T,E> {fn value(self)->i32 {self.unwrap().value()}}
    #[test]
    fn actual_java_factory_alias_state_and_error_contract(){assert_eq!(InheritedManagedFactoryProbe::run().value(),0);}
}
"#}],"test",edition);
    }
    std::fs::remove_dir_all(root).unwrap();
}
