//! Selection/peeling contracts; these local physical schemas do not claim an
//! original-Java or native-runtime execution result.
use super::*;
use crate::facts::{
    ExternalCrateApiMappingFact, ExternalCrateConstructorMappingFact, FactProvenance,
};

fn retained_env(owner: &str) -> ShapeEnv {
    let mut env = ShapeEnv::new();
    let mut parent = RustSlotShape::for_storage(crate::parser::parse_hierarchy_type(&format!(
        "{owner}<String>"
    )));
    parent.native_allocation = crate::storage_strategy::StoragePlacement::new(true, true, false);
    env.insert_local_shape("values", parent);
    env
}

fn complete_birth_or_refusal(expr: &Expr, env: &ShapeEnv, facts: &FactSet) {
    if let Some(plan) = build_stream_plan_with_shape_context(
        expr,
        env,
        ExprShapeContext::new(None, None, Some(facts)),
        facts,
    ) {
        let Expr::Call {
            receiver: Some(birth),
            ..
        } = expr
        else {
            panic!("terminal");
        };
        assert_eq!(
            plan.source().expr(),
            birth.as_ref(),
            "replaced birth cannot be peeled to its collection"
        );
        assert!(
            plan.ops().is_empty(),
            "ordinary birth executes before the terminal"
        );
    }
}

#[test]
fn fused_retained_collection_birth_preserves_selected_backend_authority() {
    for owner in ["java.util.List", "java.util.ArrayList"] {
        let env = retained_env(owner);
        let expr = crate::parser::parse_expr("values.stream().count()");
        let facts = FactSet::default();
        let representations = crate::representation::RepresentationPlan::default();
        let ctx = ExprShapeContext::new(None, Some(&representations), Some(&facts));
        let plan = build_stream_plan_with_shape_context(&expr, &env, ctx, &facts)
            .expect("selected default retained JDK collection birth");
        assert!(matches!(plan.source().expr(), Expr::Var(name, _) if name == "values"));
        for provenance in [
            FactProvenance::UserOverride,
            FactProvenance::ExternalLibraryPack,
        ] {
            let mut replaced = facts.clone();
            replaced.external_crate_constructor_mapping_facts.push(
                ExternalCrateConstructorMappingFact {
                    pack_name: None,
                    type_name: owner.into(),
                    arg_count: 0,
                    rust_type_name: Some("JavaNativeCollection".into()),
                    rust_name: "new".into(),
                    provenance,
                },
            );
            complete_birth_or_refusal(&expr, &env, &replaced);
            let mut replaced = facts.clone();
            replaced
                .external_crate_api_mapping_facts
                .push(ExternalCrateApiMappingFact {
                    receiver_type: "java.util.Collection".into(),
                    method_name: "stream".into(),
                    arg_count: Some(0),
                    rust_name: "stream".into(),
                    provenance,
                });
            complete_birth_or_refusal(&expr, &env, &replaced);
            let mut replaced = facts.clone();
            replaced.external_crate_constructor_mapping_facts.push(
                ExternalCrateConstructorMappingFact {
                    pack_name: None,
                    type_name: "java.util.stream.Stream".into(),
                    arg_count: 0,
                    rust_type_name: Some("JavaStream".into()),
                    rust_name: "new".into(),
                    provenance,
                },
            );
            assert!(
                build_stream_plan(&expr, env.type_env(), &replaced).is_none(),
                "selected Stream class backend owns its terminal too"
            );
        }
    }
}

#[test]
fn fused_collection_birth_rejects_foreign_source_binder_and_stale_descriptor() {
    for owner in ["foreign.List", "List"] {
        let mut env = retained_env(owner);
        if owner == "List" {
            env.insert_type_param_bound(
                "List",
                JavaType::Named {
                    name: "java.lang.Object".into(),
                    args: vec![],
                },
            );
        }
        let birth = crate::parser::parse_expr("values.stream()");
        let Expr::Call {
            receiver: Some(source),
            ..
        } = &birth
        else {
            panic!("birth");
        };
        assert!(stream_chain_has_source_operation(
            &birth,
            source,
            env.type_env(),
            &FactSet::default()
        ));
    }
    let parsed = crate::parser::parse_java_source(
        "class List { java.util.stream.Stream<String> stream() { return null; } }",
    );
    let resolved = crate::resolve::resolve_program(&parsed.program, parsed.diagnostics);
    let env = retained_env("List");
    let birth = crate::parser::parse_expr("values.stream()");
    let Expr::Call {
        receiver: Some(source),
        ..
    } = &birth
    else {
        panic!("birth");
    };
    assert!(stream_chain_has_source_operation(
        &birth,
        source,
        env.type_env(),
        &resolved.facts
    ));
    let env = retained_env("java.util.List");
    let mut birth = crate::parser::parse_expr("values.stream()");
    if let Expr::Call { resolved, .. } = &mut birth {
        *resolved = Some(crate::java_ir::ResolvedCall {
            invocation: None,
            declaring_type: "java.util.List".into(),
            rust_name: "stream".into(),
            kind: crate::java_ir::CallKind::Static,
            type_args: vec![],
            return_type: crate::parser::parse_hierarchy_type("java.util.stream.Stream<String>"),
            arg_target_types: vec![],
            arg_coercions: vec![],
        });
    }
    let Expr::Call {
        receiver: Some(source),
        ..
    } = &birth
    else {
        panic!("birth");
    };
    assert!(stream_chain_has_source_operation(
        &birth,
        source,
        env.type_env(),
        &FactSet::default()
    ));
}

#[test]
fn collection_birth_gate_preserves_array_factory_and_existing_stream_routes() {
    let mut env = TypeEnv::new();
    env.insert_local(
        "array",
        JavaType::Array(Box::new(JavaType::Primitive(PrimitiveType::Int))),
    );
    env.insert_local(
        "stored",
        crate::parser::parse_hierarchy_type("java.util.stream.Stream<String>"),
    );
    let facts = FactSet::default();
    for source in [
        "Arrays.stream(array).count()",
        "stored.count()",
        "IntStream.range(0, 3).count()",
    ] {
        assert!(
            build_stream_plan(&crate::parser::parse_expr(source), &env, &facts).is_some(),
            "{source}"
        );
    }
}
