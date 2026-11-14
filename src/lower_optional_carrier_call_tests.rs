use super::*;
const SOURCE: &str = include_str!("../tests/fixtures/field_header/SourceFieldHeaderProbe.java");

fn planned() -> crate::BatchTranslationContextBuild {
    let parsed = crate::parser::parse_java_source(SOURCE);
    assert!(!parsed.diagnostics.has_errors());
    let mut program = parsed.program;
    let receipt = crate::original_string_type_binding::bind_raw_units_with_receipt(
        &mut [(&mut program, SOURCE)],
    ).unwrap();
    crate::prepare_program_after_parse(&mut program, SOURCE);
    {
        let mut units = [&mut program];
        crate::qualify_duplicate_program_type_names(&mut units);
        let catalog = crate::scoped_type_parameters::BinderCatalog::collect_many(&mut units);
        catalog.normalize(units[0]);
        crate::resolve::normalize_native_optional_units(&mut units);
    }
    let prepared = receipt.seal_prepared(&program, &[&program],
        crate::original_string_type_binding::PreparedNamespaceMerge::Empty).unwrap();
    let mut emission = crate::source_emission::SourceEmissionPlan::default();
    emission.add_program(&program);
    crate::build_batch_translation_context(program, Program::default(), true,
        &crate::effective_external_facts_with_stdlib(&FactSet::default(), None),
        &emission, None, std::time::Instant::now(), Some(prepared))
}

#[test]
fn prepared_generic_optional_calls_borrow_complete_mutable_and_immutable_headers() {
    let build = planned(); let context = &build.context;
    let program = &context.support_program;
    let owner = program.types.iter().find(|ty|ty.source_names.as_ref()
        .is_some_and(|names|names.canonical == "p.SourceFieldHeaderProbe")).unwrap();
    let run = owner.members.iter().find_map(|m|match m {
        Member::Method(m) if m.name == "run" => Some(m), _=>None,
    }).unwrap();
    let signature = context.signatures.method_signature(owner, run).unwrap();
    let mut env = shape_env_for_method(owner, run, signature, &context.signatures);
    for stmt in run.body.as_ref().unwrap().statements.iter().take(2) {
        learn_stmt_shapes(stmt, &mut env, &[], &context.signatures);
    }
    let facts = &context.semantic.facts;
    let index = facts.external_lookup_index();
    let callable = &context.callable_context;
    let analysis = CallableAnalysis::new(&context.semantic.usage, &callable.exceptions, &callable.fallibility);
    let base = super::tests::lower_test_ctx_with_facts(facts.clone());
    let ctx = LowerCtx {
        program, facts, external_index: &index, source_symbols: &context.source_symbols,
        representations: &context.representations, signatures: &context.signatures,
        callable_analysis: &analysis, call_graph: &callable.call_graph,
        prepared_original_types: callable.prepared_original_types.as_ref(),
        exceptions: &callable.exceptions, support_local_type_program: program,
        source_summary_type_program: &context.summary_program,
        source_emission: &callable.source_emission, context_sources_are_emitted: true,
        current_type: Some(&owner.name), current_method: Some(&run.name),
        current_method_decl: Some(run), result_propagation_mode: ResultPropagationMode::Propagate,
        ..base
    };
    let mut calls = Vec::new();
    crate::semantic_analysis::walk_block_exprs(run.body.as_ref().unwrap(), &mut |expr| {
        if let Expr::Call { resolved: Some(call), args, .. } = expr {
            if call.invocation.as_ref().is_some_and(|r| matches!(r.declaration.java_name.as_str(), "same" | "missing")) {
                calls.push((call.clone(), args.clone()));
            }
        }
    });
    assert_eq!(calls.len(), 4, "all mutable/immutable same/missing source calls are covered");
    let mut owners = std::collections::BTreeSet::new();
    for (call, args) in &calls {
        assert!(call.invocation_is_consistent());
        assert!(call.invocation.as_ref().unwrap().generic_formal_argument(1));
        let target = CallTargetPlan::StaticSelf { rust_name: &call.rust_name };
        let ArgumentLoweringPlan::Shaped(shapes) = emitted_source_call_argument_plan(
            &target, Some(call), args.len(), ctx).unwrap() else {panic!("selected source ABI");};
        let target = &shapes[1];
        assert_eq!(target.borrow_target, crate::slot_shape::BorrowTarget::Carrier,
            "actual selected generic signature supplies the role");
        let actual = physical_call_value_shape(&args[1], &env, ctx);
        let actual_ty = crate::emit::emit_type(&rust_type_for_slot_with_facts_and_representations(
            &actual, facts, &context.representations));
        assert!(actual_ty.starts_with("Option<") && actual_ty.contains("Arc<"), "{actual_ty}");
        owners.insert(actual_ty.clone());
        assert!(optional_source_argument_has_selected_carrier(&actual, target, ctx));
        let result = optional_argument_borrow_lowered_type_for_target(
            &actual, actual.optional_element_type().unwrap(), target, ctx).unwrap();
        let LoweredType::OptionalElementBorrow { option_shape, element_shape, .. } = result else {panic!()};
        assert_eq!(*option_shape, actual);
        assert_eq!(element_shape.borrow_target, crate::slot_shape::BorrowTarget::Carrier);
        let rendered = crate::emit::emit_expr(&lower_optional_argument_for_borrowed_target(
            &args[1], &env, target, &actual, ctx).unwrap());
        assert!(rendered.contains(".as_ref()") && !rendered.contains("&**value"), "{rendered}");
        let mut payload = target.clone(); payload.borrow_target = crate::slot_shape::BorrowTarget::Payload;
        assert!(!optional_source_argument_has_selected_carrier(&actual, &payload, ctx));
        let raw = crate::representation::plan_representations(program, facts);
        assert!(!optional_source_argument_has_selected_carrier(&actual, target,
            LowerCtx { representations: &raw, ..ctx }), "missing current receipt cannot transport Carrier");
        let mut overridden = facts.clone();
        let element = actual.optional_element_type().unwrap();
        let JavaType::Named { name, .. } = element else {panic!()};
        overridden.hierarchy_overrides.push(crate::facts::HierarchyOverride {
            type_name: name, strategy: HierarchyStrategy::ErasedObject,
            provenance: crate::facts::FactProvenance::UserOverride,
        });
        assert!(!optional_source_argument_has_selected_carrier(&actual, target,
            LowerCtx { facts: &overridden, ..ctx }));
    }
    assert_eq!(owners.len(), 2);
    assert!(owners.iter().any(|ty|ty.contains("Mutex<")), "mutable source header covered");
    assert!(owners.iter().any(|ty|!ty.contains("Mutex<")), "immutable source header covered");
}

#[test]
fn selected_optional_role_transport_preserves_producer_axes_and_rejects_owned_target() {
    let mut option = RustSlotShape::for_storage(crate::types::optional_java_type(
        JavaType::Named { name: "Item".into(), args: vec![] }));
    option.native_allocation = crate::storage_strategy::StoragePlacement::new(true, true, true);
    let mut target = option.clone(); target.ownership = OwnershipShape::SharedBorrow;
    target.borrow_target = crate::slot_shape::BorrowTarget::Carrier;
    let actual = LoweredType::optional_element_borrow_from_option_shape_for_target(
        option.clone(), option.optional_element_type().unwrap(), &target, &FactSet::default()).unwrap();
    let LoweredType::OptionalElementBorrow { option_shape, element_shape, .. } = actual else {panic!()};
    assert_eq!(*option_shape, option);
    assert_eq!(element_shape.native_allocation, option.native_allocation);
    assert_eq!(element_shape.borrow_target, target.borrow_target);
    target.ownership = OwnershipShape::Owned;
    assert!(LoweredType::optional_element_borrow_from_option_shape_for_target(
        option.clone(), option.optional_element_type().unwrap(), &target, &FactSet::default()).is_none());
}
