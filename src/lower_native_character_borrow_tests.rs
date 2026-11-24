//! Nullable loans retain the selected immutable builtin owner, not its Option loan.
use crate::lower::*;
fn context()->LowerCtx<'static> {
    let mut facts=crate::stdlib::rust_stdlib_signature_facts();
    facts.java_string_identity_representation=true;
    tests::lower_test_ctx_with_facts(facts)
}
fn loan()->RustSlotShape {
    let mut shape=RustSlotShape::for_storage(crate::types::nullable_java_type(
        crate::java_character_reference_plan::java_type()));
    shape.ownership=OwnershipShape::SharedBorrow;
    shape
}
#[test]
fn nullable_character_payload_loan_clones_contained_owner_and_preserves_null() {
    let ctx=context();let actual=loan();let mut env=ShapeEnv::new();
    env.insert_local_shape("value",actual.clone());
    assert_eq!(emit::emit_type(&rust_type_for_slot_with_facts_and_representations(
        &actual,ctx.facts,ctx.representations)),"Option<&JavaBoxedCharacter>");
    let (value,shape)=native_file::materialize_receiver(&Expr::Var("value".into(), Default::default()),&actual,&env,ctx,&ExprRefinements::default()).unwrap();
    assert_eq!(emit::emit_type(&rust_type_for_slot_with_facts_and_representations(
        &shape,ctx.facts,ctx.representations)),"Option<JavaBoxedCharacter>");
    let text=emit::emit_expr(&value);
    assert!(text.contains("value.as_ref().map("),"{text}");
    assert!(text.contains("<JavaBoxedCharacter as std::clone::Clone>::clone(&**"),"{text}");
    assert!(!text.contains("<Option<JavaBoxedCharacter> as std::clone::Clone>::clone"),"{text}");
}
#[test]
fn refined_local_snapshot_publishes_nonnullable_owned_header() {
    let ctx=context();let actual=loan();let mut env=ShapeEnv::new();
    env.insert_local_shape("value",actual.clone());
    let mut refinements=ExprRefinements::default();refinements.non_null_locals.insert("value".into());
    let (value,shape)=native_file::materialize_receiver(&Expr::Var("value".into(), Default::default()),&actual,&env,ctx,&refinements).unwrap();
    assert!(shape.optional_element_type().is_none());
    assert_eq!(emit::emit_type(&rust_type_for_slot_with_facts_and_representations(
        &shape,ctx.facts,ctx.representations)),"JavaBoxedCharacter");
    assert!(!emit::emit_expr(&value).contains(".map("));
}
#[test]
fn builtin_file_existing_header_copy_is_preserved_and_payload_view_is_rejected() {
    let ctx=context();let mut env=ShapeEnv::new();
    let actual=RustSlotShape::for_storage(crate::types::nullable_java_type(crate::parser::parse_type("java.io.File")));
    env.insert_local_shape("file",actual.clone());
    let (value,shape)=native_file::materialize_receiver(&Expr::Var("file".into(), Default::default()),&actual,&env,ctx,&ExprRefinements::default()).unwrap();
    assert!(shape.optional_element_type().is_some());
    assert!(emit::emit_expr(&value).contains("<Option<File> as std::clone::Clone>::clone"));
    let mut invalid=loan();invalid.ownership=OwnershipShape::MutableBorrow;invalid.view=ViewShape::Slice;
    env.insert_local_shape("invalid",invalid.clone());
    assert!(native_file::materialize_receiver(&Expr::Var("invalid".into(), Default::default()),&invalid,&env,ctx,&ExprRefinements::default()).is_none());
}
#[test]
fn original_character_call_audit_nullable_formal_uses_real_owner_copy() {
    let translated=crate::translate_source(include_str!("../tests/corpus/callback/NativeCharacterCallAudit.java"));
    assert!(!translated.diagnostics.has_errors(),"{:?}",translated.diagnostics);
    let owner=translated.rust.split_once("impl NativeCharacterCallAudit {").expect("actual source owner").1;
    let signature=owner.lines().find(|line|line.contains("pub fn line_")&&(line.contains("Option<&JavaBoxedCharacter>")||line.contains("Option<JavaBoxedCharacter>"))).expect("actual nullable wrapper overload");
    let body=owner.split_once(signature).unwrap().1.split("\n    pub fn ").next().unwrap();
    if signature.contains("Option<&JavaBoxedCharacter>") {
        assert!(body.contains(".as_ref().map("),"{body}");
        assert!(!body.contains("<Option<JavaBoxedCharacter> as std::clone::Clone>::clone"),"{body}");
    } else {
        assert!(body.contains("<Option<JavaBoxedCharacter> as std::clone::Clone>::clone(&value)"),
            "the actual owning nullable formal retains its header: {body}");
    }
    assert!(body.contains(".char_value()"),"{body}");
}
#[test]
fn nullable_character_text_and_class_getters_share_same_retained_loan_snapshot() {
    let source="class NativeCharacterLoanProbe { static String text(Character value){return value==null?null:value.toString();} static Class<?> kind(Character value){return value==null?null:value.getClass();} }";
    let translated=crate::translate_source(source);
    assert!(!translated.diagnostics.has_errors(),"{:?}",translated.diagnostics);
    let owner=translated.rust.split_once("impl NativeCharacterLoanProbe {").expect("actual source owner").1;
    for method in ["text","kind"] {
        let body=owner.split_once(&format!("pub fn {method}")).unwrap().1.split("\n    pub fn ").next().unwrap();
        let owned_nullable = body.contains("value: Option<JavaBoxedCharacter>");
        if owned_nullable {
            assert!(body.contains("<Option<JavaBoxedCharacter> as std::clone::Clone>::clone(&value)"),
                "an actual owning nullable slot retains its whole shell: {method}: {body}");
        } else {
            assert!(body.contains("<JavaBoxedCharacter as std::clone::Clone>::clone"),"{method}: {body}");
            assert!(!body.contains("<Option<JavaBoxedCharacter> as std::clone::Clone>::clone"),
                "a loan cannot masquerade as an owned Option: {method}: {body}");
        }
        assert!(!body.contains("compile_error!"),"{method}: {body}");
    }
}
