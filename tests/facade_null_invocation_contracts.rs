use new_java2rust::facts::{
    CallableKey, FacadeAbiFact, FacadeSlot, FactProvenance, FactSet, ReceiverAbi, ResultAbi,
    Staticness, TypePattern,
};
use new_java2rust::java_ir::{JavaType, PrimitiveType};

fn abi(formal: &str, rust: &str) -> FacadeAbiFact {
    FacadeAbiFact {
        key: CallableKey::method_with_params(
            "NativeNullProbe",
            "take",
            Staticness::Instance,
            vec![TypePattern::exact(formal)],
        ),
        rust_path: rust.into(),
        receiver: ReceiverAbi::BorrowedSelf,
        args: vec![FacadeSlot::Optional(Box::new(FacadeSlot::Borrowed))],
        return_slot: FacadeSlot::Owned,
        result: ResultAbi::ResultWrapped,
        borrow_source: None,
        borrowed_return_recovery: None,
        provenance: FactProvenance::BuiltinExternalModel,
    }
}
fn lookup(facts: &FactSet) -> Option<&FacadeAbiFact> {
    facts.facade_abi_for_external_call(
        "NativeNullProbe",
        "take",
        1,
        &[JavaType::Unknown("null".into())],
    )
}
#[test]
fn null_selects_unique_typed_instance_optional_borrowed_abi() {
    let mut facts = FactSet::default();
    facts
        .facade_abi_facts
        .push(abi("java.net.URL", "NativeNullProbe::url"));
    let selected = lookup(&facts).expect("null applies to the exact reference descriptor");
    assert_eq!(selected.rust_path, "NativeNullProbe::url");
    assert_eq!(
        selected.args,
        vec![FacadeSlot::Optional(Box::new(FacadeSlot::Borrowed))]
    );
    // Selection does not fabricate a legacy arity-only ABI.
    assert!(
        facts
            .facade_abi_for_external_method("NativeNullProbe", "take", 1)
            .is_none()
    );
}
#[test]
fn null_never_selects_a_primitive_formal() {
    for formal in ["int", "boolean", "char", "double", "void"] {
        let mut facts = FactSet::default();
        facts
            .facade_abi_facts
            .push(abi(formal, "NativeNullProbe::primitive"));
        assert!(lookup(&facts).is_none(), "{formal}");
    }
}
#[test]
fn null_unrelated_reference_overloads_remain_ambiguous_in_both_orders() {
    for reverse in [false, true] {
        let mut facts = FactSet::default();
        facts.facade_abi_facts = vec![
            abi("java.lang.String", "NativeNullProbe::string"),
            abi("java.net.URL", "NativeNullProbe::url"),
        ];
        if reverse {
            facts.facade_abi_facts.reverse();
        }
        assert!(lookup(&facts).is_none());
    }
}
#[test]
fn null_uses_proven_reference_and_array_specificity() {
    for (general, specific) in [
        ("java.lang.Object", "java.lang.String"),
        ("java.lang.Object", "int[]"),
        ("java.lang.Object[]", "java.lang.String[]"),
        ("java.lang.Object[]", "int[][]"),
        ("java.lang.Cloneable", "int[]"),
        ("java.io.Serializable", "java.lang.String[]"),
    ] {
        for reverse in [false, true] {
            let mut facts = FactSet::default();
            facts.facade_abi_facts = vec![
                abi(general, "NativeNullProbe::general"),
                abi(specific, "NativeNullProbe::specific"),
            ];
            if reverse {
                facts.facade_abi_facts.reverse();
            }
            assert_eq!(
                lookup(&facts).unwrap().rust_path,
                "NativeNullProbe::specific",
                "{general} / {specific}"
            );
        }
    }
    let mut facts = FactSet::default();
    facts.facade_abi_facts = vec![
        abi("int[]", "NativeNullProbe::ints"),
        abi("long[]", "NativeNullProbe::longs"),
    ];
    assert!(lookup(&facts).is_none(), "primitive arrays are invariant");
}
#[test]
fn nonnull_primitive_ranking_is_preserved() {
    let mut facts = FactSet::default();
    facts.facade_abi_facts = vec![
        abi("int", "NativeNullProbe::int"),
        abi("long", "NativeNullProbe::long"),
    ];
    let selected = facts
        .facade_abi_for_external_call(
            "NativeNullProbe",
            "take",
            1,
            &[JavaType::Primitive(PrimitiveType::Byte)],
        )
        .unwrap();
    assert_eq!(selected.rust_path, "NativeNullProbe::int");
}

#[test]
fn null_does_not_guess_between_crossed_or_unrelated_best_formals() {
    let mut facts = FactSet::default();
    facts.facade_abi_facts = vec![
        abi("java.lang.Object", "NativeNullProbe::object"),
        abi("java.lang.String", "NativeNullProbe::string"),
        abi("java.net.URL", "NativeNullProbe::url"),
    ];
    assert!(lookup(&facts).is_none());
    facts.facade_abi_facts.clear();
    for formals in [
        ["java.lang.String", "java.lang.Object"],
        ["java.lang.Object", "java.lang.String"],
    ] {
        let mut candidate = abi("java.lang.Object", "NativeNullProbe::crossed");
        candidate.key = CallableKey::method_with_params(
            "NativeNullProbe",
            "take",
            Staticness::Instance,
            formals.into_iter().map(TypePattern::exact).collect(),
        );
        candidate.args = vec![FacadeSlot::Owned, FacadeSlot::Owned];
        facts.facade_abi_facts.push(candidate);
    }
    let null = JavaType::Unknown("null".into());
    assert!(
        facts
            .facade_abi_for_external_call("NativeNullProbe", "take", 2, &[null.clone(), null])
            .is_none()
    );
}

#[test]
fn null_overloads_compare_nonnull_formals_as_well_as_null_formals() {
    fn two(left: &str, right: &str, name: &str) -> FacadeAbiFact {
        let mut row = abi(left, name);
        row.key = CallableKey::method_with_params(
            "NativeNullProbe",
            "take",
            Staticness::Instance,
            vec![TypePattern::exact(left), TypePattern::exact(right)],
        );
        row.args.push(FacadeSlot::Owned);
        row
    }
    let actual = [
        JavaType::Unknown("null".into()),
        JavaType::Primitive(PrimitiveType::Int),
    ];
    for reverse in [false, true] {
        let mut facts = FactSet::default();
        facts.facade_abi_facts = vec![
            two("java.lang.String", "long", "crossed_string"),
            two("java.lang.Object", "int", "crossed_int"),
        ];
        if reverse {
            facts.facade_abi_facts.reverse();
        }
        assert!(
            facts
                .facade_abi_for_external_call("NativeNullProbe", "take", 2, &actual)
                .is_none(),
            "crossed formals remain ambiguous"
        );
        facts.facade_abi_facts = vec![
            two("java.lang.String", "int", "specific"),
            two("java.lang.Object", "long", "general"),
        ];
        if reverse {
            facts.facade_abi_facts.reverse();
        }
        assert_eq!(
            facts
                .facade_abi_for_external_call("NativeNullProbe", "take", 2, &actual)
                .unwrap()
                .rust_path,
            "specific"
        );
    }
}

#[test]
fn newly_applicable_null_requires_the_selected_abi_to_transport_null() {
    for slot in [
        FacadeSlot::Borrowed,
        FacadeSlot::MutBorrowed,
        FacadeSlot::Slice(Box::new(FacadeSlot::MutBorrowed)),
        FacadeSlot::Owned,
        FacadeSlot::BorrowedCarrier,
    ] {
        let mut facts = FactSet::default();
        let mut row = abi("java.net.URL", "NativeNullProbe::required");
        row.args = vec![slot.clone()];
        facts.facade_abi_facts.push(row);
        assert!(
            lookup(&facts).is_none(),
            "unproved null adapter for {slot:?}"
        );
    }
    let mut facts = FactSet::default();
    let mut existing = abi("java.net.URL", "NativeNullProbe::legacy_any");
    existing.key = CallableKey::method_with_params(
        "NativeNullProbe",
        "take",
        Staticness::Instance,
        vec![TypePattern::Any],
    );
    existing.args = vec![FacadeSlot::Borrowed];
    facts.facade_abi_facts.push(existing);
    assert_eq!(
        lookup(&facts).unwrap().rust_path,
        "NativeNullProbe::legacy_any",
        "preexisting pattern acceptance is preserved"
    );
}

#[test]
fn null_transport_is_checked_after_java_overload_ambiguity() {
    for reverse in [false, true] {
        let mut facts = FactSet::default();
        let mut required = abi("java.net.URL", "NativeNullProbe::required_url");
        required.args = vec![FacadeSlot::Borrowed];
        facts.facade_abi_facts = vec![
            abi("java.lang.String", "NativeNullProbe::optional_string"),
            required,
        ];
        if reverse {
            facts.facade_abi_facts.reverse();
        }
        assert!(
            lookup(&facts).is_none(),
            "required URL remains an applicability competitor"
        );
        let mut required = abi("java.lang.String", "NativeNullProbe::required_string");
        required.args = vec![FacadeSlot::Borrowed];
        facts.facade_abi_facts = vec![
            abi("java.lang.Object", "NativeNullProbe::optional_object"),
            required,
        ];
        if reverse {
            facts.facade_abi_facts.reverse();
        }
        assert!(
            lookup(&facts).is_none(),
            "an unrepresentable most-specific ABI must not fall back to Object"
        );
    }
}

#[test]
fn mixed_null_reference_calls_keep_all_proven_applicable_overloads() {
    fn two(left: &str, right: &str, name: &str) -> FacadeAbiFact {
        let mut row = abi(left, name);
        row.key = CallableKey::method_with_params(
            "NativeNullProbe",
            "take",
            Staticness::Instance,
            vec![TypePattern::exact(left), TypePattern::exact(right)],
        );
        row.args
            .push(FacadeSlot::Optional(Box::new(FacadeSlot::Owned)));
        row
    }
    let actual = [JavaType::Unknown("null".into()), JavaType::String];
    for reverse in [false, true] {
        let mut facts = FactSet::default();
        facts.facade_abi_facts = vec![
            two("java.lang.String", "java.lang.Object", "crossed_first"),
            two("java.lang.Object", "java.lang.String", "crossed_second"),
        ];
        if reverse {
            facts.facade_abi_facts.reverse();
        }
        assert!(
            facts
                .facade_abi_for_external_call("NativeNullProbe", "take", 2, &actual)
                .is_none()
        );
        facts.facade_abi_facts = vec![
            two("java.lang.String", "java.lang.String", "specific"),
            two("java.lang.Object", "java.lang.Object", "general"),
        ];
        if reverse {
            facts.facade_abi_facts.reverse();
        }
        assert_eq!(
            facts
                .facade_abi_for_external_call("NativeNullProbe", "take", 2, &actual)
                .unwrap()
                .rust_path,
            "specific"
        );
    }
}

#[test]
fn qualified_null_transport_failure_cannot_regrant_a_short_owner_abi() {
    for reverse in [false, true] {
        let mut facts = FactSet::default();
        let alias = abi("java.lang.String", "Alias::optional");
        let mut qualified = abi("java.lang.String", "Qualified::required");
        qualified.key = CallableKey::method_with_params(
            "p.NativeNullProbe",
            "take",
            Staticness::Instance,
            vec![TypePattern::exact("java.lang.String")],
        );
        qualified.args = vec![FacadeSlot::Borrowed];
        facts.facade_abi_facts = vec![alias, qualified];
        if reverse {
            facts.facade_abi_facts.reverse();
        }
        assert!(
            facts
                .facade_abi_for_external_call(
                    "p.NativeNullProbe",
                    "take",
                    1,
                    &[JavaType::Unknown("null".into())]
                )
                .is_none()
        );
    }
}

#[test]
fn qualified_null_ambiguity_is_terminal_before_short_owner_override() {
    for reverse in [false, true] {
        let mut facts = FactSet::default();
        let mut alias = abi("java.lang.String", "Alias::override");
        alias.provenance = FactProvenance::UserOverride;
        facts.facade_abi_facts.push(alias);
        for (formal, path) in [
            ("java.lang.String", "Qualified::string"),
            ("java.net.URL", "Qualified::url"),
        ] {
            let mut qualified = abi(formal, path);
            qualified.key = CallableKey::method_with_params(
                "p.NativeNullProbe",
                "take",
                Staticness::Instance,
                vec![TypePattern::exact(formal)],
            );
            facts.facade_abi_facts.push(qualified);
        }
        if reverse {
            facts.facade_abi_facts.reverse();
        }
        assert!(
            facts
                .facade_abi_for_external_call(
                    "p.NativeNullProbe",
                    "take",
                    1,
                    &[JavaType::Unknown("null".into())]
                )
                .is_none()
        );
    }
}

#[test]
fn null_keeps_alias_lookup_when_no_direct_declaration_is_applicable() {
    for direct_inapplicable in [false, true] {
        for reverse in [false, true] {
            let mut facts = FactSet::default();
            facts
                .facade_abi_facts
                .push(abi("java.lang.String", "Alias::optional"));
            if direct_inapplicable {
                let mut qualified = abi("int", "Qualified::primitive");
                qualified.key = CallableKey::method_with_params(
                    "p.NativeNullProbe",
                    "take",
                    Staticness::Instance,
                    vec![TypePattern::exact("int")],
                );
                qualified.args = vec![FacadeSlot::Owned];
                facts.facade_abi_facts.push(qualified);
            }
            if reverse {
                facts.facade_abi_facts.reverse();
            }
            assert_eq!(
                facts
                    .facade_abi_for_external_call(
                        "p.NativeNullProbe",
                        "take",
                        1,
                        &[JavaType::Unknown("null".into())]
                    )
                    .unwrap()
                    .rust_path,
                "Alias::optional"
            );
        }
    }
}

#[test]
fn nonnull_owner_alias_fallback_is_unchanged() {
    let mut facts = FactSet::default();
    facts
        .facade_abi_facts
        .push(abi("java.lang.String", "Alias::string"));
    let mut qualified = abi("int", "Qualified::primitive");
    qualified.key = CallableKey::method_with_params(
        "p.NativeNullProbe",
        "take",
        Staticness::Instance,
        vec![TypePattern::exact("int")],
    );
    qualified.args = vec![FacadeSlot::Owned];
    facts.facade_abi_facts.push(qualified);
    assert_eq!(
        facts
            .facade_abi_for_external_call("p.NativeNullProbe", "take", 1, &[JavaType::String])
            .unwrap()
            .rust_path,
        "Alias::string"
    );
}
