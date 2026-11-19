use super::*;
fn selected(source: &str) -> (LowerCtx<'static>, Expr, ShapeEnv) {
    let ctx = source_throwable::contracts::prepared(source);
    let owner = ctx.program.types.iter().find(|ty| ty.name == "P").unwrap();
    let method = ctx.current_method_decl.unwrap();
    let env = shape_env_for_method(
        owner,
        method,
        ctx.signatures.required_method_signature(owner, method),
        ctx.signatures,
    );
    let Stmt::Return(Some(expr)) = &method.body.as_ref().unwrap().statements[0] else {
        panic!("actual selected return")
    };
    (ctx, expr.clone(), env)
}
const NATIVE: &str = "class Fault extends Exception{} class P{static Throwable run(Exception original){return original.getCause();}}";
fn getter(expr: &Expr, env: &ShapeEnv, ctx: LowerCtx) -> Option<RustSlotShape> {
    crate::expr_shape::native_throwable_accessor_result_shape(expr, env, ctx.expr_shape_context())
}
#[test]
fn actual_native_cause_result_precedes_poisoned_compatibility_summary_at_all_consumers() {
    let (ctx, mut expr, env) = selected(NATIVE);
    let Expr::Call { resolved, name, .. } = &mut expr else {
        panic!("native accessor syntax")
    };
    // Real corpus native accessor calls can be unresolved. The existing typed
    // default facade is the positive witness; do not mint an invocation.
    let owner = resolved
        .as_ref()
        .map(|call| call.declaring_type.clone())
        .unwrap_or_else(|| "Exception".into());
    let member = name.clone();
    if let Some(call) = resolved {
        call.return_type = crate::parser::parse_hierarchy_type("Fault");
    }
    let mut facts = ctx.facts.clone();
    facts
        .external_api_effect_facts
        .push(crate::facts::ExternalApiEffectFact {
            receiver_type: Some(owner),
            method_name: member,
            arg_count: Some(0),
            parameter_patterns: Some(vec![]),
            role: crate::facts::ExternalApiRole::Getter,
            receiver_mutability: crate::facts::ReceiverMutabilityFact::ReadOnly,
            return_type: Some(crate::parser::parse_hierarchy_type("Fault")),
            return_nullability: crate::facts::NullabilityState::DefinitelyNonNull,
            thrown: vec![],
            provenance: crate::facts::FactProvenance::CorpusAnalysis,
        });
    let facts = Box::leak(Box::new(facts));
    let external_index = Box::leak(Box::new(facts.external_lookup_index()));
    let ctx = LowerCtx {
        facts,
        external_index,
        ..ctx
    };
    for actual in [
        getter(&expr, &env, ctx).expect("selected native producer"),
        infer_expr_shape_with_context(&expr, &env, ctx.expr_shape_context()),
        physical_call_value_shape(&expr, &env, ctx),
        preferred_planned_or_external_call_result_shape(&expr, &env, ctx).unwrap(),
    ] {
        assert!(
            crate::effective_facts::EffectiveFacts::new(ctx.facts)
                .native_throwable_reference_carrier(&actual.java_ty),
            "{actual:?}"
        );
        assert!(
            actual.optional_element_type().is_some(),
            "getCause physical null is preserved: {actual:?}"
        );
        assert_eq!(
            emit::emit_type(&rust_type_for_slot_with_facts_and_representations(
                &actual,
                ctx.facts,
                ctx.representations
            )),
            "Option<JavaException>"
        );
    }
}
#[test]
fn real_covariant_source_get_cause_override_keeps_its_source_result() {
    let (ctx, expr, env) = selected(
        "class Fault extends Exception{public Fault getCause(){return this;}}class P{static Fault run(Fault original){return original.getCause();}}",
    );
    assert!(
        getter(&expr, &env, ctx).is_none(),
        "SOURCE override is its own selected body/ABI"
    );
    let shape = infer_expr_shape_with_context(&expr, &env, ctx.expr_shape_context());
    let payload = shape.optional_element_type().unwrap_or(shape.java_ty);
    assert_eq!(concrete_java_type_name(&payload), Some("Fault"));
}
#[test]
fn native_accessor_requires_default_catalog_and_respects_any_selected_declaration_and_provider() {
    let (ctx, expr, env) = selected(NATIVE);
    assert!(getter(&expr, &env, ctx).is_some());
    let mut ordinary_facade = expr.clone();
    let Expr::Call { resolved, .. } = &mut ordinary_facade else {
        unreachable!()
    };
    *resolved = None;
    assert!(
        getter(&ordinary_facade, &env, ctx).is_some(),
        "real default native facade needs no fabricated invocation"
    );
    let mut foreign = expr.clone();
    let Expr::Call { resolved, name, .. } = &mut foreign else {
        unreachable!()
    };
    *resolved = Some(crate::java_ir::ResolvedCall {
        invocation: None,
        declaring_type: "foreign.Exception".into(),
        rust_name: crate::parser::to_snake_case(name),
        kind: crate::java_ir::CallKind::Instance,
        type_args: vec![],
        return_type: crate::parser::parse_hierarchy_type("Throwable"),
        arg_target_types: vec![],
        arg_coercions: vec![],
    });
    assert!(
        getter(&foreign, &env, ctx).is_none(),
        "an explicit foreign selection cannot fall back to the native receiver"
    );
    let mut generic = expr.clone();
    let Expr::Call { type_args, .. } = &mut generic else {
        unreachable!()
    };
    type_args.push(crate::parser::parse_hierarchy_type("Fault"));
    assert!(
        getter(&generic, &env, ctx).is_none(),
        "catalog getter has no Java method binder"
    );
    let mut facts = ctx.facts.clone();
    facts
        .external_rust_result_facts
        .push(crate::facts::ExternalRustResultFact {
            receiver_type: Some("java.lang.Throwable".into()),
            method_name: "getCause".into(),
            arg_count: Some(0),
            returns_result: true,
            provenance: crate::facts::FactProvenance::UserOverride,
        });
    let ctx = LowerCtx {
        facts: Box::leak(Box::new(facts)),
        ..ctx
    };
    assert!(
        getter(&expr, &env, ctx).is_none(),
        "catalog declaring Throwable provider veto survives Exception receiver"
    );
}

#[test]
fn selected_native_cause_result_is_not_captured_by_lexical_source_throwable_name() {
    let (ctx, expr, env) = selected(
        "class Throwable{}class P{static java.lang.Throwable run(java.lang.Exception original){return original.getCause();}}",
    );
    let shape = getter(&expr, &env, ctx).expect("qualified native declaration and receiver");
    assert_eq!(
        shape.optional_element_type(),
        Some(crate::parser::parse_hierarchy_type("java.lang.Throwable"))
    );
    assert_eq!(
        emit::emit_type(&rust_type_for_slot_with_facts_and_representations(
            &shape,
            ctx.facts,
            ctx.representations
        )),
        "Option<JavaException>"
    );
}

#[test]
fn contextual_source_cast_destination_does_not_retype_the_native_cause_producer() {
    let (ctx, expr, env) = selected(
        "class Fault extends Exception{}class P{static Fault run(Exception original){return (Fault)original.getCause();}}",
    );
    let Expr::Cast { expr: cause, .. } = expr else {
        panic!("actual contextual SOURCE cast")
    };
    let shape = getter(&cause, &env, ctx)
        .expect("default native producer in actual contextual SOURCE cast");
    assert_eq!(
        emit::emit_type(&rust_type_for_slot_with_facts_and_representations(
            &shape,
            ctx.facts,
            ctx.representations
        )),
        "Option<JavaException>"
    );
    assert_eq!(physical_call_value_shape(&cause, &env, ctx), shape);
}
