use super::*;

pub(in crate::lower) fn prepared(source: &str) -> LowerCtx<'static> {
    use crate::original_java_authority::{
        OriginalEncoding, OriginalTypeUnitRole, OwnedOriginalAnalysisRequest,
        VerifiedOriginalEnvironment,
    };
    use crate::original_string_type_binding::{OriginalTypeContextBinding, PreparedNamespaceMerge};
    let mut parsed = crate::parser::parse_java_source(source);
    assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
    let root = std::env::temp_dir().join(format!(
        "source-throwable-recovery-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&root).unwrap();
    let file = root.join("P.java");
    std::fs::write(&file, source).unwrap();
    let original = std::sync::Arc::new(
        VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest {
            jdk_home: "/usr/lib/jvm/java-19-openjdk-amd64".into(),
            source_files: vec![file.clone()],
            encoding: OriginalEncoding::Utf8,
            workspace: root.join("analysis"),
        })
        .unwrap(),
    );
    let context = original
        .type_selection_context(&[(file.clone(), OriginalTypeUnitRole::Primary, &parsed)])
        .unwrap();
    let mut input_facts = FactSet::default();
    input_facts.java_string_identity_representation = true;
    input_facts.original_object_equals_context = Some(
        original
            .object_equals_context(&[(file.clone(), &parsed)])
            .unwrap(),
    );
    input_facts.original_object_hash_context = Some(
        original
            .object_hash_context(&[(file.clone(), &parsed)])
            .unwrap(),
    );
    input_facts.original_raw_collection_context = Some(
        original
            .raw_collection_context(&[(file.clone(), &parsed)])
            .unwrap(),
    );
    let identities = [(Some(file.as_path()), OriginalTypeUnitRole::Primary)];
    let receipt =
        crate::original_string_type_binding::bind_raw_units_with_receipt_and_original_type_context(
            &mut [(&mut parsed.program, source)],
            Some(OriginalTypeContextBinding {
                context: &context,
                units: &identities,
            }),
        )
        .unwrap();
    assert!(crate::prepare_program_after_parse(&mut parsed.program, source).is_empty());
    crate::qualify_duplicate_program_type_names(&mut [&mut parsed.program]);
    crate::resolve::normalize_native_optional_units(&mut [&mut parsed.program]);
    let saved = receipt
        .seal_prepared(
            &parsed.program,
            &[&parsed.program],
            PreparedNamespaceMerge::PrimaryInput,
        )
        .unwrap();
    let symbols = crate::resolve::source_symbols_from_prepared_original_types(
        saved.namespace(),
        saved.clone(),
    )
    .unwrap();
    let external = crate::effective_external_facts_with_stdlib(&input_facts, None);
    let resolved = crate::resolve::resolve_prepared_program_with_source_symbols_and_facts(
        saved.namespace(),
        crate::diagnostics::DiagnosticBag::new(),
        &symbols,
        &external,
    );
    assert!(
        !resolved.diagnostics.has_errors(),
        "{:?}",
        resolved.diagnostics
    );
    let mut semantic = crate::semantic_analysis::analyze_program_with_config(
        &resolved.program,
        &resolved.facts,
        &external,
        crate::semantic_analysis_config_from_facts(&external),
    );
    semantic.facts.storage_strategies = crate::storage_strategy::plan_storage_strategies_from_facts(
        &resolved.program,
        &semantic.usage,
        &resolved.facts,
    );
    let aliases = symbols
        .current_prepared_source_aliases(&resolved.program)
        .unwrap();
    let mut reps = crate::representation::plan_representations_with_prepared_source_aliases(
        &resolved.program,
        &semantic.facts,
        Some(&aliases),
    );
    reps.project_source_hierarchy_carriers_into_facts(&mut semantic.facts);
    let mut emission = crate::source_emission::SourceEmissionPlan::default();
    emission.add_program(&resolved.program);
    let signatures = crate::signature::solve_signatures_and_provider_storage_with_original_types(
        &resolved.program,
        &mut reps,
        &semantic.usage,
        &mut semantic.facts,
        &resolved.program,
        &Program::default(),
        &emission,
        None,
        Some(&saved),
    )
    .into_parts()
    .0;
    reps.source_generic_allocations = signatures.source_generic_allocations.clone();
    reps.install_hierarchy_products(&resolved.program, &signatures);
    reps.complete_construction_headers(&resolved.program, &semantic.facts, &signatures);
    reps.record_certified_flattened_state_base_edges(
        &resolved.program,
        &Program::default(),
        &semantic.facts,
    );
    // Match production lowering: current runtime symbols intentionally carry
    // no original TYPE lease; that immutable receipt travels separately.
    let runtime_symbols = crate::resolve::source_symbols_from_program(&resolved.program);
    assert!(runtime_symbols.prepared_original_type_replay().is_none());
    assert!(
        saved
            .constructor_body_scope(&resolved.program)
            .expect("original inputs remain live for current-body validation")
            .is_some(),
        "actual resolver output must retain its authenticated body scope"
    );
    // Analyze the actual current namespace with its owned resolver symbols.
    // The raw runtime symbols below remain separate from this TYPE authority.
    let callable_context = Box::leak(Box::new(
        plan_lowering_callable_context_with_source_symbols(
            &resolved.program,
            &Program::default(),
            true,
            &semantic.facts,
            &signatures,
            &reps,
            &symbols,
        ),
    ));
    let usage = Box::leak(Box::new(semantic.usage));
    let callable_analysis = Box::leak(Box::new(CallableAnalysis::new(
        usage,
        &callable_context.exceptions,
        &callable_context.fallibility,
    )));
    let program = Box::leak(Box::new(resolved.program));
    let owner = program.types.iter().find(|ty| ty.name == "P").unwrap();
    let method = owner
        .members
        .iter()
        .find_map(|member| match member {
            Member::Method(method) if method.name == "run" => Some(method),
            _ => None,
        })
        .unwrap();
    let facts = Box::leak(Box::new(semantic.facts));
    let external_index = Box::leak(Box::new(facts.external_lookup_index()));
    let ctx = LowerCtx {
        program,
        support_local_type_program: program,
        source_summary_type_program: Box::leak(Box::new(Program::default())),
        current_type: Some(&owner.name),
        current_method_decl: Some(method),
        facts,
        external_index,
        call_graph: &callable_context.call_graph,
        callable_analysis,
        representations: Box::leak(Box::new(reps)),
        signatures: Box::leak(Box::new(signatures)),
        source_symbols: Box::leak(Box::new(runtime_symbols)),
        prepared_original_types: Some(Box::leak(Box::new(saved))),
        source_emission: Box::leak(Box::new(std::sync::Arc::new(emission))),
        liveness: Box::leak(Box::new(crate::liveness::LivenessAnalysis::for_body(
            method.body.as_ref().unwrap(),
        ))),
        ..super::super::tests::lower_test_ctx_with_facts(FactSet::default())
    };
    // This helper deliberately returns a leaked static context. Its original
    // input workspace must have the same lifetime: live authority validation
    // rereads these files. The enclosing test TMPDIR can be cleaned only after
    // the test process exits, not while the returned context remains usable.
    let ancestry = Box::leak(Box::new(AncestryFrame::capture(ctx)));
    LowerCtx {
        source_throwable_ancestry: Some(ancestry),
        ..ctx
    }
}
fn named(name: &str) -> JavaType {
    JavaType::Named {
        name: name.into(),
        args: vec![],
    }
}
const CONCRETE: &str = "class Fault extends Exception { Fault(){super(\"fault\");} } class P { static Fault run(){return new Fault();} }";

#[test]
fn genuine_sync_source_header_is_recovered_once_after_authoritative_subtype_guard() {
    let ctx = prepared(CONCRETE);
    let target = named("Fault");
    assert!(
        ctx.source_symbols.prepared_original_type_replay().is_none(),
        "production runtime namespace is not original authority"
    );
    assert!(ctx.prepared_original_types.is_some());
    assert!(authenticated(&target, ctx));
    let no_type = LowerCtx {
        prepared_original_types: None,
        ..ctx
    };
    assert!(
        !authenticated(&target, no_type),
        "ordinary runtime symbols cannot replace the separately transported TYPE receipt"
    );
    let ty = declared(&target, ctx).unwrap();
    assert!(
        ready(ty, ctx),
        "ordinary emitted SOURCE payload/final header must be available: placement={:?}, representation={:?}, field_report={:?}",
        ctx.representations.storage_placement_for(&ty.name),
        ctx.representations.representation_for(&target),
        ctx.signatures.native_contract_report()
    );
    let shape = recovery_shape(&target, ctx).unwrap();
    assert_eq!(shape.ownership, OwnershipShape::Owned);
    assert!(shape.optional_element_type().is_none());
    let output = emit::emit_expr(
        &recover(
            &target,
            &function_call_projection(RustExpr::path(["read_cause"]), vec![]),
            ctx,
        )
        .unwrap(),
    );
    assert_eq!(output.matches("read_cause(").count(), 1, "{output}");
    assert!(
        output.contains("cloned_original_source_owner::<std::sync::Arc<"),
        "{output}"
    );
    assert!(
        output.find(".is_instance(").unwrap()
            < output.find("cloned_original_source_owner").unwrap(),
        "{output}"
    );
    assert!(
        output.contains("compiler SOURCE Throwable recovery requires") && output.contains("None"),
        "{output}"
    );
    assert!(
        !output.contains("downcast_ref")
            && !output.contains("__java_from_payload_JavaException")
            && !output.contains("lock()"),
        "pure original header query: {output}"
    );
}
#[test]
fn hierarchy_recovery_queries_every_real_variant_and_uses_actual_payload_constructors() {
    let ctx = prepared(
        "class Base extends Exception {Base(){super(\"base\");}} class Leaf extends Base {} class Other extends Base {} class P {static Base run(){return new Leaf();}}",
    );
    let plan = recovery(&named("Base"), ctx).expect("complete genuine variant closure");
    assert!(
        plan.endpoints.len() >= 2,
        "closed hierarchy contains concrete SOURCE variants"
    );
    let output =
        emit::emit_expr(&recover(&named("Base"), &RustExpr::Var("runtime".into()), ctx).unwrap());
    for end in plan.endpoints {
        assert!(
            output.contains(&format!("cloned_original_source_owner::<{}>", end.header)),
            "{output}"
        );
        let (carrier, ctor) = end.constructor.expect("real closed variant");
        assert!(output.contains(&format!("{carrier}::{ctor}")), "{output}");
    }
    assert!(!output.contains("__java_from_payload_JavaException"));
}
#[test]
fn original_ancestry_demand_never_substitutes_for_final_header_emission_or_backend() {
    let ctx = prepared(CONCRETE);
    let target = named("Fault");
    let mut reps = ctx.representations.clone();
    reps.insert_test_storage_facts(
        "Fault",
        crate::storage_strategy::TypeStorageFacts::default(),
    );
    let incomplete = LowerCtx {
        representations: Box::leak(Box::new(reps)),
        ..ctx
    };
    assert!(authenticated(&target, incomplete));
    assert!(
        recovery_shape(&target, incomplete).is_none(),
        "positive TYPE demand is not current Sync physical header proof"
    );
    let missing = LowerCtx {
        source_emission: Box::leak(Box::new(std::sync::Arc::new(
            crate::source_emission::SourceEmissionPlan::default(),
        ))),
        ..ctx
    };
    assert!(!authenticated(&target, missing));
    assert!(recover(&target, &RustExpr::Var("runtime".into()), missing).is_none());
    let mut facts = ctx.facts.clone();
    facts
        .external_crate_type_mapping_facts
        .push(crate::facts::ExternalCrateTypeMappingFact {
            type_name: "Fault".into(),
            rust_type_name: "Fault".into(),
            reference_identity_method: None,
            provenance: crate::facts::FactProvenance::UserOverride,
        });
    let mapped = LowerCtx {
        facts: Box::leak(Box::new(facts)),
        ..ctx
    };
    assert!(!authenticated(&target, mapped));
    assert!(recovery_shape(&target, mapped).is_none());
    assert!(
        recovery_shape(&named("java.lang.Exception"), ctx).is_none(),
        "native Throwable is not a SOURCE owner recovery target"
    );
}
