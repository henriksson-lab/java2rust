use super::*;

fn prepared() -> LowerCtx<'static> {
    super::super::contracts::prepared(
        "class Fault extends Exception {Fault(){super(\"fault\");}} class P {static Fault run(){return new Fault();}}",
    )
}

fn proof(ctx: LowerCtx<'_>) -> SourceThrowableAncestryProof {
    ctx.signatures
        .native_contract_inventory()
        .source_throwable_owners
        .iter()
        .find(|proof| proof.owner() == "Fault")
        .expect("original SOURCE Throwable ancestry")
        .clone()
}

#[test]
fn ancestry_frame_reuses_exact_current_proof_and_inner_emitter() {
    let base = prepared();
    let frame = AncestryFrame::capture(base);
    let ctx = LowerCtx {
        source_throwable_ancestry: Some(&frame),
        ..base
    };
    let proof = proof(ctx);
    assert_eq!(frame.validated(&proof, ctx), Some(true));
    assert!(super::super::current_ancestry(&proof, base));
    assert!(super::super::current_ancestry(&proof, ctx));
    let same_emitter = std::sync::Arc::clone(ctx.source_emission);
    assert!(frame.matches(LowerCtx {
        source_emission: &same_emitter,
        ..ctx
    }));
}

#[test]
fn ancestry_frame_replacement_anchors_decline_then_replay_current_proof() {
    let base = prepared();
    let frame = AncestryFrame::capture(base);
    let ctx = LowerCtx {
        source_throwable_ancestry: Some(&frame),
        ..base
    };
    let proof = proof(ctx);
    let primary = ctx.program.clone();
    let support = ctx.support_local_type_program.clone();
    let summaries = ctx.source_summary_type_program.clone();
    let mut facts = ctx.facts.clone();
    facts
        .notes
        .push("replacement facts retain the same ancestry semantics".into());
    let prepared = ctx.prepared_original_types.unwrap().clone();
    let emitter = std::sync::Arc::new(ctx.source_emission.as_ref().clone());
    let signatures = ctx.signatures.clone();
    let symbols = crate::resolve::source_symbols_from_program(ctx.support_local_type_program);
    let replacements = [
        LowerCtx {
            program: &primary,
            ..ctx
        },
        LowerCtx {
            support_local_type_program: &support,
            ..ctx
        },
        LowerCtx {
            source_summary_type_program: &summaries,
            ..ctx
        },
        LowerCtx {
            facts: &facts,
            ..ctx
        },
        LowerCtx {
            prepared_original_types: Some(&prepared),
            ..ctx
        },
        LowerCtx {
            source_emission: &emitter,
            ..ctx
        },
        LowerCtx {
            signatures: &signatures,
            ..ctx
        },
        LowerCtx {
            source_symbols: &symbols,
            ..ctx
        },
    ];
    for (index, replaced) in replacements.into_iter().enumerate() {
        assert_eq!(
            frame.validated(&proof, replaced),
            None,
            "replacement {index}"
        );
        assert!(
            super::super::current_ancestry(&proof, replaced),
            "equivalent replacement {index} must use actual uncached replay"
        );
    }
}

#[test]
fn ancestry_frame_changed_support_and_missing_authority_use_negative_replay() {
    let base = prepared();
    let frame = AncestryFrame::capture(base);
    let ctx = LowerCtx {
        source_throwable_ancestry: Some(&frame),
        ..base
    };
    let proof = proof(ctx);
    let mut support = ctx.support_local_type_program.clone();
    support
        .types
        .iter_mut()
        .find(|ty| ty.name == "Fault")
        .unwrap()
        .extends = None;
    let empty_emitter = std::sync::Arc::new(crate::source_emission::SourceEmissionPlan::default());
    for replaced in [
        LowerCtx {
            support_local_type_program: &support,
            ..ctx
        },
        LowerCtx {
            prepared_original_types: None,
            ..ctx
        },
        LowerCtx {
            source_emission: &empty_emitter,
            ..ctx
        },
    ] {
        assert_eq!(frame.validated(&proof, replaced), None);
        assert!(!super::super::current_ancestry(&proof, replaced));
    }
    // Signature inventory remains a per-query permission boundary even when
    // an otherwise-current old proof was captured in this frame.
    let empty_signatures = SignaturePlan::default();
    let replaced = LowerCtx {
        signatures: &empty_signatures,
        ..ctx
    };
    assert_eq!(frame.validated(&proof, replaced), None);
    assert!(!super::super::authenticated(
        &JavaType::Named {
            name: "Fault".into(),
            args: vec![]
        },
        replaced
    ));
}

#[test]
fn ancestry_frame_checks_complete_proof_not_owner_name() {
    let base = prepared();
    let frame = AncestryFrame::capture(base);
    let ctx = LowerCtx {
        source_throwable_ancestry: Some(&frame),
        ..base
    };
    let different = super::super::contracts::prepared(
        "class Fault extends RuntimeException {Fault(){super(\"fault\");}} class P {static Fault run(){return new Fault();}}",
    );
    let different = proof(different);
    assert_eq!(different.owner(), "Fault");
    assert_eq!(frame.validated(&different, ctx), Some(false));
    assert!(!super::super::current_ancestry(&different, ctx));
}

#[test]
fn cached_ancestry_does_not_publish_header_or_backend_permission() {
    let base = prepared();
    let frame = AncestryFrame::capture(base);
    let ctx = LowerCtx {
        source_throwable_ancestry: Some(&frame),
        ..base
    };
    let original = proof(ctx);
    let target = JavaType::Named {
        name: "Fault".into(),
        args: vec![],
    };
    let mut representations = ctx.representations.clone();
    representations.insert_test_storage_facts(
        "Fault",
        crate::storage_strategy::TypeStorageFacts::default(),
    );
    let incomplete = LowerCtx {
        representations: &representations,
        ..ctx
    };
    assert_eq!(
        frame.validated(&original, incomplete),
        Some(true),
        "ancestry is unchanged"
    );
    assert!(super::super::authenticated(&target, incomplete));
    assert!(
        super::super::recovery_shape(&target, incomplete).is_none(),
        "a cached TYPE proof cannot replace final Sync header validation"
    );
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
        facts: &facts,
        ..ctx
    };
    assert_eq!(frame.validated(&original, mapped), None);
    assert!(!super::super::authenticated(&target, mapped));
    assert!(super::super::recovery_shape(&target, mapped).is_none());
}
