use super::*;
use crate::effective_facts::with_type_fact_lookup_session;
use crate::facts::{
    ExternalCrateConstructorMappingFact, ExternalCrateTypeMappingFact, FactProvenance, FactSet,
    HierarchyOverride, HierarchyStrategy,
};

fn base() -> FactSet {
    crate::effective_external_facts_with_stdlib(&FactSet::default(), None)
}
fn mapping(owner: &str) -> ExternalCrateTypeMappingFact {
    ExternalCrateTypeMappingFact {
        type_name: owner.into(),
        rust_type_name: "JavaException".into(),
        reference_identity_method: None,
        provenance: FactProvenance::UserOverride,
    }
}
fn evaluations() -> usize {
    DEFAULT_OWNER_EVALUATIONS.with(std::cell::Cell::get)
}
fn reset_evaluations() {
    DEFAULT_OWNER_EVALUATIONS.with(|count| count.set(0));
}

#[test]
fn native_backend_owner_session_preserves_override_and_exact_source_vetoes() {
    let original = base();
    let mut cases = vec![original.clone()];
    for owner in ["Throwable", "shadow.Throwable", "java.lang.Throwable"] {
        let mut source = original.clone();
        let mut capability = source.type_capability_overrides[0].clone();
        capability.type_name = owner.into();
        capability.provenance = FactProvenance::ParsedSource;
        source.type_capability_overrides.push(capability);
        source.hierarchy_overrides.push(HierarchyOverride {
            type_name: owner.into(),
            strategy: HierarchyStrategy::ConcreteStruct,
            provenance: FactProvenance::ParsedSource,
        });
        cases.push(source);
        for provenance in [
            FactProvenance::UserOverride,
            FactProvenance::ExternalLibraryPack,
        ] {
            let mut mapped = original.clone();
            let mut row = mapping(owner);
            row.provenance = provenance;
            mapped.external_crate_type_mapping_facts.push(row);
            cases.push(mapped);
            let mut constructed = original.clone();
            constructed.external_crate_constructor_mapping_facts.push(
                ExternalCrateConstructorMappingFact {
                    pack_name: None,
                    type_name: owner.into(),
                    arg_count: 0,
                    rust_type_name: Some("JavaException".into()),
                    rust_name: "new".into(),
                    provenance,
                },
            );
            cases.push(constructed);
            let mut hierarchy = original.clone();
            hierarchy.hierarchy_overrides.push(HierarchyOverride {
                type_name: owner.into(),
                strategy: HierarchyStrategy::ConcreteStruct,
                provenance,
            });
            cases.push(hierarchy);
        }
    }
    let queries = [
        "java.lang.Throwable",
        "Throwable",
        "shadow.Throwable",
        "shadow_Throwable",
    ];
    for facts in &cases {
        let expected = queries.map(|owner| default_owner_uncached(owner, facts));
        reset_evaluations();
        with_type_fact_lookup_session(facts, || {
            for _ in 0..3 {
                for (owner, expected) in queries.into_iter().zip(expected) {
                    assert_eq!(default_owner(owner, facts), expected, "{owner}");
                }
            }
            assert_eq!(
                evaluations(),
                queries.len(),
                "one evaluation per exact query"
            );
        });
    }
    let mut source = original.clone();
    let mut capability = source.type_capability_overrides[0].clone();
    capability.type_name = "Throwable".into();
    capability.provenance = FactProvenance::ParsedSource;
    source.type_capability_overrides.push(capability);
    with_type_fact_lookup_session(&source, || {
        assert!(default_owner("java.lang.Throwable", &source));
        assert!(!default_owner("Throwable", &source));
    });
}

#[test]
fn native_backend_owner_session_restarts_after_in_place_fact_mutations() {
    let mut facts = base();
    facts
        .external_crate_type_mapping_facts
        .push(mapping("unrelated.Owner"));
    let count = facts.external_crate_type_mapping_facts.len();
    let address = std::ptr::from_ref(&facts) as usize;
    for (owner, expected) in [
        ("unrelated.Owner", true),
        ("Throwable", false),
        ("unrelated.Owner", true),
    ] {
        facts
            .external_crate_type_mapping_facts
            .last_mut()
            .unwrap()
            .type_name = owner.into();
        assert_eq!(facts.external_crate_type_mapping_facts.len(), count);
        assert_eq!(std::ptr::from_ref(&facts) as usize, address);
        reset_evaluations();
        assert_eq!(default_owner("java.lang.Throwable", &facts), expected);
        assert_eq!(default_owner("java.lang.Throwable", &facts), expected);
        assert_eq!(
            evaluations(),
            2,
            "unscoped mutable facts are never memoized"
        );
        reset_evaluations();
        with_type_fact_lookup_session(&facts, || {
            for _ in 0..3 {
                assert_eq!(default_owner("java.lang.Throwable", &facts), expected);
            }
            assert_eq!(
                evaluations(),
                1,
                "fresh immutable epoch, including cached false"
            );
        });
    }
}

#[test]
fn native_backend_owner_session_restores_nested_facts_after_unwinding() {
    let outer = base();
    let mut inner = outer.clone();
    inner
        .external_crate_type_mapping_facts
        .push(mapping("Throwable"));
    reset_evaluations();
    with_type_fact_lookup_session(&outer, || {
        assert!(default_owner("java.lang.Throwable", &outer));
        assert!(default_owner("java.lang.Throwable", &outer));
        assert_eq!(evaluations(), 1);
        assert!(!default_owner("java.lang.Throwable", &inner));
        assert!(!default_owner("java.lang.Throwable", &inner));
        assert_eq!(
            evaluations(),
            3,
            "a different FactSet cannot borrow the active cache"
        );
        let panic = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            with_type_fact_lookup_session(&inner, || {
                assert!(!default_owner("java.lang.Throwable", &inner));
                assert!(!default_owner("java.lang.Throwable", &inner));
                assert_eq!(evaluations(), 4);
                panic!("restore outer owner memo");
            });
        }));
        assert!(panic.is_err());
        assert!(default_owner("java.lang.Throwable", &outer));
        assert_eq!(
            evaluations(),
            4,
            "outer positive cache survives inner panic"
        );
        with_type_fact_lookup_session(&outer, || {
            assert!(default_owner("java.lang.Throwable", &outer));
            assert_eq!(
                evaluations(),
                5,
                "even a nested same-FactSet session is a new epoch"
            );
        });
        assert!(default_owner("java.lang.Throwable", &outer));
        assert_eq!(evaluations(), 5);
    });
    assert!(default_owner("java.lang.Throwable", &outer));
    assert_eq!(
        evaluations(),
        6,
        "no owner memo survives the immutable session"
    );
}

#[test]
fn native_backend_owner_sessions_are_thread_local() {
    let facts = base();
    reset_evaluations();
    with_type_fact_lookup_session(&facts, || {
        assert!(default_owner("java.lang.Throwable", &facts));
        let children = [false, true].map(|veto| {
            std::thread::spawn(move || {
                let mut facts = base();
                if veto {
                    facts
                        .external_crate_type_mapping_facts
                        .push(mapping("Throwable"));
                }
                reset_evaluations();
                with_type_fact_lookup_session(&facts, || {
                    for _ in 0..3 {
                        assert_eq!(default_owner("java.lang.Throwable", &facts), !veto);
                    }
                    assert_eq!(evaluations(), 1);
                });
                assert_eq!(evaluations(), 1);
            })
        });
        for child in children {
            child.join().unwrap();
        }
        assert!(default_owner("java.lang.Throwable", &facts));
        assert_eq!(
            evaluations(),
            1,
            "child sessions cannot replace the parent's memo"
        );
    });
}

#[test]
fn native_backend_owner_memo_keeps_coder_lexical_and_physical_gates_live() {
    use crate::native_charset_coder_provider::{self as provider, Kind};
    let mut facts = base();
    facts.java_string_identity_representation = false;
    let ty = Kind::Encoder.java_type();
    let env = crate::types::TypeEnv::default();
    with_type_fact_lookup_session(&facts, || {
        assert!(default_owner(Kind::Encoder.owner(), &facts));
        assert!(provider::selected_in_env(&ty, &env, &facts).is_none());
        assert_eq!(
            provider::null_argument_return_type(
                &ty,
                "isLegalReplacement",
                &[JavaType::Unknown("null".into())],
                &env,
                &facts,
            ),
            Some(JavaType::Primitive(crate::java_ir::PrimitiveType::Boolean))
        );
    });
    facts.java_string_identity_representation = true;
    with_type_fact_lookup_session(&facts, || {
        assert!(provider::selected_in_env(&ty, &env, &facts).is_some());
        let mut binder = env.clone();
        binder.insert_type_param_declaration("java", None);
        assert!(provider::selected_in_env(&ty, &binder, &facts).is_none());
        let mut foreign = env.clone();
        foreign.insert_static_type_alias("CharsetEncoder", "foreign.CharsetEncoder");
        let short = JavaType::Named {
            name: "CharsetEncoder".into(),
            args: vec![],
        };
        assert!(provider::selected_in_env(&short, &foreign, &facts).is_none());
        assert!(provider::selected_in_env(&ty, &env, &facts).is_some());
    });
}
