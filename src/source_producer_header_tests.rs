use super::*;

const SOURCE: &str = r#"package producer;
class Token { int value; }
interface Producer<T,E extends Throwable> {
    T apply(String input) throws E;
    default int count() { return 3; }
}
class Stateful implements Producer<Token,RuntimeException> {
    Token token = new Token(); int calls;
    public Token apply(String input) { calls++; return token; }
    public int count() { return calls; }
}
class Holder {
    static Stateful shared = new Stateful();
    static Producer<Token,RuntimeException> value = shared;
    static Producer<Token,RuntimeException> callback = input -> shared.apply(input);
}"#;

fn finalized() -> (Program, FactSet, crate::representation::RepresentationPlan, crate::signature::SignaturePlan) {
    let mut parsed = crate::parser::parse_java_source(SOURCE);
    assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
    let census = crate::original_string_type_binding::bind_raw_units_with_receipt(&mut [(&mut parsed.program,SOURCE)]).unwrap();
    assert!(crate::prepare_program_after_parse(&mut parsed.program,SOURCE).is_empty());
    crate::qualify_duplicate_program_type_names(&mut [&mut parsed.program]);
    let binders=crate::scoped_type_parameters::BinderCatalog::collect(&mut parsed.program);
    assert!(binders.normalize(&mut parsed.program).is_empty());
    crate::resolve::normalize_native_optional_units(&mut [&mut parsed.program]);
    let prepared=census.seal_prepared(&parsed.program,&[&parsed.program],crate::original_string_type_binding::PreparedNamespaceMerge::PrimaryInput).unwrap();
    let symbols=crate::resolve::source_symbols_from_prepared_original_types(&parsed.program,prepared).unwrap();
    let mut facts=crate::stdlib::rust_stdlib_signature_facts(); facts.java_string_identity_representation=true;
    let resolved=crate::resolve::resolve_prepared_program_with_source_symbols_and_facts(&parsed.program,parsed.diagnostics,&symbols,&facts);
    assert!(!resolved.diagnostics.has_errors(),"{:?}",resolved.diagnostics);
    facts.extend_from(resolved.facts);
    let program=resolved.program;
    let semantic=crate::semantic_analysis::analyze_program(&program,&facts,&FactSet::default());
    facts=semantic.facts;
    facts.storage_strategies=crate::storage_strategy::plan_storage_strategies_from_facts(&program,&semantic.usage,&facts);
    let aliases=symbols.current_prepared_source_aliases(&program).unwrap();
    let mut reps=crate::representation::plan_representations_with_prepared_source_aliases(&program,&facts,Some(&aliases));
    reps.project_source_hierarchy_carriers_into_facts(&mut facts);
    let signatures=crate::signature::solve_signatures_and_provider_storage(&program,&mut reps,&semantic.usage,&mut facts,&program,None).into_parts().0;
    reps.source_generic_allocations=signatures.source_generic_allocations.clone(); reps.install_hierarchy_products(&program,&signatures);
    (program,facts,reps,signatures)
}
fn interface(program:&Program)->&TypeDecl { program.types.iter().find(|ty|ty.kind==TypeKind::Interface).unwrap() }

#[test]
fn settled_original_producer_keeps_canonical_result_and_typed_concrete_method_separate() {
    let (program,facts,reps,signatures)=finalized(); let owner=interface(&program);
    let recipe=source_producer_header_recipe(owner,&program,&facts,&reps,&signatures).expect("actual settled original producer header");
    assert!(recipe.header.producer_originals.is_some());
    assert!(crate::erased_reference_storage::canonical_header_slot(&recipe.header.result,&facts));
    assert_eq!(recipe.header.result.nominal_java_type(),&recipe.declaration.method().return_type);
    let specialized=crate::representation_lowering::specialized_interface_method_return_shape(owner,recipe.declaration.method(),
        &crate::parser::parse_type("producer.Token"),&program,&signatures,&reps).unwrap();
    assert_eq!(specialized,recipe.header.result,"effective Token cannot replace physical canonical result");
    let concrete=program.types.iter().find(|ty|ty.name.ends_with("Stateful")).unwrap();
    let method=concrete.members.iter().find_map(|m|if let Member::Method(m)=m { (m.name=="apply").then_some(m) }else{None}).unwrap();
    let own=signatures.method_signature(concrete,method).unwrap().return_shape().unwrap();
    assert!(!crate::erased_reference_storage::canonical_header_slot(own,&facts),"ordinary concrete method retains typed result");
    assert!(format!("{:?}",own.nominal_java_type()).contains("Token"));
}

#[test]
fn typed_raw_wildcard_views_copy_same_physical_header_without_reading_result_argument() {
    let (program,facts,reps,signatures)=finalized();let owner=interface(&program);
    let variants=[vec![],vec![crate::parser::parse_type("producer.Token"),crate::parser::parse_type("RuntimeException")],vec![JavaType::Wildcard(None),JavaType::Wildcard(None)]];
    let mut headers=Vec::new();
    for args in variants {
        let nominal=JavaType::Named{name:owner.name.clone(),args};
        let mut slot=crate::shape_projection::storage_shape_for_java_type(&reps,nominal.clone());slot.ownership=crate::slot_shape::OwnershipShape::Owned;slot.borrow_target=crate::slot_shape::BorrowTarget::Carrier;
        let recipe=source_producer_header_recipe_for_slot(&slot,&program,&facts,&reps,&signatures).expect("same authenticated erased physical header");
        assert_eq!(recipe.header.owner,nominal);assert_eq!(recipe.header.owned_shape.nominal_java_type(),&nominal);
        assert!(crate::source_interface_projection::current_header_copy_contract(&slot,Some(&program),Some(&signatures),&facts,&reps).is_some());
        headers.push(recipe.header.owned_rust_type);
    }
    assert!(headers.windows(2).all(|pair|pair[0]==pair[1]));
}

#[test]
fn stale_method_provider_and_missing_signature_do_not_receive_settled_recipe() {
    let (program,facts,reps,signatures)=finalized();let owner=interface(&program);
    assert!(source_producer_header_recipe(owner,&program,&facts,&reps,&crate::signature::SignaturePlan::default()).is_none());
    let mut stale=program.clone();let stale_owner=stale.types.iter_mut().find(|ty|ty.kind==TypeKind::Interface).unwrap();
    let method=stale_owner.members.iter_mut().find_map(|m|if let Member::Method(m)=m {m.body.is_some().then_some(m)}else{None}).unwrap();method.body=None;
    assert!(source_producer_header_recipe(interface(&stale),&stale,&facts,&reps,&signatures).is_none());
    let mut replaced=facts.clone();replaced.external_crate_type_mapping_facts.push(crate::facts::ExternalCrateTypeMappingFact{type_name:owner.name.clone(),rust_type_name:"Producer<JavaErasedValue,JavaException>".into(),reference_identity_method:None,provenance:crate::facts::FactProvenance::UserOverride});
    assert!(source_producer_header_recipe(owner,&program,&replaced,&reps,&signatures).is_none());
}
