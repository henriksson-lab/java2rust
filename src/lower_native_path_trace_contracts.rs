//! Observational trace controls must not change native Paths selection/output.
use super::*;

/// Use the production PRIMARY-unit resolution seam after full owned-original
/// batch preparation; the simpler prepared_return helper retains raw IR.
fn prepared_resolved_return(source: &str) -> (LowerCtx<'static>, ShapeEnv, &'static Expr) {
    let batch = super::super::native_path_original_contracts::prepared_original_batch(vec![(
        "P.java", source,
    )]);
    let (ctx, env, method) =
        super::super::native_path_original_contracts::prepared_batch_method(batch, "P", "run");
    let Stmt::Return(Some(expr)) = &method.body.as_ref().unwrap().statements[0] else {
        panic!("actual resolved PRIMARY return");
    };
    assert!(
        matches!(expr, Expr::Call { .. }),
        "actual primary return call"
    );
    assert!(
        ctx.prepared_original_types.is_some(),
        "owned original namespace receipt"
    );
    (ctx, env, expr)
}

struct FilterOverride(Option<Option<String>>);
impl FilterOverride {
    fn set(filter: Option<&str>) -> Self {
        Self(FACTORY_TRACE_OVERRIDE.with(|value| value.replace(Some(filter.map(str::to_string)))))
    }
}
impl Drop for FilterOverride {
    fn drop(&mut self) {
        FACTORY_TRACE_OVERRIDE.with(|value| {
            value.replace(self.0.take());
        });
    }
}

#[test]
fn original_path_factory_trace_preserves_selected_shape_and_rust_output() {
    let (ctx, env, expr) = prepared_resolved_return(
        r#"import java.nio.file.Path;
import java.nio.file.Paths;
class P { static Path run() { return Paths.get("/tmp", "leaf"); } }"#,
    );
    let disabled = FilterOverride::set(None);
    let before = lower_factory(expr, &env, ctx).expect("actual original String factory");
    let before_text = emit::emit_expr(&before.0);
    let before_selection = factory_selection(expr, &env, ctx);
    drop(disabled);
    let enabled = FilterOverride::set(Some("P#run#Paths"));
    assert!(factory_trace_matches("P#run#Paths", expr, ctx));
    let after = lower_factory(expr, &env, ctx).expect("same selected original factory with trace");
    assert_eq!(before_selection, factory_selection(expr, &env, ctx));
    assert_eq!(before.1, after.1);
    assert_eq!(before_text, emit::emit_expr(&after.0));
    assert!(!FACTORY_TRACE_ACTIVE.with(|active| active.get()));
    drop(enabled);
}

#[test]
fn original_path_factory_trace_records_first_refusal_without_admitting_uri() {
    let (ctx, env, expr) = prepared_resolved_return(
        r#"import java.nio.file.Path;
import java.nio.file.Paths;
class P { static Path run(java.net.URI uri) { return Paths.get(uri); } }"#,
    );
    let disabled = FilterOverride::set(None);
    let before = factory_selection(expr, &env, ctx);
    assert!(
        before.is_err(),
        "URI overload is outside String native factory"
    );
    assert!(lower_factory(expr, &env, ctx).is_none());
    drop(disabled);
    let _enabled = FilterOverride::set(Some("P#run"));
    assert_eq!(factory_selection(expr, &env, ctx), before);
    assert!(lower_factory(expr, &env, ctx).is_none());
    // Observe the actual refusal selected by this attributed invocation,
    // without inventing an Original descriptor or changing its arguments.
    FACTORY_TRACE_ACTIVE.with(|active| active.set(true));
    let lease = FactoryTraceLease;
    let record = factory_trace_record(expr, &env, ctx, before);
    drop(lease);
    assert_eq!(record["outcome"].as_str(), before.err());
    assert!(
        record["actual_first_operand"]["expression"]
            .as_str()
            .is_some()
    );
    let Expr::Call { resolved, .. } = expr else {
        unreachable!()
    };
    assert_eq!(
        record["resolved_call"],
        resolved
            .as_ref()
            .map(|call| serde_json::Value::String(format!("{call:?}")))
            .unwrap_or(serde_json::Value::Null),
        "observation must preserve naturally absent as well as present resolution"
    );
    assert_eq!(
        record["outcome"],
        "inferred_first_operand_not_native_string"
    );
    assert_eq!(
        record["actual_first_operand"]["inferred_native_string_selected"],
        false
    );
    assert!(!FACTORY_TRACE_ACTIVE.with(|active| active.get()));
}

#[test]
fn path_factory_trace_filters_current_owner_method_and_receiver_without_global_env_mutation() {
    let (ctx, env, expr) = prepared_resolved_return(
        r#"import java.nio.file.Path;
import java.nio.file.Paths;
class P { static Path run() { return Paths.get("/tmp"); } }"#,
    );
    for filter in [
        "",
        "#",
        "##",
        "P",
        "P#run#Paths#extra",
        "Other#run",
        "P#other",
        "P#run#Files",
    ] {
        assert!(
            !factory_trace_matches(filter, expr, ctx),
            "filter {filter:?}"
        );
    }
    for filter in ["P#run", "P#run#Paths", "#run#Paths", "P##Paths"] {
        assert!(
            factory_trace_matches(filter, expr, ctx),
            "filter {filter:?}"
        );
    }
    let _disabled = FilterOverride::set(None);
    let original = factory_selection(expr, &env, ctx);
    let mut shadowed = env.clone();
    let Expr::Call {
        receiver: Some(receiver),
        ..
    } = expr
    else {
        panic!("original receiver call");
    };
    let target = lexical_name(receiver).expect("original lexical target");
    let first = target.split('.').next().unwrap();
    shadowed.insert_local_shape(first, RustSlotShape::for_storage(path_type()));
    assert_eq!(
        factory_selection(expr, &shadowed, ctx),
        Err("receiver_local_value")
    );
    assert_eq!(
        factory_selection(expr, &env, ctx),
        original,
        "observing another current environment cannot change selection"
    );
}

fn assert_native_factory_value(value: &RustExpr) {
    let text = emit::emit_expr(value);
    assert_eq!(
        text.matches("Path::from_java_strings_result(").count(),
        1,
        "selected producer must execute once: {text}"
    );
    assert!(
        !text.contains("JavaNioFilePaths::") && !text.contains("compile_error!"),
        "a selected native result cannot be supplied by a facade: {text}"
    );
    assert!(
        !text.contains("??"),
        "producer Result completed twice: {text}"
    );
}

#[test]
fn original_path_factory_slots_consume_the_selected_native_producer() {
    let (ctx, env, expr) = prepared_resolved_return(
        r#"import java.nio.file.Path;
import java.nio.file.Paths;
class P { static Path run() { return Paths.get(System.getProperty("java.io.tmpdir")); } }"#,
    );
    let _disabled = FilterOverride::set(None);
    let actual = factory_shape(expr, &env, ctx).expect("natural original factory shape accepted");
    assert_native_factory_value(&lower_factory(expr, &env, ctx).unwrap().0);
    for slot in [
        Slot::Assignment(actual.clone()),
        Slot::Return(actual.clone()),
        Slot::Argument(actual.clone()),
    ] {
        let lowered = lower_expr_for_slot_with_refinements(
            expr,
            &env,
            slot,
            ctx,
            &ExprRefinements::default(),
        );
        assert_native_factory_value(&lowered);
        assert!(
            crate::coercion::expr_is_result_propagated(&lowered),
            "slot retains completed native factory result: {}",
            emit::emit_expr(&lowered)
        );
    }
}

#[test]
fn original_path_local_declaration_uses_native_factory_in_actual_method_body() {
    let batch = super::super::native_path_original_contracts::prepared_original_batch(vec![(
        "P.java",
        r#"import java.nio.file.Path;
import java.nio.file.Paths;
class P { static Path run() {
    Path root = Paths.get(System.getProperty("java.io.tmpdir"));
    return root;
} }"#,
    )]);
    let (ctx, env, method) =
        super::super::native_path_original_contracts::prepared_batch_method(batch, "P", "run");
    let _disabled = FilterOverride::set(None);
    let Stmt::VarDecl {
        initializer: Some(expr),
        binding: Some(_),
        ..
    } = &method.body.as_ref().unwrap().statements[0]
    else {
        panic!("actual original local initializer");
    };
    assert!(
        factory_shape(expr, &env, ctx).is_some(),
        "native shape alone was insufficient"
    );
    let owner = ctx
        .program
        .types
        .iter()
        .find(|owner| Some(owner.name.as_str()) == ctx.current_type)
        .unwrap();
    let function = lower_method(ctx.program, owner, method, ctx);
    let text = emit::emit_file(&RustFile {
        items: vec![RustItem::Function(function)],
    });
    assert!(
        text.contains("fn run"),
        "actual Source owner method: {text}"
    );
    assert_eq!(
        text.matches("Path::from_java_strings_result(").count(),
        1,
        "{text}"
    );
    assert!(
        !text.contains("JavaNioFilePaths::") && !text.contains("compile_error!"),
        "{text}"
    );
}

#[test]
fn original_path_factory_slot_keeps_null_input_and_declines_uri_or_source_owner() {
    let _disabled = FilterOverride::set(None);
    let (ctx, env, expr) = prepared_resolved_return(
        r#"import java.nio.file.Path;
import java.nio.file.Paths;
class P { static Path run() { return Paths.get((String) null); } }"#,
    );
    let actual =
        factory_shape(expr, &env, ctx).expect("String overload is selected even when input null");
    let value = lower_expr_for_slot_with_refinements(
        expr,
        &env,
        Slot::Assignment(actual),
        ctx,
        &ExprRefinements::default(),
    );
    assert_native_factory_value(&value);
    assert!(
        emit::emit_expr(&value).contains("None"),
        "Java null reaches checked native factory"
    );
    for source in [
        r#"import java.nio.file.Path;
import java.nio.file.Paths;
class P { static Path run(java.net.URI uri) { return Paths.get(uri); } }"#,
        r#"import java.nio.file.Path;
class Paths { static Path get(String value) { return null; } }
class P { static Path run() { return Paths.get("source"); } }"#,
    ] {
        let (ctx, env, expr) = prepared_resolved_return(source);
        assert!(
            factory_shape(expr, &env, ctx).is_none(),
            "unselected producer has no native result authority"
        );
        assert!(lower_factory(expr, &env, ctx).is_none());
        let value = lower_expr_for_slot_with_refinements(
            expr,
            &env,
            Slot::Return(RustSlotShape::for_storage(path_type())),
            ctx,
            &ExprRefinements::default(),
        );
        assert!(
            !emit::emit_expr(&value).contains("Path::from_java_strings_result"),
            "destination Path cannot manufacture default-native birth: {}",
            emit::emit_expr(&value)
        );
    }
}
