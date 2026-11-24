use super::*;

#[test]
fn native_url_symbol_is_distinct_in_both_runtime_domains() {
    let facts=rust_stdlib_signature_facts();
    for item in [java_class_support_item_with_classloader_shim(true,&[],&facts),java_platform_facade_support_item()] {
        let crate::rust_ir::RustItem::Raw(text)=item else{panic!("runtime text")};
        assert_eq!(text.matches("pub struct JavaNetURL {").count(),1);
        assert!(!text.contains("pub struct URL {"));
        assert!(text.contains("-> Option<JavaNetURL>"));
        assert!(text.contains("JavaNetURL::new(path)"));
    }
    let crate::rust_ir::RustItem::Raw(class)=java_class_support_item_with_classloader_shim(true,&[],&facts) else{panic!("class")};
    assert!(class.contains("location: JavaNetURL"));
    assert!(class.contains("location: JavaNetURL::new(location)"));
}

#[test]
fn native_url_constructor_and_resource_facts_keep_java_and_rust_names_separate() {
    let facts=rust_stdlib_signature_facts();
    for owner in ["URL","java.net.URL"] {
        assert!(facts.external_constructor_facts.iter().any(|f|f.type_name==owner && f.arg_types==[JavaType::String] && f.provenance==FactProvenance::BuiltinExternalModel));
        let abi=facts.facade_abi_for_external_call(owner,"getFile",0,&[]).expect("compiled backend witness");
        assert_eq!(abi.rust_path,"JavaNetURL::get_file");
    }
    for (owner,name,args) in [("ClassLoader","getResource",1),("CodeSource","getLocation",0)] {
        assert_eq!(known_external_method_return_type(Some(owner),name,args),Some(JavaType::Named{name:"java.net.URL".into(),args:vec![]}));
    }
}
