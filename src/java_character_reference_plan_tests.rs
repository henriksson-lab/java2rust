use super::*;
use crate::{call_plan::{self, CallTargetPlan, NativeJavaStaticMethod}, slot_shape::{DispatchShape, OwnershipShape, RustSlotShape, ViewShape}, conversion_plan::{shape_coercion_plan_with_facts, CharacterReferenceCoercion}, rust_ir::RustExpr};
fn facts() -> FactSet { let mut facts = crate::stdlib::rust_stdlib_signature_facts(); facts.java_string_identity_representation = true; facts }
fn char_type() -> JavaType { JavaType::Primitive(PrimitiveType::Char) }
fn object(sync: bool) -> RustSlotShape {
    let mut target = RustSlotShape::for_storage(crate::parser::parse_type("java.lang.Object"));
    target.dispatch = DispatchShape::ErasedObject;
    target.erased_reference_storage.require_canonical_at(&[]);
    if sync { target.native_allocation = crate::storage_strategy::StoragePlacement::new(true, false, true); }
    target
}
#[test]
fn exact_character_members_keep_fresh_constructor_distinct_from_cached_factory() {
    let facts = facts(); let mut env = TypeEnv::default(); env.insert_local("unit", char_type());
    env.insert_local("boxed", crate::types::nullable_java_type(java_type()));
    for argument in ["unit", "boxed"] {
        let args = [crate::parser::parse_expr(argument)];
        assert!(constructor(&java_type(), None, &args, &env, &facts).is_some());
        let target = call_plan::plan_native_java_static_owner_call_with_facts("java.lang.Character", "valueOf", Some(&args), &env, &facts).unwrap();
        assert!(matches!(target, CallTargetPlan::NativeJavaStatic { method: NativeJavaStaticMethod::CharacterValueOf }));
        assert_eq!(call_plan::native_java_call_lowered_type(&target).unwrap().java_ty(), Some(&java_type()));
    }
    for source in ["1", "\"x\"", "null"] {
        let args = [crate::parser::parse_expr(source)];
        assert!(constructor(&java_type(), None, &args, &env, &facts).is_none(), "{source}");
        assert!(call_plan::plan_native_java_static_owner_call_with_facts("java.lang.Character", "valueOf", Some(&args), &env, &facts).is_none(), "{source}");
    }
    let args = [crate::parser::parse_expr("unit"), crate::parser::parse_expr("unit")];
    assert!(constructor(&java_type(), None, &args, &env, &facts).is_none());
    assert!(call_plan::plan_native_java_static_owner_call_with_facts("java.lang.Character", "valueOf", Some(&args), &env, &facts).is_none());
}
#[test]
fn character_scope_source_and_same_rust_mapping_do_not_grant_native_body() {
    let facts = facts(); let mut binder = TypeEnv::default(); binder.insert_type_param_declaration("Character", None);
    let simple = crate::parser::parse_type("Character");
    assert!(!selected(&simple, &binder, &facts));
    assert!(selected(&java_type(), &binder, &facts), "qualified platform TYPE is independent of short binder");
    assert!(!selected(&crate::parser::parse_type("other.Character"), &TypeEnv::default(), &facts));
    assert!(!selected(&crate::parser::parse_type("java.lang.Character<String>"), &TypeEnv::default(), &facts));
    let parsed = crate::parser::parse_java_source("class Character { String charValue(){return \"source\";} }");
    let mut source = facts.clone(); source.extend_from(crate::resolve::declaration_facts_from_program(&parsed.program));
    assert!(!selected(&simple, &TypeEnv::default(), &source));
    let mut custom = facts.clone(); custom.external_crate_type_mapping_facts.push(crate::facts::ExternalCrateTypeMappingFact {
        type_name: "java.lang.Character".into(), rust_type_name: "JavaBoxedCharacter".into(), reference_identity_method: None, provenance: FactProvenance::UserOverride,
    });
    assert!(!selected(&java_type(), &TypeEnv::default(), &custom));
    assert!(!member_backend("valueOf", &[char_type()], &custom));
}
#[test]
fn primitive_character_canonical_birth_uses_one_cached_owner_and_selected_factory() {
    let facts = facts(); let primitive = RustSlotShape::for_storage(char_type());
    let boxed = RustSlotShape::for_storage(java_type());
    let typed = shape_coercion_plan_with_facts(&primitive, &boxed, &facts);
    assert!(matches!(typed.character_reference(), Some(CharacterReferenceCoercion::Box { .. })));
    for sync in [false, true] {
        let mut target = object(sync);
        target.nominal_java_ty = Some(JavaType::Unknown("__SAM_V".into()));
        let plan = shape_coercion_plan_with_facts(&primitive, &target, &facts);
        assert!(matches!(plan.character_reference(), Some(CharacterReferenceCoercion::Box { .. })), "{plan:?}");
        assert!(plan.numeric_reference().is_none());
        assert!(plan.unsupported_diagnostics().is_empty(), "{plan:?}");
        let operand = crate::coercion::propagate_result_projection(RustExpr::raw_leaf("read_once()"));
        let text = crate::emit::emit_expr(&crate::coercion::apply_shape_coercion_plan(operand, &plan));
        assert_eq!(text.matches("read_once()").count(), 1, "{text}");
        assert_eq!(text.matches("JavaBoxedCharacter::value_of").count(), 1, "{text}");
        assert!(text.contains("__java_provider_6a6176612e6c616e672e436861726163746572_"), "{text}");
        assert!(!text.contains("Box<dyn std::any::Any>"), "{text}");
        assert_eq!(plan.target().nominal_java_ty, target.nominal_java_ty);
        assert!(matches!(plan.coercions().as_slice(), [crate::coercion::Coercion::CharacterReference(_)]));
        let mut nullable = target.clone(); nullable.java_ty = crate::types::nullable_java_type(nullable.java_ty);
        let wrapped = shape_coercion_plan_with_facts(&primitive, &nullable, &facts);
        let text = crate::emit::emit_expr(&crate::coercion::apply_shape_coercion_plan(RustExpr::Var("unit".into()), &wrapped));
        assert!(text.contains("Some(") && text.matches("value_of").count()==1, "{text}");
    }
}
#[test]
fn character_unbox_preserves_nullable_check_and_never_acquires_number_view() {
    let facts = facts(); let mut boxed = RustSlotShape::for_storage(java_type());
    let plan = shape_coercion_plan_with_facts(&boxed, &RustSlotShape::for_storage(char_type()), &facts);
    assert!(matches!(plan.character_reference(), Some(CharacterReferenceCoercion::Unbox { .. })));
    boxed.java_ty = crate::types::nullable_java_type(boxed.java_ty);
    let plan = shape_coercion_plan_with_facts(&boxed, &RustSlotShape::for_storage(char_type()), &facts);
    let text = crate::emit::emit_expr(&crate::coercion::apply_shape_coercion_plan(RustExpr::Var("maybe".into()), &plan));
    assert_eq!(text.matches("char_value").count(), 1, "{text}");
    assert!(text.contains("expect(\"Java null receiver\")"), "the standard null-unwrapping marker must reach exception completion: {text}");
    for target in ["java.lang.Number", "java.lang.Integer", "java.lang.String"] {
        let plan = shape_coercion_plan_with_facts(&RustSlotShape::for_storage(java_type()), &RustSlotShape::for_storage(crate::parser::parse_type(target)), &facts);
        assert!(plan.character_reference().is_none(), "{target}: {plan:?}");
        assert!(plan.numeric_reference().is_none(), "{target}");
    }
    let mut bad = RustSlotShape::for_storage(java_type()); bad.view = ViewShape::ErasedObjectView;
    assert!(shape_coercion_plan_with_facts(&bad, &RustSlotShape::for_storage(char_type()), &facts).character_reference().is_none());
    let mut bad = RustSlotShape::for_storage(java_type()); bad.ownership = OwnershipShape::SharedBorrow; bad.view = ViewShape::Slice;
    assert!(shape_coercion_plan_with_facts(&bad, &object(false), &facts).character_reference().is_none());
}

fn scalar_provider() -> FactSet {
    use crate::facts::{CallableKey, FacadeAbiFact, FacadeSlot, ReceiverAbi, ResultAbi, Staticness};
    let mut facts = facts();
    facts.facade_abi_facts.push(FacadeAbiFact {
        key: CallableKey::method_with_params("java.lang.Character", "charValue", Staticness::Instance, vec![]),
        rust_path: "selected_scalar::read_code_unit".into(), receiver: ReceiverAbi::FreeFunction,
        args: vec![], return_slot: FacadeSlot::Owned, result: ResultAbi::ResultWrapped,
        borrow_source: None, borrowed_return_recovery: None, provenance: FactProvenance::UserOverride,
    });
    facts
}
#[test]
fn selected_scalar_provider_keeps_finite_factory_without_original_owner_authority() {
    let facts = scalar_provider(); let env = TypeEnv::default();
    let args = [crate::parser::parse_expr("'x'")];
    assert!(legacy_scalar_value_of(&java_type(), &args, &env, &facts));
    assert!(!selected(&java_type(), &env, &facts));
    assert!(crate::external_original_reference_provider::selected(&java_type(), &env, &facts).is_none());
    let target = call_plan::plan_native_java_static_owner_call_with_facts("java.lang.Character", "valueOf", Some(&args), &env, &facts).unwrap();
    assert!(matches!(target, CallTargetPlan::NativeJavaStatic { method: NativeJavaStaticMethod::CharacterScalarValueOf }));
    let lowered = call_plan::native_java_call_lowered_type(&target).unwrap();
    assert_eq!(lowered.java_ty(), Some(&java_type()));
    assert!(matches!(lowered, crate::conversion_plan::LoweredType::RustScalar { rust_type_name, .. } if rust_type_name == "JavaCodeUnit"));
    let mut scalar_return = facts.clone();
    scalar_return.external_rust_return_type_facts.push(crate::facts::ExternalRustReturnTypeFact {
        receiver_type: Some("java.lang.Character".into()), method_name: "charValue".into(), arg_count: Some(0),
        rust_type_name: "u16".into(), return_slot: crate::facts::FacadeSlot::Owned,
        borrowed_return_recovery: None, provenance: FactProvenance::UserOverride,
    });
    assert!(legacy_scalar_value_of(&java_type(), &args, &env, &scalar_return));
}
#[test]
fn scalar_factory_rejects_source_binder_mapping_replaced_factory_and_boxed_argument() {
    let facts = scalar_provider(); let args = [crate::parser::parse_expr("'x'")];
    let mut binder = TypeEnv::default(); binder.insert_type_param_declaration("Character", None);
    assert!(!legacy_scalar_value_of(&crate::parser::parse_type("Character"), &args, &binder, &facts));
    let parsed = crate::parser::parse_java_source("class Character { char charValue(){return 'x';} }");
    let mut source = facts.clone(); source.extend_from(crate::resolve::declaration_facts_from_program(&parsed.program));
    assert!(!legacy_scalar_value_of(&crate::parser::parse_type("Character"), &args, &TypeEnv::default(), &source));
    let mut mapped = facts.clone(); mapped.external_crate_type_mapping_facts.push(crate::facts::ExternalCrateTypeMappingFact {
        type_name: "java.lang.Character".into(), rust_type_name: "JavaCodeUnit".into(),
        reference_identity_method: None, provenance: FactProvenance::UserOverride,
    });
    assert!(!legacy_scalar_value_of(&java_type(), &args, &TypeEnv::default(), &mapped));
    let mut replaced = facts.clone(); let mut row = replaced.facade_abi_facts.last().unwrap().clone();
    row.key = crate::facts::CallableKey::method_with_params("java.lang.Character", "valueOf", crate::facts::Staticness::Static, vec![crate::facts::TypePattern::exact("char")]);
    replaced.facade_abi_facts.push(row);
    assert!(!legacy_scalar_value_of(&java_type(), &args, &TypeEnv::default(), &replaced));
    let mut env = TypeEnv::default(); env.insert_local("boxed", java_type());
    assert!(!legacy_scalar_value_of(&java_type(), &[crate::parser::parse_expr("boxed")], &env, &facts));
    assert!(!legacy_scalar_value_of(&java_type(), &[crate::parser::parse_expr("1")], &env, &facts));
    assert!(!legacy_scalar_value_of(&crate::parser::parse_type("foreign.Character"), &args, &env, &facts));
    assert!(!legacy_scalar_value_of(&java_type(), &args, &env, &crate::stdlib::rust_stdlib_signature_facts()), "default complete owner keeps real cached birth");
}

#[test]
fn character_canonical_birth_does_not_borrow_replaced_object_carrier_or_protocol() {
    use crate::facts::{CallableKey, FacadeAbiFact, FacadeSlot, ReceiverAbi, ResultAbi, Staticness};
    let defaults = facts();
    let mut cases = Vec::new();
    for owner in ["Object", "java.lang.Object"] {
        let mut mapped = defaults.clone();
        mapped.external_crate_type_mapping_facts.push(crate::facts::ExternalCrateTypeMappingFact {
            type_name: owner.into(), rust_type_name: "JavaErasedValue".into(),
            reference_identity_method: None, provenance: FactProvenance::UserOverride,
        });
        cases.push((format!("same physical Object mapping {owner}"), mapped));
        let mut overridden = defaults.clone();
        overridden.facade_abi_facts.push(FacadeAbiFact {
            key: CallableKey::method_with_params(owner, "equals", Staticness::Instance,
                vec![crate::facts::TypePattern::exact("java.lang.Object")]),
            rust_path: "selected_object::equals".into(), receiver: ReceiverAbi::FreeFunction,
            args: vec![FacadeSlot::Owned], return_slot: FacadeSlot::Owned,
            result: ResultAbi::ResultWrapped, borrow_source: None, borrowed_return_recovery: None,
            provenance: FactProvenance::UserOverride,
        });
        cases.push((format!("selected Object operation {owner}"), overridden));
    }
    let parsed = crate::parser::parse_java_source("class Object { boolean equals(Object value){return true;} }");
    let mut source = defaults.clone();
    source.extend_from(crate::resolve::declaration_facts_from_program(&parsed.program));
    cases.push(("SOURCE Object".into(), source));
    for (label, facts) in cases {
        for sync in [false, true] {
            let target = object(sync);
            let owner = RustSlotShape::for_storage(java_type());
            let plan = shape_coercion_plan_with_facts(&owner, &target, &facts);
            assert!(plan.character_reference().is_none(), "{label}: {plan:?}");
            let birth = shape_coercion_plan_with_facts(&RustSlotShape::for_storage(char_type()), &target, &facts);
            assert!(birth.character_reference().is_none(), "primitive must not bypass rejected Object endpoint: {label}: {birth:?}");
        }
    }
}

#[test]
fn character_canonical_factory_requires_actual_object_target_instead_of_binder_spelling() {
    let facts = facts();
    let source = RustSlotShape::for_storage(java_type());
    let mut binder = object(false);
    binder.java_ty = JavaType::Unknown("__SAM_V".into());
    let plan = shape_coercion_plan_with_facts(&source, &binder, &facts);
    assert!(plan.character_reference().is_none(), "a nominal generic binder is not a physical native Object target: {plan:?}");
    let mut actual = object(false);
    actual.nominal_java_ty = Some(JavaType::Unknown("__SAM_V".into()));
    let plan = shape_coercion_plan_with_facts(&source, &actual, &facts);
    assert!(matches!(plan.character_reference(), Some(CharacterReferenceCoercion::Erase { .. })), "real canonical Object can retain its SOURCE SAM result binder: {plan:?}");
}
