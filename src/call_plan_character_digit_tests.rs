use super::*;
use crate::facts::{ExternalCrateApiMappingFact, ExternalCrateTypeMappingFact, FactProvenance};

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
    env.insert_local("radix", JavaType::Primitive(PrimitiveType::Int));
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
    let args = [
        Expr::Var("unit".into(), Default::default()),
        Expr::Var("radix".into(), Default::default()),
    ];
    matches!(
        plan_native_java_static_call(Some(&owner), "digit", 2, Some(&args), facts, env, resolved),
        Some(CallTargetPlan::NativeJavaStatic {
            method: NativeJavaStaticMethod::CharacterDigitChar
        })
    )
}
#[test]
fn native_character_digit_char_selects_exact_int_result_and_evaluates_operands_once() {
    let (env, facts) = frame("class Frame {}");
    assert!(selected("Character", &env, &facts, None));
    assert!(selected("java.lang.Character", &env, &facts, None));
    let target = CallTargetPlan::NativeJavaStatic {
        method: NativeJavaStaticMethod::CharacterDigitChar,
    };
    assert_eq!(
        native_java_call_lowered_type(&target).unwrap().java_ty(),
        Some(&JavaType::Primitive(PrimitiveType::Int))
    );
    let operand = |name: &str| crate::rust_ir::RustExpr::Call {
        function: Box::new(crate::rust_ir::RustExpr::Var(name.into())),
        args: vec![],
    };
    let call = crate::call_lowering::apply_call_target(
        &target,
        None,
        vec![operand("next_unit"), operand("next_radix")],
    );
    assert_eq!(
        crate::emit::emit_expr(&call),
        "java_numeric_digit_char(next_unit().as_u16(), next_radix())"
    );
}
#[test]
fn native_character_digit_char_refuses_code_point_overload_and_wrong_member_receipts() {
    let (mut env, facts) = frame("class Frame {}");
    for primitive in [
        PrimitiveType::Byte,
        PrimitiveType::Short,
        PrimitiveType::Int,
        PrimitiveType::Long,
    ] {
        env.insert_local("unit", JavaType::Primitive(primitive));
        assert!(
            !selected("Character", &env, &facts, None),
            "{primitive:?} cannot narrow into a char operation"
        );
    }
    env.insert_local("unit", JavaType::Primitive(PrimitiveType::Char));
    let mut call = ResolvedCall {
        invocation: None,
        declaring_type: "java.lang.Character".into(),
        rust_name: "digit".into(),
        kind: CallKind::Static,
        type_args: vec![],
        return_type: JavaType::Primitive(PrimitiveType::Int),
        arg_target_types: vec![
            JavaType::Primitive(PrimitiveType::Char),
            JavaType::Primitive(PrimitiveType::Int),
        ],
        arg_coercions: vec![],
    };
    assert!(selected("Character", &env, &facts, Some(&call)));
    call.arg_target_types[0] = JavaType::Primitive(PrimitiveType::Int);
    assert!(!selected("java.lang.Character", &env, &facts, Some(&call)));
    call.arg_target_types[0] = JavaType::Primitive(PrimitiveType::Char);
    call.kind = CallKind::Instance;
    assert!(!selected("Character", &env, &facts, Some(&call)));
    call.kind = CallKind::Static;
    call.return_type = JavaType::Primitive(PrimitiveType::Boolean);
    assert!(!selected("Character", &env, &facts, Some(&call)));
    call.return_type = JavaType::Primitive(PrimitiveType::Int);
    call.declaring_type = "foreign.Character".into();
    assert!(!selected("java.lang.Character", &env, &facts, Some(&call)));
    env.insert_local("radix", JavaType::Primitive(PrimitiveType::Long));
    assert!(!selected("Character", &env, &facts, None));
}
#[test]
fn native_character_digit_char_requires_current_original_type_and_default_member_backend() {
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
    let mut global = facts.clone();
    global
        .external_rust_result_facts
        .push(crate::facts::ExternalRustResultFact {
            receiver_type: None,
            method_name: "digit".into(),
            arg_count: Some(2),
            returns_result: true,
            provenance: FactProvenance::UserOverride,
        });
    assert!(!selected("Character", &env, &global, None));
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
            replaced
                .external_crate_api_mapping_facts
                .push(ExternalCrateApiMappingFact {
                    receiver_type: owner.into(),
                    method_name: "digit".into(),
                    arg_count: Some(2),
                    rust_name: "digit".into(),
                    provenance,
                });
            assert!(!selected("Character", &env, &replaced, None));
        }
    }
}
