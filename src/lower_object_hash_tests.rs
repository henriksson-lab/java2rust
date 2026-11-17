use super::*;

#[test]
fn original_source_hash_factory_joins_actual_outer_companion_and_preserves_equals() {
    let source="class HashBirthProbe {static class Base {int calls; public int hashCode(){calls++;return calls;} }static class Child extends Base {} static Object expose(Child value){return value;} static Child create(){return new Child();}}";
    let root=std::env::temp_dir().join(format!("java2rust-hash-birth-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir(&root).unwrap();let file=root.join("HashBirthProbe.java");std::fs::write(&file,source).unwrap();
    let parsed=crate::parser::parse_java_source(source);
    let environment=std::sync::Arc::new(crate::original_java_authority::VerifiedOriginalEnvironment::analyze(&crate::original_java_authority::OwnedOriginalAnalysisRequest{jdk_home:"/usr/lib/jvm/java-19-openjdk-amd64".into(),source_files:vec![file.clone()],encoding:crate::original_java_authority::OriginalEncoding::Utf8,workspace:root.join("analysis")}).unwrap());
    let mut facts=crate::facts::FactSet::default();facts.java_string_identity_representation=true;
    facts.original_object_equals_context=Some(environment.object_equals_context(&[(file.clone(),&parsed)]).unwrap());
    facts.original_object_hash_context=Some(environment.object_hash_context(&[(file,&parsed)]).unwrap());
    let output=crate::translate_source_with_facts(source,&facts);assert!(!output.diagnostics.has_errors(),"{:?}",output.diagnostics);
    let start=output.rust.find("impl JavaCanonicalObjectHash for std::rc::Rc<std::cell::RefCell<HashBirthProbe_Child>>").expect(&output.rust);
    let body=&output.rust[start..];let body=&body[..body.find("\nimpl ").unwrap()];
    assert!(body.contains("HashBirthProbe_Child::hash_code_with_outer("),"{body}");
    assert!(!body.contains(".borrow(")&&!body.contains(".borrow_mut("),"Java operation runs on owning outer header: {body}");
    let factory=output.rust.find("pub fn __java_erased_reference_with_object_equals").expect(&output.rust);
    assert!(output.rust[factory..].contains("with_java_canonical_object_hash_projection"),"original equals erasure must retain hash independently");
    let mut no_hash=facts.clone();no_hash.original_object_hash_context=None;
    let unchanged=crate::translate_source_with_facts(source,&no_hash);assert!(!unchanged.diagnostics.has_errors());
    assert!(unchanged.rust.contains("impl JavaCanonicalObjectEquals for"));
    assert!(!unchanged.rust.contains("impl JavaCanonicalObjectHash for std::rc::Rc"),"legacy hash availability cannot grant original capability");
    let changed=crate::translate_source_with_facts(&source.replace("return calls;","return calls+1;"),&facts);
    assert!(changed.diagnostics.has_errors()&&changed.rust.is_empty());
    std::fs::remove_dir_all(root).unwrap();
}
