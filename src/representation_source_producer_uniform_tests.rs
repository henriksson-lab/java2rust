use super::*;
fn prepared(source:&str,override_facts:impl FnOnce(&mut FactSet))->(Program,FactSet,crate::usage::UsageFacts,RepresentationPlan){
 let mut parsed=crate::parser::parse_java_source(source);
 assert!(!parsed.diagnostics.has_errors(),"{:?}",parsed.diagnostics);
 let census=crate::original_string_type_binding::bind_raw_units_with_receipt(&mut[(&mut parsed.program,source)]).unwrap();
 assert!(crate::prepare_program_after_parse(&mut parsed.program,source).is_empty());
 crate::qualify_duplicate_program_type_names(&mut[&mut parsed.program]);
 let binders=crate::scoped_type_parameters::BinderCatalog::collect(&mut parsed.program);
 assert!(binders.normalize(&mut parsed.program).is_empty());
 crate::resolve::normalize_native_optional_units(&mut[&mut parsed.program]);
 let namespace=census.seal_prepared(&parsed.program,&[&parsed.program],crate::original_string_type_binding::PreparedNamespaceMerge::PrimaryInput).unwrap();
 let symbols=crate::resolve::source_symbols_from_prepared_original_types(&parsed.program,namespace).unwrap();
 let mut facts=crate::stdlib::rust_stdlib_signature_facts();facts.java_string_identity_representation=true;
 let resolved=crate::resolve::resolve_prepared_program_with_source_symbols_and_facts(&parsed.program,parsed.diagnostics,&symbols,&facts);
 assert!(!resolved.diagnostics.has_errors(),"{:?}",resolved.diagnostics);facts.extend_from(resolved.facts);
 let semantic=crate::semantic_analysis::analyze_program(&resolved.program,&facts,&FactSet::default());
 facts=semantic.facts;facts.storage_strategies=crate::storage_strategy::plan_storage_strategies_from_facts(&resolved.program,&semantic.usage,&facts);
 override_facts(&mut facts);
 let aliases=symbols.current_prepared_source_aliases(&resolved.program).unwrap();
 let reps=plan_representations_with_prepared_source_aliases(&resolved.program,&facts,Some(&aliases));
 (resolved.program,facts,semantic.usage,reps)
}
const ORIGINAL:&str=include_str!("../tests/fixtures/HeaderOriginalReferenceProbe.java");
fn all_wild()->JavaType{crate::parser::parse_hierarchy_type("HeaderOriginProducer<?,?>")}
#[test]
fn mixed_named_and_callback_producers_keep_one_header_through_wildcard_slots_and_inventory(){
 let(program,mut facts,usage,mut reps)=prepared(ORIGINAL,|_|{});
 let producer=program.types.iter().find(|ty|ty.name=="HeaderOriginProducer").unwrap();
 assert!(reps.source_producer_declaration(producer,&program,&facts).is_some());
 assert!(reps.existential_interface_carrier_for(&all_wild()).is_none());
 assert!(reps.existential_interface_carrier_for_interface(&producer.name).is_none(),"no dead finite enum inventory can be emitted");
 let mut expected=None;
 for java in [all_wild(),crate::parser::parse_hierarchy_type("HeaderOriginProducer"),crate::parser::parse_hierarchy_type("HeaderOriginProducer<String,RuntimeException>")] {
  let shape=crate::shape_projection::storage_shape_for_java_type(&reps,java.clone());
  assert!(matches!(shape.dispatch,DispatchShape::BoxedDynTrait{..}),"actual storage must not become a finite named-only enum: {shape:?}");
  assert_eq!(shape.nominal_java_type(),&java,"logical wildcard/raw/typed view is retained");
  let rust=crate::emit::emit_type(&crate::slot_render::rust_type_for_slot_with_facts_and_representations(&shape,&facts,&reps));
  if let Some(expected)=&expected{assert_eq!(expected,&rust);}else{expected=Some(rust);}
 }
 let signatures=crate::signature::solve_signatures_and_provider_storage(&program,&mut reps,&usage,&mut facts,&program,None).into_parts().0;
 let owner=program.types.iter().find(|ty|ty.name=="HeaderOriginalReferenceProbe").unwrap();
 let forward=owner.members.iter().find_map(|member|match member{Member::Method(method)if method.name=="forward"=>Some(method),_=>None}).unwrap();
 let actual=signatures.required_method_signature(owner,forward).params()[0].shape();
 assert!(!matches!(actual.dispatch,DispatchShape::ClosedEnum{..}),"final parameter must use the same producer transport: {actual:?}");
 assert!(!crate::emit::emit_type(&crate::slot_render::rust_type_for_slot_with_facts_and_representations(&actual,&facts,&reps)).contains("WildcardValue"));
}
#[test]
fn nonproducer_existentials_and_missing_source_or_provider_authority_keep_their_own_policy(){
 let source="interface Hetero<T>{int tag();} class A implements Hetero<String>{public int tag(){return 1;}} class B implements Hetero<Integer>{public int tag(){return 2;}} class Use{Hetero<?> value;}";
 let(program,facts,_,reps)=prepared(source,|_|{});
 let interface=program.types.iter().find(|ty|ty.name=="Hetero").unwrap();
 assert!(reps.source_producer_declaration(interface,&program,&facts).is_none());
 assert!(matches!(reps.representation_for(&crate::parser::parse_hierarchy_type("Hetero<?>")),ObjectRepresentation::ClosedEnum{..}));
 for provider in [false,true]{
  let(program,facts,_,reps)=prepared(ORIGINAL,|facts|{
   if provider{facts.external_rust_result_facts.push(crate::facts::ExternalRustResultFact{receiver_type:Some("HeaderOriginProducer".into()),method_name:"apply".into(),arg_count:Some(1),returns_result:true,provenance:FactProvenance::UserOverride});}
   else{facts.external_crate_type_mapping_facts.push(crate::facts::ExternalCrateTypeMappingFact{type_name:"HeaderOriginProducer".into(),rust_type_name:"HeaderOriginProducer".into(),reference_identity_method:None,provenance:FactProvenance::UserOverride});}
  });
  let producer=program.types.iter().find(|ty|ty.name=="HeaderOriginProducer").unwrap();
  assert!(reps.source_producer_declaration(producer,&program,&facts).is_none(),"selected replacement cannot borrow SOURCE transport authority");
  assert!(reps.existential_interface_carrier_for_interface(&producer.name).is_some(),"this bounded fix does not prune an unproved backend's preexisting inventory");
 }
 let(program,facts,_,_)=prepared(ORIGINAL,|_|{});let legacy=plan_representations(&program,&facts);
 assert!(legacy.existential_interface_carrier_for(&all_wild()).is_some(),"missing prepared namespace gets no new uniform SOURCE permission");
}
