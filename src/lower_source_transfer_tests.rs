use super::*;

fn planned(sources: &[&str]) -> crate::BatchTranslationContextBuild {
    let mut units = sources.iter().map(|source| crate::parser::parse_java_source(source)).collect::<Vec<_>>();
    assert!(units.iter().all(|unit| !unit.diagnostics.has_errors()));
    let receipt = {
        let mut raw = units.iter_mut().zip(sources).map(|(unit, source)| (&mut unit.program, *source)).collect::<Vec<_>>();
        crate::original_string_type_binding::bind_raw_units_with_receipt(&mut raw).unwrap()
    };
    for (unit, source) in units.iter_mut().zip(sources) { crate::prepare_program_after_parse(&mut unit.program, source); }
    {
        let mut programs = units.iter_mut().map(|unit| &mut unit.program).collect::<Vec<_>>();
        crate::qualify_duplicate_program_type_names(&mut programs);
        let binders = crate::scoped_type_parameters::BinderCatalog::collect_many(&mut programs);
        for program in &mut programs { binders.normalize(program); }
        crate::resolve::normalize_native_optional_units(&mut programs);
    }
    let mut namespace = Program::default();
    for unit in &units { crate::merge_program_context(&mut namespace, unit.program.clone()); }
    let inputs = units.iter().map(|unit| &unit.program).collect::<Vec<_>>();
    let prepared = receipt.seal_prepared(&namespace, &inputs,
        crate::original_string_type_binding::PreparedNamespaceMerge::Empty).unwrap();
    let mut emission = crate::source_emission::SourceEmissionPlan::default(); emission.add_program(&namespace);
    crate::build_batch_translation_context(namespace, Program::default(), true,
        &crate::effective_external_facts_with_stdlib(&FactSet::default(), None), &emission,
        None, std::time::Instant::now(), Some(prepared))
}
fn with_context(build: &crate::BatchTranslationContextBuild, test: impl FnOnce(LowerCtx<'_>)) {
    let c = &build.context; let facts = &c.semantic.facts; let index = facts.external_lookup_index();
    let callable = &c.callable_context;
    let analysis = CallableAnalysis::new(&c.semantic.usage, &callable.exceptions, &callable.fallibility);
    test(LowerCtx { program: &c.support_program, support_local_type_program: &c.support_program,
        source_summary_type_program: &c.summary_program, facts, external_index: &index,
        source_symbols: &c.source_symbols, representations: &c.representations,
        signatures: &c.signatures, callable_analysis: &analysis, call_graph: &callable.call_graph,
        prepared_original_types: callable.prepared_original_types.as_ref(), exceptions: &callable.exceptions,
        source_emission: &callable.source_emission, context_sources_are_emitted: true,
        ..super::tests::lower_test_ctx_with_facts(facts.clone()) });
}
fn owner<'a>(ctx: LowerCtx<'a>, name: &str) -> &'a TypeDecl {
    ctx.program.types.iter().find(|ty| ty.source_names.as_ref().is_some_and(|names| names.canonical == name)).unwrap()
}

#[test]
fn qualified_live_parent_wrap_copies_header_before_consuming_selected_variant() {
    let build = planned(&[
        include_str!("../tests/fixtures/parent_transfer/OwningParentTransferProbe.java"),
        include_str!("../tests/fixtures/parent_transfer/contract/Parent.java")]);
    with_context(&build, |base| {
        let ty = owner(base, "OwningParentTransferProbe");
        let method = ty.members.iter().find_map(|member| match member {
            Member::Method(method) if method.name == "run" => Some(method), _ => None }).unwrap();
        let signature = base.signatures.method_signature(ty, method).unwrap();
        let body = method.body.as_ref().unwrap(); let liveness = crate::liveness::LivenessAnalysis::for_body(body);
        let mut env = shape_env_for_method(ty, method, signature, base.signatures);
        learn_stmt_shapes(&body.statements[0], &mut env, signature.locals(), base.signatures);
        let statement = &body.statements[1];
        let Stmt::VarDecl { binding: Some(binding), initializer: Some(value), .. } = statement else { panic!("real parent alias declaration") };
        let target = base.signatures.local_shape_by_binding(signature.locals(), binding).unwrap();
        let ctx = LowerCtx { current_type: Some(&ty.name), current_method_decl: Some(method),
            current_method: Some(method.rust_name.as_deref().unwrap()), current_stmt: Some(statement),
            current_local_shapes: signature.locals(), liveness: &liveness, ..base };
        let slot = assignment_value_plan_for_shape(target).into_slot();
        let actual = actual_shape_for_slot_expr_with_slot(value, &env, ctx.expr_shape_context(), &slot);
        let plan = plan_slot_conversion(actual.clone(), slot.clone(), ctx.facts);
        assert!(selected_source_parent_wrap_preserves_header(&plan, ctx), "{actual:?} -> {target:?}: {plan:?}");
        let needs_copy = shape_has_unconditional_reference_clone(&actual, ctx)
            && MoveUseContext::new(ctx).needs_copy_before_consume("value", &env);
        let portable = lower_live_source_parent_wrap(lower_expr(value, &env, ctx), &plan, needs_copy, ctx).unwrap();
        let rendered = emit::emit_expr(&portable);
        assert!(rendered.contains("__java_from_payload_") && rendered.contains("Clone::clone(&value)"), "{rendered}");
        assert!(lower_live_source_parent_wrap(lower_expr(value, &env, ctx), &plan, false, ctx).is_none(), "last-use needs no extra copy");
        // A specialized source adapter may win first. It must retain the same
        // live header; the portable plan above exercises the newly fixed path.
        let complete = emit::emit_expr(&lower_expr_for_slot(value, &env, slot, ctx));
        assert!(complete.contains("Clone::clone(&value)"), "{complete}");
        // Required nominal identity does not erase a physical Java null shell.
        let mut nullable = actual.clone(); nullable.java_ty = crate::types::optional_java_type(actual.java_ty.clone());
        nullable.nominal_java_ty = Some(actual.nominal_java_type().clone());
        assert!(ctx.representations.source_existing_parent_payload_constructor(
            &nullable, target, ctx.facts, ctx.support_local_type_program).is_none());
        let raw = crate::representation::plan_representations(ctx.support_local_type_program, ctx.facts);
        assert!(!selected_source_parent_wrap_preserves_header(&plan, LowerCtx { representations: &raw, ..ctx }));
    });
}

#[test]
fn owning_parent_alias_diagnostic_requires_binding_slots_and_complete_source_proof() {
    let build = planned(&[
        include_str!("../tests/fixtures/parent_transfer/OwningParentTransferProbe.java"),
        include_str!("../tests/fixtures/parent_transfer/contract/Parent.java")]);
    with_context(&build, |ctx| {
        let ty = owner(ctx, "OwningParentTransferProbe");
        let mut primary = ctx.program.clone();
        primary.types.retain(|candidate| candidate.name == ty.name);
        let report = |support: &Program, representations: &RepresentationPlan,
                      signatures: &SignaturePlan| {
            let mut diagnostics = DiagnosticBag::default();
            crate::aliasing::report_observable_aliases(
                &primary, support, &build.context.semantic.usage, ctx.facts,
                representations, signatures, &mut diagnostics,
            );
            diagnostics.iter().filter(|diagnostic| diagnostic.code() == "observable_alias").count()
        };
        assert_eq!(report(ctx.program, ctx.representations, ctx.signatures), 0,
            "the actual local binding slots and selected conversion retain one mutable header");
        assert!(report(&primary, ctx.representations, ctx.signatures) > 0,
            "a primary-file subset cannot stand in for the complete current source namespace");
        assert!(report(ctx.program, ctx.representations, &SignaturePlan::default()) > 0,
            "nominal source ancestry does not establish physical binding storage");
        let raw = crate::representation::plan_representations(ctx.program, ctx.facts);
        assert!(report(ctx.program, &raw, ctx.signatures) > 0,
            "an unprepared representation has no original source transfer receipt");
    });
}

const CONSTRUCTORS: &str = r#"
class Single<U> { final U payload; Single(U payload) { this.payload = payload; } }
class Moved<U> extends Single<U> { Moved(U payload) { super(payload); } }
class Repeated<U> { U first; U second; Repeated(U payload) { this.first = payload; this.second = payload; } }
class Twice<U> extends Repeated<U> { Twice(U payload) { super(payload); } }
class After<U> extends Single<U> { U later; After(U payload) { super(payload); this.later = payload; } }
"#;
#[test]
fn flattened_constructor_moves_only_binding_proven_single_store_generic_value() {
    let build = planned(&[CONSTRUCTORS, include_str!("../tests/fixtures/source_number_access/SourceNumberAccessProbe.java")]);
    with_context(&build, |ctx| {
        let ty = owner(ctx, "p.DefaultNum");
        let ctor = ty.members.iter().find_map(|member| if let Member::Constructor(ctor) = member { Some(ctor) } else { None }).unwrap();
        let function = lower_constructor(ctx.program, ty, ctor, ctx);
        let rust = emit::emit_file(&RustFile { items: vec![RustItem::Function(function)] });
        assert!(rust.contains("Some(payload)") && !rust.contains("Clone::clone(&payload)"), "{rust}");
        // Two stores in the selected superclass cannot acquire the sole-store proof.
        let repeated = owner(ctx, "Repeated");
        let repeated_ctor = repeated.members.iter().find_map(|member| if let Member::Constructor(ctor) = member { Some(ctor) } else { None }).unwrap();
        let formal = &repeated_ctor.params[0];
        let uses = ctx.callable_analysis.source_constructor_usage(repeated, repeated_ctor).unwrap()
            .binding_facts_for_id(formal.binding().unwrap()).unwrap().uses();
        assert!(uses.len() > 2);
        // A later child read is measured in its actual source statement schedule.
        let after = owner(ctx, "After");
        let after_ctor = after.members.iter().find_map(|member| if let Member::Constructor(ctor) = member { Some(ctor) } else { None }).unwrap();
        let body = after_ctor.body.as_ref().unwrap(); let live = crate::liveness::LivenessAnalysis::for_body(body);
        assert_eq!(live.binding_is_live_after(&body.statements[0], "payload"), Some(true));
        for name in ["Twice", "After"] {
            let ty = owner(ctx, name); let ctor = ty.members.iter().find_map(|member| if let Member::Constructor(ctor) = member { Some(ctor) } else { None }).unwrap();
            let function = lower_constructor(ctx.program, ty, ctor, ctx);
            let rust = emit::emit_file(&RustFile { items: vec![RustItem::Function(function)] });
            assert!(rust.contains("Clone::clone("), "no new sole-use move permission for {name}: {rust}");
        }
    });
}
