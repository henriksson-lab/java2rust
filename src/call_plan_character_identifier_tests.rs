use super::*;
use crate::facts::{
    ExternalCrateApiMappingFact, ExternalCrateConstructorMappingFact, ExternalCrateTypeMappingFact,
    FactProvenance,
};

fn frame(source: &str) -> (TypeEnv, FactSet) {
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
    let mut env = TypeEnv::new();
    env.set_scoped_type_prefix_bindings(
        symbols
            .scoped_type_prefix_bindings("Frame", &parsed.program.imports)
            .unwrap(),
    );
    env.insert_local("unit", JavaType::Primitive(PrimitiveType::Char));
    let resolved = crate::resolve::resolve_prepared_program_with_source_symbols_and_facts(
        &parsed.program,
        parsed.diagnostics,
        &symbols,
        &FactSet::default(),
    );
    (
        env,
        crate::effective_external_facts_with_stdlib(&resolved.facts, None),
    )
}
fn selected(owner: &str, env: &TypeEnv, facts: &FactSet, resolved: Option<&ResolvedCall>) -> bool {
    let owner = crate::parser::parse_expr(owner);
    let args = [Expr::Var("unit".into(), Default::default())];
    matches!(
        plan_native_java_static_call(
            Some(&owner),
            "isJavaIdentifierPart",
            1,
            Some(&args),
            facts,
            env,
            resolved
        ),
        Some(CallTargetPlan::NativeJavaStatic {
            method: NativeJavaStaticMethod::CharacterIsJavaIdentifierPartChar
        })
    )
}

#[test]
fn native_identifier_char_selects_bool_and_emits_one_lossless_operand() {
    let (env, facts) = frame("class Frame {}");
    assert!(selected("Character", &env, &facts, None));
    assert!(selected("java.lang.Character", &env, &facts, None));
    let target = CallTargetPlan::NativeJavaStatic {
        method: NativeJavaStaticMethod::CharacterIsJavaIdentifierPartChar,
    };
    assert_eq!(
        native_java_call_lowered_type(&target).unwrap().java_ty(),
        Some(&JavaType::Primitive(PrimitiveType::Boolean))
    );
    let call = crate::call_lowering::apply_call_target(
        &target,
        None,
        vec![crate::rust_ir::RustExpr::Call {
            function: Box::new(crate::rust_ir::RustExpr::Var("next_unit".into())),
            args: vec![],
        }],
    );
    let rust = crate::emit::emit_expr(&call);
    assert_eq!(
        rust,
        "java_character_is_java_identifier_part_char(next_unit())"
    );
}

#[test]
fn native_identifier_char_refuses_integer_overload_and_stale_descriptor() {
    let (mut env, facts) = frame("class Frame {}");
    env.insert_local("unit", JavaType::Primitive(PrimitiveType::Int));
    assert!(
        !selected("Character", &env, &facts, None),
        "int overload cannot narrow into char table"
    );
    env.insert_local("unit", JavaType::Primitive(PrimitiveType::Char));
    let mut call = ResolvedCall {
        invocation: None,
        declaring_type: "java.lang.Character".into(),
        rust_name: "is_java_identifier_part".into(),
        kind: CallKind::Static,
        type_args: vec![],
        return_type: JavaType::Primitive(PrimitiveType::Boolean),
        arg_target_types: vec![JavaType::Primitive(PrimitiveType::Char)],
        arg_coercions: vec![],
    };
    assert!(selected("Character", &env, &facts, Some(&call)));
    call.arg_target_types[0] = JavaType::Primitive(PrimitiveType::Int);
    assert!(!selected("java.lang.Character", &env, &facts, Some(&call)));
    call.arg_target_types[0] = JavaType::Primitive(PrimitiveType::Char);
    call.kind = CallKind::Instance;
    assert!(!selected("Character", &env, &facts, Some(&call)));
}

#[test]
fn native_identifier_char_requires_current_type_and_default_class_member_backend() {
    for source in [
        "class Frame { static class Character {} }",
        "import foreign.Character; class Frame {}",
    ] {
        let (env, facts) = frame(source);
        assert!(!selected("Character", &env, &facts, None));
    }
    let (mut env, facts) = frame("class Frame {}");
    env.insert_type_param_declaration("Character", None);
    assert!(!selected("Character", &env, &facts, None));
    let (mut env, facts) = frame("class Frame {}");
    env.insert_local("Character", JavaType::Primitive(PrimitiveType::Int));
    assert!(!selected("Character", &env, &facts, None));
    assert!(selected("java.lang.Character", &env, &facts, None));
    let (env, facts) = frame("class Frame {}");
    for owner in ["Character", "java.lang.Character"] {
        for provenance in [
            FactProvenance::UserOverride,
            FactProvenance::ExternalLibraryPack,
        ] {
            let mut replaced = facts.clone();
            replaced
                .external_crate_type_mapping_facts
                .push(ExternalCrateTypeMappingFact {
                    type_name: owner.into(),
                    rust_type_name: "JavaBoxedCharacter".into(),
                    reference_identity_method: None,
                    provenance,
                });
            assert!(!selected("Character", &env, &replaced, None));
            let mut replaced = facts.clone();
            replaced.external_crate_constructor_mapping_facts.push(
                ExternalCrateConstructorMappingFact {
                    pack_name: None,
                    type_name: owner.into(),
                    arg_count: 1,
                    rust_type_name: Some("JavaBoxedCharacter".into()),
                    rust_name: "value_of".into(),
                    provenance,
                },
            );
            assert!(!selected("Character", &env, &replaced, None));
            let mut replaced = facts.clone();
            replaced
                .external_crate_api_mapping_facts
                .push(ExternalCrateApiMappingFact {
                    receiver_type: owner.into(),
                    method_name: "isJavaIdentifierPart".into(),
                    arg_count: Some(1),
                    rust_name: "is_java_identifier_part".into(),
                    provenance,
                });
            assert!(!selected("Character", &env, &replaced, None));
        }
    }
}
