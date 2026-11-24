use super::*;

fn context() -> LowerCtx<'static> {
    context_for_source("class EnumQueryOwner { enum Flag { ONE, TWO } static class Other {} }")
}

pub(super) fn context_for_source(source: &str) -> LowerCtx<'static> {
    // The enum operation consumes an authenticated current source declaration,
    // not merely a parser enum shape. Mirror the prepared production lane.
    let mut parsed = crate::parser::parse_java_source(source);
    assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
    let census = crate::original_string_type_binding::bind_raw_units_with_receipt(
        &mut [(&mut parsed.program, source)],
    ).expect("actual original TYPE census");
    assert!(crate::prepare_program_after_parse(&mut parsed.program, source).is_empty());
    crate::qualify_duplicate_program_type_names(&mut [&mut parsed.program]);
    let binders = crate::scoped_type_parameters::BinderCatalog::collect(&mut parsed.program);
    assert!(binders.normalize(&mut parsed.program).is_empty());
    crate::resolve::normalize_native_optional_units(&mut [&mut parsed.program]);
    let receipt = census.seal_prepared(&parsed.program, &[&parsed.program],
        crate::original_string_type_binding::PreparedNamespaceMerge::PrimaryInput).unwrap();
    let symbols = crate::resolve::source_symbols_from_prepared_original_types(&parsed.program, receipt.clone()).unwrap();
    let mut facts = crate::stdlib::rust_stdlib_signature_facts();
    facts.java_string_identity_representation = true;
    let resolved = crate::resolve::resolve_prepared_program_with_source_symbols_and_facts(
        &parsed.program, parsed.diagnostics, &symbols, &facts);
    assert!(!resolved.diagnostics.has_errors(), "{:?}", resolved.diagnostics);
    let program = Box::leak(Box::new(resolved.program));
    facts.extend_from(resolved.facts);
    let semantic = crate::semantic_analysis::analyze_program(program, &facts, &FactSet::default());
    let usage = Box::leak(Box::new(semantic.usage));
    let mut facts = semantic.facts;
    let lease = symbols.current_prepared_source_aliases(program)
        .expect("exact current prepared SOURCE alias lease");
    let mut representations = crate::representation::plan_representations_with_prepared_source_aliases(
        program, &facts, Some(&lease),
    );
    let signatures = crate::signature::solve_signatures_and_provider_storage(
        program, &mut representations, usage, &mut facts, program, None,
    ).into_parts().0;
    let facts = Box::leak(Box::new(facts));
    let representations = Box::leak(Box::new(representations));
    let signatures = Box::leak(Box::new(signatures));
    let summaries = Box::leak(Box::new(Program::default()));
    let callables = Box::leak(Box::new(plan_lowering_callable_context_with_original_types(
        program, summaries, true, facts, signatures, representations, Some(receipt.clone()),
    )));
    let mut emission = crate::source_emission::SourceEmissionPlan::default();
    emission.add_program(program);
    LowerCtx {
        program, support_local_type_program: program, source_summary_type_program: summaries,
        facts, representations, signatures,
        external_index: Box::leak(Box::new(facts.external_lookup_index())),
        source_symbols: Box::leak(Box::new(symbols)),
        prepared_original_types: Some(Box::leak(Box::new(receipt))),
        source_emission: Box::leak(Box::new(std::sync::Arc::new(emission))),
        context_sources_are_emitted: true,
        exceptions: &callables.exceptions,
        callable_analysis: Box::leak(Box::new(CallableAnalysis::new(usage, &callables.exceptions, &callables.fallibility))),
        ..super::tests::lower_test_ctx_with_facts(facts.clone())
    }
}
fn selected_shape(ctx: LowerCtx) -> RustSlotShape {
    let owner = ctx.program.types[0].members.iter().find_map(|member|
        if let Member::Type(ty) = member { (ty.kind == TypeKind::Enum).then_some(ty) } else { None }).unwrap();
    assert!(owner.original_declaration.as_ref().is_some_and(|id| id.matches_type_declaration(owner)),
        "the positive must carry an actual current original enum identity");
    assert!(ctx.representations.same_current_source_owner_in_program(
        &owner.name, &owner.name, ctx.facts, ctx.support_local_type_program),
        "representation must join the actual prepared SOURCE census");
    RustSlotShape::for_storage(JavaType::Named { name: owner.name.clone(), args: vec![] })
}
#[test]
fn actual_source_enum_query_erasure_uses_original_token_operation_once_and_keeps_null() {
    let ctx = context();
    for nullable in [false, true] {
        let mut actual = selected_shape(ctx);
        if nullable { actual.java_ty = crate::types::nullable_java_type(actual.java_ty); }
        assert!(source_enum_equals_header(&actual, ctx), "{actual:?}");
        let mut env = ShapeEnv::new();
        env.insert_local_shape("value", actual.clone());
        let mut target = RustSlotShape::for_storage(JavaType::Named { name:"java.lang.Object".into(),args:vec![] });
        target.java_ty = crate::types::nullable_java_type(target.java_ty);
        target.erased_reference_storage.require_canonical_at(&[]);
        let lowered = lower_canonical_erased_reference_for_slot(&Expr::Var("value".into(), Default::default()), &env, &Slot::Argument(target), ctx, &ExprRefinements::default())
            .expect("actual emitted SOURCE enum endpoint has a canonical operation");
        let text = crate::emit::emit_expr(&lowered);
        assert_eq!(text.matches("from_source_enum_with_object_equals").count(), 1, "{text}");
        assert!(!text.contains("__java_erased_reference_with_object_equals"), "an enum is not a SOURCE class-factory guess: {text}");
        assert_eq!(text.contains(".map("), nullable, "None is preserved without a check: {text}");
        assert!(!text.contains("expect(") && !text.contains("ok_or_else"), "{text}");
    }
}
#[test]
fn enum_query_endpoint_rejects_source_class_foreign_provider_and_missing_emission() {
    let ctx = context();let actual = selected_shape(ctx);
    // Retain the measured legacy setup as a negative: nominal enum shape
    // and an emission name alone cannot manufacture original declaration proof.
    let raw = super::tests::enum_payload_location_test_ctx_from_parsed(crate::parser::parse_java_source(
        "class EnumQueryOwner { enum Flag { ONE, TWO } static class Other {} }"));
    let raw_enum = raw.program.types[0].members.iter().find_map(|member|
        if let Member::Type(owner) = member { (owner.kind == TypeKind::Enum).then_some(owner) } else { None }).unwrap();
    let unproved = RustSlotShape::for_storage(JavaType::Named { name: raw_enum.name.clone(), args: vec![] });
    assert!(!source_enum_equals_header(&unproved, raw), "an unsealed raw enum endpoint is not an original token operation");
    let mut wrong = actual.clone();
    wrong.java_ty = JavaType::Named {name:"foreign.Flag".into(),args:vec![]};
    assert!(!source_enum_equals_header(&wrong,ctx));
    let other = ctx.program.types[0].members.iter().find_map(|member|
        if let Member::Type(ty) = member { (ty.kind == TypeKind::Class).then_some(ty) } else {None}).unwrap();
    wrong.java_ty = JavaType::Named{name:other.name.clone(),args:vec![]};
    assert!(!source_enum_equals_header(&wrong,ctx), "a SOURCE class cannot borrow enum final-equality permission");
    let mut mapped = ctx.facts.clone();
    let JavaType::Named{name,..}=&actual.java_ty else{unreachable!()};
    mapped.external_crate_type_mapping_facts.push(crate::facts::ExternalCrateTypeMappingFact {
        type_name:name.clone(),rust_type_name:crate::emit::emit_type(&rust_type_for_slot_with_facts_and_representations(&actual,ctx.facts,ctx.representations)),
        reference_identity_method:None,provenance:crate::facts::FactProvenance::UserOverride,
    });
    let mapped=LowerCtx{facts:Box::leak(Box::new(mapped)),..ctx};
    assert!(!source_enum_equals_header(&actual,mapped), "equal Rust spelling is not an original enum operation proof");
    let no_emission=LowerCtx{source_emission:Box::leak(Box::new(std::sync::Arc::new(crate::source_emission::SourceEmissionPlan::default()))),..ctx};
    assert!(!source_enum_equals_header(&actual,no_emission));
}
