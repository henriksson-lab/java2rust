#[path = "common/mod.rs"]
mod common;

macro_rules! probe {
    ($audit:ident) => { concat!(r#"
mod boxed_character_probe {
    trait Exit { fn code(self) -> i32; }
    impl Exit for i32 { fn code(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Exit for Result<i32, E> {
        fn code(self) -> i32 { self.unwrap() }
    }
    #[test] fn contract() { assert_eq!(super::"#, stringify!($audit), r#"::run().code(), 0); }
}
"#) };
}

#[test]
fn boxed_character_call_preserves_overloads_code_units_and_null_exceptions() {
    common::verify_java_fixture_zero_contract(
        "boxed_character_native", "boxedcharacter.NativeCharacterCallAudit",
        "tests/corpus/callback/NativeCharacterCallAudit.java",
        include_str!("corpus/callback/NativeCharacterCallAudit.java"),
        probe!(NativeCharacterCallAudit),
    );
}

#[test]
fn boxed_character_call_does_not_replace_a_source_character_member() {
    common::verify_java_fixture_zero_contract(
        "boxed_character_source", "sourcecharacter.SourceCharacterCallAudit",
        "tests/corpus/callback/SourceCharacterCallAudit.java",
        include_str!("corpus/callback/SourceCharacterCallAudit.java"),
        probe!(SourceCharacterCallAudit),
    );
}

#[test]
fn boxed_character_call_uses_the_selected_facade_and_result_abi() {
    use new_java2rust::facts::{CallableKey, FacadeAbiFact, FacadeSlot,
        FactProvenance, FactSet, ReceiverAbi, ResultAbi, Staticness};
    let source = include_str!("corpus/callback/NativeCharacterCallAudit.java");
    common::verify_java_sources_zero_contract("boxedcharacter.NativeCharacterCallAudit", &[
        ("tests/corpus/callback/NativeCharacterCallAudit.java", source),
    ]);
    let mut facts = FactSet::default();
    facts.facade_abi_facts.push(FacadeAbiFact {
        key: CallableKey::method_with_params("java.lang.Character", "charValue", Staticness::Instance, vec![]),
        rust_path: "override_probe::custom::read_code_unit".into(),
        receiver: ReceiverAbi::FreeFunction,
        args: vec![], return_slot: FacadeSlot::Owned, result: ResultAbi::ResultWrapped,
        borrow_source: None, borrowed_return_recovery: None,
        provenance: FactProvenance::UserOverride,
    });
    let translated = new_java2rust::translate_source_with_facts(source, &facts);
    assert!(!translated.diagnostics.has_errors(), "{:?}", translated.diagnostics);
    assert!(translated.rust.contains("override_probe::custom::read_code_unit"));
    common::cargo_test_generated_modules("boxed_character_selected_facade", vec![common::GeneratedCrateModule {
        name: "fixture", rust: translated.rust,
        tests: r#"
mod override_probe {
    pub mod custom {
        pub static CALLS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        pub fn read_code_unit<T: Copy>(value: T) -> Result<T, super::super::JavaException> {
            CALLS.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            Ok(value)
        }
    }
    trait Exit { fn code(self) -> i32; }
    impl Exit for i32 { fn code(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Exit for Result<i32, E> {
        fn code(self) -> i32 { self.unwrap() }
    }
    #[test] fn contract() {
        assert_eq!(super::NativeCharacterCallAudit::run().code(), 0);
        assert_eq!(custom::CALLS.load(std::sync::atomic::Ordering::SeqCst), 3);
    }
}
"#,
    }]);
}

#[test]
fn boxed_character_call_native_provider_cannot_capture_a_source_character() {
    use new_java2rust::facts::{CallableKey, FacadeAbiFact, FacadeSlot,
        FactProvenance, FactSet, ReceiverAbi, ResultAbi, Staticness};
    let source = include_str!("corpus/callback/SourceCharacterCallAudit.java");
    common::verify_java_sources_zero_contract("sourcecharacter.SourceCharacterCallAudit", &[
        ("tests/corpus/callback/SourceCharacterCallAudit.java", source),
    ]);
    let mut facts = FactSet::default();
    facts.facade_abi_facts.push(FacadeAbiFact {
        key: CallableKey::method_with_params("java.lang.Character", "charValue", Staticness::Instance, vec![]),
        rust_path: "override_probe::unexpected".into(), receiver: ReceiverAbi::FreeFunction,
        args: vec![], return_slot: FacadeSlot::Owned, result: ResultAbi::ResultWrapped,
        borrow_source: None, borrowed_return_recovery: None,
        provenance: FactProvenance::UserOverride,
    });
    let translated = new_java2rust::translate_source_with_facts(source, &facts);
    assert!(!translated.diagnostics.has_errors(), "{:?}", translated.diagnostics);
    assert!(!translated.rust.contains("override_probe::unexpected"),
        "a java.lang provider is not the unrelated SOURCE Character member");
    common::cargo_test_generated_modules("boxed_character_source_provider_boundary", vec![common::GeneratedCrateModule {
        name: "fixture", rust: translated.rust,
        tests: probe!(SourceCharacterCallAudit),
    }]);
}

#[test]
fn boxed_character_call_handles_a_provider_result_without_another_fallible_operation() {
    use new_java2rust::facts::{CallableKey, FacadeAbiFact, FacadeSlot,
        FactProvenance, FactSet, ReceiverAbi, ResultAbi, Staticness};
    let source = include_str!("corpus/callback/SelectedProviderFallibilityAudit.java");
    common::verify_java_sources_zero_contract("selectedprovider.SelectedProviderFallibilityAudit", &[
        ("tests/corpus/callback/SelectedProviderFallibilityAudit.java", source),
    ]);
    let mut facts = FactSet::default();
    facts.facade_abi_facts.push(FacadeAbiFact {
        key: CallableKey::method_with_params("java.lang.Character", "charValue", Staticness::Instance, vec![]),
        rust_path: "override_probe::read_code_unit".into(), receiver: ReceiverAbi::FreeFunction,
        args: vec![], return_slot: FacadeSlot::Owned, result: ResultAbi::ResultWrapped,
        borrow_source: None, borrowed_return_recovery: None,
        provenance: FactProvenance::UserOverride,
    });
    let translated = new_java2rust::translate_source_with_facts(source, &facts);
    assert!(!translated.diagnostics.has_errors(), "{:?}", translated.diagnostics);
    common::cargo_test_generated_modules("boxed_character_provider_only_result", vec![common::GeneratedCrateModule {
        name: "fixture", rust: translated.rust,
        tests: r#"
mod override_probe {
    static CALLS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    pub fn read_code_unit<T: Copy>(value: T) -> Result<T, super::JavaException> {
        CALLS.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        Ok(value)
    }
    trait Exit { fn code(self) -> i32; }
    impl Exit for i32 { fn code(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Exit for Result<i32, E> {
        fn code(self) -> i32 { self.unwrap() }
    }
    #[test] fn contract() {
        assert_eq!(super::SelectedProviderFallibilityAudit::run().code(), 0);
        assert_eq!(CALLS.load(std::sync::atomic::Ordering::SeqCst), 1);
    }
}
"#,
    }]);
}

#[test]
fn boxed_character_call_preserves_the_selected_scalar_provider_return() {
    use new_java2rust::facts::{CallableKey, ExternalRustReturnTypeFact, FacadeAbiFact,
        FacadeSlot, FactProvenance, FactSet, ReceiverAbi, ResultAbi, Staticness};
    let source = include_str!("corpus/callback/SelectedProviderFallibilityAudit.java");
    common::verify_java_sources_zero_contract("selectedprovider.SelectedProviderFallibilityAudit", &[
        ("tests/corpus/callback/SelectedProviderFallibilityAudit.java", source),
    ]);
    let mut facts = FactSet::default();
    facts.facade_abi_facts.push(FacadeAbiFact {
        key: CallableKey::method_with_params("java.lang.Character", "charValue", Staticness::Instance, vec![]),
        rust_path: "scalar_provider_probe::read_code_unit".into(), receiver: ReceiverAbi::FreeFunction,
        args: vec![], return_slot: FacadeSlot::Owned, result: ResultAbi::ResultWrapped,
        borrow_source: None, borrowed_return_recovery: None,
        provenance: FactProvenance::UserOverride,
    });
    facts.external_rust_return_type_facts.push(ExternalRustReturnTypeFact {
        receiver_type: Some("java.lang.Character".into()), method_name: "charValue".into(),
        arg_count: Some(0), rust_type_name: "u16".into(), return_slot: FacadeSlot::Owned,
        borrowed_return_recovery: None, provenance: FactProvenance::UserOverride,
    });
    assert!(facts.external_api_effect_facts.is_empty());
    assert!(facts.external_rust_result_facts.is_empty());
    let translated = new_java2rust::translate_source_with_facts(source, &facts);
    assert!(!translated.diagnostics.has_errors(), "{:?}", translated.diagnostics);
    common::cargo_test_generated_modules("boxed_character_scalar_provider_return", vec![common::GeneratedCrateModule {
        name: "fixture", rust: translated.rust,
        tests: r#"
mod scalar_provider_probe {
    static CALLS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    pub fn read_code_unit(value: super::JavaCodeUnit) -> Result<u16, super::JavaException> {
        CALLS.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        Ok(value.as_u16())
    }
    trait Exit { fn code(self) -> i32; }
    impl Exit for i32 { fn code(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Exit for Result<i32, E> {
        fn code(self) -> i32 { self.unwrap() }
    }
    #[test] fn contract() {
        assert_eq!(super::SelectedProviderFallibilityAudit::run().code(), 0);
        assert_eq!(CALLS.load(std::sync::atomic::Ordering::SeqCst), 1);
    }
}
"#,
    }]);
}
