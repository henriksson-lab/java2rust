use super::*;
use crate::signature::*;
const SOURCE:&str=r#"
interface HeaderProducer<V,X extends Throwable>{V apply(String value)throws X;}
interface Marker {}
class HeaderFactory {
 static int calls;
 static final HeaderProducer<Object,RuntimeException> HEADER=value->{calls++;return value;};
 static HeaderProducer<?,?> selected(){return HEADER;}
 static <T>T direct(){return(T)HEADER;}
 static <T>T fromCall(){return(T)selected();}
 static <T>T fromParameter(HeaderProducer<?,?> header){return(T)header;}
 static int objectOnly(HeaderProducer<?,?> header){return header.hashCode();}
 static <T>T alias(){HeaderProducer<?,?> first=HEADER;HeaderProducer<?,?> second=first;T value=(T)second;return value;}
 static <T>T join(boolean choose){T value;if(choose)value=(T)HEADER;else value=(T)HEADER;return value;}
 static <T>T canonical(T fallback,boolean choose){T value=(T)HEADER;if(choose)return(T)value;return(T)fallback;}
 static <T>T nullable(boolean choose){return choose?(T)HEADER:(T)null;}
 static <T>T mixed(boolean choose,Object opaque){return choose?(T)HEADER:(T)opaque;}
 static <T>T intermediate(Object opaque){T ignored=(T)opaque;return(T)HEADER;}
 static <T>T overwritten(Object opaque){T value=(T)HEADER;value=(T)opaque;return value;}
 static <T>T newObject(boolean choose){return choose?(T)HEADER:(T)new Object();}
 static <T>T loop(boolean choose){while(choose){return(T)HEADER;}return null;}
 static <T extends Number>T bounded(){return(T)HEADER;}
 static <T extends Marker>T interfaceBound(){return(T)HEADER;}
 static <T>T nested(T value){java.util.function.Supplier<T> callback=()->(T)HEADER;return value;}
}
"#;
fn solved(configure:impl FnOnce(&mut FactSet))->(Program,SignaturePlan,RepresentationPlan,FactSet){
 let mut parsed=crate::parser::parse_java_source(SOURCE);assert!(!parsed.diagnostics.has_errors());
 static NEXT:std::sync::atomic::AtomicU64=std::sync::atomic::AtomicU64::new(1);
 let folder=std::env::temp_dir().join(format!("j2r-header-forwarding-{}-{}",std::process::id(),NEXT.fetch_add(1,std::sync::atomic::Ordering::Relaxed)));
 std::fs::create_dir_all(&folder).unwrap();let file=folder.join("HeaderFactory.java");std::fs::write(&file,SOURCE).unwrap();
 let environment=std::sync::Arc::new(crate::original_java_authority::VerifiedOriginalEnvironment::analyze(&crate::original_java_authority::OwnedOriginalAnalysisRequest{
  jdk_home:"/usr/lib/jvm/java-19-openjdk-amd64".into(),source_files:vec![file.clone()],encoding:crate::original_java_authority::OriginalEncoding::Utf8,workspace:folder.join("analysis"),
 }).unwrap());
 let raw=environment.raw_collection_context(&[(file.clone(),&parsed)]).unwrap();
 let equals=environment.object_equals_context(&[(file.clone(),&parsed)]).unwrap();
 let hash=environment.object_hash_context(&[(file,&parsed)]).unwrap();
 let census=crate::original_string_type_binding::bind_raw_units_with_receipt(&mut[(&mut parsed.program,SOURCE)]).unwrap();
 assert!(crate::prepare_program_after_parse(&mut parsed.program,SOURCE).is_empty());
 crate::qualify_duplicate_program_type_names(&mut[&mut parsed.program]);
 let binders=crate::scoped_type_parameters::BinderCatalog::collect(&mut parsed.program);assert!(binders.normalize(&mut parsed.program).is_empty());
 crate::resolve::normalize_native_optional_units(&mut[&mut parsed.program]);
 let prepared=census.seal_prepared(&parsed.program,&[&parsed.program],crate::original_string_type_binding::PreparedNamespaceMerge::PrimaryInput).unwrap();
 let symbols=crate::resolve::source_symbols_from_prepared_original_types(&parsed.program,prepared).unwrap();
 let mut external=crate::effective_external_facts_with_stdlib(&FactSet::default(),None);
 external.original_raw_collection_context=Some(raw);external.original_object_equals_context=Some(equals);external.original_object_hash_context=Some(hash);configure(&mut external);
 let resolved=crate::resolve::resolve_prepared_program_with_source_symbols_and_facts(&parsed.program,parsed.diagnostics,&symbols,&external);
 assert!(!resolved.diagnostics.has_errors(),"{:?}",resolved.diagnostics);
 let mut semantic=crate::semantic_analysis::analyze_program_with_config(&resolved.program,&resolved.facts,&external,crate::semantic_analysis_config_from_facts(&external));
 semantic.facts.storage_strategies=crate::storage_strategy::plan_storage_strategies_from_facts(&resolved.program,&semantic.usage,&resolved.facts);
 let lease=symbols.current_prepared_source_aliases(&resolved.program).unwrap();
 let mut reps=crate::representation::plan_representations_with_prepared_source_aliases(&resolved.program,&semantic.facts,Some(&lease));
 let plan=solve_signatures_and_provider_storage(&resolved.program,&mut reps,&semantic.usage,&mut semantic.facts,&resolved.program,None).into_parts().0;
 let _=std::fs::remove_dir_all(folder);(resolved.program,plan,reps,semantic.facts)
}
fn factory(program:&Program)->&TypeDecl{program.types.iter().find(|owner|owner.name=="HeaderFactory").unwrap()}
fn method<'a>(owner:&'a TypeDecl,name:&str)->&'a MethodDecl{owner.members.iter().find_map(|member|match member{Member::Method(method)if method.name==name=>Some(method),_=>None}).unwrap()}
fn return_cast(method:&MethodDecl)->&Expr{method.body.as_ref().unwrap().statements.iter().find_map(|statement|match statement{Stmt::Return(Some(expr@Expr::Cast{..}))=>Some(expr),_=>None}).unwrap()}
#[test]
fn original_header_materialization_projects_actual_field_parameter_call_and_alias_contracts(){
 let(program,signatures,reps,facts)=solved(|_|{});let owner=factory(&program);
 assert!(crate::source_callbacks::source_producer_original_reference_enabled(&facts));
 for name in ["direct","fromCall","fromParameter","alias","join","canonical","nullable"]{
  let method=method(owner,name);
  assert_eq!(signatures.method_erased_reference_binder_ordinals(owner,method),Some(&[0][..]),"{name}");
  assert_eq!(signatures.method_generic_retained_ordinals(owner,method),Some(&[][..]),"{name}");
  let slot=signatures.method_signature(owner,method).unwrap().return_shape().unwrap();
  assert!(crate::erased_reference_storage::canonical_header_slot(slot,&facts),"{name}: {slot:?}");
  assert!(bare(slot.nominal_java_type(),&method.type_params[0]));
 }
 for name in ["direct","fromCall","fromParameter"]{
  let method=method(owner,name);let proof=super::super::erased_forwarding::collect(&program,&program,&signatures,&reps,&facts).into_iter().find(|proof|proof.matches(owner,method)).unwrap();
  let origin=proof.header_origin_for_cast(owner,method,return_cast(method),&program,&reps,&facts,&signatures);
  if name=="fromParameter" {
   assert!(matches!(origin,Some(HeaderMaterialization::OwningHeader(_)|HeaderMaterialization::BorrowedProducer(_))),"{name}");
  } else { assert!(matches!(origin,Some(HeaderMaterialization::OwningHeader(_))),"{name}"); }
 }
}
#[test]
fn opaque_competitors_materializations_bounds_and_loop_flow_do_not_borrow_header_seed(){
 let(program,signatures,_,_)=solved(|_|{});let owner=factory(&program);
 for name in ["mixed","intermediate","overwritten","newObject","loop","bounded","interfaceBound"]{
  assert!(signatures.method_erased_reference_binder_ordinals(owner,method(owner,name)).is_none(),"{name}");
 }
}
#[test]
fn exact_final_origin_replay_rejects_body_field_signature_provider_and_metadata_changes(){
 let(program,signatures,reps,facts)=solved(|_|{});let owner=factory(&program);let method=method(owner,"direct");let cast=return_cast(method);
 let proof=super::super::erased_forwarding::collect(&program,&program,&signatures,&reps,&facts).into_iter().find(|proof|proof.matches(owner,method)).unwrap();
 assert!(proof.header_origin_for_cast(owner,method,cast,&program,&reps,&facts,&signatures).is_some());
 let mut stale=program.clone();let changed=stale.types.iter_mut().find(|ty|ty.name=="HeaderFactory").unwrap();
 let field=changed.members.iter_mut().find_map(|member|match member{Member::Field(field)if field.name=="HEADER"=>Some(field),_=>None}).unwrap();field.initializer=Some(Expr::Literal(Literal::Null));
 assert!(proof.header_origin_for_cast(factory(&stale),method,cast,&stale,&reps,&facts,&signatures).is_none());
 assert!(proof.header_origin_for_cast(owner,method,cast,&program,&reps,&facts,&SignaturePlan::default()).is_none());
 let mut missing=facts.clone();missing.original_object_hash_context=None;
 assert!(proof.header_origin_for_cast(owner,method,cast,&program,&reps,&missing,&signatures).is_none());
 let mut foreign=facts.clone();foreign.external_crate_type_mapping_facts.push(crate::facts::ExternalCrateTypeMappingFact{
  type_name:"HeaderProducer".into(),rust_type_name:"HeaderProducer".into(),reference_identity_method:None,provenance:crate::facts::FactProvenance::UserOverride});
 assert!(proof.header_origin_for_cast(owner,method,cast,&program,&reps,&foreign,&signatures).is_none());
}
#[test]
fn canonical_alias_and_null_sites_have_distinct_proofs_and_nested_lambda_is_not_method_return(){
 let(program,signatures,reps,facts)=solved(|_|{});let owner=factory(&program);
 let declaration=method(owner,"canonical");let analysis=analyze(owner,declaration,0,&program,&reps,&facts,&signatures);let proof=analysis.proof.unwrap();
 assert!(proof.sites.iter().any(|site|matches!(site.origin,MaterializationOrigin::Canonical(_))));
 let declaration=method(owner,"nullable");let analysis=analyze(owner,declaration,0,&program,&reps,&facts,&signatures);let proof=analysis.proof.unwrap();
 assert!(proof.sites.iter().any(|site|matches!(site.origin,MaterializationOrigin::Null)));
 let nested=method(owner,"nested");assert!(!analyze(owner,nested,0,&program,&reps,&facts,&signatures).saw_header,"lambda body cannot seed its enclosing method");
}

#[test]
fn producer_parameters_publish_owning_original_reference_and_reject_concrete_payload_loans(){
 let(program,signatures,reps,facts)=solved(|_|{});let owner=factory(&program);
 for name in ["fromParameter","objectOnly"]{
  let declaration=method(owner,name);
  let actual=signatures.method_signature(owner,declaration).unwrap().params()[0].shape().clone();
  // Current collection deliberately requires ownership for every erased
  // producer parameter, even this nonescaping Object-member borrower. This
  // test records the real published ABI; it does not fabricate a &dyn slot.
  assert_eq!(actual.ownership,OwnershipShape::Owned,"actual prepared producer parameter {name}: {actual:?}");
  assert!(matches!(actual.dispatch,crate::slot_shape::DispatchShape::BoxedDynTrait{..}),"{name}: {actual:?}");
  let invocation=crate::source_callbacks::source_producer_original_reference_invocation_recipe_for_slot(
   &actual,&program,&facts,&reps,&signatures).expect("actual owning header original-reference operation");
  assert!(!invocation.borrowed_vtable,"current prepared ABI does not exercise BorrowedProducer");
  let binder=declaration.type_params.first().map(String::as_str).unwrap_or("__no_method_binder");
  let check=Check{owner,method:declaration,binder,program:&program,reps:&reps,facts:&facts,signatures:&signatures,
   env:Vec::new(),sites:Vec::new(),valid:true,saw_header:false};
  let retained=check.header(actual.clone(),Endpoint::Parameter{index:0,shape:actual.clone()})
   .expect("actual owning producer original-reference origin");
  let mut materialized=actual.clone();materialized.borrow_target=BorrowTarget::Carrier;
  assert_eq!(retained.shape,materialized,"only the owning materialization target changes; no domain/view/dispatch upgrade");
  assert_eq!(retained.invocation,invocation,"complete actual owning invocation receipt retained");
  assert!(crate::source_callbacks::source_producer_original_reference_invocation_recipe_for_slot(
   &actual,&program,&facts,&reps,&SignaturePlan::default()).is_none(),"final endpoint must replay");
  if name=="fromParameter"{
   let proof=analyze(owner,declaration,0,&program,&reps,&facts,&signatures).proof.expect("actual generic header forwarding");
   let origin=proof.origin_for_cast(owner,declaration,return_cast(declaration),&program,&reps,&facts,&signatures);
   assert_eq!(origin,Some(HeaderMaterialization::OwningHeader(materialized)),"sealed generic materialization uses actual owning header");
   assert!(proof.origin_for_cast(owner,declaration,return_cast(declaration),&program,&reps,&facts,&SignaturePlan::default()).is_none(),"full generic endpoint replay");
  }
  // Deliberately malformed NEGATIVE: a concrete payload loan must not acquire
  // a producer-vtable operation from its copied nominal interface descriptor.
  let mut payload=actual.clone();payload.nominal_java_ty=Some(actual.nominal_java_type().clone());
  payload.java_ty=JavaType::Named{name:owner.name.clone(),args:Vec::new()};
  payload.ownership=OwnershipShape::SharedBorrow;payload.borrow_target=BorrowTarget::Payload;
  payload.dispatch=crate::slot_shape::DispatchShape::Concrete;payload.view=crate::slot_shape::ViewShape::Native;
  let endpoint=Endpoint::Parameter{index:0,shape:payload.clone()};
  assert!(check.header(payload,endpoint).is_none(),"raw SOURCE payload loan cannot borrow producer operation by nominal spelling");
 }
 // The separate BorrowedProducer invocation/lowering branch remains a future
 // or alternate ABI operation, unexercised by current prepared publication.
}
