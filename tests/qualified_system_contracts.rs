#[path="common/mod.rs"] mod common;
mod probe_oracle {
 use std::{path::Path,process::Command};
 pub fn check(class:&str,path:&str,expected_out:&str,expected_err:&str){
  let scratch=std::env::temp_dir().join(format!("qualified-system-original-{}-{}",class,std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));std::fs::create_dir_all(&scratch).unwrap();
  let source=Path::new(env!("CARGO_MANIFEST_DIR")).join(path);
  let javac=Command::new("javac").arg("-d").arg(&scratch).arg(source).output().unwrap();assert!(javac.status.success(),"{}",String::from_utf8_lossy(&javac.stderr));
  let java=Command::new("java").arg("-cp").arg(&scratch).arg(class).output().unwrap();assert!(java.status.success(),"{}",String::from_utf8_lossy(&java.stderr));
  assert_eq!(String::from_utf8(java.stdout).unwrap(),expected_out);assert_eq!(String::from_utf8(java.stderr).unwrap(),expected_err);std::fs::remove_dir_all(scratch).unwrap();
 }
}
fn check(class:&str,path:&str,source:&str,out:&str,err:&str){
 probe_oracle::check(class,path,out,err);
 let caller=format!(r#"mod probe {{trait Exit{{fn value(self)->i32;}}impl Exit for i32{{fn value(self)->i32{{self}}}}impl<E:std::fmt::Debug> Exit for Result<i32,E>{{fn value(self)->i32{{self.unwrap()}}}}pub fn run(){{assert_eq!(translated::{class}::run().value(),0);}}}}fn main(){{probe::run();}}"#);
 let(result,_)=common::cargo_observe_translated_batch_sources(class,&[new_java2rust::BatchSource::new(path,source)],&caller);
 assert_eq!(result.stdout,out);assert_eq!(result.stderr,err);
}
#[test]fn qualified_native_stream_values_keep_source_system_and_printstream_aliases(){check("QualifiedSystemStreamsProbe","tests/fixtures/qualified_system/QualifiedSystemStreamsProbe.java",include_str!("fixtures/qualified_system/QualifiedSystemStreamsProbe.java"),"O","E");}
#[test]fn value_prefix_java_keeps_actual_field_receiver(){check("ValuePrefixSystemProbe","tests/fixtures/qualified_system/ValuePrefixSystemProbe.java",include_str!("fixtures/qualified_system/ValuePrefixSystemProbe.java"),"","");}
#[test]fn source_type_prefix_java_keeps_actual_source_type(){check("TypePrefixSystemProbe","tests/fixtures/qualified_system/TypePrefixSystemProbe.java",include_str!("fixtures/qualified_system/TypePrefixSystemProbe.java"),"","");}
#[test]fn unrelated_sibling_nested_java_does_not_capture_jdk_package_prefix(){check("SiblingPrefixSystemProbe","tests/fixtures/qualified_system/SiblingPrefixSystemProbe.java",include_str!("fixtures/qualified_system/SiblingPrefixSystemProbe.java"),"S","");}
#[test]fn explicit_imported_source_java_keeps_actual_source_prefix(){
 let path="tests/fixtures/qualified_system/ImportPrefixSystemProbe.java";
 probe_oracle::check("scoped.ImportPrefixSystemProbe",path,"","");
 let(result,_)=common::cargo_observe_translated_batch_sources("ImportPrefixSystemProbe",&[new_java2rust::BatchSource::new(path,include_str!("fixtures/qualified_system/ImportPrefixSystemProbe.java"))],r#"mod probe{trait Exit{fn value(self)->i32;}impl Exit for i32{fn value(self)->i32{self}}impl<E:std::fmt::Debug>Exit for Result<i32,E>{fn value(self)->i32{self.unwrap()}}pub fn run(){assert_eq!(translated::ImportPrefixSystemProbe::run().value(),0);}}fn main(){probe::run();}"#);
 assert_eq!(result.stdout,"");assert_eq!(result.stderr,"");
}
#[test]fn local_type_java_has_point_in_body_scope_and_restores_jdk_prefix_outside_block(){check("LocalPrefixSystemProbe","tests/fixtures/qualified_system/LocalPrefixSystemProbe.java",include_str!("fixtures/qualified_system/LocalPrefixSystemProbe.java"),"BA","");}

#[test]fn local_source_system_utility_uses_selected_source_method_and_restores_jdk_after_block(){check("LocalUtilityProbe","tests/fixtures/qualified_system/LocalUtilityProbe.java",include_str!("fixtures/qualified_system/LocalUtilityProbe.java"),"","");}
