//! Tests are registered inside lower_native_character; root helpers are private.
use super::super::*;

fn source_method(method: &str) -> String {
    static TRANSLATION: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    let rust = TRANSLATION.get_or_init(|| {
        let output = crate::translate_source(SOURCE);
        assert!(!output.diagnostics.has_errors(), "{:?}", output.diagnostics);
        output.rust
    });
    let owner = rust.split_once("impl CharacterEqualsCall {").expect("actual SOURCE owner implementation").1;
    let method = owner.split_once(&format!("pub fn {method}")).expect("actual source method").1;
    method.split("\n    pub fn ").next().unwrap().to_string()
}
const SOURCE: &str = r#"
class CharacterEqualsCall {
    static int calls;
    static char next(boolean fail) throws Exception {
        calls++;
        if (fail) throw new Exception("char source");
        return 'A';
    }
    static boolean same(Character value) { return value.equals('A'); }
    static boolean checked(Character value) throws Exception { return value.equals(next(false)); }
    static boolean throwing(Character value) throws Exception { return value.equals(next(true)); }
    static boolean text(String value) { return value.equals('A'); }
    static boolean forceNullable(boolean choice) throws Exception {
        return choice ? checked(null) : throwing(null);
    }
}
"#;
#[test]
fn typed_character_and_string_equals_box_primitive_argument_as_original_owner() {
    for method in ["same", "text"] {
        let text = source_method(method);
        assert_eq!(text.matches("JavaBoxedCharacter::value_of").count(), 1, "{method}: {text}");
        assert!(text.contains("__java_provider_6a6176612e6c616e672e436861726163746572_local"), "{method}: {text}");
        assert!(text.contains("java_erased_any_equals_result"), "{method}: {text}");
        assert!(text.contains("__java_string_equals_argument_owner"), "own the boxed header before Any borrow: {text}");
        assert!(!text.contains("compile_error!"), "{method}: {text}");
    }
}
#[test]
fn nullable_equals_receiver_checks_after_once_completed_character_argument() {
    for method in ["checked", "throwing"] {
        let text = source_method(method);
        assert_eq!(text.matches("CharacterEqualsCall::next(").count(), 1, "{method}: {text}");
        assert_eq!(text.matches("JavaBoxedCharacter::value_of").count(), 1, "{method}: {text}");
        let receiver = text.find("let __java_boxed_equals_receiver").expect("retained original receiver before RHS");
        let argument = text.find("CharacterEqualsCall::next(").expect("actual checked RHS");
        let null = text.find("NullPointerException").expect("nullable receiver still throws");
        assert!(receiver < argument && argument < null, "receiver/RHS/receiver-NPE order: {text}");
        assert!(text[argument..null].contains('?'), "checked child completes before NPE: {text}");
        assert!(!text.contains("compile_error!"), "{method}: {text}");
    }
}
#[test]
fn replaced_character_provider_never_aliases_a_bare_codeunit_as_equals_argument() {
    let mut facts = crate::stdlib::rust_stdlib_signature_facts();
    facts.java_string_identity_representation = true;
    facts.external_crate_type_mapping_facts.push(crate::facts::ExternalCrateTypeMappingFact {
        type_name: "java.lang.Character".into(), rust_type_name: "JavaBoxedCharacter".into(),
        reference_identity_method: None, provenance: crate::facts::FactProvenance::UserOverride,
    });
    let ctx = tests::lower_test_ctx_with_facts(facts);
    let mut env = ShapeEnv::new();
    let mut object = RustSlotShape::for_storage(crate::parser::parse_type("java.lang.Object"));
    object.erased_reference_storage.require_canonical_at(&[]);
    env.insert_local_shape("receiver", object);
    let value = lower_erased_object_equals_call_for_op(BinaryOp::Eq, &Expr::Var("receiver".into(), Default::default()),
        &crate::parser::parse_expr("'A'"), &env, ctx, &ExprRefinements::default()).unwrap();
    let text = emit::emit_expr(&value);
    assert!(text.contains("compile_error!"), "unproved provider must fail closed: {text}");
    assert!(!text.contains("as &dyn std::any::Any"), "bare code unit is not owner authority: {text}");
}
