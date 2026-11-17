use super::*;
fn facts()->FactSet{crate::stdlib::rust_stdlib_signature_facts()}
fn env(owner:&str)->TypeEnv{let mut env=TypeEnv::new();env.insert_param("props",crate::parser::parse_hierarchy_type(owner));env}
#[test]
fn closed_properties_schemas_use_declared_object_slots_and_nullable_string_results(){
    let facts=facts();let env=env("java.util.Properties");
    for (text,operation,arity) in [
        ("props.getProperty(\"k\")",NativePropertiesOperation::GetProperty,1),
        ("props.getProperty(\"k\", null)",NativePropertiesOperation::GetProperty,2),
        ("props.put(\"k\", \"v\")",NativePropertiesOperation::Put,2),
        ("props.setProperty(\"k\", \"v\")",NativePropertiesOperation::SetProperty,2),
        ("props.propertyNames()",NativePropertiesOperation::PropertyNames,0),
        ("props.get(\"k\")",NativePropertiesOperation::Get,1),
        ("props.size()",NativePropertiesOperation::Size,0),("props.clear()",NativePropertiesOperation::Clear,0),
    ] {
        let expr=crate::parser::parse_expr(text);let selected=select(&expr,&env,&facts).expect(text);
        assert_eq!(selected.operation,operation);assert_eq!(selected.argument_types().len(),arity);
        assert_eq!(selected.owner_type(),properties());assert!(selected.receiver.is_some());
        if matches!(operation,NativePropertiesOperation::GetProperty){
            assert_eq!(selected.return_type(),crate::types::nullable_java_type(JavaType::String));
            assert_eq!(selected.null_sensitive_arguments(),&[0]);
        }
        if matches!(operation,NativePropertiesOperation::Put|NativePropertiesOperation::Get){
            assert!(selected.argument_types().iter().all(|ty|ty==&object()));
            assert_eq!(selected.return_type(),crate::types::nullable_java_type(object()));
        }
        if matches!(operation,NativePropertiesOperation::PropertyNames){
            assert!(selected.possible_exceptions().contains(&"ClassCastException"));
            assert_eq!(selected.return_type(),JavaType::Named{name:"java.util.Enumeration".into(),args:vec![JavaType::Wildcard(None)]});
            assert_eq!(selected.erased_item_java_type(),Some(object()));
        }
    }
}
#[test]
fn nongeneric_constructors_allow_null_defaults_but_not_fabricated_map_parameters(){
    let facts=facts();let env=TypeEnv::new();
    for (text,operation) in [("new Properties()",NativePropertiesOperation::Constructor),("new java.util.Properties(null)",NativePropertiesOperation::ConstructorDefaults)]{
        let expr=crate::parser::parse_expr(text);let selected=select(&expr,&env,&facts).expect(text);
        assert_eq!(selected.operation,operation);assert_eq!(selected.return_type(),properties());
        assert!(selected.null_sensitive_arguments().is_empty());assert!(selected.possible_exceptions().is_empty());
        if operation==NativePropertiesOperation::ConstructorDefaults{assert_eq!(selected.argument_types(),vec![crate::types::nullable_java_type(properties())]);}
    }
    assert!(select(&crate::parser::parse_expr("new Properties<String,Object>()"),&env,&facts).is_none());
    assert!(select(&crate::parser::parse_expr("new foreign.Properties()"),&env,&facts).is_none());
    assert!(select(&crate::parser::parse_expr("new Properties(null,null)"),&env,&facts).is_none());
}
#[test]
fn exact_owner_and_selected_provider_precedence_are_not_leaf_or_map_guesses(){
    let facts=facts();let expr=crate::parser::parse_expr("props.getProperty(\"k\")");
    for owner in ["Properties","java.util.Properties"]{assert!(select(&expr,&env(owner),&facts).is_some());}
    for owner in ["foreign.Properties","Properties<String,Object>","java.util.Map<String,Object>"]{assert!(select(&expr,&env(owner),&facts).is_none());}
    let mut bound=env("Properties");bound.insert_type_param_declaration("Properties",None);assert!(select(&expr,&bound,&facts).is_none());
    let mut alias=env("Properties");alias.insert_static_type_alias("Properties","foreign.Properties");assert!(select(&expr,&alias,&facts).is_none());
    let mut local=env("Properties");local.note_local_type_prefix(&crate::parser::parse_java_source("class Properties {}").program.types[0]);assert!(select(&expr,&local,&facts).is_none());
    let parsed=crate::parser::parse_java_source("class Properties {String getProperty(String key){return key;} }");
    let source=crate::resolve::resolve_program(&parsed.program,parsed.diagnostics).facts;
    assert!(select(&expr,&env("Properties"),&source).is_none());
    // An unrelated SOURCE leaf must not steal an explicitly selected native QName.
    assert!(select(&expr,&env("java.util.Properties"),&source).is_some());
    let mut mapped=facts.clone();mapped.external_crate_type_mapping_facts.push(crate::facts::ExternalCrateTypeMappingFact{type_name:"java.util.Properties".into(),rust_type_name:"ProviderProperties".into(),reference_identity_method:None,provenance:FactProvenance::UserOverride});
    assert!(select(&expr,&env("Properties"),&mapped).is_none());
    let mut provider=facts.clone();provider.facade_abi_facts.push(crate::facts::FacadeAbiFact{
        key:crate::facts::CallableKey::method("java.util.Properties","getProperty",crate::facts::Staticness::Unknown,1),rust_path:"provider::property".into(),receiver:crate::facts::ReceiverAbi::BorrowedSelf,args:vec![crate::facts::FacadeSlot::Owned],return_slot:crate::facts::FacadeSlot::Owned,result:crate::facts::ResultAbi::Plain,borrow_source:None,borrowed_return_recovery:None,provenance:FactProvenance::UserOverride});
    assert!(select(&expr,&env("Properties"),&provider).is_none());
}
#[test]
fn inherited_hashtable_receipt_requires_exact_owner_formals_and_instance_selection(){
    let facts=facts();let env=env("java.util.Properties");let mut expr=crate::parser::parse_expr("props.get(\"k\")");
    let Expr::Call{resolved,..}=&mut expr else{panic!()};
    *resolved=Some(crate::java_ir::ResolvedCall{invocation:None,declaring_type:"java.util.Hashtable".into(),rust_name:"get".into(),kind:CallKind::Instance,type_args:vec![],return_type:object(),arg_target_types:vec![object()],arg_coercions:vec![]});
    assert!(select(&expr,&env,&facts).is_some());
    if let Expr::Call{resolved:Some(call),..}=&mut expr{call.declaring_type="foreign.Hashtable".into();}
    assert!(select(&expr,&env,&facts).is_none());
    if let Expr::Call{resolved:Some(call),..}=&mut expr{call.declaring_type="java.util.Hashtable".into();call.arg_target_types=vec![JavaType::String];}
    assert!(select(&expr,&env,&facts).is_none());
}
