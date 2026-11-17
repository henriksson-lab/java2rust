use super::*;
use crate::{facts::FactSet,representation::RepresentationPlan,signature::*,slot_shape::*};
const SOURCE:&str=r#"
interface Producer<T,E extends Throwable>{T apply(java.lang.String text)throws E;}
class Forwarding {
 static class Token{int value;}
 static class Stateful implements Producer<Token,RuntimeException>{public Token apply(java.lang.String text){return new Token();}}
 static <T> T get(java.util.function.Supplier<T> fallback){return fallback==null?null:fallback.get();}
 static <T> Producer<T,?> lookup(java.lang.Class<T> token){return null;}
 static <T> T read(Producer<T,?> producer,java.util.function.Supplier<T> fallback)throws Throwable{
  final T value=producer.apply("value");return value==null?get(fallback):value;
 }
 static <T> T forward(Producer<T,?> producer,java.util.function.Supplier<T> fallback)throws Throwable{return read(producer,fallback);}
 static Object objectUse(Producer<Token,?> producer,java.util.function.Supplier<Token> fallback)throws Throwable{
  Object result=read(producer,fallback);Object alias=result;return alias;
 }
 static Object competing(Producer<Token,?> producer,java.util.function.Supplier<Token> fallback,Object other,boolean change)throws Throwable{
  Object mixed=read(producer,fallback);if(change)mixed=other;return mixed;
 }
 static <T> T lazy(Producer<T,?> producer,T fallback)throws Throwable{return read(producer,()->fallback);}
 static <T> T lazyAlias(Producer<T,?> producer,T fallback)throws Throwable{return lazy(producer,fallback);}
 static Object callbackAliases(Producer<Token,?> producer)throws Throwable{
  java.util.function.Supplier<Token> local=()->new Token();
  java.util.function.Supplier<Token> alias=local;
  Object result=read(producer,alias);return result;
 }
 static class Wrong implements Producer<java.lang.Object,RuntimeException>{
  final java.lang.String value="owned";
  public java.lang.Object apply(java.lang.String text){return text==null?null:value;}
 }
 static class Opaque implements Producer<java.lang.Object,RuntimeException>{
  public java.lang.Object apply(java.lang.String text){return foreign();}
  static native java.lang.Object foreign();
 }
 static <Unused,Used> Used untouched(Used value){return value;}
 static <T extends Number> T bounded(java.util.function.Supplier<T> fallback){return fallback.get();}
 static <T,U extends T> T dependent(java.util.function.Supplier<T> fallback){return fallback.get();}
 static <T> java.util.List<T> container(java.util.function.Supplier<T> fallback){return null;}
}
"#;
fn solved(configure:impl FnOnce(&mut FactSet))->(Program,SignaturePlan,RepresentationPlan,FactSet){
 let mut parsed=crate::parser::parse_java_source(SOURCE);assert!(!parsed.diagnostics.has_errors());
 static NEXT:std::sync::atomic::AtomicU64=std::sync::atomic::AtomicU64::new(1);
 let folder=std::env::temp_dir().join(format!("j2r-erased-forwarding-{}-{}",std::process::id(),NEXT.fetch_add(1,std::sync::atomic::Ordering::Relaxed)));
 std::fs::create_dir_all(&folder).unwrap();let file=folder.join("Forwarding.java");std::fs::write(&file,SOURCE).unwrap();
 let environment=std::sync::Arc::new(crate::original_java_authority::VerifiedOriginalEnvironment::analyze(&crate::original_java_authority::OwnedOriginalAnalysisRequest{
  jdk_home:"/usr/lib/jvm/java-19-openjdk-amd64".into(),source_files:vec![file.clone()],encoding:crate::original_java_authority::OriginalEncoding::Utf8,workspace:folder.join("analysis"),
 }).unwrap());
 let raw_context=environment.raw_collection_context(&[(file,&parsed)]).unwrap();
 let census=crate::original_string_type_binding::bind_raw_units_with_receipt(&mut[(&mut parsed.program,SOURCE)]).unwrap();
 assert!(crate::prepare_program_after_parse(&mut parsed.program,SOURCE).is_empty());
 crate::qualify_duplicate_program_type_names(&mut[&mut parsed.program]);
 let binders=crate::scoped_type_parameters::BinderCatalog::collect(&mut parsed.program);assert!(binders.normalize(&mut parsed.program).is_empty());
 crate::resolve::normalize_native_optional_units(&mut[&mut parsed.program]);
 let prepared=census.seal_prepared(&parsed.program,&[&parsed.program],crate::original_string_type_binding::PreparedNamespaceMerge::PrimaryInput).unwrap();
 let symbols=crate::resolve::source_symbols_from_prepared_original_types(&parsed.program,prepared).unwrap();
 let mut external=crate::effective_external_facts_with_stdlib(&FactSet::default(),None);external.original_raw_collection_context=Some(raw_context);configure(&mut external);
 let resolved=crate::resolve::resolve_prepared_program_with_source_symbols_and_facts(&parsed.program,parsed.diagnostics,&symbols,&external);
 assert!(!resolved.diagnostics.has_errors(),"{:?}",resolved.diagnostics);
 let mut semantic=crate::semantic_analysis::analyze_program_with_config(&resolved.program,&resolved.facts,&external,crate::semantic_analysis_config_from_facts(&external));
 semantic.facts.storage_strategies=crate::storage_strategy::plan_storage_strategies_from_facts(&resolved.program,&semantic.usage,&resolved.facts);
 let lease=symbols.current_prepared_source_aliases(&resolved.program).unwrap();
 let mut reps=crate::representation::plan_representations_with_prepared_source_aliases(&resolved.program,&semantic.facts,Some(&lease));
 let plan=solve_signatures_and_provider_storage(&resolved.program,&mut reps,&semantic.usage,&mut semantic.facts,&resolved.program,None).into_parts().0;
 let _=std::fs::remove_dir_all(folder);
 (resolved.program,plan,reps,semantic.facts)
}
fn owner<'a>(p:&'a Program,name:&str)->&'a TypeDecl{p.types.iter().find(|t|t.name==name).unwrap()}
fn method<'a>(ty:&'a TypeDecl,name:&str)->&'a MethodDecl{ty.members.iter().find_map(|m|match m{Member::Method(m)if m.name==name=>Some(m),_=>None}).unwrap()}
fn canonical(shape:&RustSlotShape,facts:&FactSet)->bool{crate::erased_reference_storage::canonical_header_slot(shape,facts)}
#[test]
fn authentic_sam_return_is_erased_but_concrete_source_method_stays_typed(){
 let(p,s,reps,facts)=solved(|_|{});let producer=owner(&p,"Producer");let apply=method(producer,"apply");
 assert!(reps.source_producer_declaration(producer,&p,&facts).is_some());
 let shape=s.method_return_shape(producer,apply).unwrap();
 assert!(canonical(&shape,&facts),"{shape:?}");
 assert_eq!(crate::types::without_nullable(shape.nominal_java_type()),&JavaType::Named{name:"T".into(),args:vec![]});
 assert_eq!(s.interface_return_shape(producer,apply).unwrap().as_ref(),Some(&shape));
 let flow=owner(&p,"Forwarding");let concrete=flow.members.iter().find_map(|m|match m{Member::Type(t)if t.name.ends_with("Stateful")=>Some(t),_=>None}).unwrap();
 let actual=s.method_return_shape(concrete,method(concrete,"apply")).unwrap();
 assert!(!canonical(&actual,&facts),"concrete return is its actual Token, not the trait operation view: {actual:?}");
 assert!(matches!(crate::types::without_nullable(&actual.java_ty),JavaType::Named{name,..}if name.ends_with("Token")));
}
#[test]
fn live_reference_forwarding_preserves_nominal_binders_and_supplier_value_paths(){
 let(p,s,reps,facts)=solved(|_|{});let flow=owner(&p,"Forwarding");
 for name in ["get","read","forward","lookup"]{
  let m=method(flow,name);assert_eq!(s.method_erased_reference_binder_ordinals(flow,m),Some(&[0][..]),"{name}");
  assert_eq!(s.method_generic_retained_ordinals(flow,m),Some(&[][..]),"{name}");
 }
 let read=method(flow,"read");let sig=s.method_signature(flow,read).unwrap();
 assert!(canonical(sig.return_shape().unwrap(),&facts));
 let supplier=sig.params()[1].shape();
 assert!(matches!(supplier.nominal_java_type(),JavaType::Named{args,..}if args==&vec![JavaType::Named{name:"T".into(),args:vec![]}]));
 assert!(supplier.erased_reference_storage.at(&[0])==crate::erased_reference_storage::ErasedReferenceLayout::CanonicalHeader);
 let render=crate::emit::emit_type(&crate::slot_render::rust_type_for_slot_with_facts_and_representations(supplier,&facts,&reps));
 assert!(render.contains("JavaErasedValue")&&!render.contains("<T>"),"{render}");
 let local=sig.locals().iter().find(|l|l.binding().name()=="value").unwrap();
 assert!(canonical(local.shape(),&facts));assert_eq!(crate::types::without_nullable(local.shape().nominal_java_type()),&JavaType::Named{name:"T".into(),args:vec![]});
}
#[test]
fn class_token_role_drops_only_physical_marker_and_mirrors_java_index(){
 let(p,s,_,_)=solved(|_|{});let flow=owner(&p,"Forwarding");let m=method(flow,"lookup");let sig=s.method_signature(flow,m).unwrap();
 let shape=sig.params()[0].shape();
 assert!(matches!(crate::types::without_nullable(&shape.java_ty),JavaType::Named{name,args}if matches!(crate::types::without_nullable(&m.params[0].ty),JavaType::Named{name:declared,..}if name==declared)&&args==&vec![JavaType::Wildcard(None)]),"{shape:?}");
 assert!(matches!(shape.nominal_java_type(),JavaType::Named{args,..}if args==&vec![JavaType::Named{name:"T".into(),args:vec![]}]));
 assert!(shape.erased_reference_storage.paths().next().is_none(),"Class markers are not stored Object children");
 let key=JavaCallableKey::source_method_for_type(flow,m);assert_eq!(s.methods_by_java_key.get(&key).unwrap(),sig);
}
#[test]
fn bounded_dependent_container_and_unseeded_binders_keep_legacy_contract(){
 let(p,s,_,_)=solved(|_|{});let flow=owner(&p,"Forwarding");
 for name in ["bounded","dependent","container"]{assert!(s.method_erased_reference_binder_ordinals(flow,method(flow,name)).is_none(),"{name}");}
 let untouched=method(flow,"untouched");assert_eq!(s.method_generic_retained_ordinals(flow,untouched),Some(&[1][..]));
 assert!(s.method_erased_reference_binder_ordinals(flow,untouched).is_some_and(|xs|xs.is_empty()));
}
#[test]
fn current_snapshot_and_selected_backend_are_required_for_live_forwarding(){
 let(p,s,_,_)=solved(|_|{});let flow=owner(&p,"Forwarding");let m=method(flow,"read");let mut stale=m.clone();stale.body.as_mut().unwrap().statements.push(Stmt::Expr(Expr::Raw("opaque".into())));
 assert!(s.method_generic_retained_ordinals(flow,&stale).is_none());
 let mut reordered=m.clone();reordered.params.swap(0,1);assert!(s.method_erased_reference_binder_ordinals(flow,&reordered).is_none());
 let(p,s,_,_)=solved(|facts|facts.external_crate_type_mapping_facts.push(crate::facts::ExternalCrateTypeMappingFact{type_name:"java.util.function.Supplier".into(),rust_type_name:"Supplier".into(),reference_identity_method:None,provenance:crate::facts::FactProvenance::UserOverride}));
 let flow=owner(&p,"Forwarding");assert!(s.method_erased_reference_binder_ordinals(flow,method(flow,"get")).is_none(),"same Rust type spelling cannot select the default Supplier value-domain ABI");
}

#[test]
fn selected_physical_result_reaches_object_aliases_but_not_opaque_competitors(){
 let(p,s,reps,facts)=solved(|_|{});let flow=owner(&p,"Forwarding");let m=method(flow,"objectUse");let sig=s.method_signature(flow,m).unwrap();
 for name in ["result","alias"]{
  let shape=sig.locals().iter().find(|l|l.binding().name()==name).unwrap().shape();
  assert!(canonical(shape,&facts),"{name}: {shape:?}");
 }
 let competing=s.method_signature(flow,method(flow,"competing")).unwrap();
 let mixed=competing.locals().iter().find(|l|l.binding().name()=="mixed").unwrap().shape();
 assert!(!canonical(mixed,&facts),"one known producer cannot certify an opaque competing Object: {mixed:?}");
 let call=m.body.as_ref().unwrap().statements.iter().find_map(|stmt|match stmt{
  Stmt::VarDecl{initializer:Some(Expr::Call{resolved:Some(call),..}),..}=>Some(call),_=>None}).unwrap();
 let actual=s.selected_erased_source_call_result_shape(call,&p,&reps,&facts).expect("actual selected generic source call");
 assert!(canonical(&actual,&facts));assert_eq!(actual.nominal_java_type(),&call.return_type);
 let mut replaced=facts.clone();replaced.facade_abi_facts.push(crate::facts::FacadeAbiFact{
  key:crate::facts::CallableKey::method("Forwarding","read",crate::facts::Staticness::Static,2),
  rust_path:"provider::read".into(),receiver:crate::facts::ReceiverAbi::AssociatedFunction,
  args:vec![crate::facts::FacadeSlot::Owned;2],return_slot:crate::facts::FacadeSlot::Owned,
  result:crate::facts::ResultAbi::Plain,borrow_source:None,borrowed_return_recovery:None,
  provenance:crate::facts::FactProvenance::UserOverride,
 });
 assert!(s.selected_erased_source_call_result_shape(call,&p,&reps,&replaced).is_none(),"selected provider owns its result ABI");
}

#[test]
fn completed_lazy_default_lambda_forwards_live_binder_without_invoking_it(){
 let(p,s,_,facts)=solved(|_|{});let flow=owner(&p,"Forwarding");
 for name in ["lazy","lazyAlias"]{
  let method=method(flow,name);assert_eq!(s.method_erased_reference_binder_ordinals(flow,method),Some(&[0][..]),"{name}");
  let signature=s.method_signature(flow,method).unwrap();assert!(canonical(signature.params()[1].shape(),&facts));assert!(canonical(signature.return_shape().unwrap(),&facts));
 }
 let mut seen=false;crate::semantic_analysis::walk_program_exprs(&p,&mut|expr|if let Expr::Call{args,resolved:Some(call),..}=expr{
  if call.invocation.as_ref().is_some_and(|r|r.declaration.java_name=="read")&&args.iter().any(|e|matches!(e,Expr::Lambda{..})){
   seen=true;assert!(call.invocation_is_consistent());let evidence=call.arg_coercions.iter().find(|c|matches!(c.kind,crate::java_ir::JavaCoercionKind::LambdaAdaptation)).unwrap();
   assert!(matches!(&evidence.actual,JavaType::Unknown(kind)if kind=="lambda"));
  }
 });assert!(seen,"regression must reach the retained poly sentinel in a completed invocation");
}
#[test]
fn selected_supplier_child_abi_reaches_actual_local_and_binding_alias(){
 let(p,s,reps,facts)=solved(|_|{});let flow=owner(&p,"Forwarding");let m=method(flow,"callbackAliases");let sig=s.method_signature(flow,m).unwrap();
 for name in ["local","alias"]{
  let local=sig.locals().iter().find(|l|l.binding().name()==name).unwrap();let shape=local.shape();
  assert!(shape.erased_reference_storage.at(&[0])==crate::erased_reference_storage::ErasedReferenceLayout::CanonicalHeader,"{name}: {shape:?}");
  let child=crate::shape_projection::native_collection_stored_child_shape(shape,0,&facts,&reps).unwrap();assert!(canonical(&child,&facts),"{name}: {shape:?}");
  assert!(matches!(shape.nominal_java_type(),JavaType::Named{args,..}if matches!(&args[0],JavaType::Named{name,..}if name.ends_with("Token"))));
  assert!(!shape.native_allocation.sync(),"canonical callback result must not upgrade a local Supplier closure");
 }
}
#[test]
fn original_object_implementation_return_is_canonical_but_token_stays_typed(){
 let(p,s,_,facts)=solved(|_|{});let flow=owner(&p,"Forwarding");
 let nested=|name:&str|flow.members.iter().find_map(|m|match m{Member::Type(t)if t.name.ends_with(name)=>Some(t),_=>None}).unwrap();
 let wrong=nested("Wrong");let apply=method(wrong,"apply");let result=s.method_signature(wrong,apply).unwrap().return_shape().unwrap();
 assert!(canonical(result,&facts),"original native Object override must publish its real canonical return ABI: {result:?}");
 assert!(matches!(crate::types::without_nullable(result.nominal_java_type()),JavaType::Named{name,..}if name=="java.lang.Object"));
 let concrete=nested("Stateful");assert!(!canonical(s.method_signature(concrete,method(concrete,"apply")).unwrap().return_shape().unwrap(),&facts));
 let opaque=nested("Opaque");assert!(s.method_signature(opaque,method(opaque,"foreign")).unwrap().return_shape().is_some_and(|shape|!canonical(shape,&facts)),"canonical implementation ABI cannot manufacture an opaque foreign producer capability");
 let(_,s,_,facts)=solved(|facts|facts.external_crate_type_mapping_facts.push(crate::facts::ExternalCrateTypeMappingFact{type_name:"java.lang.Object".into(),rust_type_name:"JavaErasedValue".into(),reference_identity_method:None,provenance:crate::facts::FactProvenance::UserOverride}));
 assert!(s.source_object_producer_returns.is_empty(),"same Rust text on custom Object backend is not original canonical authority: {facts:?}");
}
