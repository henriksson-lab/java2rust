use super::*;
use crate::facts::{
    ExternalCrateConstructorMappingFact, ExternalCrateTypeMappingFact, FactProvenance,
};

// Genuine current prepared TYPE namespace; no hand-built namespace product.
// This syntax/current-declaration proof is not an original-javac oracle run.
pub(crate) fn current_frame(source: &str) -> (ShapeEnv, FactSet) {
    let mut parsed = crate::parser::parse_java_source(source);
    assert!(!parsed.diagnostics.has_errors());
    let census = crate::original_string_type_binding::bind_raw_units_with_receipt(&mut [(
        &mut parsed.program,
        source,
    )])
    .unwrap();
    crate::prepare_program_after_parse(&mut parsed.program, source);
    let prepared = census
        .seal_prepared(
            &parsed.program,
            &[&parsed.program],
            crate::original_string_type_binding::PreparedNamespaceMerge::PrimaryInput,
        )
        .unwrap();
    let symbols =
        crate::resolve::source_symbols_from_prepared_original_types(&parsed.program, prepared)
            .unwrap();
    let mut env = ShapeEnv::new();
    env.set_scoped_type_prefix_bindings(
        symbols
            .scoped_type_prefix_bindings("Frame", &parsed.program.imports)
            .unwrap(),
    );
    let resolved = crate::resolve::resolve_prepared_program_with_source_symbols_and_facts(
        &parsed.program,
        parsed.diagnostics,
        &symbols,
        &FactSet::default(),
    );
    (env, resolved.facts)
}

fn boxed(name: &str) -> RustSlotShape {
    RustSlotShape::for_storage(JavaType::Named {
        name: name.into(),
        args: vec![],
    })
}
fn result(element: RustSlotShape, env: &ShapeEnv, facts: &FactSet) -> RustSlotShape {
    stream_reference_extremum_result_shape_with_context(element, env.type_env(), facts)
}
fn optional(ty: JavaType) -> JavaType {
    JavaType::Named {
        name: "java.util.Optional".into(),
        args: vec![ty],
    }
}

#[test]
fn current_native_numeric_type_unifies_scalar_and_boxed_extremum_descriptors() {
    let (env, facts) = current_frame("class Frame {}");
    for (short, primitive) in [
        ("Byte", PrimitiveType::Byte),
        ("Short", PrimitiveType::Short),
        ("Integer", PrimitiveType::Int),
        ("Long", PrimitiveType::Long),
        ("Float", PrimitiveType::Float),
        ("Double", PrimitiveType::Double),
    ] {
        let scalar = result(
            RustSlotShape::for_storage(JavaType::Primitive(primitive)),
            &env,
            &facts,
        );
        let original = boxed(short);
        let materialized = result(original.clone(), &env, &facts);
        assert_eq!(
            materialized.java_ty,
            optional(original.java_ty),
            "physical boxed {short} remains boxed"
        );
        assert_eq!(
            scalar.nominal_java_type(),
            materialized.nominal_java_type(),
            "same current Java {short}"
        );
        assert_eq!(
            materialized.nominal_java_type(),
            &optional(crate::java_number_plan::numeric_wrapper_java_type(primitive).unwrap())
        );
        assert!(crate::conversion_plan::native_optional_descriptors_match(
            scalar.nominal_java_type(),
            materialized.nominal_java_type()
        ));
    }
}

#[test]
fn numeric_nominal_expansion_requires_current_type_scope_and_default_wrapper_backend() {
    let unchanged = |env: &ShapeEnv, facts: &FactSet, name: &str| {
        let before = boxed(name);
        assert_eq!(
            result(before.clone(), env, facts).nominal_java_type(),
            &optional(before.java_ty)
        );
    };
    unchanged(&ShapeEnv::new(), &FactSet::default(), "Integer");
    let (mut env, facts) = current_frame("class Frame {}");
    env.insert_type_param_bound(
        "Integer",
        JavaType::Named {
            name: "java.lang.Object".into(),
            args: vec![],
        },
    );
    unchanged(&env, &facts, "Integer");
    for source in [
        "import foreign.Integer; class Frame {}",
        "class Frame { static class Integer {} }",
    ] {
        let (env, facts) = current_frame(source);
        unchanged(&env, &facts, "Integer");
    }
    let (env, facts) = current_frame("class Frame {}");
    unchanged(&env, &facts, "foreign.Integer");
    for owner in ["Integer", "java.lang.Integer"] {
        for provenance in [
            FactProvenance::UserOverride,
            FactProvenance::ExternalLibraryPack,
        ] {
            let mut replaced = facts.clone();
            replaced
                .external_crate_type_mapping_facts
                .push(ExternalCrateTypeMappingFact {
                    type_name: owner.into(),
                    rust_type_name: "JavaBoxedInteger".into(),
                    reference_identity_method: None,
                    provenance,
                });
            unchanged(&env, &replaced, "Integer");
            let mut replaced = facts.clone();
            replaced.external_crate_constructor_mapping_facts.push(
                ExternalCrateConstructorMappingFact {
                    pack_name: None,
                    type_name: owner.into(),
                    arg_count: 1,
                    rust_type_name: Some("JavaBoxedInteger".into()),
                    rust_name: "value_of".into(),
                    provenance,
                },
            );
            unchanged(&env, &replaced, "Integer");
        }
    }
}

#[test]
fn materialized_comparator_source_retains_boxed_payload_and_canonical_java_descriptor() {
    let (mut env, facts) = current_frame("class Frame {}");
    env.insert_local(
        "values",
        crate::parser::parse_hierarchy_type("java.util.stream.Stream<Integer>"),
    );
    // A value named Integer does not replace the Java TYPE Integer.
    env.insert_local("Integer", JavaType::Primitive(PrimitiveType::Int));
    let expr = crate::parser::parse_expr("values.max(compare)");
    let plan = build_stream_plan(&expr, env.type_env(), &facts).unwrap();
    let physical = crate::shape_projection::native_cursor_shape_with_element(
        "java.util.stream.Stream",
        boxed("Integer"),
    );
    let replay = plan
        .with_produced_comparator_source(
            &physical,
            env.type_env(),
            &facts,
            &crate::representation::RepresentationPlan::default(),
        )
        .unwrap();
    assert_eq!(
        replay.actual().clone().into_slot_shape().java_ty,
        optional(boxed("Integer").java_ty)
    );
    assert_eq!(
        replay
            .actual()
            .clone()
            .into_slot_shape()
            .nominal_java_type(),
        &optional(crate::java_number_plan::numeric_wrapper_java_type(PrimitiveType::Int).unwrap())
    );
    assert_eq!(
        replay.source_element().shape().java_ty,
        boxed("Integer").java_ty
    );
}
