//! Selected Character providers retain their own receiver and Result ABI.
use super::*;
use crate::facts::{
    CallableKey, ExternalApiEffectFact, ExternalApiRole, ExternalApiCoverage,
    ExternalCrateApiMappingFact, ExternalCrateTypeMappingFact, ExternalLibraryMode,
    ExternalLibraryPackFact, ExternalRustResultFact, ExternalStringAbi, FacadeAbiFact,
    FacadeSlot, FactProvenance, ReceiverAbi, ReceiverMutabilityFact, ResultAbi, Staticness,
};

fn java_character() -> JavaType {
    JavaType::Named { name: "java.lang.Character".into(), args: vec![] }
}

fn declared_character_effect(provenance: FactProvenance) -> ExternalApiEffectFact {
    ExternalApiEffectFact {
        receiver_type: Some("java.lang.Character".into()),
        method_name: "charValue".into(), arg_count: Some(0), parameter_patterns: None,
        role: ExternalApiRole::Getter, receiver_mutability: ReceiverMutabilityFact::ReadOnly,
        return_type: Some(JavaType::Primitive(PrimitiveType::Char)),
        return_nullability: crate::facts::NullabilityState::DefinitelyNonNull,
        thrown: vec![JavaType::Named { name: "custom.Problem".into(), args: vec![] }],
        provenance,
    }
}

fn receiver_env(nullable: bool) -> (Expr, TypeEnv) {
    let mut env = TypeEnv::new();
    env.insert_local("ch", if nullable {
        JavaType::Nullable(Box::new(java_character()))
    } else { java_character() });
    (Expr::Var("ch".into()), env)
}

#[test]
fn character_custom_facade_keeps_selected_path_result_and_nullable_receiver() {
    let mut facts = FactSet::default();
    facts.disable_builtin_external_packs = true;
    facts.facade_abi_facts.push(FacadeAbiFact {
        key: CallableKey::method_with_params("java.lang.Character", "charValue", Staticness::Instance, vec![]),
        rust_path: "custom::Character::read_code_unit".into(),
        receiver: ReceiverAbi::BorrowedSelf, args: vec![], return_slot: FacadeSlot::Owned,
        result: ResultAbi::ResultWrapped, borrow_source: None, borrowed_return_recovery: None,
        provenance: FactProvenance::UserOverride,
    });
    facts.external_api_effect_facts.push(declared_character_effect(FactProvenance::UserOverride));
    for nullable in [false, true] {
        let (receiver, env) = receiver_env(nullable);
        // A primitive RESULT is non-null; that says nothing about RECEIVER nullability.
        assert_eq!(crate::stdlib::known_external_method_return_type(
            Some("java.lang.Character"), "charValue", 0),
            Some(JavaType::Primitive(PrimitiveType::Char)));
        let selected_index = facts.external_lookup_index();
        assert!(facade_abi_for_receiver_call(&receiver, "charValue", &[], &facts, &selected_index, &env).is_some(),
            "typed argument selection must identify the explicit provider before native retargeting");
        let CallExprPlan::Target(target) = plan_call_expr(
            Some(&receiver), "charValue", &[], None, &facts, &env)
            else { panic!("selected custom call cannot become a trivial SOURCE accessor"); };
        let CallTargetPlan::ExternalFacadeReceiver {
            receiver: selected_receiver, rust_path, receiver_abi, result_abi, arg_count, ..
        } = &target else {
            panic!("custom facade must win over native PrimitiveNumberValue: {target:?}");
        };
        assert!(std::ptr::eq(*selected_receiver, &receiver));
        assert_eq!(rust_path, "custom::Character::read_code_unit");
        assert_eq!(*receiver_abi, ReceiverAbi::BorrowedSelf);
        assert_eq!(*result_abi, ResultAbi::ResultWrapped);
        assert_eq!(*arg_count, 0);
        assert!(target.adapts_optional_instance_receiver());
        let index = facts.external_lookup_index();
        let abi = facade_abi_for_receiver_call(&receiver, "charValue", &[], &facts, &index, &env)
            .expect("same selected receiver must retain its exact facade ABI");
        assert_eq!(abi.rust_path, *rust_path);
        assert_eq!(abi.result, ResultAbi::ResultWrapped);
        assert!(external_call_returns_rust_result_for_receiver(&facts, "java.lang.Character", "charValue", 0));
        if nullable {
            assert!(matches!(crate::types::infer_expr_type(&receiver, &env), JavaType::Nullable(_)));
            let optional = optional_receiver_slot_plan(java_character(), false, false, &facts);
            assert_eq!(optional.receiver_abi(), ReceiverAbi::BorrowedSelf);
            assert_eq!(optional.projection(), crate::coercion::OptionalReceiverProjection::Shared);
        }
    }
}

#[test]
fn character_crate_mapping_keeps_selected_member_result_and_nullable_receiver() {
    let mut facts = FactSet::default();
    facts.disable_builtin_external_packs = true;
    facts.external_library_packs.push(ExternalLibraryPackFact {
        pack_name: "custom.character".into(), package_prefix: "java.lang.Character".into(),
        mode: ExternalLibraryMode::RustCrateMapping, coverage: ExternalApiCoverage::Mapped,
        rust_target: Some("custom_character".into()), string_abi: ExternalStringAbi::Utf16,
        provenance: FactProvenance::UserOverride,
    });
    facts.external_crate_type_mapping_facts.push(ExternalCrateTypeMappingFact {
        type_name: "java.lang.Character".into(), rust_type_name: "CustomCharacter".into(),
        reference_identity_method: None, provenance: FactProvenance::UserOverride,
    });
    facts.external_crate_api_mapping_facts.push(ExternalCrateApiMappingFact {
        receiver_type: "java.lang.Character".into(), method_name: "charValue".into(),
        arg_count: Some(0), rust_name: "read_code_unit".into(), provenance: FactProvenance::UserOverride,
    });
    // A mapped pack owns its Java descriptor; UserOverride effects intentionally
    // select another contract rather than claiming the pack's callable descriptor.
    facts.external_api_effect_facts.push(declared_character_effect(FactProvenance::ExternalLibraryPack));
    facts.external_rust_result_facts.push(ExternalRustResultFact {
        receiver_type: Some("java.lang.Character".into()), method_name: "charValue".into(),
        arg_count: Some(0), returns_result: true, provenance: FactProvenance::UserOverride,
    });
    for nullable in [false, true] {
        let (receiver, env) = receiver_env(nullable);
        let CallExprPlan::Target(target) = plan_call_expr(
            Some(&receiver), "charValue", &[], None, &facts, &env)
            else { panic!("selected crate call cannot become a trivial SOURCE accessor"); };
        let CallTargetPlan::ExternalCrateReceiver {
            receiver: selected_receiver, crate_name, rust_name, mutates_receiver, ..
        } = &target else {
            panic!("mapped Character must not invoke native scalar unboxing: {target:?}");
        };
        assert!(std::ptr::eq(*selected_receiver, &receiver));
        assert_eq!(crate_name, "custom_character");
        assert_eq!(rust_name, "read_code_unit");
        assert!(!*mutates_receiver);
        assert!(target.adapts_optional_instance_receiver());
        assert!(external_call_returns_rust_result_for_receiver(&facts, "java.lang.Character", "charValue", 0));
        if nullable {
            assert!(matches!(crate::types::infer_expr_type(&receiver, &env), JavaType::Nullable(_)));
            let optional = optional_receiver_slot_plan(java_character(), false, false, &facts);
            assert_eq!(optional.projection(), crate::coercion::OptionalReceiverProjection::Shared);
        }
    }
}

#[test]
fn character_builtin_facade_metadata_keeps_the_native_scalar_recipe() {
    let mut facts = FactSet::default();
    facts.facade_abi_facts.push(FacadeAbiFact {
        key: CallableKey::method_with_params("java.lang.Character", "charValue", Staticness::Instance, vec![]),
        rust_path: "fallback::read_code_unit".into(), receiver: ReceiverAbi::BorrowedSelf,
        args: vec![], return_slot: FacadeSlot::Owned, result: ResultAbi::Plain,
        borrow_source: None, borrowed_return_recovery: None,
        provenance: FactProvenance::BuiltinExternalModel,
    });
    for nullable in [false, true] {
        let (receiver, env) = receiver_env(nullable);
        assert!(matches!(plan_call_expr(Some(&receiver), "charValue", &[], None, &facts, &env),
            CallExprPlan::Target(CallTargetPlan::NativeJavaInstance {
                method: NativeJavaInstanceMethod::PrimitiveNumberValue {
                    source: Some(PrimitiveType::Char), target: PrimitiveType::Char,
                }, ..
            })), "default facade metadata cannot replace the native body");
    }
}
