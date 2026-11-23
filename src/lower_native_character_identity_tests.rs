//! Reference Character operators must precede compatibility numeric promotion.
use crate::lower::*;

fn source_method(method: &str) -> String {
    static TRANSLATION: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    let rust = TRANSLATION.get_or_init(|| {
        let output = crate::translate_source(r#"
class CharacterIdentityCall {
    static Character stored;
    static Character next() { stored = null; return Character.valueOf('A'); }
    static boolean same(Character left, Character right) { return left == right; }
    static boolean different(Character left, Character right) { return left != right; }
    static boolean required() { return Character.valueOf('A') == Character.valueOf('A'); }
    static boolean mixed(Character left, Object right) { return left == right; }
    static boolean primitive(Character left, char right) { return left == right; }
    static boolean nullable(boolean flag) { return flag ? same(null, null) : different(null, null); }
    static boolean ordered() { return stored == next(); }
    static boolean array(Character[] values, Character right) { return values[0] == right; }
    static boolean list(java.util.List<Character> values, Character right) { return values.get(0) != right; }
    static boolean cast(Object value, Character right) { return (Character)value == right; }
}
"#);
        assert!(!output.diagnostics.has_errors(), "{:?}", output.diagnostics);
        output.rust
    });
    let owner = rust.split_once("impl CharacterIdentityCall {").expect("actual SOURCE owner").1;
    let body = owner.split_once(&format!("pub fn {method}")).expect("actual SOURCE method").1;
    body.split("\n    pub fn ").next().unwrap().to_string()
}

#[test]
fn character_reference_pairs_retain_owners_instead_of_unboxing_values() {
    for method in ["same", "different", "required", "mixed", "array", "list", "cast"] {
        let body = source_method(method);
        assert!(body.contains("java_reference_equals"), "{method}: {body}");
        assert!(!body.contains(".as_u16()"), "reference equality cannot become code-unit equality: {method}: {body}");
        assert!(!body.contains(".copied()"), "reference equality must retain nullable owners: {method}: {body}");
        assert!(!body.contains(".char_value()"), "reference equality cannot unbox: {method}: {body}");
        assert!(!body.contains("compile_error!"), "{method}: {body}");
    }
    let body = source_method("same");
    assert!(!body.contains("NullPointerException"), "null reference peers compare without dereferencing: {body}");
}

#[test]
fn character_identity_snapshots_left_before_reentrant_right_once() {
    let body = source_method("ordered");
    assert!(body.contains("java_reference_equals"), "{body}");
    assert_eq!(body.matches("CharacterIdentityCall::next(").count(), 1, "{body}");
    let snapshot = body.find("__java_reference_snapshot").expect("retained field read");
    let argument = body.find("CharacterIdentityCall::next(").expect("actual right producer");
    assert!(snapshot < argument, "left owner must survive right mutation: {body}");
    assert!(!body.contains(".char_value()"), "{body}");
}

#[test]
fn character_with_primitive_peer_keeps_numeric_unboxing_contract() {
    let body = source_method("primitive");
    assert!(!body.contains("java_reference_equals"), "primitive/reference equality unboxes the reference: {body}");
    assert!(body.contains(".char_value()") || body.contains(".primitive_value()"), "{body}");
}

#[test]
fn nullable_character_array_read_clones_the_real_owner_inside_checked_read() {
    let mut facts = crate::stdlib::rust_stdlib_signature_facts();
    facts.java_string_identity_representation = true;
    let ctx = LowerCtx { result_propagation_mode: ResultPropagationMode::Propagate, ..tests::lower_test_ctx_with_facts(facts) };
    let mut env = ShapeEnv::new();
    let character = crate::java_character_reference_plan::java_type();
    let array = RustSlotShape::for_storage(JavaType::Array(Box::new(character.clone())));
    env.insert_local_shape("values", array);
    let target = RustSlotShape::for_storage(crate::types::nullable_java_type(character));
    let expression = crate::parser::parse_expr("values[0]");
    let value = lower_array_access_expr_for_slot(&expression, &env, &Slot::Assignment(target), ctx, &ExprRefinements::default()).expect("native Character original nullable read");
    let text = emit::emit_expr(&value);
    assert!(text.contains(".as_ref().cloned()"), "retain owner, including null: {text}");
    assert!(!text.contains(".copied()"), "Character has no Copy permission: {text}");
    assert!(!text.contains(".char_value()"), "reference read does not unbox: {text}");
    assert_eq!(text.matches("__java_arrays_index = 0").count(), 1, "index runs once: {text}");
}

#[test]
fn character_array_descriptor_comes_from_current_reifiable_creation_owner() {
    let facts = crate::stdlib::rust_stdlib_signature_facts();
    let ctx = tests::lower_test_ctx_with_facts(facts.clone());
    let character = crate::java_character_reference_plan::java_type();
    let array = JavaType::Array(Box::new(character.clone()));
    assert_eq!(reifiable_runtime_type_descriptor(&array, ctx).as_deref(), Some("[Ljava.lang.Character;"));
    let generic = crate::parser::parse_java_source("class CharacterBinder<Character> {}");
    let binder = LowerCtx { program: &generic.program, support_local_type_program: &generic.program,
        source_summary_type_program: &generic.program, current_type: Some("CharacterBinder"), ..ctx };
    assert!(reifiable_runtime_type_descriptor(&crate::parser::parse_type("Character"), binder).is_none());
    let source = crate::parser::parse_java_source("class Character {}");
    let source_ctx = LowerCtx { program: &source.program, support_local_type_program: &source.program,
        source_summary_type_program: &source.program, ..ctx };
    assert_ne!(reifiable_runtime_type_descriptor(&crate::parser::parse_type("Character"), source_ctx).as_deref(), Some("Ljava.lang.Character;"));
    let mut mapped = facts;
    mapped.external_crate_type_mapping_facts.push(crate::facts::ExternalCrateTypeMappingFact {
        type_name: "java.lang.Character".into(), rust_type_name: "JavaBoxedCharacter".into(),
        reference_identity_method: None, provenance: crate::facts::FactProvenance::UserOverride,
    });
    let mapped = tests::lower_test_ctx_with_facts(mapped);
    assert!(reifiable_runtime_type_descriptor(&array, mapped).is_none());
}

#[test]
fn native_character_array_erasure_selects_existing_nullable_owner_codec_in_both_domains() {
    let facts = crate::stdlib::rust_stdlib_signature_facts();
    let component = crate::java_character_reference_plan::java_type();
    for sync in [false, true] {
        let mut array = RustSlotShape::for_storage(JavaType::Array(Box::new(component.clone())));
        array.native_allocation = crate::storage_strategy::StoragePlacement::new(true, true, sync);
        let mut object = RustSlotShape::for_storage(crate::parser::parse_type("java.lang.Object"));
        object.dispatch = DispatchShape::ErasedObject;
        if sync { object.native_allocation = crate::storage_strategy::StoragePlacement::new(true, false, true); }
        let plan = crate::conversion_plan::shape_coercion_plan_with_facts(&array, &object, &facts);
        assert_eq!(plan.erased_array_adapter(), crate::conversion_plan::ErasedArrayAdapter::FinalReference, "{plan:?}");
        let rendered = emit::emit_expr(&crate::coercion::apply_shape_coercion_plan(RustExpr::Var("original_array".into()), &plan));
        assert!(rendered.contains(if sync { "java_erase_sync_final_reference_array" } else { "java_erase_local_final_reference_array" }), "{rendered}");
        assert!(!rendered.contains("java_erase_native_reference("), "identity-only erasure cannot supply reference-array operations: {rendered}");
    }
    let mut mapped = facts.clone();
    mapped.external_crate_type_mapping_facts.push(crate::facts::ExternalCrateTypeMappingFact {
        type_name: "java.lang.Character".into(), rust_type_name: "JavaBoxedCharacter".into(),
        reference_identity_method: None, provenance: crate::facts::FactProvenance::UserOverride,
    });
    let mut source = facts.clone();
    let parsed = crate::parser::parse_java_source("class Character {}");
    source.extend_from(crate::resolve::declaration_facts_from_program(&parsed.program));
    for (facts, element) in [(&mapped, component.clone()), (&source, crate::parser::parse_type("Character")), (&facts, crate::parser::parse_type("T"))] {
        let mut array = RustSlotShape::for_storage(JavaType::Array(Box::new(element)));
        array.native_allocation = crate::storage_strategy::StoragePlacement::new(true, true, false);
        let target = RustSlotShape::for_storage(crate::parser::parse_type("Object"));
        let plan = crate::conversion_plan::shape_coercion_plan_with_facts(&array, &target, facts);
        assert_eq!(plan.erased_array_adapter(), crate::conversion_plan::ErasedArrayAdapter::IdentityOnly, "unproved component cannot borrow native owner codec: {plan:?}");
    }
}
