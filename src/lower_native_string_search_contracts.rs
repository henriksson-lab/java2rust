//! Compiler-only search contracts; independent native execution is separate.
use super::*;

fn prepared_call(source: &str) -> (LowerCtx<'static>, ShapeEnv, &'static Expr) {
    let base = source_throwable::contracts::prepared(source);
    let owner = base.program.types.iter().find(|ty| ty.name == "P").unwrap();
    let method = base.current_method_decl.expect("selected run declaration");
    let signature = base.signatures.required_method_signature(owner, method);
    let statement = method.body.as_ref().unwrap().statements.last().unwrap();
    let Stmt::Return(Some(expr)) = statement else {
        panic!("actual return call")
    };
    let mut env = shape_env_for_method(owner, method, signature, base.signatures);
    seed_primary_type_fields(&mut env, base.program, base.signatures);
    let ctx = LowerCtx {
        current_method: Some(&method.name),
        current_stmt: Some(statement),
        current_local_shapes: signature.locals(),
        result_propagation_mode: ResultPropagationMode::Propagate,
        ..base
    };
    (ctx, env, expr)
}

fn search_text(expr: &Expr, env: &ShapeEnv, ctx: LowerCtx) -> String {
    let value = native_string_search::lower(expr, env, ctx, &ExprRefinements::default())
        .expect("selected native String search with actual owning headers");
    assert!(value.is_plain_value());
    assert_eq!(
        value.recorded_slot_shape().unwrap().java_ty,
        JavaType::Primitive(PrimitiveType::Boolean)
    );
    emit::emit_expr(&value)
}

#[test]
fn prepared_qualified_string_searches_borrow_retained_headers() {
    for (method, helper) in [
        ("contains", "java_string_contains"),
        ("startsWith", "java_string_starts_with"),
        ("endsWith", "java_string_ends_with"),
    ] {
        let source = format!(
            "class P {{ static boolean run(java.lang.String value) {{ return value.{method}(\"needle\"); }} }}"
        );
        let (ctx, env, expr) = prepared_call(&source);
        let text = search_text(expr, &env, ctx);
        assert!(
            text.contains("<JavaString as std::clone::Clone>::clone"),
            "{text}"
        );
        let invocation = text.rfind(&format!("{helper}(")).expect("selected helper");
        assert!(
            text[invocation..].contains("(&"),
            "retained receiver loan: {text}"
        );
        assert!(
            !text.contains("AsRef") && !text.contains("from_utf8"),
            "{text}"
        );
        for dispatched in [
            lower_expr_with_refinements(expr, &env, ctx, &ExprRefinements::default()),
            lower_expr_for_slot_with_refinements(
                expr,
                &env,
                Slot::Condition,
                ctx,
                &ExprRefinements::default(),
            ),
        ] {
            let routed = emit::emit_expr(&dispatched);
            assert!(
                routed.contains("let __java_search_receiver"),
                "selected dispatch: {routed}"
            );
            assert_eq!(routed.matches(&format!("{helper}(")).count(), 1, "{routed}");
        }
    }
}

#[test]
fn search_snapshots_effectful_receiver_and_argument_once_before_null_checks() {
    let (ctx, env, expr) = prepared_call(
        r#"
class P {
 static java.lang.String receiver() throws java.lang.Exception { throw new java.lang.Exception("receiver"); }
 static java.lang.String needle() throws java.lang.Exception { throw new java.lang.Exception("needle"); }
 static boolean run() throws java.lang.Exception { return receiver().contains(needle()); }
}"#,
    );
    let text = search_text(expr, &env, ctx);
    assert_eq!(text.matches("::receiver(").count(), 1, "{text}");
    assert_eq!(text.matches("::needle(").count(), 1, "{text}");
    let receiver = text.find("::receiver(").unwrap();
    let argument = text.find("::needle(").unwrap();
    let checked = text
        .find("let __java_search_receiver")
        .expect("post-operands receiver check");
    assert!(receiver < argument && argument < checked, "{text}");
    assert!(
        checked < text.find("let __java_search_argument").unwrap(),
        "{text}"
    );
}

#[test]
fn search_rebinding_argument_cannot_change_the_captured_receiver() {
    let (ctx, env, expr) = prepared_call(
        r#"class P {
 static boolean run(java.lang.String value) { return value.contains(value="new"); }
}"#,
    );
    let text = search_text(expr, &env, ctx);
    let clone = text
        .find("<JavaString as std::clone::Clone>::clone")
        .unwrap();
    let replacement = text.find("value =").expect("actual argument rebinding");
    assert!(clone < replacement, "snapshot before rebind: {text}");
    let checked = text.find("let __java_search_receiver").unwrap();
    assert!(
        replacement < checked,
        "receiver check after argument: {text}"
    );
}

#[test]
fn search_null_needle_is_checked_only_after_receiver_and_argument_capture() {
    let (ctx, env, expr) = prepared_call(
        "class P { static boolean run(java.lang.String value) { return value.endsWith(null); } }",
    );
    let text = search_text(expr, &env, ctx);
    let none = text.find("None").expect("raw nullable argument");
    let receiver = text.find("let __java_search_receiver").unwrap();
    let argument = text.find("let __java_search_argument").unwrap();
    assert!(none < receiver && receiver < argument, "{text}");
    assert!(
        argument < text.find("java_string_ends_with(").unwrap(),
        "{text}"
    );
}

#[test]
fn search_declines_source_charsequence_binder_and_same_name_replacement_backend() {
    for source in [
        "class P { static boolean run(java.lang.String value,java.lang.CharSequence needle) { return value.contains(needle); } }",
        "class String { boolean contains(String other) { return false; } } class P { static boolean run(String value,String needle) { return value.contains(needle); } }",
        "class P { static <String extends java.lang.CharSequence> boolean run(java.lang.String value,String needle) { return value.contains(needle); } }",
    ] {
        let (ctx, env, expr) = prepared_call(source);
        assert!(
            native_string_search::lower(expr, &env, ctx, &ExprRefinements::default()).is_none()
        );
    }
    let (ctx, env, expr) = prepared_call(
        "class P { static boolean run(java.lang.String value) { return value.contains(\"x\"); } }",
    );
    let mut facts = ctx.facts.clone();
    facts
        .external_crate_type_mapping_facts
        .push(crate::facts::ExternalCrateTypeMappingFact {
            type_name: "java.lang.String".into(),
            rust_type_name: "JavaString".into(),
            reference_identity_method: None,
            provenance: crate::facts::FactProvenance::UserOverride,
        });
    let replaced = LowerCtx {
        facts: Box::leak(Box::new(facts)),
        ..ctx
    };
    assert!(
        native_string_search::lower(expr, &env, replaced, &ExprRefinements::default()).is_none()
    );
}
