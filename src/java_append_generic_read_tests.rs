use super::*;
use crate::java_ir::{CallKind, ResolvedCall};

fn env() -> TypeEnv {
    let mut env=TypeEnv::new();
    env.insert_param("builder",crate::parser::parse_hierarchy_type("java.lang.StringBuilder"));
    env
}
#[test]
fn existential_reads_select_object_without_changing_sequence_or_array_overloads() {
    let facts=crate::stdlib::rust_stdlib_signature_facts();
    let mut types=env();
    let expression=crate::parser::parse_expr("builder.append(value)");
    for (ty,expected) in [("?",true),("? super String",true),("? extends Object",true),("? extends String",false),("? extends CharSequence",false),("String",false),("char[]",false),("int",false)] {
        types.insert_param("value",crate::parser::parse_hierarchy_type(ty));
        assert_eq!(plan_object_append(&expression,&types,&facts).is_some(),expected,"{ty}");
    }
    types.insert_param("items",crate::parser::parse_hierarchy_type("Iterator<?>"));
    assert!(plan_object_append(&crate::parser::parse_expr("builder.append(items.next())"),&types,&facts).is_some());
}
#[test]
fn source_foreign_binder_backend_and_selected_providers_keep_append_authority() {
    let facts=crate::stdlib::rust_stdlib_signature_facts();
    let expression=crate::parser::parse_expr("builder.append(value)");
    let mut types=env();types.insert_param("value",JavaType::Wildcard(None));
    let mut foreign=types.clone();foreign.insert_static_type_alias("java.lang.StringBuilder","foreign.StringBuilder");
    assert!(plan_object_append(&expression,&foreign,&facts).is_none());
    let mut binder=types.clone();binder.insert_type_param_declaration("java.lang.StringBuilder",None);
    assert!(plan_object_append(&expression,&binder,&facts).is_none());
    let mut mapped=facts.clone();mapped.external_crate_type_mapping_facts.push(crate::facts::ExternalCrateTypeMappingFact {
        type_name:"java.lang.StringBuilder".into(),rust_type_name:"MyBuilder".into(),reference_identity_method:None,provenance:crate::facts::FactProvenance::UserOverride,
    });
    assert!(plan_object_append(&expression,&types,&mapped).is_none());
    let mut provider=facts.clone();provider.facade_abi_facts.push(crate::facts::FacadeAbiFact {
        key:crate::facts::CallableKey::method("java.lang.StringBuilder","append",crate::facts::Staticness::Unknown,1),
        rust_path:"provider::append".into(),receiver:crate::facts::ReceiverAbi::BorrowedSelf,args:vec![crate::facts::FacadeSlot::Owned],
        return_slot:crate::facts::FacadeSlot::Owned,result:crate::facts::ResultAbi::Plain,borrow_source:None,borrowed_return_recovery:None,
        provenance:crate::facts::FactProvenance::UserOverride,
    });
    assert!(plan_object_append(&expression,&types,&provider).is_none());
    let parsed=crate::parser::parse_java_source("class StringBuilder { StringBuilder append(Object item){return this;} }");
    let source=crate::resolve::resolve_program(&parsed.program,parsed.diagnostics).facts;
    let mut local=types.clone();local.insert_param("builder",crate::parser::parse_hierarchy_type("StringBuilder"));
    assert!(plan_object_append(&expression,&local,&source).is_none());
}
#[test]
fn published_object_formal_is_checked_before_native_interception() {
    let facts=crate::stdlib::rust_stdlib_signature_facts();let mut types=env();types.insert_param("value",JavaType::Wildcard(None));
    let mut expression=crate::parser::parse_expr("builder.append(value)");
    let Expr::Call{resolved,..}=&mut expression else{panic!()};
    *resolved=Some(ResolvedCall{invocation:None,declaring_type:"java.lang.StringBuilder".into(),rust_name:"append".into(),kind:CallKind::Instance,type_args:vec![],return_type:crate::parser::parse_hierarchy_type("StringBuilder"),arg_target_types:vec![crate::parser::parse_hierarchy_type("java.lang.Object")],arg_coercions:vec![]});
    assert!(plan_object_append(&expression,&types,&facts).is_some());
    if let Expr::Call{resolved:Some(call),..}=&mut expression{call.arg_target_types=vec![JavaType::String];}
    assert!(plan_object_append(&expression,&types,&facts).is_none());
    if let Expr::Call{resolved:Some(call),..}=&mut expression{call.arg_target_types=vec![crate::parser::parse_hierarchy_type("java.lang.Object")];call.declaring_type="foreign.StringBuilder".into();}
    assert!(plan_object_append(&expression,&types,&facts).is_none());
}
