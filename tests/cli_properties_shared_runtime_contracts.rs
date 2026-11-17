#[path="common/mod.rs"]
mod common;

#[test]
fn checked_properties_export_keeps_the_complete_producer_kernel(){
    let support=new_java2rust::RuntimeSupport::from_name("checked-properties").expect("producer-owned support kind");
    let rust=support.emit_rust();
    assert!(rust.contains(include_str!("../src/java_properties.rs").trim()));
    for declaration in ["pub struct JavaProperties ","pub struct JavaSyncProperties ","pub struct JavaPropertiesReadView ",
        "struct JavaLocalPropertiesCore ","struct JavaSyncPropertiesCore ","trait JavaPropertiesStorage "]{
        assert_eq!(rust.matches(declaration).count(),1,"one complete nominal kernel: {declaration}");
    }
}

#[test]
fn constructor_only_factory_and_separate_consumer_share_properties_runtime_identity(){
    const FACTORY:&str=include_str!("fixtures/PropertiesRuntimeFactory.java");
    const CONSUMER:&str=include_str!("fixtures/PropertiesRuntimeConsumer.java");
    common::verify_java_sources_zero_contract("PropertiesRuntimeConsumer",&[("tests/fixtures/PropertiesRuntimeFactory.java",FACTORY),("tests/fixtures/PropertiesRuntimeConsumer.java",CONSUMER)]);
    let harness=r#"
mod properties_shared_entry {
 trait Completion{fn value(self)->i32;}
 impl Completion for i32{fn value(self)->i32{self}}
 impl<E:std::fmt::Debug> Completion for Result<i32,E>{fn value(self)->i32{self.expect("Properties shared runtime caller")}}
 pub fn run(){assert_eq!(translated::PropertiesRuntimeConsumer::run().value(),0);println!("0");}
}
fn main(){properties_shared_entry::run();}
"#;
    let(observed,directory)=common::cargo_observe_translated_batch_sources_with_original_analysis("cli_properties_shared_runtime",
        &[new_java2rust::BatchSource::new("PropertiesRuntimeFactory.java",FACTORY),new_java2rust::BatchSource::new("PropertiesRuntimeConsumer.java",CONSUMER)],harness);
    assert_eq!(observed.stdout,"0\n");
    let shared=std::fs::read_to_string(directory.join("out/generated-shared-support.rs")).unwrap();
    assert_eq!(shared.matches("pub struct JavaProperties {").count(),1,"one crate-root owning header");
    assert_eq!(shared.matches("struct JavaLocalPropertiesCore {").count(),1,"private core belongs to the same kernel");
    let generated=directory.join("out/generated-crate/src/generated");
    for entry in std::fs::read_dir(generated).unwrap(){
        let path=entry.unwrap().path();if path.extension().and_then(|p|p.to_str())!=Some("rs"){continue;}
        let module=std::fs::read_to_string(&path).unwrap();
        assert!(!module.contains("pub struct JavaProperties {")&&!module.contains("struct JavaLocalPropertiesCore {"),"no per-source nominal copy: {}",path.display());
    }
}

#[test]
fn properties_names_and_cursor_support_share_one_checked_runtime_group() {
    const FACTORY: &str = include_str!("fixtures/PropertiesRuntimeFactory.java");
    const CONSUMER: &str = include_str!("fixtures/PropertiesRuntimeNamesConsumer.java");
    common::verify_java_sources_zero_contract("PropertiesRuntimeNamesConsumer", &[
        ("tests/fixtures/PropertiesRuntimeFactory.java", FACTORY),
        ("tests/fixtures/PropertiesRuntimeNamesConsumer.java", CONSUMER),
    ]);
    let harness = r#"
mod properties_names_entry {
    trait Completion { fn value(self) -> i32; }
    impl Completion for i32 { fn value(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Completion for Result<i32, E> {
        fn value(self) -> i32 { self.expect("translated Properties names caller") }
    }
    pub fn run() { assert_eq!(translated::PropertiesRuntimeNamesConsumer::run().value(), 0); println!("0"); }
}
fn main() { properties_names_entry::run(); }
"#;
    let (observed, _) = common::cargo_observe_translated_batch_sources_with_original_analysis(
        "cli_properties_names_shared_runtime", &[
            new_java2rust::BatchSource::new("PropertiesRuntimeFactory.java", FACTORY),
            new_java2rust::BatchSource::new("PropertiesRuntimeNamesConsumer.java", CONSUMER),
        ], harness);
    assert_eq!(observed.stdout, "0\n");
}
