//! Returned builders use the same selected Rust ABI as ordinary expressions.
use super::*;
fn context(facts:FactSet)->LowerCtx<'static>{
    LowerCtx{result_propagation_mode:ResultPropagationMode::Propagate,..tests::lower_test_ctx_with_facts(facts)}
}
fn facts()->FactSet{let mut facts=crate::stdlib::rust_stdlib_signature_facts();facts.java_string_identity_representation=true;facts}
#[test]
fn selected_native_text_and_capacity_return_classification_match_physical_callees(){
    let ctx=context(facts());let mut env=ShapeEnv::new();
    env.insert_local_shape("text",RustSlotShape::for_storage(JavaType::String));
    env.insert_local_shape("capacity",RustSlotShape::for_storage(JavaType::Primitive(PrimitiveType::Int)));
    for owner in ["StringBuilder","java.lang.StringBuilder","StringBuffer","java.lang.StringBuffer"]{
        let text=crate::parser::parse_expr(&format!("new {owner}(text)"));
        let capacity=crate::parser::parse_expr(&format!("new {owner}(capacity)"));
        assert!(!lowered_return_value_needs_result_propagation(&text,&env,ctx),"{owner} text is plain Self");
        assert!(lowered_return_value_needs_result_propagation(&capacity,&env,ctx),"{owner} capacity returns Result");
        assert!(!slot_expr_needs_result_propagation(&text,&env,ctx));
        assert!(slot_expr_needs_result_propagation(&capacity,&env,ctx));
    }
}
#[test]
fn source_return_emission_does_not_try_plain_builder_text_constructor(){
    let output=crate::translate_source_with_facts("class BuilderReturnProbe { static int inputs; static StringBuilder input(String text){inputs++;return new StringBuilder(text);} static StringBuilder capacity(int size){return new StringBuilder(size);} }",&facts());
    assert!(!output.diagnostics.has_errors(),"{:?}",output.diagnostics);
    let owner=output.rust.split("impl BuilderReturnProbe {").nth(1).expect("actual source owner");
    let input=owner.split("pub fn input").nth(1).unwrap().split("pub fn ").next().unwrap();
    assert!(input.contains("StringBuilder::new_1(")&&!input.contains("StringBuilder::new_1(text)?"),"{input}");
    let capacity=owner.split("pub fn capacity").nth(1).unwrap().split("pub fn ").next().unwrap();
    assert!(capacity.contains("new_capacity_result")&&capacity.contains('?'),"{capacity}");
}
#[test]
fn explicit_replacement_result_contract_is_not_overridden_by_native_text_shortcut(){
    let mut facts=facts();
    facts.external_constructor_rust_result_facts.push(crate::facts::ExternalConstructorRustResultFact {
        type_name:"java.lang.StringBuilder".into(),arg_count:1,returns_result:true,provenance:crate::facts::FactProvenance::UserOverride,
    });
    let ctx=context(facts);let mut env=ShapeEnv::new();env.insert_local_shape("text",RustSlotShape::for_storage(JavaType::String));
    assert!(lowered_return_value_needs_result_propagation(&crate::parser::parse_expr("new java.lang.StringBuilder(text)"),&env,ctx));
    assert!(slot_expr_needs_result_propagation(&crate::parser::parse_expr("new java.lang.StringBuilder(text)"),&env,ctx));
    assert!(external_constructor_result_applies_to_expr(&crate::parser::parse_type("java.lang.StringBuilder"),&[crate::parser::parse_expr("text")],&env,ctx.facts));
}
#[test]
fn nullable_text_return_keeps_java_null_failure_in_the_catchable_path(){
    let output=crate::translate_source_with_facts("class NullableBuilderReturnProbe { static StringBuilder read(String text){return new StringBuilder(text);} static int run(){try{read(null);return 1;}catch(NullPointerException error){return 0;}} }",&facts());
    assert!(!output.diagnostics.has_errors(),"{:?}",output.diagnostics);
    let owner=output.rust.split("impl NullableBuilderReturnProbe {").nth(1).expect("actual source owner");
    let read=owner.split("pub fn read").nth(1).unwrap().split("pub fn ").next().unwrap();
    assert!(read.contains("StringBuilder::new_1("),"{read}");
    assert!(!read.contains("StringBuilder::new_1(text)?"),"{read}");
    assert!(read.contains("Option<JavaString>"),"nullable String argument storage must survive the constructor return classification: {read}");
    assert!(read.contains("ok_or_else")&&read.contains("NullPointerException")&&read.contains('?'),"nullable argument must fail as Java Result before the infallible native constructor, not reach Option initial-value panic: {read}");
    let run=owner.split("pub fn run").nth(1).unwrap().split("pub fn ").next().unwrap();
    assert!(run.contains("NullPointerException"),"the actual source catch remains selected; maintained execution fixture verifies runtime transport: {run}");
}
#[test]
fn source_owned_builder_name_keeps_its_emitted_constructor_result_contract(){
    let output=crate::translate_source_with_facts("class StringBuilder { StringBuilder(String text) throws Exception { throw new Exception(); } } class SourceBuilderReturnProbe { static StringBuilder read(String text) throws Exception {return new StringBuilder(text);} }",&facts());
    assert!(!output.diagnostics.has_errors(),"{:?}",output.diagnostics);
    let owner=output.rust.split("impl SourceBuilderReturnProbe {").nth(1).expect("actual source owner");
    let read=owner.split("pub fn read").nth(1).unwrap().split("pub fn ").next().unwrap();
    assert!(read.contains("Result<")&&read.contains('?')&&!read.contains("new_capacity_result"),"{read}");
}
#[test]
fn nullable_text_constructor_argument_plan_is_required_only_for_current_native_abi(){
    let facts=facts();let mut env=ShapeEnv::new();
    env.insert_local_shape("text",RustSlotShape::for_storage(crate::types::optional_java_type(JavaType::String)));
    let args=[crate::parser::parse_expr("text")];
    for name in ["StringBuilder","java.lang.StringBuilder","StringBuffer","java.lang.StringBuffer"] {
        assert_eq!(selected_native_builder_required_text_argument(&crate::parser::parse_type(name),None,&args,&env,&facts),Some(JavaType::String));
    }
    let mut replaced=facts.clone();
    replaced.external_constructor_rust_result_facts.push(crate::facts::ExternalConstructorRustResultFact {
        type_name:"StringBuilder".into(),arg_count:1,returns_result:true,provenance:crate::facts::FactProvenance::UserOverride,
    });
    assert!(selected_native_builder_required_text_argument(&crate::parser::parse_type("StringBuilder"),None,&args,&env,&replaced).is_none());
    assert!(selected_native_builder_required_text_argument(&crate::parser::parse_type("q.StringBuilder"),None,&args,&env,&facts).is_none());
}
