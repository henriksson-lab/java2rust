use super::*;
const SOURCE:&str=r#"
interface Action<V>{V apply(String text);}
interface Overloads extends Action<String>{boolean equals(String text);String toString(int x);int hashCode(int x);}
interface Declared{boolean equals(java.lang.Object other);String toString();int hashCode();}
interface UserShadow {boolean equals(Object other);}
interface Defaults {default int code(){return this.hashCode();}}
class Object {}
class Class {}
class FieldCalls {Action<String> Action;int code(){return Action.hashCode();}}
class Calls {
 static java.lang.Class<?> type(Action<String> value){return value.getClass();}
 static String text(Action<String> value){return value.toString();}
 static int hash(Action<String> value){return value.hashCode();}
 static boolean same(Action<String> value,java.lang.Object other){return value.equals(other);}
 static boolean stringOverload(Overloads value){return value.equals("typed");}
 static boolean objectOverload(Overloads value,java.lang.Object other){return value.equals(other);}
 static String textOverload(Overloads value){return value.toString(1);}
 static int hashOverload(Overloads value){return value.hashCode(1);}
 static boolean redeclared(Declared value,java.lang.Object other){return value.equals(other);}
 static boolean sourceObjectOverload(UserShadow value,Object other){return value.equals(other);}
 static boolean nativeObjectOverload(UserShadow value,java.lang.Object other){return value.equals(other);}
 static <T extends Action<String>> int bounded(T value){return value.hashCode();}
}
"#;
fn resolved(configure:impl FnOnce(&mut FactSet))->ResolvedProgram {
 let mut parsed=crate::parser::parse_java_source(SOURCE);assert!(!parsed.diagnostics.has_errors());
 let census=crate::original_string_type_binding::bind_raw_units_with_receipt(&mut[(&mut parsed.program,SOURCE)]).unwrap();
 assert!(crate::prepare_program_after_parse(&mut parsed.program,SOURCE).is_empty());
 crate::qualify_duplicate_program_type_names(&mut[&mut parsed.program]);
 let binders=crate::scoped_type_parameters::BinderCatalog::collect(&mut parsed.program);assert!(binders.normalize(&mut parsed.program).is_empty());
 normalize_native_optional_units(&mut[&mut parsed.program]);
 let prepared=census.seal_prepared(&parsed.program,&[&parsed.program],crate::original_string_type_binding::PreparedNamespaceMerge::PrimaryInput).unwrap();
 let symbols=source_symbols_from_prepared_original_types(&parsed.program,prepared).unwrap();
 let mut facts=crate::stdlib::rust_stdlib_signature_facts();configure(&mut facts);
 resolve_prepared_program_with_source_symbols_and_facts(&parsed.program,parsed.diagnostics,&symbols,&facts)
}
fn method<'a>(program:&'a Program,owner:&str,name:&str)->&'a MethodDecl{
 program.types.iter().find(|ty|ty.name==owner).unwrap().members.iter().find_map(|member|match member{Member::Method(method)if method.name==name=>Some(method),_=>None}).unwrap()
}
fn returned_call(method:&MethodDecl)->Option<&ResolvedCall>{
 match method.body.as_ref()?.statements.first()?{Stmt::Return(Some(Expr::Call{resolved,..}))=>resolved.as_ref(),_=>None}
}
#[test]
fn actual_source_interface_object_members_use_fqn_native_owner_and_consistent_invocation(){
 let result=resolved(|_|{});assert!(!result.diagnostics.has_errors(),"{:?}",result.diagnostics);
 for(name,java,rust)in[("type","getClass","get_class"),("text","toString","to_string"),("hash","hashCode","hash_code"),("same","equals","equals"),("bounded","hashCode","hash_code")]{
  let call=returned_call(method(&result.program,"Calls",name)).expect(name);
  assert_eq!(call.declaring_type,"java.lang.Object","{name}: {call:?}");assert_eq!(call.rust_name,rust);
  assert!(call.invocation_is_consistent(),"{name}: {call:?}");
  let receipt=call.invocation.as_ref().unwrap();assert_eq!(receipt.declaration.java_name,java);assert_eq!(receipt.declaration.declaring_type,"java.lang.Object");assert_eq!(call.kind,CallKind::Instance);
 }
 let get_class=returned_call(method(&result.program,"Calls","type")).unwrap();
 assert_eq!(get_class.return_type,JavaType::Named{name:"java.lang.Class".into(),args:vec![JavaType::Wildcard(Some(WildcardBound::Extends(Box::new(JavaType::Named{name:"Action".into(),args:vec![]}))))]});
 let equals=returned_call(method(&result.program,"Calls","same")).unwrap();
 assert_eq!(equals.arg_target_types,vec![JavaType::Named{name:"java.lang.Object".into(),args:vec![]}]);
 assert_eq!(equals.return_type,JavaType::Primitive(PrimitiveType::Boolean));
 assert_eq!(returned_call(method(&result.program,"Calls","text")).unwrap().return_type,JavaType::String);
}
#[test]
fn source_object_overloads_redeclarations_and_explicit_this_keep_java_selection_precedence(){
 let result=resolved(|_|{});assert!(!result.diagnostics.has_errors(),"{:?}",result.diagnostics);
 for(name,owner)in[("stringOverload","Overloads"),("objectOverload","java.lang.Object"),("textOverload","Overloads"),("hashOverload","Overloads"),("redeclared","Declared"),("sourceObjectOverload","UserShadow"),("nativeObjectOverload","java.lang.Object")]{
  let call=returned_call(method(&result.program,"Calls",name)).expect(name);assert_eq!(call.declaring_type,owner,"{name}: {call:?}");assert!(call.invocation_is_consistent());
 }
 for owner in ["Defaults","FieldCalls"]{
  let call=returned_call(method(&result.program,owner,"code")).unwrap();assert_eq!(call.declaring_type,"java.lang.Object");assert!(call.invocation_is_consistent(),"{owner}: {call:?}");
 }
}
#[test]
fn selected_object_backend_and_method_providers_do_not_receive_default_native_permission(){
 for owner in ["Action","java.lang.Object"]{
  let result=resolved(|facts|facts.external_crate_type_mapping_facts.push(crate::facts::ExternalCrateTypeMappingFact{
   type_name:owner.into(),rust_type_name:"SameRustSpelling".into(),reference_identity_method:None,provenance:FactProvenance::UserOverride}));
  for name in ["type","text","hash","same"]{assert!(returned_call(method(&result.program,"Calls",name)).is_none(),"{owner}/{name}");}
 }
 let result=resolved(|facts|facts.external_rust_result_facts.push(crate::facts::ExternalRustResultFact{
  method_name:"hashCode".into(),receiver_type:Some("Action".into()),arg_count:Some(0),returns_result:false,provenance:FactProvenance::UserOverride}));
 assert!(returned_call(method(&result.program,"Calls","hash")).is_none());
}
#[test]
fn type_receiver_and_bare_binder_cannot_borrow_an_interface_value_contract(){
 let parsed=crate::parser::parse_java_source("interface Action<V>{V apply(String text);} class Cases{} ");
 let symbols=ProgramSymbols::from_program(&parsed.program);let methods=symbols.methods_for_hierarchy("Action");let facts=crate::stdlib::rust_stdlib_signature_facts();
 let mut env=TypeEnv::new();
 assert!(source_interface_object_members("hashCode",&[],&methods,None,&symbols,&env,&facts).is_empty(),"TYPE/no VALUE receiver");
 // Bind the same written name to a method type variable instead of the actual
 // SOURCE interface. This is not a source object operation receipt.
 env.insert_type_param_declaration("Action",None);
 assert!(source_interface_object_members("hashCode",&[],&methods,Some(&JavaType::Named{name:"Action".into(),args:vec![]}),&symbols,&env,&facts).is_empty());
}
#[test]
fn source_interface_bound_and_unbound_object_method_references_share_typed_member_selection(){
 let result=resolved(|_|{});assert!(!result.diagnostics.has_errors(),"{:?}",result.diagnostics);
 let symbols=source_symbols_from_program(&result.program);let facts=crate::stdlib::rust_stdlib_signature_facts();
 let actual=JavaType::Named{name:"Action".into(),args:vec![JavaType::String]};
 let mut env=TypeEnv::new();env.insert_local("action",actual.clone());
 let bound=resolve_source_method_reference_with_input_types("action","hashCode",&[],"Calls",&symbols,&env,&facts).unwrap();
 let unbound=resolve_source_method_reference_with_input_types("Action","hashCode",&[actual],"Calls",&symbols,&env,&facts).unwrap();
 for call in [bound,unbound]{assert_eq!(call.declaring_type,"java.lang.Object");assert_eq!(call.rust_name,"hash_code");assert!(call.invocation_is_consistent(),"{call:?}");}
}
