use super::*;

fn planned(source: &str) -> (Program, FactSet, RepresentationPlan) {
    let mut parsed = crate::parser::parse_java_source(source);
    assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
    let census = crate::original_string_type_binding::bind_raw_units_with_receipt(
        &mut [(&mut parsed.program, source)]).expect("actual original TYPE census");
    assert!(crate::prepare_program_after_parse(&mut parsed.program, source).is_empty());
    crate::qualify_duplicate_program_type_names(&mut [&mut parsed.program]);
    let binders = crate::scoped_type_parameters::BinderCatalog::collect(&mut parsed.program);
    assert!(binders.normalize(&mut parsed.program).is_empty());
    crate::resolve::normalize_native_optional_units(&mut [&mut parsed.program]);
    let prepared = census.seal_prepared(&parsed.program, &[&parsed.program],
        crate::original_string_type_binding::PreparedNamespaceMerge::PrimaryInput).unwrap();
    let symbols = crate::resolve::source_symbols_from_prepared_original_types(&parsed.program, prepared).unwrap();
    let mut facts = crate::stdlib::rust_stdlib_signature_facts();
    facts.java_string_identity_representation = true;
    let resolved = crate::resolve::resolve_prepared_program_with_source_symbols_and_facts(
        &parsed.program, parsed.diagnostics, &symbols, &facts);
    assert!(!resolved.diagnostics.has_errors(), "{:?}", resolved.diagnostics);
    facts.extend_from(resolved.facts);
    let semantic = crate::semantic_analysis::analyze_program(&resolved.program, &facts, &FactSet::default());
    let facts = semantic.facts;
    let aliases = symbols.current_prepared_source_aliases(&resolved.program).expect("current original namespace");
    let representations = plan_representations_with_prepared_source_aliases(&resolved.program, &facts, Some(&aliases));
    (resolved.program, facts, representations)
}
const SOURCE: &str = r#"package producer;
class Token { int value; }
interface Producer<T,E extends Throwable> {
    T apply(String input) throws E;
    default int count() { return 3; }
}"#;
fn producer(program: &Program) -> &TypeDecl {
    program.types.iter().find(|ty| ty.kind == TypeKind::Interface).unwrap()
}
#[test]
fn authenticated_typed_raw_and_wildcard_views_render_one_header_without_changing_nominal_types() {
    let (program, facts, reps) = planned(SOURCE);
    let owner = producer(&program);
    let proof = reps.source_producer_declaration(owner, &program, &facts).expect("authentic declaration product");
    assert!(proof.original_owner().matches_type_declaration(owner));
    assert_eq!(proof.roles().result_parameter, 0);
    assert_eq!(proof.roles().effect_parameters, [1]);
    let effective = EffectiveFacts::new(&facts);
    let mut rendered_views = Vec::new();
    let render_arg = |index, arg: &JavaType| crate::slot_render::rust_type_for_source_generic_argument(
        &owner.name, index, arg, &effective, &reps);
    for result in [JavaType::Named { name: "producer.Token".into(), args: vec![] },
        JavaType::Wildcard(None), JavaType::Named { name: owner.type_params[0].clone(), args: vec![] }] {
        assert_eq!(render_arg(0, &result), crate::rust_ir::RustType::Named("JavaErasedValue".into()));
        let nominal = JavaType::Named { name: owner.name.clone(), args: vec![result, JavaType::Named { name: "java.lang.Exception".into(), args: vec![] }] };
        let shape = crate::shape_projection::storage_shape_for_java_type(&reps, nominal.clone());
        rendered_views.push(crate::slot_render::rust_type_for_slot_with_facts_and_representations(&shape, &facts, &reps));
        assert!(reps.uses_erased_producer_result(&nominal));
        assert_eq!(shape.java_ty, nominal);
        assert_eq!(shape.nominal_java_type(), &nominal);
    }
    assert_eq!(render_arg(1, &JavaType::Named { name: "java.lang.Exception".into(), args: vec![] }), crate::rust_ir::RustType::Named("JavaException".into()));
    let raw = JavaType::Named { name: owner.name.clone(), args: vec![] };
    assert!(reps.uses_erased_producer_result(&raw));
    let raw_shape = crate::shape_projection::storage_shape_for_java_type(&reps, raw.clone());
    let rendered = crate::slot_render::rust_type_for_slot_with_facts_and_representations(&raw_shape, &facts, &reps);
    assert!(rendered_views.iter().all(|view| view == &rendered), "all nominal views share one physical header: {rendered_views:?} vs {rendered:?}");
    let text = crate::emit::emit_type(&rendered);
    assert!(text.contains("JavaErasedValue") && text.contains("JavaException"), "raw view must not omit physical trait arguments: {text}");
    assert_eq!(raw_shape.java_ty, raw);
    // Existing raw classifier does not become a typed/header authority.
    let legacy = plan_representations(&program, &facts);
    assert!(legacy.producer_erasure_contract(owner).is_some());
    assert!(legacy.source_producer_declaration(owner, &program, &facts).is_none());
    assert!(!legacy.uses_erased_producer_result(&JavaType::Named { name: owner.name.clone(), args: vec![JavaType::Named { name:"producer.Token".into(),args:vec![] }, JavaType::Named { name:"java.lang.Exception".into(),args:vec![] }] }));
}

#[test]
fn current_namespace_sam_default_and_binder_snapshots_are_not_reusable_after_edits() {
    let (program, facts, reps) = planned(SOURCE);
    let original = producer(&program);
    for change in 0..4 {
        let mut stale = program.clone();
        if change == 0 { stale.package = Some("foreign".into()); }
        else {
            let owner = stale.types.iter_mut().find(|ty|ty.kind==TypeKind::Interface).unwrap();
            match change {
                1 => owner.type_params.reverse(),
                2 => { let sam = owner.members.iter_mut().find_map(|m|if let Member::Method(m)=m { m.body.is_none().then_some(m) }else{None}).unwrap(); sam.return_type = JavaType::String; },
                _ => { let default = owner.members.iter_mut().find_map(|m|if let Member::Method(m)=m { m.body.is_some().then_some(m) }else{None}).unwrap(); default.body = None; },
            }
        }
        assert!(reps.source_producer_declaration(producer(&stale), &stale, &facts).is_none(), "change{change}");
        assert!(reps.source_producer_declaration(original, &stale, &facts).is_none(), "old declaration cannot validate changed current program{change}");
    }
    let mut ambiguous = reps.clone();
    ambiguous.prepared_source_aliases.insert(original.name.clone(), None);
    assert!(ambiguous.source_producer_declaration_for_name(&original.name, &facts).is_none());
}

#[test]
fn foreign_or_custom_owner_cannot_borrow_the_same_runtime_spelling_or_early_product() {
    let (program, facts, reps) = planned(SOURCE);
    let owner = producer(&program);
    assert!(reps.source_producer_declaration_for_name("foreign.Producer", &facts).is_none());
    let mut mapped = facts.clone();
    mapped.external_crate_type_mapping_facts.push(crate::facts::ExternalCrateTypeMappingFact {
        type_name: owner.name.clone(), rust_type_name: "Producer<JavaErasedValue, JavaException>".into(),
        reference_identity_method: None, provenance: FactProvenance::UserOverride,
    });
    assert!(reps.source_producer_declaration(owner, &program, &mapped).is_none());
    assert!(reps.source_producer_declaration_for_name(&owner.name, &mapped).is_none());
}

#[test]
fn dependent_inputs_and_bounded_results_do_not_acquire_the_new_physical_projection() {
    for source in ["interface Consumer<T> { T apply(T value); }", "interface Bound<T extends Number> { T apply(String value); }", "class Failure extends RuntimeException {} interface Shadow<T,E extends Failure> { T apply(String value) throws E; }"] {
        let (program, facts, reps) = planned(source);
        let owner = producer(&program);
        assert!(reps.source_producer_declaration(owner, &program, &facts).is_none());
    }
}
