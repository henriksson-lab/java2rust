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
