use super::*;
use crate::facts::{ExternalCrateTypeMappingFact, FactProvenance};

fn facts() -> FactSet {
    let mut facts = crate::stdlib::rust_stdlib_signature_facts();
    facts.java_string_identity_representation = true;
    facts
}
fn ty(name: &str) -> JavaType { crate::parser::parse_type(name) }

#[test]
fn only_the_selected_simple_native_base_physical_type_is_admitted() {
    let facts = facts();
    let env = TypeEnv::default();
    assert!(selected_base(&ty("InputStream"), &env, &facts));
    assert!(selected_base(&crate::types::nullable_java_type(ty("InputStream")), &env, &facts));
    for name in ["java.io.InputStream", "JavaIoInputStream", "q.InputStream", "InputStream<String>", "FileInputStream"] {
        assert!(!selected_base(&ty(name), &env, &facts), "{name}");
    }
    assert!(!selected_base(&ty("InputStream"), &env, &FactSet::default()));
    assert!(crate::external_original_reference_provider::selected(
        &ty("InputStream"), &env, &facts).is_none(), "a base cast plan is no original-provider grant");
}

#[test]
fn lexical_binder_source_and_foreign_type_aliases_veto_native_base_cast() {
    let facts = facts();
    let mut env = TypeEnv::default();
    env.insert_type_param_declaration("InputStream", None);
    assert!(!selected_base(&ty("InputStream"), &env, &facts));
    let mut env = TypeEnv::default();
    env.insert_static_type_alias("InputStream", "q.InputStream");
    assert!(!selected_base(&ty("InputStream"), &env, &facts));
    let mut env = TypeEnv::default();
    env.insert_static_type_alias("InputStream", "java.io.InputStream");
    assert!(selected_base(&ty("InputStream"), &env, &facts), "a proven JDK import retains the already-selected simple physical ABI");
    let parsed = crate::parser::parse_java_source("class InputStream {}");
    let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
    let mut source = facts;
    source.extend_from(resolved.facts);
    assert!(!selected_base(&ty("InputStream"), &TypeEnv::default(), &source));
}

#[test]
fn replacing_either_native_stream_backend_removes_the_finite_cast_path() {
    for owner in ["InputStream", "java.io.InputStream", "FileInputStream", "java.io.FileInputStream"] {
        let mut facts = facts();
        facts.external_crate_type_mapping_facts.push(ExternalCrateTypeMappingFact {
            type_name: owner.into(), rust_type_name: "OtherStream".into(),
            reference_identity_method: None, provenance: FactProvenance::UserOverride,
        });
        assert!(crate::external_original_reference_runtime::native_input_stream_cast_path(&facts).is_none(), "{owner}");
    }
}

#[test]
fn finite_base_cast_runtime_is_emitted_only_with_both_native_authorities() {
    let facts = facts();
    let render = |facts: &FactSet, platform| {
        crate::emit::emit_file(&crate::rust_ir::RustFile {
            items: crate::external_original_reference_runtime::support_items(facts, platform),
        })
    };
    let text = render(&facts, true);
    assert!(text.contains("pub fn __java_native_input_stream_cast<"));
    assert!(text.contains("java_erased_object_downcast_ref::<InputStream,B>(value)"));
    assert!(text.contains("return Ok(base.clone())"), "an exact native operation view preserves its qualifier and shared state");
    assert!(text.contains("java_erased_object_downcast_ref::<FileInputStream,B>(value).is_some()"));
    assert!(text.contains("_cast(value).map(std::convert::Into::<InputStream>::into)"), "FIS is checked through its current original provider before base adaptation");
    assert!(text.contains("positive subtype has no original base adapter"));
    assert!(text.contains("original runtime Class is unknown"));
    assert!(!render(&facts, false).contains("pub fn __java_native_input_stream_cast<"));
    let mut missing_fis = facts.clone();
    missing_fis.external_constructor_rust_result_facts.retain(|row|
        !matches!(row.type_name.as_str(), "FileInputStream" | "java.io.FileInputStream"));
    assert!(crate::external_original_reference_runtime::native_input_stream_cast_path(&missing_fis).is_none());
    assert!(!render(&missing_fis, true).contains("pub fn __java_native_input_stream_cast<"));
}
