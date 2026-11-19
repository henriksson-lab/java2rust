use super::*;
fn provider_facts() -> FactSet {
    let parsed = crate::external_packs::parse_external_pack_manifest(include_str!(
        "../runtime/java-math/manifests/big-integer.facts"
    ));
    assert!(
        !parsed.diagnostics().has_errors(),
        "{:?}",
        parsed.diagnostics()
    );
    parsed.into_parts().0
}
fn callback(owner: &str, inputs: &[JavaType], facts: &FactSet) -> Option<Expr> {
    let parsed = crate::parser::parse_java_source("class Host {}");
    let symbols = source_symbols_from_program(&parsed.program);
    let index = facts.external_lookup_index();
    native_method_reference_lambda(
        owner,
        "new",
        inputs,
        &symbols,
        &TypeEnv::default(),
        facts,
        &index,
    )
}
#[test]
fn exact_selected_math_constructor_reference_has_typed_new_invocation_without_source_proof() {
    let facts = provider_facts();
    for owner in ["java.math.BigInteger", "java.math.BigDecimal"] {
        let Expr::Lambda {
            params,
            body: LambdaBody::Expr(body),
            ..
        } = callback(owner, &[JavaType::String], &facts).unwrap()
        else {
            panic!("typed lambda")
        };
        assert_eq!(params[0].ty, Some(JavaType::String));
        assert!(
            matches!(&*body, Expr::New { ty: JavaType::Named { name, .. }, args, resolved: None, .. }
            if name == owner && args.len() == 1)
        );
        // This predicate admits plain native births as well as SOURCE births.
        // The resolved=None check above verifies that no SOURCE selection was fabricated.
        assert!(crate::call_plan::new_expression_is_plain(&body));
    }
}
#[test]
fn missing_replaced_or_untyped_provider_constructor_does_not_get_a_native_lambda() {
    let base = provider_facts();
    for owner in ["foreign.BigInteger", "java.math.Object"] {
        assert!(callback(owner, &[JavaType::String], &base).is_none());
    }
    assert!(
        callback(
            "java.math.BigInteger",
            &[JavaType::Primitive(crate::java_ir::PrimitiveType::Boolean)],
            &base
        )
        .is_none()
    );
    for variant in 0..4 {
        let mut facts = base.clone();
        match variant {
            0 => facts.external_original_reference_provider_facts.clear(),
            1 => {
                let mut mapping = facts
                    .external_crate_type_mapping_for("java.math.BigInteger")
                    .unwrap()
                    .clone();
                mapping.provenance = crate::facts::FactProvenance::UserOverride;
                facts.external_crate_type_mapping_facts.push(mapping);
            }
            2 => facts
                .external_constructor_facts
                .iter_mut()
                .filter(|row| row.type_name == "java.math.BigInteger")
                .for_each(|row| {
                    row.arg_types
                        .fill(JavaType::Primitive(crate::java_ir::PrimitiveType::Boolean))
                }),
            _ => {
                let mut mapping = facts
                    .external_crate_constructor_mapping_for("java.math.BigInteger", 1)
                    .unwrap()
                    .clone();
                mapping.provenance = crate::facts::FactProvenance::UserOverride;
                facts.external_crate_constructor_mapping_facts.push(mapping);
            }
        }
        assert!(
            callback("java.math.BigInteger", &[JavaType::String], &facts).is_none(),
            "variant {variant}"
        );
    }
}
