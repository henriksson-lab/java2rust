use super::*;

fn qualified() -> JavaType {
    JavaType::Named { name: "java.lang.String".into(), args: vec![] }
}

#[test]
fn collection_string_alias_components_require_the_same_default_native_owner() {
    let mut facts = crate::stdlib::rust_stdlib_signature_facts();
    facts.java_string_identity_representation = true;
    let ctx = tests::lower_test_ctx_with_facts(facts.clone());
    for (actual, target) in [(JavaType::String, qualified()), (qualified(), JavaType::String)] {
        assert!(collection_array_components_match(&actual, &target, ctx));
        let mut custom = facts.clone();
        custom.external_crate_type_mapping_facts.push(crate::facts::ExternalCrateTypeMappingFact {
            type_name: "java.lang.String".into(), rust_type_name: "CustomString".into(),
            reference_identity_method: None, provenance: crate::facts::FactProvenance::UserOverride,
        });
        let custom_ctx = tests::lower_test_ctx_with_facts(custom);
        assert!(!collection_array_components_match(&actual, &target, custom_ctx),
            "logical alias matching cannot grant the default backend's array contract to a custom carrier");
        assert!(!existing_array_has_exact_component(&Expr::Var("destination".into(), Default::default()), &qualified(), &ShapeEnv::new(), custom_ctx),
            "a qualified name alone cannot certify a custom carrier's component contract");
    }
    let source = JavaType::Named { name: "source.String".into(), args: vec![] };
    assert!(!collection_array_components_match(&source, &JavaType::String, ctx));
    assert!(!collection_array_components_match(&JavaType::String, &source, ctx));
    assert!(!existing_array_has_exact_component(&Expr::Var("destination".into(), Default::default()), &source, &ShapeEnv::new(), ctx));
    assert!(existing_array_has_exact_component(&Expr::Var("destination".into(), Default::default()), &qualified(), &ShapeEnv::new(), ctx),
        "the final native String component remains exact under qualified spelling");
}

#[test]
fn collection_string_alias_mixed_destination_calls_keep_the_retained_array_recipe() {
    let source = include_str!("../tests/corpus/callback/MixedStringArrayAliasAudit.java");
    let mut facts = FactSet::default();
    facts.java_string_identity_representation = true;
    let translated = crate::translate_source_with_facts(source, &facts);
    assert!(!translated.diagnostics.has_errors(), "{:?}", translated.diagnostics);
    assert!(!translated.rust.contains("typed Collection.toArray requires"));
    assert!(!translated.rust.contains("compile_error!"), "the actual alias fixture must emit every source method");
    let owner = translated.rust.split("impl MixedStringArrayAliasAudit {")
        .skip(1).map(|body| body.split("\n}").next().unwrap())
        .find(|body| body.contains("pub fn from_qualified"))
        .expect("actual source owner's array methods");
    for name in ["from_qualified", "from_intrinsic", "into_qualified"] {
        let declaration = format!("pub fn {name}");
        let body = owner.split(declaration.as_str()).nth(1).expect("actual array method")
            .split("\n    }").next().unwrap();
        assert!(body.contains("__java_to_array_destination"),
            "{name} must use the existing destination/identity-aware operation: {body}");
    }
}
