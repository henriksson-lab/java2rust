use super::*;

fn call(ok: RustType) -> CertifiedSourceProtocolCall {
    CertifiedSourceProtocolCall {
        checked_call: RustExpr::Var("actual_checked_companion".into()),
        source_ok_type: ok,
        where_bounds: vec![],
    }
}

#[test]
fn exact_companion_text_normalization_preserves_nullable_and_result_channels() {
    for logical in [RustType::Named("JavaString".into()), RustType::String] {
        let plain = normalize_call(call(logical.clone()), &logical).unwrap();
        assert_eq!(
            emit::emit_expr(&plain),
            "actual_checked_companion.map(Some)"
        );
        let nullable =
            normalize_call(call(RustType::Option(Box::new(logical.clone()))), &logical).unwrap();
        assert_eq!(emit::emit_expr(&nullable), "actual_checked_companion");
        for wrong in [
            RustType::Named("UnverifiedTextAlias".into()),
            RustType::Str,
            RustType::Generic {
                base: "Result".into(),
                args: vec![logical.clone(), RustType::Named("JavaException".into())],
            },
        ] {
            assert!(normalize_call(call(wrong), &logical).is_err());
        }
        let mut bounded = call(logical.clone());
        bounded.where_bounds.push("T: Clone".into());
        assert!(normalize_call(bounded, &logical).is_err());
    }
}

fn declarations() -> (Program, TypeDecl, TypeDecl) {
    let source = r#"package proof;
        class Good extends Exception {
            @Override public String getMessage() { return "good"; }
            @Override public String getLocalizedMessage() { return null; }
            @Override public String toString() { return "text"; }
        }
        class Other extends Exception {
            @Override public String getMessage() { return "other"; }
        }
    "#;
    let mut parsed = crate::parser::parse_java_source(source);
    assert!(!parsed.diagnostics.has_errors());
    crate::original_string_type_binding::bind_raw_units_with_receipt(&mut [(
        &mut parsed.program,
        source,
    )])
    .unwrap();
    let good = parsed.program.types[0].clone();
    let other = parsed.program.types[1].clone();
    (parsed.program, good, other)
}

#[test]
fn original_text_census_requires_direct_declarations_and_rejects_signature_donation() {
    let (_, good, other) = declarations();
    let original = slot_census(&good).unwrap();
    assert_eq!(original.len(), 3);
    let getter = other
        .members
        .iter()
        .find_map(|member| {
            if let Member::Method(method) = member {
                Some(method.clone())
            } else {
                None
            }
        })
        .unwrap();
    let mut donated = good.clone();
    donated
        .members
        .retain(|member| !matches!(member, Member::Method(method) if method.name == "getMessage"));
    donated.members.push(Member::Method(getter));
    assert!(slot_census(&donated).is_err());
    let mut duplicate = good.clone();
    duplicate.members.push(
        good.members
            .iter()
            .find(|member| matches!(member, Member::Method(method) if method.name == "getMessage"))
            .unwrap()
            .clone(),
    );
    assert!(slot_census(&duplicate).is_err());
    let mut wrong_return = good.clone();
    let method = wrong_return
        .members
        .iter_mut()
        .find_map(|member| {
            if let Member::Method(method) = member {
                (method.name == "getMessage").then_some(method)
            } else {
                None
            }
        })
        .unwrap();
    method.return_type = JavaType::Primitive(PrimitiveType::Int);
    assert!(slot_census(&wrong_return).is_err());
    let mut removed = good.clone();
    removed
        .members
        .retain(|member| !matches!(member, Member::Method(method) if method.name == "getMessage"));
    assert_ne!(slot_census(&removed).unwrap(), original);
}

#[test]
fn native_fallback_exports_original_owner_and_bypasses_only_selected_slot() {
    for (slot, operation) in [
        (Slot::ToString, "base_to_string_result().map(Some)"),
        (
            Slot::GetLocalizedMessage,
            "base_get_localized_message_result()",
        ),
        (Slot::GetMessage, "base_get_message_result()"),
    ] {
        let body = base_body(slot);
        assert!(
            body.contains("Into::<JavaException>::into(std::clone::Clone::clone(__java_self))")
        );
        assert!(body.contains(operation));
        assert!(!body.contains("__java_super"));
        assert!(!body.contains(".lock("));
        assert!(!body.contains(".borrow("));
        assert!(!body.contains(".to_string_result()"));
    }
}
