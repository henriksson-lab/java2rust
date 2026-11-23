//! Actual owning Character compareTo and Java invocation ordering.
use super::*;
fn source_method(method: &str) -> String {
    static TRANSLATION: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    let rust = TRANSLATION.get_or_init(|| {
        let output = crate::translate_source(SOURCE);
        assert!(!output.diagnostics.has_errors(), "{:?}", output.diagnostics);
        output.rust
    });
    let owner = rust.split_once("impl CharacterCompareCall {").expect("actual SOURCE owner implementation").1;
    let method = owner.split_once(&format!("pub fn {method}")).expect("actual source method").1;
    method.split("\n    pub fn ").next().unwrap().to_string()
}
const SOURCE:&str = r#"
class CharacterCompareCall {
 static Character next(boolean fail) throws Exception { if(fail) throw new IllegalArgumentException(); return Character.valueOf('D'); }
 static int exact(Character left,Character right) { return left.compareTo(right); }
 static int primitive(Character left,char right) { return left.compareTo(right); }
 static int checked(Character left) throws Exception { return left.compareTo(next(false)); }
 static int throwing(Character left) throws Exception { return left.compareTo(next(true)); }
 static int forceNullable(boolean choose) throws Exception { return choose ? checked(null) : throwing(null); }
}
"#;
#[test]
fn actual_character_owners_compare_unsigned_units_by_exact_difference() {
    let body = source_method("exact");
    assert_eq!(body.matches(".char_value()").count(),2,"{body}");
    assert_eq!(body.matches(".as_u16()").count(),2,"{body}");
    assert!(body.contains("as i32) - ("),"exact unsigned-unit subtraction, not sign-only comparison: {body}");
    assert!(body.contains("Clone>::clone"),"argument/reference copies retain existing owners: {body}");
    assert!(!body.contains("java_primitive_compare"),"{body}");
    assert!(!body.contains("compile_error!"),"{body}");
    let body=source_method("primitive");
    assert_eq!(body.matches("JavaBoxedCharacter::value_of").count(),1,"{body}");
    assert!(!body.contains("compile_error!"),"{body}");
}
#[test]
fn argument_completion_precedes_receiver_null_check_and_right_dereference() {
    for method in ["checked","throwing"] {
        let body=source_method(method);
        let receiver=body.find("let __java_character_compare_receiver").expect("retained receiver");
        let right=body.find("CharacterCompareCall::next(").expect("actual argument call");
        let null=body.find("NullPointerException").expect("receiver dereference remains checked");
        assert!(receiver<right && right<null,"{body}");
        assert_eq!(body.matches("CharacterCompareCall::next(").count(),1,"{body}");
        assert!(body[right..null].contains('?'),"checked argument finishes before receiver null: {body}");
        assert_eq!(body.matches(".char_value()").count(),2,"{body}");
        assert!(!body.contains("compile_error!"),"{body}");
    }
}
#[test]
fn foreign_or_replaced_character_compare_cannot_acquire_native_body() {
    let mut facts=crate::stdlib::rust_stdlib_signature_facts();
    facts.java_string_identity_representation=true;
    facts.external_rust_result_facts.push(crate::facts::ExternalRustResultFact {
        receiver_type:Some("java.lang.Character".into()),method_name:"compareTo".into(),arg_count:Some(1),
        returns_result:true,provenance:crate::facts::FactProvenance::UserOverride,
    });
    let ctx=tests::lower_test_ctx_with_facts(facts);
    let mut env=ShapeEnv::new();
    let ty=crate::java_character_reference_plan::java_type();
    env.insert_local_shape("left",RustSlotShape::for_storage(ty.clone()));
    env.insert_local_shape("right",RustSlotShape::for_storage(ty));
    assert!(compare_to_shape(&crate::parser::parse_expr("left.compareTo(right)"),&env,ctx).is_none());
    env.insert_local_shape("left",RustSlotShape::for_storage(crate::parser::parse_type("foreign.Character")));
    assert!(compare_to_shape(&crate::parser::parse_expr("left.compareTo(right)"),&env,ctx).is_none());
}
