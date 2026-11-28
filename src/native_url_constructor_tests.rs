use super::*;
use crate::facts::{CallableKey,ExternalConstructorFact,ExternalConstructorRustResultFact,FacadeAbiFact,Staticness};
use crate::java_ir::{Param,ResolvedConstructor};
fn ty(name:&str)->JavaType {crate::parser::parse_hierarchy_type(name)}
fn expr(owner:&str)->Expr {crate::parser::parse_expr(&format!("new {owner}(\"http://example.invalid/\")"))}
fn facts()->FactSet {
    let mut f=crate::stdlib::rust_stdlib_signature_facts();f.java_string_identity_representation=true;
    f.native_process_launch_profile=Some(crate::facts::NativeProcessLaunchProfile::LinuxGnu64Utf8Classpath);
    f.external_constructor_facts.retain(|r|!owns(&r.type_name));
    f.external_constructor_rust_result_facts.retain(|r|!owns(&r.type_name));
    f.facade_abi_facts.retain(|r|!owns(r.key.owner_type())||r.key.member_name()!="getFile");
    for owner in ["URL","java.net.URL"] {
        f.external_constructor_facts.push(ExternalConstructorFact {type_name:owner.into(),arg_types:vec![JavaType::String],provenance:FactProvenance::BuiltinExternalModel});
        f.external_constructor_rust_result_facts.push(ExternalConstructorRustResultFact {type_name:owner.into(),arg_count:1,returns_result:true,provenance:FactProvenance::BuiltinExternalModel});
        f.facade_abi_facts.push(FacadeAbiFact {key:CallableKey::method(owner,"getFile",Staticness::Unknown,0),rust_path:"JavaNetURL::get_file".into(),receiver:ReceiverAbi::BorrowedSelf,args:vec![],return_slot:FacadeSlot::Owned,result:ResultAbi::Plain,borrow_source:None,borrowed_return_recovery:None,provenance:FactProvenance::BuiltinExternalModel});
    }
    crate::native_url_original_provider::install_profile_abis(&mut f);
    f
}
fn resolved()->ResolvedConstructor {
    ResolvedConstructor {invocation:None,declaring_type:"java.net.URL".into(),rust_name:"new".into(),constructed_type:ty("java.net.URL"),params:vec![Param {name:"spec".into(),source_name:"spec".into(),ty:JavaType::String,is_varargs:false,binding:None}],arg_coercions:vec![]}
}
#[test]
fn native_url_constructor_requires_exact_positive_descriptor_result_and_backend() {
    let f=facts();let env=TypeEnv::default();
    for owner in ["URL","java.net.URL"] {assert_eq!(selected(&expr(owner),&env,&f).unwrap().physical_owner(),"JavaNetURL");}
    assert!(selected(&expr("URL"),&env,&FactSet::default()).is_none());
    for family in 0..3 {
        let mut absent=f.clone();
        match family {0=>absent.external_constructor_facts.clear(),1=>absent.external_constructor_rust_result_facts.clear(),_=>absent.facade_abi_facts.clear()}
        assert!(selected(&expr("URL"),&env,&absent).is_none());
    }
    for axis in 0..7 {
        let mut changed=f.clone();
        let abi=changed.facade_abi_facts.iter_mut().rev().find(|row|row.key.owner_type()=="java.net.URL"&&row.key.member_name()=="getFile").unwrap();
        match axis {
            0=>changed.external_constructor_facts.last_mut().unwrap().arg_types=vec![ty("Object")],
            1=>changed.external_constructor_rust_result_facts.last_mut().unwrap().returns_result=false,
            2=>abi.rust_path="URL::get_file".into(),
            3=>abi.receiver=ReceiverAbi::OwnedSelf,
            4=>abi.result=ResultAbi::ResultWrapped,
            5=>abi.return_slot=FacadeSlot::Borrowed,
            _=>abi.provenance=FactProvenance::UserOverride,
        }
        assert!(selected(&expr("URL"),&env,&changed).is_none(),"axis {axis}");
    }
}
#[test]
fn source_url_foreign_leaves_and_lexical_binders_do_not_gain_native_constructor() {
    let f=facts();
    for owner in ["q.URL","Outer.URL","JavaNetURL"] {assert!(selected(&expr(owner),&TypeEnv::default(),&f).is_none(),"{owner}");}
    let mut env=TypeEnv::default();env.insert_static_type_alias("URL","q.URL");
    assert!(selected(&expr("URL"),&env,&f).is_none());
    for binder in ["URL","java"] {
        let mut env=TypeEnv::default();env.insert_type_param_declaration(binder,None);
        assert!(selected(&expr(if binder=="URL"{"URL"}else{"java.net.URL"}),&env,&f).is_none());
    }
    let parsed=crate::parser::parse_java_source("class URL{URL(String value){}}");
    let mut shadow=f.clone();shadow.extend_from(crate::resolve::declaration_facts_from_program(&parsed.program));
    assert!(selected(&expr("URL"),&TypeEnv::default(),&shadow).is_none());
    assert!(selected(&expr("java.net.URL"),&TypeEnv::default(),&shadow).is_some(),"qualified native owner survives SOURCE short peer");
    let mut local=TypeEnv::default();local.note_local_type_prefix(&parsed.program.types[0]);
    assert!(selected(&expr("URL"),&local,&f).is_none());
    let mut foreign=f.clone();foreign.external_constructor_facts.push(ExternalConstructorFact {type_name:"q.URL".into(),arg_types:vec![ty("Object")],provenance:FactProvenance::UserOverride});
    assert!(selected(&expr("java.net.URL"),&TypeEnv::default(),&foreign).is_some(),"foreign leaf facts do not replace native namespace");
}
#[test]
fn resolved_url_constructor_requires_native_string_formal_and_constructed_owner() {
    let f=facts();let mut env=TypeEnv::default();env.insert_local("spec",crate::types::nullable_java_type(JavaType::String));
    let mut e=crate::parser::parse_expr("new java.net.URL(spec)");
    let Expr::New{resolved:call,..}=&mut e else{panic!("new")};*call=Some(resolved());
    assert!(selected(&e,&env,&f).is_some());
    for axis in 0..5 {
        let mut bad=e.clone();let Expr::New{resolved:Some(call),..}=&mut bad else{panic!("resolved")};
        match axis {0=>call.declaring_type="q.URL".into(),1=>call.constructed_type=ty("q.URL"),2=>call.params[0].ty=ty("Object"),3=>call.params[0].is_varargs=true,_=>call.params.clear()}
        assert!(selected(&bad,&env,&f).is_none(),"axis{axis}");
    }
    for source in ["new java.net.URL(1)","new java.net.URL(new Object())","new java.net.URL(\"x\",\"y\")","new java.net.URL(\"x\") {}"] {
        assert!(selected(&crate::parser::parse_expr(source),&env,&f).is_none(),"{source}");
    }
}
#[test]
fn exact_replacement_constructor_and_same_rust_name_never_borrow_native_authority() {
    let f=facts();let env=TypeEnv::default();
    for axis in 0..4 {
        let mut replaced=f.clone();
        match axis {
            0=>replaced.external_constructor_facts.push(ExternalConstructorFact {type_name:"java.net.URL".into(),arg_types:vec![JavaType::String],provenance:FactProvenance::UserOverride}),
            1=>replaced.external_constructor_rust_result_facts.push(ExternalConstructorRustResultFact {type_name:"URL".into(),arg_count:1,returns_result:true,provenance:FactProvenance::UserOverride}),
            2=>replaced.external_crate_type_mapping_facts.push(crate::facts::ExternalCrateTypeMappingFact {type_name:"java.net.URL".into(),rust_type_name:"JavaNetURL".into(),reference_identity_method:None,provenance:FactProvenance::UserOverride}),
            _=>replaced.external_crate_constructor_mapping_facts.push(crate::facts::ExternalCrateConstructorMappingFact {pack_name:None,type_name:"URL".into(),arg_count:1,rust_type_name:Some("JavaNetURL".into()),rust_name:"new_result".into(),provenance:FactProvenance::UserOverride}),
        }
        assert!(selected(&expr("java.net.URL"),&env,&replaced).is_none(),"axis{axis}");
    }
}
#[test]
fn named_string_argument_replays_lexical_type_authority_but_intrinsic_strings_do_not() {
    let f=facts();let e=crate::parser::parse_expr("new URL(spec)");
    let mut short=TypeEnv::default();short.insert_type_param_declaration("String",None);
    let named_string=JavaType::Named {name:"String".into(),args:vec![]};
    short.insert_local("spec",named_string.clone());
    assert_eq!(short.local_type("spec"),Some(&named_string));
    assert_eq!(crate::types::infer_expr_type(&crate::parser::parse_expr("spec"),&short),named_string);
    assert!(selected(&e,&short,&f).is_none(),"a String type parameter is not native text");
    assert!(selected(&expr("URL"),&short,&f).is_some(),"literal remains an intrinsic Java String");
    short.insert_local("spec",ty("java.lang.String"));
    assert!(selected(&e,&short,&f).is_some(),"unrelated String binder cannot shadow explicit native FQN");
    let parsed=crate::parser::parse_java_source("class String{}");
    let mut source=f.clone();source.extend_from(crate::resolve::declaration_facts_from_program(&parsed.program));
    let mut env=TypeEnv::default();env.insert_local("spec",JavaType::Named {name:"String".into(),args:vec![]});
    assert!(selected(&e,&env,&source).is_none(),"SOURCE String is its own owner");
    assert!(selected(&expr("URL"),&env,&source).is_some(),"SOURCE String does not replace literal text");
    env.insert_local("spec",ty("java.lang.String"));
    assert!(selected(&e,&env,&source).is_some(),"SOURCE short peer leaves explicit native String intact");
    env.insert_type_param_declaration("java",None);
    assert!(selected(&e,&env,&f).is_some(),"semantic value type is not rebound by caller prefix binder");
    assert!(selected(&expr("URL"),&env,&f).is_some(),"intrinsic literal needs no lexical java prefix");
}
#[test]
fn informational_constructor_rows_neither_supply_nor_replace_positive_builtin_authority() {
    let base=facts();let env=TypeEnv::default();
    for descriptor in [JavaType::String,ty("Object")] {
        let row=ExternalConstructorFact {type_name:"java.net.URL".into(),arg_types:vec![descriptor],provenance:FactProvenance::ConservativeFallback};
        let mut with=base.clone();with.external_constructor_facts.push(row.clone());
        assert!(selected(&expr("URL"),&env,&with).is_some(),"informational fallback is not a backend replacement");
        with.external_constructor_facts.retain(|r|r.provenance!=FactProvenance::BuiltinExternalModel);
        assert!(selected(&expr("URL"),&env,&with).is_none(),"fallback is not positive constructor authority");
        let mut replaced=base.clone();replaced.external_constructor_facts.push(ExternalConstructorFact {provenance:FactProvenance::UserOverride,..row});
        assert!(selected(&expr("URL"),&env,&replaced).is_none(),"explicit replacement owns its constructor");
    }
}
#[test]
fn imported_url_semantic_descriptors_survive_unrelated_java_prefix_binder() {
    // Valid original Java: import java.net.URL; class C<java> {
    // URL make() throws Exception {return new URL("http://example.invalid/");}}
    let f=facts();let mut env=TypeEnv::default();
    env.insert_static_type_alias("URL","java.net.URL");
    env.insert_type_param_declaration("java",None);
    let mut e=expr("URL");let Expr::New{resolved:call,..}=&mut e else{panic!("new")};
    let mut descriptor=resolved();descriptor.params[0].ty=ty("java.lang.String");*call=Some(descriptor);
    assert!(selected(&e,&env,&f).is_some(),"resolved native owner/formal are not caller-written java prefixes");
    assert!(selected(&expr("java.net.URL"),&env,&f).is_none(),"source-written qualified name is blocked by java binder");
}
fn raw_returned_new(program:&crate::java_ir::Program)->Expr {
    program.types.iter().flat_map(|t|t.members.iter()).find_map(|member|{
        let crate::java_ir::Member::Method(method)=member else{return None;};
        if method.name!="make" {return None;}
        let crate::java_ir::Stmt::Return(Some(expr))=method.body.as_ref()?.statements.first()? else{return None;};
        Some(expr.clone())
    }).expect("actual make return constructor")
}
fn bind_original_url_unit(source:&str)->crate::java_ir::Program {
    use crate::original_java_authority::{VerifiedOriginalEnvironment,OwnedOriginalAnalysisRequest,OriginalEncoding,OriginalTypeUnitRole};
    use crate::original_string_type_binding::OriginalTypeContextBinding;
    let mut parsed=crate::parser::parse_java_source(source);
    assert!(!parsed.diagnostics.has_errors(),"{:?}",parsed.diagnostics);
    let root=std::env::temp_dir().join(format!("native-url-original-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir(&root).unwrap();let path=root.join("P.java");std::fs::write(&path,source).unwrap();
    let original=std::sync::Arc::new(VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest {
        jdk_home:"/usr/lib/jvm/java-19-openjdk-amd64".into(),source_files:vec![path.clone()],encoding:OriginalEncoding::Utf8,workspace:root.join("analysis"),
    }).unwrap());
    let context=original.type_selection_context(&[(path.clone(),OriginalTypeUnitRole::Primary,&parsed)]).unwrap();
    let identities=[(Some(path.as_path()),OriginalTypeUnitRole::Primary)];
    crate::original_string_type_binding::bind_raw_units_with_receipt_and_original_type_context(
        &mut[(&mut parsed.program,source)],Some(OriginalTypeContextBinding {context:&context,units:&identities})).unwrap();
    let program=parsed.program;std::fs::remove_dir_all(root).unwrap();program
}
#[test]
fn raw_original_url_binding_retains_written_import_for_prefix_guard() {
    let source="import java.net.URL; class P<java>{URL make()throws Exception{return new URL(\"http://example.invalid/\");}}";
    let bound=bind_original_url_unit(source);let expr=raw_returned_new(&bound);
    let Expr::New{origin,ty:current,..}=&expr else{panic!("new")};
    assert_eq!(current,&ty("java.net.URL"),"actual raw TYPE normalization");
    assert_eq!(origin.original_written_type(),Some(&ty("URL")),"immutable written syntax");
    let mut env=TypeEnv::default();env.insert_static_type_alias("URL","java.net.URL");env.insert_type_param_declaration("java",None);
    assert!(selected(&expr,&env,&facts()).is_some(),"imported native owner survives normalization");
    let invalid="import java.net.URL; class P<java>{URL make()throws Exception{return new java.net.URL(\"http://example.invalid/\");}}";
    let mut parsed=crate::parser::parse_java_source(invalid);
    let binding=crate::original_string_type_binding::bind_raw_units_with_receipt(&mut[(&mut parsed.program,invalid)]);
    assert!(binding.is_err()||selected(&raw_returned_new(&parsed.program),&env,&facts()).is_none(),"written qualified prefix must remain rejected/Pending");
}
#[test]
fn outer_field_string_type_survives_method_prefix_binder() {
    let source="import java.net.URL; class P{java.lang.String spec; <java> URL make()throws Exception{return new URL(spec);}}";
    let bound=bind_original_url_unit(source);let expr=raw_returned_new(&bound);
    let field=bound.types[0].members.iter().find_map(|member|if let crate::java_ir::Member::Field(field)=member{Some(field)}else{None}).unwrap();
    let mut env=TypeEnv::default();env.insert_static_type_alias("URL","java.net.URL");env.insert_type_param_declaration("java",None);env.insert_field("spec",field.ty.clone());
    assert!(selected(&expr,&env,&facts()).is_some(),"field's earlier semantic String owner is retained: {field:?}");
}
#[test]
fn synthetic_constructor_without_written_origin_keeps_lexical_guard() {
    let mut e=expr("java.net.URL");let Expr::New{origin,..}=&mut e else{panic!("new")};*origin=crate::original_java_authority::NewExprOrigin::default();
    let mut env=TypeEnv::default();env.insert_type_param_declaration("java",None);
    assert!(selected(&e,&env,&facts()).is_none(),"synthetic FQN gains no prefix waiver");
}

#[test]
fn native_url_null_and_unsupported_overload_are_profile_scoped() {
    let f=facts();let env=TypeEnv::default();
    let null=crate::parser::parse_expr("new java.net.URL(null)");
    assert!(selected(&null,&env,&f).is_some());
    assert!(unsupported_overload(&null,&env,&f).is_none());
    let other=crate::parser::parse_expr("new java.net.URL(\"http\", \"host\", \"/\")");
    assert!(selected(&other,&env,&f).is_none());
    assert!(unsupported_overload(&other,&env,&f).is_some());
    let mut absent=f.clone();absent.native_process_launch_profile=None;
    assert!(unsupported_overload(&other,&env,&absent).is_none());
    let parsed=crate::parser::parse_java_source("class URL{URL(String a,String b,String c){}}");
    let mut source=f.clone();source.extend_from(crate::resolve::declaration_facts_from_program(&parsed.program));
    let other=crate::parser::parse_expr("new URL(\"a\", \"b\", \"c\")");
    assert!(unsupported_overload(&other,&env,&source).is_none());
}
