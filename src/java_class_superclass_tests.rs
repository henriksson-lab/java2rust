use super::*;

#[test]
fn class_superclass_has_nullable_class_effect_and_optional_physical_abi() {
    let facts = rust_stdlib_signature_facts();
    for owner in ["Class", "java.lang.Class", "JavaClass", "JavaLangClass"] {
        let effect = facts
            .external_api_effect_for_call(Some(owner), "getSuperclass", &[])
            .expect("superclass descriptor");
        assert_eq!(effect.return_nullability, NullabilityState::MaybeNull);
        assert_eq!(
            effect.return_type,
            Some(JavaType::Named {
                name: "java.lang.Class".into(),
                args: vec![JavaType::Wildcard(None)],
            })
        );
        let abi = facts
            .facade_abi_facts
            .iter()
            .rev()
            .find(|row| row.key.owner_type() == owner && row.key.member_name() == "getSuperclass")
            .expect("physical superclass ABI");
        assert_eq!(abi.rust_path, "JavaClass::get_superclass");
        assert_eq!(abi.key.staticness(), Staticness::Instance);
        assert!(abi.key.params().is_empty());
        let normalized = crate::call_plan::lowered_type_for_facade_abi(
            abi,
            effect.return_type.as_ref().unwrap(),
        )
        .expect("selected physical result contract")
        .into_slot_shape();
        assert!(normalized.optional_element_type().is_some());
        assert_eq!(normalized.ownership, OwnershipShape::Owned);
        assert_eq!(
            crate::emit::emit_type(&rust_type_for_slot_with_facts(&normalized, &facts)),
            "Option<JavaClass<()>>"
        );
    }
    let crate::rust_ir::RustItem::Raw(runtime) = java_class_support_item() else {
        unreachable!()
    };
    assert!(runtime.contains("pub fn get_superclass(&self) -> Option<JavaClass<()>>"));
    assert!(
        runtime.contains(".map(JavaClass::<()>::literal)"),
        "parent tokens retain actual Class identity"
    );
    assert!(runtime.contains("unsupported Java Class.getSuperclass"));
}

#[test]
fn superclass_chained_name_uses_nullable_boundary_before_text_method() {
    let translated = crate::translate_source(
        r#"
class SuperclassChainProbe {
    static String parent(Class<?> token) { return token.getSuperclass().getName(); }
}

"#,
    );
    assert!(
        !translated.diagnostics.has_errors(),
        "{:?}",
        translated.diagnostics
    );
    let owner = translated
        .rust
        .split_once("impl SuperclassChainProbe {")
        .expect("source owner")
        .1;
    let method = owner
        .split_once("pub fn parent")
        .expect("source method")
        .1
        .split("\n    pub fn ")
        .next()
        .unwrap();
    assert!(method.contains("get_superclass"), "{method}");
    assert!(method.contains("get_java_name"), "{method}");
    assert!(
        method.contains("NullPointerException"),
        "nullable parent must be checked before getName: {method}"
    );
}

#[test]
fn null_superclass_dereference_is_a_catchable_java_exception() {
    let translated = crate::translate_source(
        r#"
class SuperclassNullProbe {
    static String parent() {
        try { return Object.class.getSuperclass().getName(); }
        catch (NullPointerException expected) { return "caught"; }
    }
}
"#,
    );
    assert!(
        !translated.diagnostics.has_errors(),
        "{:?}",
        translated.diagnostics
    );
    let owner = translated
        .rust
        .split_once("impl SuperclassNullProbe {")
        .expect("source owner")
        .1;
    let method = owner
        .split_once("pub fn parent")
        .expect("source method")
        .1
        .split("\n    pub fn ")
        .next()
        .unwrap();
    assert!(method.contains("get_superclass"), "{method}");
    assert!(
        method.contains("ok_or_else") && method.contains("NullPointerException"),
        "a null parent completes as Java NPE for the catch handler: {method}"
    );
    assert!(
        !method.contains("expect(\"Java null receiver\")"),
        "{method}"
    );
}
