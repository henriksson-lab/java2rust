#[path = "common/mod.rs"]
mod common;
const SOURCE: &str = include_str!("fixtures/OwningProducerIngressProbe.java");
const ADAPTER: &str = r#"
mod owning_producer_ingress_parity_probe {
 use super::*;
 trait ExitValue { fn value(self)->i32; }
 impl ExitValue for i32 { fn value(self)->i32 { self } }
 impl<E:std::fmt::Debug> ExitValue for Result<i32,E> { fn value(self)->i32 { self.unwrap() } }
 pub fn check() { assert_eq!(OwningProducerIngressProbe::run().value(), 17); }
}
"#;
// This original Object-return contract needs attributed native-read authority.
// The metadata-limited plain translate_source API does not grant that proof.
fn authoritative_standalone_translation() -> new_java2rust::Translation {
 use new_java2rust::original_java_authority::{OriginalEncoding,OriginalTypeUnitRole,OwnedOriginalAnalysisRequest,VerifiedOriginalEnvironment};
 let root=std::env::temp_dir().join(format!("java2rust-owning-ingress-authority-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
 std::fs::create_dir_all(&root).unwrap();
 let file=root.join("OwningProducerIngressProbe.java");std::fs::write(&file,SOURCE).unwrap();
 let parsed=new_java2rust::parser::parse_java_source(SOURCE);
 assert!(!parsed.diagnostics.has_errors(),"{:?}",parsed.diagnostics);
 let environment=std::sync::Arc::new(VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest {
  jdk_home:"/usr/lib/jvm/java-19-openjdk-amd64".into(),source_files:vec![file.clone()],encoding:OriginalEncoding::Utf8,workspace:root.join("owned"),
 }).unwrap());
 let units=[(file.clone(),&parsed)];
 let mut facts=new_java2rust::facts::FactSet::default();facts.java_string_identity_representation=true;
 facts.original_raw_collection_context=Some(environment.raw_collection_context(&units).unwrap());
 facts.original_object_equals_context=Some(environment.object_equals_context(&units).unwrap());
 facts.original_object_hash_context=Some(environment.object_hash_context(&units).unwrap());
 let context=environment.type_selection_context(&[(file.clone(),OriginalTypeUnitRole::Primary,&parsed)]).unwrap();
 let identities=[(Some(file.as_path()),OriginalTypeUnitRole::Primary)];
 let translated=new_java2rust::translate_source_with_facts_and_original_type_context(SOURCE,&facts,new_java2rust::OriginalTypeSelectionBinding{context:&context,units:&identities});
 std::fs::remove_dir_all(root).unwrap();
 translated
}

#[test]
fn original_owning_producer_ingress_standalone() {
 let tests: &'static str = Box::leak(format!("{ADAPTER}\n#[test] fn original_header_ingress() {{ owning_producer_ingress_parity_probe::check(); }}\n").into_boxed_str());
 common::verify_java_sources_zero_contract("OwningProducerIngressProbe", &[("tests/fixtures/OwningProducerIngressProbe.java",SOURCE)]);
 let translated=authoritative_standalone_translation();
 assert!(!translated.diagnostics.has_errors(),"{:?}",translated.diagnostics);
 common::cargo_verify_generated_modules_with_edition("owning_producer_ingress_authoritative",vec![common::GeneratedCrateModule{name:"fixture",rust:translated.rust,tests}],"test","2021");
}
#[test]
fn original_owning_producer_ingress_production() {
 common::verify_java_sources_zero_contract("OwningProducerIngressProbe", &[("tests/fixtures/OwningProducerIngressProbe.java",SOURCE)]);
 let harness = format!("use translated::*;\n{ADAPTER}\nfn main() {{ owning_producer_ingress_parity_probe::check(); println!(\"0\"); }}\n");
 // Production assembly needs the same attributed Object-return authority as
 // the standalone lane; the metadata-limited route cannot grant that header.
 let (observed,_) = common::cargo_observe_translated_batch_sources_with_original_analysis("owning_producer_ingress_production", &[new_java2rust::BatchSource::new("OwningProducerIngressProbe.java",SOURCE)], &harness);
 assert_eq!(observed.stdout,"0\n");
}
