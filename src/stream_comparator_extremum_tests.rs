use super::*;

fn stream_type(element: JavaType) -> JavaType {
    JavaType::Named { name: "java.util.stream.Stream".into(), args: vec![element] }
}

#[test]
fn reference_extremum_preserves_nominal_boxed_element_and_optional_object() {
    let mut element = RustSlotShape::for_storage(JavaType::Primitive(crate::java_ir::PrimitiveType::Int));
    element.retain_nominal_java_type(&JavaType::Named { name: "java.lang.Integer".into(), args: vec![] });
    let result = crate::stream::stream_reference_extremum_result_shape(element);
    assert_eq!(result.java_ty, JavaType::Named { name: "java.util.Optional".into(), args: vec![JavaType::Primitive(crate::java_ir::PrimitiveType::Int)] });
    assert_eq!(result.nominal_java_type(), &JavaType::Named { name: "java.util.Optional".into(), args: vec![JavaType::Named { name: "java.lang.Integer".into(), args: vec![] }] });
}

#[test]
fn selected_reference_terminal_stages_receiver_then_comparator_before_consumption() {
    let facts = FactSet::default();
    let mut env = ShapeEnv::new();
    env.insert_local("values", stream_type(JavaType::Named { name: "java.lang.Integer".into(), args: vec![] }));
    let expr = crate::parser::parse_expr("values.max(Integer::compareTo)");
    let plan = crate::stream::build_stream_plan(&expr, env.type_env(), &facts).expect("native reference Stream");
    assert!(plan.comparator_extremum_callback().is_some());
    let lowered = render_stream_plan_with_context(&plan, RustExpr::Var("values".into()), StreamRenderContext { propagate_java_exceptions: true, ..StreamRenderContext::new_with_facts(&env, &facts) }).expect("selected native comparator");
    let rust = crate::emit::emit_expr(&lowered.into_expr());
    let receiver = rust.find("let __java_stream_source_before_comparator").unwrap();
    let comparator = rust.find("let mut __java_stream_compare").unwrap();
    let traversal = rust.find("into_iter_once_result").unwrap();
    assert!(receiver < comparator && comparator < traversal, "{rust}");
    assert!(rust.contains("java_stream_extremum_by_result"), "{rust}");
    assert!(!rust.contains("Integer::compare_to") && !rust.contains(".collect::<Vec"), "{rust}");
}

#[test]
fn null_comparator_is_checked_before_empty_traversal_and_winner_shape_is_required() {
    let facts = FactSet::default();
    let mut env = ShapeEnv::new();
    env.insert_local("values", stream_type(crate::types::optional_java_type(JavaType::String)));
    let expr = crate::parser::parse_expr("values.min(null)");
    let plan = crate::stream::build_stream_plan(&expr, env.type_env(), &facts).unwrap();
    let lowered = render_stream_plan_with_context(&plan, RustExpr::Var("values".into()), StreamRenderContext { propagate_java_exceptions: true, ..StreamRenderContext::new_with_facts(&env, &facts) }).unwrap();
    let rust = crate::emit::emit_expr(&lowered.into_expr());
    assert!(rust.find("null stream comparator").unwrap() < rust.find("into_iter_once_result").unwrap(), "{rust}");
    assert!(rust.contains(".is_none()") && rust.contains(".flatten()"), "{rust}");
}

#[test]
fn primitive_and_foreign_streams_do_not_acquire_comparator_terminal() {
    let facts = FactSet::default();
    for owner in ["java.util.stream.IntStream", "sample.Stream"] {
        let mut env = ShapeEnv::new();
        env.insert_local("values", JavaType::Named { name: owner.into(), args: vec![] });
        let expr = crate::parser::parse_expr("values.max(Integer::compareTo)");
        assert!(crate::stream::build_stream_plan(&expr, env.type_env(), &facts).is_none(), "{owner}");
    }
}

#[test]
fn comparator_extrema_preserve_selected_method_provider_authority() {
    use crate::facts::{ExternalCrateApiMappingFact, ExternalRustResultFact,
        ExternalRustReturnTypeFact, FacadeSlot, FactProvenance};
    let mut env = ShapeEnv::new();
    env.insert_local("values", stream_type(JavaType::Named { name: "java.lang.Integer".into(), args: vec![] }));
    for method in ["max", "min"] {
        let expr = crate::parser::parse_expr(&format!("values.{method}(Integer::compareTo)"));
        assert!(crate::stream::build_stream_plan(&expr, env.type_env(), &FactSet::default()).is_some());
        for provider in 0..3 {
            let mut facts = FactSet::default();
            match provider {
                0 => facts.external_rust_result_facts.push(ExternalRustResultFact {
                    receiver_type: Some("java.util.stream.Stream".into()), method_name: method.into(),
                    arg_count: Some(1), returns_result: false, provenance: FactProvenance::UserOverride,
                }),
                1 => facts.external_rust_return_type_facts.push(ExternalRustReturnTypeFact {
                    receiver_type: Some("java.util.stream.Stream".into()), method_name: method.into(),
                    arg_count: Some(1), rust_type_name: "ProviderOptional".into(), return_slot: FacadeSlot::Owned,
                    borrowed_return_recovery: None, provenance: FactProvenance::UserOverride,
                }),
                _ => facts.external_crate_api_mapping_facts.push(ExternalCrateApiMappingFact {
                    receiver_type: "java.util.stream.Stream".into(), method_name: method.into(),
                    arg_count: Some(1), rust_name: "provider_extremum".into(), provenance: FactProvenance::UserOverride,
                }),
            }
            assert!(crate::stream::build_stream_plan(&expr, env.type_env(), &facts).is_none(), "{method} provider {provider}");
        }
    }
}

#[test]
fn comparator_poly_arguments_select_only_the_matching_typed_provider() {
    use crate::facts::{ExternalApiEffectFact, ExternalApiRole, FactProvenance,
        NullabilityState, ReceiverMutabilityFact, TypePattern};
    let mut env = ShapeEnv::new();
    env.insert_local("values", stream_type(JavaType::Named { name: "java.lang.Integer".into(), args: vec![] }));
    for method in ["max", "min"] {
        for callback in ["Integer::compareTo", "(left, right) -> left.compareTo(right)", "null"] {
            let expr = crate::parser::parse_expr(&format!("values.{method}({callback})"));
            let Expr::Call { args, .. } = &expr else { panic!("call fixture"); };
            assert_eq!(crate::call_plan::native_reference_stream_argument_types(method, args, env.type_env()),
                vec![JavaType::Named { name: "java.util.Comparator".into(), args: vec![] }]);
            for (formal, veto) in [("java.util.Comparator", true), ("java.util.function.Function", false)] {
                let mut facts = FactSet::default();
                facts.external_api_effect_facts.push(ExternalApiEffectFact {
                    receiver_type: Some("java.util.stream.Stream".into()), method_name: method.into(), arg_count: Some(1),
                    parameter_patterns: Some(vec![TypePattern::erased(formal)]), role: ExternalApiRole::Getter,
                    receiver_mutability: ReceiverMutabilityFact::ReadOnly, return_type: Some(JavaType::String),
                    return_nullability: NullabilityState::MaybeNull, thrown: vec![], provenance: FactProvenance::UserOverride,
                });
                assert_eq!(crate::stream::build_stream_plan(&expr, env.type_env(), &facts).is_none(), veto,
                    "{method}({callback}) with {formal}");
            }
        }
    }
}
