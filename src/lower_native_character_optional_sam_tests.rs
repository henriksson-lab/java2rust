//! Primitive ternary results must box before entering a nullable wildcard SAM result.
use super::super::*;
#[test]
fn actual_wildcard_map_character_registration_publishes_two_owning_branch_results() {
    let source=include_str!("../tests/fixtures/NativeCharacterOriginalProbe.java");
    let output=crate::translate_source(source);
    assert!(!output.diagnostics.has_errors(),"{:?}",output.diagnostics);
    let owner=output.rust.split_once("impl NativeCharacterOriginalProbe {").expect("actual SOURCE owner").1;
    let body=owner.split_once("pub fn put_wildcard_defaults").expect("actual registration method").1.split("\n    pub fn ").next().unwrap();
    assert!(!body.contains("compile_error!"),"{body}");
    assert_eq!(body.matches("JavaBoxedCharacter::value_of").count(),2,"both taken branches publish a cached original owner: {body}");
    assert!(body.contains("__java_provider_6a6176612e6c616e672e436861726163746572_local"),"the SOURCE SAM returns its actual canonical local ABI: {body}");
    assert!(!body.contains("Some(std::clone::Clone::clone(&(if"),"a primitive indexed value is not an existing borrowed canonical result: {body}");
}
#[test]
fn actual_borrowed_reference_array_ternary_retains_nullable_reference_results() {
    let output=crate::translate_source("class ReferenceArrayJoinProbe { static String pick(boolean choose,String[] values,String other){return choose?values[0]:other;} }");
    assert!(!output.diagnostics.has_errors(),"{:?}",output.diagnostics);
    let owner=output.rust.split_once("impl ReferenceArrayJoinProbe {").expect("actual SOURCE owner").1;
    let body=owner.split_once("pub fn pick").unwrap().1.split("\n    pub fn ").next().unwrap();
    assert!(!body.contains("compile_error!"),"{body}");
    assert!(!body.contains("JavaBoxedCharacter::value_of"),"reference-array values are retained, never boxed as primitive chars: {body}");
    assert!(body.contains("values")&&body.contains("other"),"both actual reference branches remain: {body}");
}
