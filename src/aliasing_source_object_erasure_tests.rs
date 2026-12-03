use super::*;

const SOURCE: &str = r#"
class Plain { final int x = 1; }
class Root { final int x = 2; }
class Child extends Root {}
class P {
    static int plain(Plain value) {
        Object erased = value;
        erased.toString();
        return value.x;
    }
    static int hierarchy(Child child) {
        Root parent = child;
        Object erased = parent;
        erased.toString();
        return parent.x;
    }
}
"#;

fn planned() -> crate::BatchTranslationContextBuild {
    let mut parsed = crate::parser::parse_java_source(SOURCE);
    assert!(!parsed.diagnostics.has_errors());
    let receipt = crate::original_string_type_binding::bind_raw_units_with_receipt(&mut [(
        &mut parsed.program,
        SOURCE,
    )])
    .unwrap();
    crate::prepare_program_after_parse(&mut parsed.program, SOURCE);
    crate::qualify_duplicate_program_type_names(&mut [&mut parsed.program]);
    crate::scoped_type_parameters::BinderCatalog::collect_many(&mut [&mut parsed.program])
        .normalize(&mut parsed.program);
    crate::resolve::normalize_native_optional_units(&mut [&mut parsed.program]);
    let prepared = receipt
        .seal_prepared(
            &parsed.program,
            &[&parsed.program],
            crate::original_string_type_binding::PreparedNamespaceMerge::PrimaryInput,
        )
        .unwrap();
    let mut emission = crate::source_emission::SourceEmissionPlan::default();
    emission.add_program(&parsed.program);
    crate::build_batch_translation_context(
        parsed.program,
        Program::default(),
        true,
        &crate::effective_external_facts_with_stdlib(&FactSet::default(), None),
        &emission,
        None,
        std::time::Instant::now(),
        Some(prepared),
    )
}

#[test]
fn source_object_erasure_keeps_immutable_headers_under_conservative_virtual_effects() {
    let build = planned();
    let c = &build.context;
    let facts = &c.semantic.facts;
    let effect = facts
        .external_api_effect_for_receiver_with_arity_or_rust_name(
            Some("Object"),
            "toString",
            Some(0),
        )
        .unwrap();
    assert_eq!(
        effect.receiver_mutability,
        ReceiverMutabilityFact::MutatesReceiver
    );
    let aliases = observable_aliases_with_signatures(
        &c.support_program,
        &c.semantic.usage,
        facts,
        Some(&c.signatures),
    );
    let mut covered = HashSet::new();
    for alias in aliases.iter().filter(|alias| alias.alias() == "erased") {
        let (actual, target) = alias
            .source_transfer_shapes
            .as_ref()
            .expect("actual binding slots");
        let source = alias.original_ty.as_ref().unwrap();
        let JavaType::Named { name, .. } = source else {
            panic!("SOURCE owner");
        };
        assert!(!c
            .representations
            .storage_placement_for(name)
            .interior_mutable());
        assert!(
            c.representations
                .source_object_erasure_reference_receipt(actual, target, facts, &c.support_program,)
                .is_some(),
            "{alias:?}"
        );
        covered.insert(name.as_str());
    }
    assert!(
        covered.contains("Plain") && covered.contains("Root"),
        "{aliases:?}"
    );
    let mut diagnostics = DiagnosticBag::default();
    report_observable_aliases(
        &c.support_program,
        &c.support_program,
        &c.semantic.usage,
        facts,
        &c.representations,
        &c.signatures,
        &mut diagnostics,
    );
    assert!(
        !diagnostics
            .iter()
            .any(|row| row.code() == "observable_alias"),
        "{diagnostics:?}"
    );
}

#[test]
fn source_object_erasure_requires_current_slots_complete_variants_and_native_transport() {
    let build = planned();
    let c = &build.context;
    let facts = &c.semantic.facts;
    let aliases = observable_aliases_with_signatures(
        &c.support_program,
        &c.semantic.usage,
        facts,
        Some(&c.signatures),
    );
    let plain = aliases
        .iter()
        .find(|alias| alias.original() == "value" && alias.alias() == "erased")
        .unwrap();
    let (actual, target) = plain.source_transfer_shapes.as_ref().unwrap();
    let prove = |actual: &crate::slot_shape::RustSlotShape,
                 target: &crate::slot_shape::RustSlotShape,
                 representations: &RepresentationPlan,
                 facts: &FactSet,
                 program: &Program| {
        representations
            .source_object_erasure_reference_receipt(actual, target, facts, program)
            .is_some()
    };
    assert!(prove(
        actual,
        target,
        &c.representations,
        facts,
        &c.support_program
    ));
    let unprepared = crate::representation::plan_representations(&c.support_program, facts);
    assert!(!prove(
        actual,
        target,
        &unprepared,
        facts,
        &c.support_program
    ));
    let mut nonshared = c.representations.clone();
    nonshared.insert_test_storage_facts(
        "Plain",
        crate::storage_strategy::TypeStorageFacts::default(),
    );
    assert!(!prove(
        actual,
        target,
        &nonshared,
        facts,
        &c.support_program
    ));
    let mut damaged = actual.clone();
    damaged.ownership = crate::slot_shape::OwnershipShape::SharedBorrow;
    assert!(!prove(
        &damaged,
        target,
        &c.representations,
        facts,
        &c.support_program
    ));
    let mut damaged = actual.clone();
    damaged.view = crate::slot_shape::ViewShape::Str;
    assert!(!prove(
        &damaged,
        target,
        &c.representations,
        facts,
        &c.support_program
    ));
    let mut damaged = actual.clone();
    damaged.view = crate::slot_shape::ViewShape::EnumView;
    assert!(
        !prove(
            &damaged,
            target,
            &c.representations,
            facts,
            &c.support_program
        ),
        "a concrete Source header cannot borrow hierarchy view authority"
    );
    let mut damaged = target.clone();
    damaged.java_ty = JavaType::String;
    assert!(!prove(
        actual,
        &damaged,
        &c.representations,
        facts,
        &c.support_program
    ));
    let mut damaged = target.clone();
    damaged.native_allocation = crate::storage_strategy::StoragePlacement::new(true, false, true);
    assert!(!prove(
        actual,
        &damaged,
        &c.representations,
        facts,
        &c.support_program
    ));
    let mut replaced = facts.clone();
    replaced
        .external_crate_type_mapping_facts
        .push(crate::facts::ExternalCrateTypeMappingFact {
            type_name: "java.lang.Object".into(),
            rust_type_name: "Box<dyn std::any::Any>".into(),
            reference_identity_method: None,
            provenance: crate::facts::FactProvenance::UserOverride,
        });
    assert!(!prove(
        actual,
        target,
        &c.representations,
        &replaced,
        &c.support_program
    ));
    let hierarchy = aliases
        .iter()
        .find(|alias| alias.original() == "parent" && alias.alias() == "erased")
        .unwrap();
    let (actual, target) = hierarchy.source_transfer_shapes.as_ref().unwrap();
    assert_eq!(actual.view, crate::slot_shape::ViewShape::EnumView);
    let mut damaged = actual.clone();
    damaged.view = crate::slot_shape::ViewShape::Str;
    assert!(!prove(
        &damaged,
        target,
        &c.representations,
        facts,
        &c.support_program
    ));
    let entry = c.representations.type_representation("Root").unwrap();
    let crate::representation::ObjectRepresentation::SourceHierarchyCarrier {
        carrier_name,
        variants,
    } = entry.representation()
    else {
        panic!("actual hierarchy carrier");
    };
    assert!(variants.len() > 1);
    let mut partial = c.representations.clone();
    partial.insert_test_type_representation(crate::representation::TypeRepresentation::new(
        "Root",
        crate::representation::ObjectRepresentation::SourceHierarchyCarrier {
            carrier_name: carrier_name.clone(),
            variants: variants[..1].to_vec(),
        },
        entry.provenance(),
        entry.direct_subtypes().to_vec(),
    ));
    assert!(!prove(actual, target, &partial, facts, &c.support_program));
    let mut partial_program = c.support_program.clone();
    partial_program.types.retain(|ty| ty.name != "Child");
    assert!(!prove(
        actual,
        target,
        &c.representations,
        facts,
        &partial_program
    ));
    let mut diagnostics = DiagnosticBag::default();
    report_observable_aliases(
        &c.support_program,
        &c.support_program,
        &c.semantic.usage,
        facts,
        &c.representations,
        &crate::signature::SignaturePlan::default(),
        &mut diagnostics,
    );
    assert!(
        diagnostics
            .iter()
            .any(|row| row.code() == "observable_alias"),
        "missing binding-slot proof must retain diagnostic: {diagnostics:?}"
    );
}
