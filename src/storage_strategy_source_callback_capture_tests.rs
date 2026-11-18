use super::*;

const ORIGINAL: &str = include_str!("../tests/fixtures/HeaderOriginalReferenceProbe.java");

fn prepared(source: &str) -> (Program, FactSet, UsageFacts) {
    let mut parsed = crate::parser::parse_java_source(source);
    assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
    let census = crate::original_string_type_binding::bind_raw_units_with_receipt(
        &mut [(&mut parsed.program, source)],
    ).unwrap();
    assert!(crate::prepare_program_after_parse(&mut parsed.program, source).is_empty());
    crate::qualify_duplicate_program_type_names(&mut [&mut parsed.program]);
    let binders = crate::scoped_type_parameters::BinderCatalog::collect(&mut parsed.program);
    assert!(binders.normalize(&mut parsed.program).is_empty());
    crate::resolve::normalize_native_optional_units(&mut [&mut parsed.program]);
    let namespace = census.seal_prepared(&parsed.program, &[&parsed.program],
        crate::original_string_type_binding::PreparedNamespaceMerge::PrimaryInput).unwrap();
    let symbols = crate::resolve::source_symbols_from_prepared_original_types(
        &parsed.program, namespace,
    ).unwrap();
    let mut facts = crate::stdlib::rust_stdlib_signature_facts();
    facts.java_string_identity_representation = true;
    let resolved = crate::resolve::resolve_prepared_program_with_source_symbols_and_facts(
        &parsed.program, parsed.diagnostics, &symbols, &facts,
    );
    assert!(!resolved.diagnostics.has_errors(), "{:?}", resolved.diagnostics);
    facts.extend_from(resolved.facts);
    assert!(symbols.current_prepared_source_aliases(&resolved.program).is_some());
    let semantic = crate::semantic_analysis::analyze_program(
        &resolved.program, &facts, &FactSet::default(),
    );
    (resolved.program, semantic.facts, semantic.usage)
}

#[test]
fn original_bound_reference_retains_receiver_in_the_source_header_sync_domain() {
    let (program, facts, usage) = prepared(ORIGINAL);
    let plan = plan_storage_strategies_from_facts(&program, &usage, &facts);
    // The fixture's receiver is a fresh local allocation, not a static field
    // or a named implementor. Its only edge to the header domain is ::append.
    assert!(facts.captures.owners.iter().any(|owner|
        owner.kind == crate::facts::CaptureOwnerKind::MethodReference
            && owner.captures.iter().any(|capture|
                matches!(&capture.ty, JavaType::Named { name, .. } if name == "HeaderMethodTarget"))));
    assert!(plan.source_callback_sync.contains("HeaderOriginProducer"));
    assert!(plan.facts("HeaderMethodTarget").unwrap().threaded());
    assert!(plan.placement("HeaderMethodTarget").shared());
    assert!(plan.placement("HeaderMethodTarget").sync(), "{plan:?}");
    assert_eq!(plan.handle("HeaderMethodTarget"), SharedHandle::Sync);
    // The one canonical per-declaration placement also serves constructor
    // births, local aliases, fields and every signature/slot consumer.
    assert!(!plan.native_callback_requires_sync("HeaderOriginProducer"));
}

#[test]
fn absent_source_identity_or_selected_replacement_does_not_add_source_capture_edges() {
    for replacement in [false, true] {
        let (mut program, mut facts, usage) = prepared(ORIGINAL);
        if replacement {
            facts.external_rust_result_facts.push(crate::facts::ExternalRustResultFact {
                receiver_type: Some("HeaderOriginProducer".into()), method_name: "apply".into(),
                arg_count: Some(1), returns_result: true,
                provenance: crate::facts::FactProvenance::UserOverride,
            });
        } else {
            program.types.iter_mut().find(|ty| ty.name == "HeaderOriginProducer")
                .unwrap().source_names.as_mut().unwrap().original_declaration = None;
        }
        let plan = plan_storage_strategies_from_facts(&program, &usage, &facts);
        assert!(!plan.source_callback_sync.contains("HeaderOriginProducer"));
        assert!(!plan.placement("HeaderMethodTarget").sync(), "{replacement}: {plan:?}");
    }
}

#[test]
fn native_callback_capture_stays_native_and_source_local_callback_stays_local() {
    let (program, facts, usage) = prepared(r#"
        interface Local<T> { T get(); }
        class NativeCell { int n; }
        class LocalCell { int n; }
        class Use {
            static java.util.function.Supplier<Integer> ROOT = nativeFactory();
            static java.util.function.Supplier<Integer> nativeFactory() {
                NativeCell c = new NativeCell(); return () -> ++c.n;
            }
            static Local<Integer> localFactory() {
                LocalCell c = new LocalCell(); return () -> ++c.n;
            }
        }
    "#);
    let plan = plan_storage_strategies_from_facts(&program, &usage, &facts);
    assert!(plan.placement("NativeCell").sync(), "{plan:?}");
    assert!(plan.native_callback_requires_sync("java.util.function.Supplier"));
    assert!(!plan.source_callback_sync.contains("java.util.function.Supplier"));
    assert!(!plan.placement("LocalCell").sync(), "{plan:?}");
}
