use super::*;

fn prepared(source: &str) -> (Program, FactSet, RepresentationPlan, UsageFacts) {
    let mut parsed=crate::parser::parse_java_source(source);
    assert!(!parsed.diagnostics.has_errors(),"{:?}",parsed.diagnostics);
    let census=crate::original_string_type_binding::bind_raw_units_with_receipt(&mut [(&mut parsed.program,source)]).unwrap();
    assert!(crate::prepare_program_after_parse(&mut parsed.program,source).is_empty());
    crate::qualify_duplicate_program_type_names(&mut [&mut parsed.program]);
    let binders=crate::scoped_type_parameters::BinderCatalog::collect(&mut parsed.program);
    assert!(binders.normalize(&mut parsed.program).is_empty());
    crate::resolve::normalize_native_optional_units(&mut [&mut parsed.program]);
    let prepared=census.seal_prepared(&parsed.program,&[&parsed.program],crate::original_string_type_binding::PreparedNamespaceMerge::PrimaryInput).unwrap();
    let symbols=crate::resolve::source_symbols_from_prepared_original_types(&parsed.program,prepared).unwrap();
    let mut facts=crate::stdlib::rust_stdlib_signature_facts();facts.java_string_identity_representation=true;
    let resolved=crate::resolve::resolve_prepared_program_with_source_symbols_and_facts(&parsed.program,parsed.diagnostics,&symbols,&facts);
    assert!(!resolved.diagnostics.has_errors(),"{:?}",resolved.diagnostics);
    facts.extend_from(resolved.facts);
    let program=resolved.program;
    let semantic=crate::semantic_analysis::analyze_program(&program,&facts,&FactSet::default());
    facts=semantic.facts;
    facts.storage_strategies=crate::storage_strategy::plan_storage_strategies_from_facts(&program,&semantic.usage,&facts);
    let aliases=symbols.current_prepared_source_aliases(&program).unwrap();
    let reps=crate::representation::plan_representations_with_prepared_source_aliases(&program,&facts,Some(&aliases));
    (program,facts,reps,semantic.usage)
}
fn fixture() -> &'static str {include_str!("../tests/fixtures/OwningProducerIngressProbe.java")}
fn method_node(program:&Program,owner:&str,name:&str) -> SignatureDependencyNode {
    let ty=program.types.iter().find(|ty|ty.name==owner).unwrap();
    let method=ty.members.iter().find_map(|m|match m{Member::Method(m)if m.name==name=>Some(m),_=>None}).unwrap();
    SignatureDependencyNode::MethodReturn{method:MethodKey::source_method(ty,method)}
}
#[test]
fn original_ingress_has_no_concrete_child_but_preserves_sam_result_domain() {
    let (program,mut facts,mut reps,usage)=prepared(fixture());
    let plan=solve_signatures_and_provider_storage(&program,&mut reps,&usage,&mut facts,&program,None).into_parts().0;
    let report=plan.resolved_native_contracts(&facts).with_representations(&reps).check();
    assert!(!report.diagnostics.iter().any(|d|d.code=="native_contract_invalid_path"),"{:?}",report.diagnostics);
    let mut state=collect_signature_constraints_with_representations(&program,&reps,&usage,&facts);
    let role=method_node(&program,"OwningProducerIngressProbe","ordinary");
    let placement=crate::storage_strategy::StoragePlacement::new(true,false,true);
    let request=SignatureConstraint::RequiredNestedNativeAllocation{path:vec![0],placement};
    assert!(add_collection_storage_constraint_scoped(&mut state,&role,request,None));
    let topology=build_source_override_constraint_topology(&state,&program,&facts);
    let mut converged=false;
    for _ in 0..8 {
        let (next,_)=solve_signature_constraints_to_fixpoint(state,&usage);state=next;
        if !equalize_source_override_nullability_constraints_with_topology(&mut state,&topology){converged=true;break;}
    }
    assert!(converged,"result-domain generic/override loop must saturate");
    for node in [SignatureDependencyNode::GenericParameter{owner:JavaOwnerKey::source_type_in_program(&program,program.types.iter().find(|ty|ty.name=="IngressProducer").unwrap()),index:0},
        method_node(&program,"IngressProducer","apply"),method_node(&program,"IngressConcrete","apply")] {
        assert!(collection_storage_node_constraints(&state,&node).unwrap_or_default().iter().any(|c|
            matches!(c,SignatureConstraint::RequiredNativeAllocation(p)if p.shared()&&p.sync())),"result-domain obligation lost at {node:?}");
    }
    for slot in state.method_allocation_slots.values().filter(|slot|
        matches!(crate::types::without_nullable(&slot.ty),JavaType::Named{name,args}if name=="IngressConcrete"&&args.is_empty())) {
        assert!(!collection_storage_node_constraints(&state,&slot.node).unwrap_or_default().iter().any(|c|
            matches!(c,SignatureConstraint::RequiredNestedNativeAllocation{path,..}if path==&[0])),"wrong concrete child at {:?}",slot.node);
    }
}
#[test]
fn selected_coordinates_refuse_effect_suffix_stale_header_and_same_rust_provider() {
    let(program,facts,reps,usage)=prepared(fixture());
    let state=collect_signature_constraints_with_representations(&program,&reps,&usage,&facts);
    let source=method_node(&program,"OwningProducerIngressProbe","ordinary");
    let target=state.method_allocation_slots.keys().find(|n|matches!(n,
        SignatureDependencyNode::MethodParam{method,..}if method.rust_name=="ordinary")).unwrap().clone();
    let request=SignatureConstraint::RequiredNestedNativeAllocation{path:vec![0],placement:crate::storage_strategy::StoragePlacement::new(true,false,false)};
    assert!(!source_value_allocation_transfer_allowed(&state,&source,&target,&request));
    for node in state.method_allocation_slots.keys() {
        for requirement in [&request,&SignatureConstraint::RequiredNativeAllocation(crate::storage_strategy::StoragePlacement::new(true,true,true))] {
            assert_eq!(source_value_allocation_transfer_from_optional(&state,None,node,requirement),
                native_reference_allocation_transfer_allowed(&state,node,requirement),"missing origin must preserve target policy at {node:?}");
        }
    }
    for path in [vec![1],vec![0,0]] {
        assert!(source_value_allocation_transfer_allowed(&state,&source,&target,
            &SignatureConstraint::RequiredNestedNativeAllocation{path,placement:crate::storage_strategy::StoragePlacement::new(true,false,false)}),"unproved coordinate remains checker-visible");
    }
    let mut stale=program.clone();stale.types.iter_mut().find(|ty|ty.name=="IngressConcrete").unwrap().implements.clear();
    let mut changed=state.clone();install_source_generic_allocation_edges_with_representations(&stale,&usage,&facts,Some(&reps),&mut changed);
    assert!(source_value_allocation_transfer_allowed(&changed,&source,&target,&request));
    let mut replaced=facts.clone();replaced.external_crate_type_mapping_facts.push(crate::facts::ExternalCrateTypeMappingFact {
        type_name:"IngressConcrete".into(),rust_type_name:"IngressConcrete".into(),reference_identity_method:None,provenance:crate::facts::FactProvenance::UserOverride});
    install_source_generic_allocation_edges_with_representations(&program,&usage,&replaced,Some(&reps),&mut changed);
    assert!(source_value_allocation_transfer_allowed(&changed,&source,&target,&request));
}
#[test]
fn real_generic_storage_and_explicit_malformed_requirement_are_not_erased() {
    let source=format!("{}\nclass StoredBox<U> {{ U stored; U get() {{ return stored; }} }}",fixture());
    let(program,mut facts,mut reps,usage)=prepared(&source);
    let mut plan=solve_signatures_and_provider_storage(&program,&mut reps,&usage,&mut facts,&program,None).into_parts().0;
    assert!(plan.native_contracts.generic_edges.iter().any(|edge|
        matches!(&edge.source,SignatureDependencyNode::GenericParameter{owner,index:0}if owner.as_str()=="StoredBox")
        && matches!(&edge.target,SignatureDependencyNode::Field{field}if field.field_name=="stored")),"real stored generic field keeps binder edge");
    let node=plan.native_contracts.requirements.iter().find_map(|r|match &r.slot.node {
        SignatureDependencyNode::MethodParam{method,..}if method.rust_name=="ordinary"=>Some(r.slot.node.clone()),_=>None
    }).unwrap_or_else(||{
        let state=collect_signature_constraints_with_representations(&program,&reps,&usage,&facts);
        state.method_allocation_slots.keys().find(|n|matches!(n,SignatureDependencyNode::MethodParam{method,..}if method.rust_name=="ordinary")).unwrap().clone()
    });
    plan.native_contracts.requirements.push(crate::plan_contracts::NativeRequirement {
        slot:crate::plan_contracts::NativeSlotKey{node,path:vec![0]},placement:crate::storage_strategy::StoragePlacement::new(true,false,false)});
    let report=plan.resolved_native_contracts(&facts).with_representations(&reps).check();
    assert!(report.diagnostics.iter().any(|d|d.code=="native_contract_invalid_path"),"explicit malformed paths remain errors: {:?}",report.diagnostics);
}

fn source_result_fixture()->&'static str {
    include_str!("../tests/fixtures/SourceProducerSourceResultProbe.java")
}

#[test]
fn selected_source_result_header_requires_exact_role_scope_arity_and_backend() {
    let (program,facts,reps,_)=prepared(source_result_fixture());
    let ty=crate::parser::parse_type("SourceResultProducer<?,?>");
    let receipt=crate::source_callback_erasure::SourceProducerResultHeader::capture(&ty,&[],&program,&facts,&reps).unwrap();
    assert!(receipt.matches(&ty,&[0],&facts,&reps));
    for path in [vec![],vec![1],vec![0,0]] {assert!(!receipt.matches(&ty,&path,&facts,&reps));}
    for written in ["SourceResultProducer", "SourceResultProducer<String>","SourceResultProducer<String,Exception>"] {
        assert!(!receipt.matches(&crate::parser::parse_type(written),&[0],&facts,&reps));
    }
    assert!(crate::source_callback_erasure::SourceProducerResultHeader::capture(&ty,&["SourceResultProducer".into()],&program,&facts,&reps).is_none());
    let mut replaced=facts.clone();
    replaced.external_crate_type_mapping_facts.push(crate::facts::ExternalCrateTypeMappingFact {
        type_name:"SourceResultProducer".into(),rust_type_name:"SourceResultProducer".into(),reference_identity_method:None,provenance:FactProvenance::UserOverride});
    assert!(!receipt.matches(&ty,&[0],&replaced,&reps));
    let source="interface Reordered<E extends Throwable,T>{T apply(String text)throws E;}";
    let (program,facts,reps,_)=prepared(source);
    let ty=crate::parser::parse_type("Reordered<?,?>");
    let receipt=crate::source_callback_erasure::SourceProducerResultHeader::capture(&ty,&[],&program,&facts,&reps).unwrap();
    assert!(receipt.matches(&ty,&[1],&facts,&reps));
    assert!(!receipt.matches(&ty,&[0],&facts,&reps));
}

#[test]
fn selected_source_result_header_preserves_prepared_package_alias_identity() {
    let source="package producer; interface Result<T,E extends Throwable>{T apply(String text)throws E;}";
    let (program,facts,reps,_)=prepared(source);
    let short=crate::parser::parse_type("Result<?,?>");
    let qualified=crate::parser::parse_type("producer.Result<?,?>");
    let receipt=crate::source_callback_erasure::SourceProducerResultHeader::capture(&short,&[],&program,&facts,&reps).unwrap();
    assert!(receipt.matches(&qualified,&[0],&facts,&reps));
    assert!(!receipt.matches(&crate::parser::parse_type("foreign.Result<?,?>"),&[0],&facts,&reps));
}

#[test]
fn concrete_source_result_demand_routes_to_selected_return_and_solves_original_provider() {
    let (program,mut facts,mut reps,usage)=prepared(source_result_fixture());
    let mut state=collect_signature_constraints_with_representations(&program,&reps,&usage,&facts);
    let source=method_node(&program,"SourceProducerSourceResultProbe","ordinary");
    let demand=SignatureConstraint::RequiredNestedNativeAllocation{path:vec![0],placement:crate::storage_strategy::StoragePlacement::new(true,false,false)};
    assert!(add_collection_storage_constraint_scoped(&mut state,&source,demand,None));
    let (state,_)=solve_signature_constraints_to_fixpoint(state,&usage);
    let inventory=native_contract_inventory(&program,&state,&reps,&facts,&usage);
    let domain=inventory.source_producer_result_domains.iter().find(|domain|domain.callback_owner.name=="SourceResultState").expect("selected SOURCE return obligation, not a dropped result path");
    assert_eq!(domain.result.node,method_node(&program,"SourceResultState","apply"));
    assert_eq!(domain.provider.name,"SourceResultToken");
    assert!(inventory.requirements.iter().any(|required|required.slot==domain.result));
    for slot in state.method_allocation_slots.values().filter(|slot|matches!(crate::types::without_nullable(&slot.ty),JavaType::Named{name,args}if name=="SourceResultState"&&args.is_empty())) {
        assert!(!collection_storage_node_constraints(&state,&slot.node).unwrap_or_default().iter().any(|c|
            matches!(c,SignatureConstraint::RequiredNestedNativeAllocation{path,..}if path==&[0])),"concrete callback has no result field at {:?}",slot.node);
    }
    let requirements=inventory.source_producer_result_domains.iter().flat_map(|domain|[
        (domain.callback_owner.name.clone(),crate::storage_strategy::StoragePlacement::new(true,false,false)),
        (domain.provider.name.clone(),crate::storage_strategy::StoragePlacement::new(true,false,false)),
    ]).collect::<BTreeMap<_,_>>();
    let storage=crate::storage_strategy::plan_storage_with_provider_requirements(&program,&usage,&facts,&requirements,&inventory.source_storage_instances);
    facts.storage_strategies.extend_from(storage.clone());reps.extend_solved_source_storage(storage);
    let mut state=collect_signature_constraints_with_representations(&program,&reps,&usage,&facts);
    add_collection_storage_constraint_scoped(&mut state,&source,SignatureConstraint::RequiredNestedNativeAllocation{path:vec![0],placement:crate::storage_strategy::StoragePlacement::new(true,false,false)},None);
    let (state,_)=solve_signature_constraints_to_fixpoint(state,&usage);
    let mut plan=build_signature_plan_from_constraints(&program,&program,&reps,&state,1,vec![],&facts,&usage);
    let report=plan.resolved_native_contracts(&facts).with_representations(&reps).check();
    assert!(!report.diagnostics.iter().any(|d|matches!(d.code,"native_contract_source_producer_result_domain"|"native_contract_invalid_path"|"native_contract_non_native_position")),"{:?}",report.diagnostics);
    for placement in [crate::storage_strategy::StoragePlacement::new(true,true,false),crate::storage_strategy::StoragePlacement::new(true,false,true)] {
        let mut invalid=plan.clone();
        let header=invalid.native_contracts.source_producer_result_domains.iter().find(|domain|domain.callback_owner.name=="SourceResultState").unwrap().result_header.clone();
        invalid.native_contracts.requirements.push(crate::plan_contracts::NativeRequirement{slot:header,placement});
        let failed=invalid.resolved_native_contracts(&facts).with_representations(&reps).check();
        assert!(failed.diagnostics.iter().any(|d|d.code=="native_contract_non_native_position"),"physical local immutable result header cannot grant {placement:?}: {:?}",failed.diagnostics);
    }
    let mut replaced=facts.clone();
    replaced.external_crate_type_mapping_facts.push(crate::facts::ExternalCrateTypeMappingFact {
        type_name:"SourceResultToken".into(),rust_type_name:"SourceResultToken".into(),reference_identity_method:None,provenance:FactProvenance::UserOverride});
    assert!(plan.resolved_native_contracts(&replaced).with_representations(&reps).check().diagnostics.iter().any(|d|d.code=="native_contract_source_producer_result_domain"));
    let domain=plan.native_contracts.source_producer_result_domains.iter_mut().find(|domain|domain.callback_owner.name=="SourceResultState").unwrap();
    let original_result=domain.result.clone();let original_header=domain.result_header.clone();
    domain.result.node=method_node(&program,"SourceProducerSourceResultProbe","unrelated");
    let failed=plan.resolved_native_contracts(&facts).with_representations(&reps).check();
    assert!(failed.diagnostics.iter().any(|d|d.code=="native_contract_source_producer_result_domain"));
    assert!(failed.invalid_nodes.contains(&original_header.node));
    let wrong=plan.native_contracts.source_producer_result_domains.iter().find(|domain|domain.callback_owner.name=="SourceResultState").unwrap().result.node.clone();
    assert!(failed.invalid_nodes.contains(&wrong));
    plan.native_contract_report=Some(Arc::new(failed));
    assert!(crate::plan_contracts::FrozenNativeSlot::from_checked(&plan,&original_header.node).is_none());
    assert!(crate::plan_contracts::FrozenNativeSlot::from_checked(&plan,&wrong).is_none());
    assert_ne!(original_result.node,wrong);
}

#[test]
fn selected_source_result_uses_actual_inherited_owner_overload_and_covariant_provider() {
    let source=r#"interface Producer<T,E extends Throwable>{T apply(String text)throws E;}
        class Token {} class ChildToken extends Token {}
        class Body { public ChildToken apply(String text){return new ChildToken();} public String apply(Object other){return "other";} }
        class Callback extends Body implements Producer<Token,Exception> {}
        class GenericBody<U>{public U apply(String text){return null;}}
        class GenericCallback extends GenericBody<Token> implements Producer<Token,Exception>{}
        class Use { static Producer<Token,Exception> view(Callback value){return value;} }"#;
    let (program,facts,reps,usage)=prepared(source);
    let mut state=collect_signature_constraints_with_representations(&program,&reps,&usage,&facts);
    let source=method_node(&program,"Use","view");
    add_collection_storage_constraint_scoped(&mut state,&source,SignatureConstraint::RequiredNestedNativeAllocation{path:vec![0],placement:crate::storage_strategy::StoragePlacement::new(true,false,false)},None);
    let inventory=native_contract_inventory(&program,&state,&reps,&facts,&usage);
    let selected=inventory.source_producer_result_domains.iter().find(|domain|domain.callback_owner.name=="Callback").unwrap();
    assert_eq!(selected.provider.name,"ChildToken");
    let SignatureDependencyNode::MethodReturn{method}= &selected.result.node else{panic!("method return");};
    assert_eq!(method.type_name(),"Body");
    assert_eq!(selected.selection.return_type(),&crate::parser::parse_type("ChildToken"));
    assert!(!inventory.source_producer_result_domains.iter().any(|domain|domain.callback_owner.name=="GenericCallback"),"uninstantiated inherited U cannot become a same-spelled SOURCE provider");
}

#[test]
fn selected_source_result_rejects_declaration_only_and_replaced_selected_method() {
    let (program,facts,reps,_)=prepared(source_result_fixture());
    let owner=program.types.iter().find(|owner|owner.name=="SourceResultState").unwrap();
    let method=owner.members.iter().find_map(|member|match member {Member::Method(method)if method.name=="apply"=>Some(method),_=>None}).unwrap();
    let receipt=crate::source_callback_erasure::SelectedProducerResult::capture(owner,method,&program,&facts,&reps).unwrap();
    for provenance in [FactProvenance::UserOverride,FactProvenance::ExternalLibraryPack] {
        let mut replaced=facts.clone();
        replaced.external_crate_api_mapping_facts.push(crate::facts::ExternalCrateApiMappingFact {
            receiver_type:owner.name.clone(),method_name:method.name.clone(),arg_count:Some(method.params.len()),
            rust_name:method.name.clone(),provenance,
        });
        assert!(!receipt.current(&replaced,&reps),"same Rust method spelling cannot inherit original body authority");
        assert!(crate::source_callback_erasure::SelectedProducerResult::capture(owner,method,&program,&replaced,&reps).is_none());
    }
    let mut declaration_only=program.clone();
    let owner=declaration_only.types.iter_mut().find(|owner|owner.name=="SourceResultState").unwrap();
    let method=owner.members.iter_mut().find_map(|member|match member {Member::Method(method)if method.name=="apply"=>Some(method),_=>None}).unwrap();
    method.body=None;
    let owner=declaration_only.types.iter().find(|owner|owner.name=="SourceResultState").unwrap();
    let method=owner.members.iter().find_map(|member|match member {Member::Method(method)if method.name=="apply"=>Some(method),_=>None}).unwrap();
    assert!(crate::source_callback_erasure::SelectedProducerResult::capture(owner,method,&declaration_only,&facts,&reps).is_none());
    let ty=crate::parser::parse_type("SourceResultProducer<?,?>");
    let header=crate::source_callback_erasure::SourceProducerResultHeader::capture(&ty,&[],&program,&facts,&reps).unwrap();
    let mut replaced=facts.clone();
    replaced.external_rust_result_facts.push(crate::facts::ExternalRustResultFact {
        receiver_type:Some("SourceResultProducer".into()),method_name:"apply".into(),arg_count:Some(1),returns_result:true,provenance:FactProvenance::UserOverride,
    });
    assert!(!header.matches(&ty,&[0],&replaced,&reps));
}

/// Diagnostic preparation follows the batch original-unit pipeline and stops
/// at constraints/inventory. It does not lower or emit a translated program.
fn diagnostic_prepared_units(sources:&[&str])->(Program,FactSet,RepresentationPlan,UsageFacts) {
    let mut units=sources.iter().map(|source|crate::parser::parse_java_source(source)).collect::<Vec<_>>();
    assert!(units.iter().all(|unit|!unit.diagnostics.has_errors()));
    let census={
        let mut rows=units.iter_mut().zip(sources).map(|(unit,source)|(&mut unit.program,*source)).collect::<Vec<_>>();
        crate::original_string_type_binding::bind_raw_units_with_receipt(&mut rows).unwrap()
    };
    let scopes=crate::scoped_type_parameters::original_scopes_for_programs(&units.iter().map(|unit|&unit.program).collect::<Vec<_>>());
    let mut names=std::collections::BTreeSet::new();
    if let Ok(scopes)=&scopes {scopes.reserve_identifiers(&mut names);}
    for (unit,source) in units.iter_mut().zip(sources) {
        assert!(crate::prepare_program_after_parse_with_scopes(&mut unit.program,source,&scopes,&mut names).is_empty());
    }
    {
        let mut programs=units.iter_mut().map(|unit|&mut unit.program).collect::<Vec<_>>();
        crate::qualify_duplicate_program_type_names(&mut programs);
        let binders=crate::scoped_type_parameters::BinderCatalog::collect_many(&mut programs);
        for program in &mut programs {assert!(binders.normalize(program).is_empty());}
        crate::resolve::normalize_native_optional_units(&mut programs);
    }
    let mut program=Program::default();
    for unit in &units {crate::merge_program_context(&mut program,unit.program.clone());}
    let prepared=census.seal_prepared(&program,&units.iter().map(|unit|&unit.program).collect::<Vec<_>>(),crate::original_string_type_binding::PreparedNamespaceMerge::Empty).unwrap();
    let symbols=crate::resolve::source_symbols_from_prepared_original_types(&program,prepared).unwrap();
    let mut facts=crate::stdlib::rust_stdlib_signature_facts();facts.java_string_identity_representation=true;
    let resolved=crate::resolve::resolve_prepared_program_with_source_symbols_and_facts(&program,crate::diagnostics::DiagnosticBag::new(),&symbols,&facts);
    assert!(!resolved.diagnostics.has_errors(),"{:?}",resolved.diagnostics);
    facts.extend_from(resolved.facts);
    let program=resolved.program;
    let semantic=crate::semantic_analysis::analyze_program(&program,&facts,&FactSet::default());
    facts=semantic.facts;
    facts.storage_strategies=crate::storage_strategy::plan_storage_strategies_from_facts(&program,&semantic.usage,&facts);
    let aliases=symbols.current_prepared_source_aliases(&program).unwrap();
    let reps=crate::representation::plan_representations_with_prepared_source_aliases(&program,&facts,Some(&aliases));
    (program,facts,reps,semantic.usage)
}

#[test]
fn nested_fluent_source_producer_first_insertion_diagnostic() {
    const INTERFACE:&str="interface Producer<T,E extends Throwable>{T apply(String text)throws E;}";
    const BODY:&str=r#"class NestedFlow {
        static final class Token {int value; Token(int value){this.value=value;}}
        static final class Sentinel extends Exception {}
        static final class Stateful implements Producer<Token,Sentinel> {
            final Token token;int calls;
            Stateful(Token token){this.token=token;}
            public Token apply(String text)throws Sentinel{calls++;token.value++;return token;}
        }
        static final class Builder {
            private Producer<?,?> saved;
            public Builder converter(final Producer<?,?> converter){this.saved=converter;return this;}
        }
        static Producer<Token,?> alias(Stateful original){return original;}
        public static void main(String[] args)throws Throwable {
            Token original=new Token(1);Stateful state=new Stateful(original);
            Builder builder=new Builder().converter(state);
            Producer<Token,?> first=alias(state);
            Object result=first.apply("one");
            if(result!=original || state.calls!=1)throw new AssertionError();
        }
    }"#;
    let single=format!("{INTERFACE}\n{BODY}");
    let imported_interface=format!("package selected; public {INTERFACE}");
    let imported_body=format!("import selected.Producer; {BODY}");
    for (label,sources) in [("nested_single",vec![single.as_str()]),("nested_imported_two_units",vec![imported_interface.as_str(),imported_body.as_str()])] {
        with_source_allocation_trace("state",&[0],"Stateful",|| {
            eprintln!("SOURCE_ALLOCATION_TRACE case={label} phase=prepare");
            let (program,facts,reps,usage)=diagnostic_prepared_units(&sources);
            if label=="nested_imported_two_units" {
                assert_eq!(program.package.as_deref(),Some("selected"));
                let owner=reps.current_source_owner_in_program("NestedFlow.Token",&facts,&program);
                assert_eq!(owner,Some("NestedFlow.Token"));
                assert!(crate::inherited_members::find_type_decl_for_owner_context(&program,"",owner.unwrap()).is_none(),
                    "aggregate-package visibility lookup differs from authenticated exact identity retrieval");
                eprintln!("SOURCE_ALLOCATION_TRACE proved aggregate_package={:?} exact_prepared_owner={owner:?} aggregate_visibility_lookup=None",program.package);
            }
            let collected=collect_signature_constraints_with_representations(&program,&reps,&usage,&facts);
            let target=collected.method_allocation_slots.keys().find(|node|matches!(node,
                SignatureDependencyNode::MethodLocal{method,binding:Some(binding),..}if method.rust_name=="main"&&binding.name()=="state")).unwrap().clone();
            let source=collected.method_allocation_slots.keys().find(|node|matches!(node,
                SignatureDependencyNode::MethodParam{method,index:0,..}if method.rust_name=="converter")).unwrap().clone();
            eprintln!("SOURCE_ALLOCATION_TRACE case={label} initial_coordinates={}",collected.source_producer_allocation_coordinates.trace_reason(Some(&source),&target,&[0]));
            trace_source_allocation_constraints("natural_collected",&collected);
            for (left,right,retain,projection) in native_collection_storage_edges(&collected,&usage) {
                if source_allocation_trace_matches(&left.0,&left.1)||source_allocation_trace_matches(&right.0,&right.1) {
                    eprintln!("SOURCE_ALLOCATION_TRACE case={label} initial_edge left={left:?} right={right:?} retain={retain} projection={projection:?}");
                }
            }
            for (phase,mut state) in [("natural",collected.clone()),("EXPLICIT_SYNTHETIC_RESULT_DEMAND",collected)] {
                eprintln!("SOURCE_ALLOCATION_TRACE case={label} phase={phase}");
                if phase=="EXPLICIT_SYNTHETIC_RESULT_DEMAND" {
                    let inserted=add_collection_storage_constraint_scoped(&mut state,&source,SignatureConstraint::RequiredNestedNativeAllocation{
                        path:vec![0],placement:crate::storage_strategy::StoragePlacement::new(true,false,false)},None);
                    eprintln!("SOURCE_ALLOCATION_TRACE case={label} explicitly_seeded_builder_param={inserted}");
                }
                let (state,iterations)=solve_signature_constraints_to_fixpoint(state,&usage);
                trace_source_allocation_constraints(phase,&state);
                let inventory=native_contract_inventory(&program,&state,&reps,&facts,&usage);
                let malformed=inventory.requirements.iter().filter(|required|required.slot.node==target&&required.slot.path==[0]).count();
                eprintln!("SOURCE_ALLOCATION_TRACE case={label} phase={phase} iterations={iterations} state_path0_requirements={malformed} final_coordinates={}",state.source_producer_allocation_coordinates.trace_reason(Some(&source),&target,&[0]));
            }
        });
    }
}

#[test]
fn prepared_result_provider_identity_survives_mixed_packages_order_and_nested_shadow() {
    const INTERFACE:&str="package selected; public interface Producer<T,E extends Throwable>{T apply(String text)throws E;}";
    const BODY:&str=r#"import selected.Producer;
        class NestedFlow {
            private static final class Token {}
            static final class Stateful implements Producer<Token,Exception> {
                final Token token=new Token();
                public Token apply(String text){return token;}
            }
            static final class Builder {
                Producer<?,?> saved;
                Builder converter(Producer<?,?> converter){saved=converter;return this;}
            }
            static void main(){Stateful state=new Stateful();new Builder().converter(state);}
        }
        class Token {}
    "#;
    const FOREIGN:&str="package foreign; class Token {}";
    for sources in [vec![INTERFACE,BODY,FOREIGN],vec![BODY,INTERFACE,FOREIGN],vec![FOREIGN,BODY,INTERFACE]] {
        let (program,facts,reps,usage)=diagnostic_prepared_units(&sources);
        let owner=reps.current_source_owner_in_program("NestedFlow.Token",&facts,&program).unwrap();
        assert_eq!(owner,"NestedFlow.Token");
        assert!(crate::inherited_members::find_type_decl_for_owner_context(&program,"",owner).is_none(),
            "named aggregate package must not supply access context for a default-package result identity");
        let mut state=collect_signature_constraints_with_representations(&program,&reps,&usage,&facts);
        let source=state.method_allocation_slots.keys().find(|node|matches!(node,
            SignatureDependencyNode::MethodParam{method,index:0,..}if method.rust_name=="converter")).unwrap().clone();
        let target=state.method_allocation_slots.keys().find(|node|matches!(node,
            SignatureDependencyNode::MethodLocal{method,binding:Some(binding),..}if method.rust_name=="main"&&binding.name()=="state")).unwrap().clone();
        let demand=SignatureConstraint::RequiredNestedNativeAllocation{path:vec![0],placement:crate::storage_strategy::StoragePlacement::new(true,false,false)};
        assert!(!source_value_allocation_transfer_allowed(&state,&source,&target,&demand));
        add_collection_storage_constraint_scoped(&mut state,&source,demand,None);
        let (state,_)=solve_signature_constraints_to_fixpoint(state,&usage);
        let inventory=native_contract_inventory(&program,&state,&reps,&facts,&usage);
        assert!(!inventory.requirements.iter().any(|required|required.slot.node==target&&required.slot.path==[0]));
        let selected=inventory.source_producer_result_domains.iter().find(|domain|domain.callback_owner.name=="NestedFlow.Stateful").unwrap();
        assert_eq!(selected.provider.name,"NestedFlow.Token");
        assert_eq!(selected.result_java_type,crate::parser::parse_type("NestedFlow.Token"));
        assert_eq!(selected.result.node,SignatureDependencyNode::MethodReturn{method:selected.selection.key()});
        assert!(inventory.requirements.iter().any(|required|required.slot==selected.result),
            "the actual returned provider obligation must survive instead of dropping state[0]");
        let mut replaced=facts.clone();
        replaced.external_crate_type_mapping_facts.push(crate::facts::ExternalCrateTypeMappingFact {
            type_name:"NestedFlow.Token".into(),rust_type_name:"NestedFlow_Token".into(),reference_identity_method:None,provenance:FactProvenance::UserOverride});
        assert!(reps.current_source_owner_in_program("NestedFlow.Token",&replaced,&program).is_none());
        let replaced_state=collect_signature_constraints_with_representations(&program,&reps,&usage,&replaced);
        assert!(source_value_allocation_transfer_allowed(&replaced_state,&source,&target,
            &SignatureConstraint::RequiredNestedNativeAllocation{path:vec![0],placement:crate::storage_strategy::StoragePlacement::new(true,false,false)}),
            "a replacement provider cannot borrow the selected original result projection");
    }
}

#[test]
fn prepared_nested_result_declaration_retrieval_preserves_census_scope_and_backend_guards() {
    const BODY:&str=r#"class Holder {
        interface Producer<T,E extends Throwable>{T apply(String text)throws E;}
        static final class Token {}
    }
    interface Producer<T,E extends Throwable>{T apply(String text)throws E;}"#;
    const NAMED:&str="package unrelated; class Noise {}";
    for sources in [vec![BODY,NAMED],vec![NAMED,BODY]] {
        let (program,facts,reps,_)=diagnostic_prepared_units(&sources);
        assert_eq!(program.package.as_deref(),Some("unrelated"));
        let owner=reps.current_source_owner_in_program("Holder.Producer",&facts,&program).unwrap();
        assert_eq!(owner,"Holder.Producer");
        assert!(crate::inherited_members::find_type_decl_for_owner_context(&program,"",owner).is_none());
        let declaration=reps.current_source_declaration_in_program("Holder.Producer",&facts,&program).unwrap();
        assert_eq!(declaration.name,"Holder.Producer");
        let ty=crate::parser::parse_type("Holder.Producer<?,?>");
        let header=crate::source_callback_erasure::SourceProducerResultHeader::capture(&ty,&[],&program,&facts,&reps).unwrap();
        assert!(header.matches(&ty,&[0],&facts,&reps));
        assert!(crate::source_callback_erasure::SourceProducerResultHeader::capture(&ty,&["Holder".into()],&program,&facts,&reps).is_none());
        assert!(reps.current_source_declaration_in_program("foreign.Holder.Producer",&facts,&program).is_none());
        let mut duplicate=program.clone();
        duplicate.types.push(program.types.iter().find(|owner|owner.name=="Holder").unwrap().clone());
        assert!(reps.current_source_declaration_in_program("Holder.Producer",&facts,&duplicate).is_none(),"exact duplicate declaration invalidates the prepared census");
        let mut stale=program.clone();
        let holder=stale.types.iter_mut().find(|owner|owner.name=="Holder").unwrap();
        let producer=holder.members.iter_mut().find_map(|member|match member{Member::Type(owner)if owner.name=="Holder.Producer"=>Some(owner),_=>None}).unwrap();
        let method=producer.members.iter_mut().find_map(|member|match member{Member::Method(method)=>Some(method),_=>None}).unwrap();
        method.return_type=JavaType::String;
        assert!(crate::source_callback_erasure::SourceProducerResultHeader::capture(&ty,&[],&stale,&facts,&reps).is_none(),"identity retrieval cannot authorize a changed producer declaration body/schema");
        let mut replaced=facts.clone();
        replaced.external_crate_type_mapping_facts.push(crate::facts::ExternalCrateTypeMappingFact {
            type_name:"Holder.Producer".into(),rust_type_name:"Holder_Producer".into(),reference_identity_method:None,provenance:FactProvenance::UserOverride});
        assert!(reps.current_source_declaration_in_program("Holder.Producer",&replaced,&program).is_none());
        assert!(!header.matches(&ty,&[0],&replaced,&reps));
    }
}
