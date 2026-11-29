//! Actual producer/consumer contracts for native Optional after stream fallback.
//! These compile-unit checks do not replace independent original/native execution.
use super::*;

#[test]
fn original_source_collection_mapper_preserves_optional_descriptor_at_materialization() {
    let source = r#"
import java.util.List;
import java.util.ArrayList;
class P {
    static class Node { int value; }
    static int maps;
    static List<Node> values = new ArrayList<>();
    static List<Node> source() { values.add(null); return values; }
    static int run() {
        return source().stream().map(node -> {
            maps++;
            if (node == null) return -100;
            node.value++;
            return node.value;
        }).max(Integer::compareTo).orElse(-200);
    }
}
"#;
    let (ctx, env, expression) = super::native_path_original_contracts::prepared_return(source);
    let Expr::Call { receiver: Some(extremum), .. } = expression else {
        panic!("actual original orElse receiver");
    };
    let inferred = physical_call_value_shape(extremum, &env, ctx);
    let plan = crate::stream::build_stream_plan_with_shape_context(
        extremum, &env, ctx.expr_shape_context(), ctx.facts,
    ).expect("actual selected original extremum plan");
    eprintln!("ORIGINAL_STREAM_OPTIONAL planned={:#?} comparator_input={:#?}",
        plan.actual(), plan.comparator_extremum_callback().map(|(_, input)| input));
    let produced = lower_stream_expr(extremum, &env, ctx)
        .expect("actual original mapper and extremum producer");
    let materialized = produced.actual().clone().into_slot_shape();
    eprintln!("ORIGINAL_STREAM_OPTIONAL inferred={inferred:#?} materialized={materialized:#?}");
    assert!(
        materialized_native_optional_nominal_matches(&inferred, &materialized, &env, ctx),
        "complete producer must preserve original Optional descriptor: inferred={inferred:#?}; produced={materialized:#?}"
    );
    let (snapshot, actual) = lower_native_optional_receiver_snapshot(
        extremum, &env, ctx, &ExprRefinements::default(),
    ).expect("actual selected Optional receiver");
    assert_eq!(actual, materialized);
    let text = emit::emit_expr(&snapshot);
    assert!(!text.contains("compile_error!"), "{text}");
    assert_eq!(text.matches("P::source(").count(), 1, "one original getter: {text}");
    assert_eq!(text.matches("java_stream_extremum_by_result(").count(), 1, "one terminal: {text}");
}

const BLOCK_MAPPER: &str = r#"
    import java.util.List;
    public class MaterializedOptionalProbe {
        static int maps;
        static int run(List<Node> values) {
            return values.stream().map(node -> {
                maps++;
                return node.value;
            }).max(Integer::compareTo).orElse(-100);
        }
    }
    class Node { int value; }
"#;

fn planned_return(source: &str) -> (LowerCtx<'static>, ShapeEnv, &'static Expr) {
    let base = super::tests::planned_source_header_test_ctx(source);
    let owner = &base.program.types[0];
    let method = base.current_method_decl.expect("actual selected run");
    let signature = base.signatures.required_method_signature(owner, method);
    let statement = &method.body.as_ref().unwrap().statements[0];
    let Stmt::Return(Some(expression)) = statement else {
        panic!("probe run returns its actual Java operation");
    };
    let mut env = shape_env_for_method(owner, method, signature, base.signatures);
    seed_imported_static_type_aliases(&mut env, base.program);
    seed_primary_type_fields(&mut env, base.program, base.signatures);
    let ctx = LowerCtx {
        current_method: Some(&method.name),
        current_local_shapes: signature.locals(),
        current_stmt: Some(statement),
        result_propagation_mode: ResultPropagationMode::Propagate,
        ..base
    };
    (ctx, env, expression)
}

fn method(source: &str, owner: &str) -> String {
    let translated = crate::translate_source(source);
    assert!(
        !translated.diagnostics.has_errors(),
        "{:?}",
        translated.diagnostics
    );
    super::source_frame_contracts::emitted_method(&translated.rust, owner, "run").to_string()
}

#[test]
fn block_mapper_optional_snapshot_keeps_the_actual_lowered_producer_payload() {
    let (ctx, env, expression) = planned_return(BLOCK_MAPPER);
    let Expr::Call {
        receiver: Some(extremum),
        name,
        ..
    } = expression
    else {
        panic!("actual orElse call");
    };
    assert!(matches!(name.as_str(), "orElse" | "or_else"));
    let produced = lower_stream_expr(extremum, &env, ctx)
        .expect("the ordinary block mapper publishes its actual native terminal");
    let actual = produced.actual().clone().into_slot_shape();
    let payload = crate::expr_shape::native_optional_get_value_shape_from_container(
        &actual,
        ctx.expr_shape_context(),
    )
    .expect("actual genuine Optional payload");
    assert_eq!(
        crate::effective_facts::EffectiveFacts::new(ctx.facts)
            .native_boxed_number_primitive(&payload.java_ty),
        Some(PrimitiveType::Int),
        "ordinary mapper output is the actual immutable Integer header: {actual:?}",
    );
    let (snapshot, snapshot_shape) =
        lower_native_optional_receiver_snapshot(extremum, &env, ctx, &ExprRefinements::default())
            .expect("selected materialized producer");
    assert_eq!(
        snapshot_shape, actual,
        "do not replace the published slot with scalar inference"
    );
    let text = emit::emit_expr(&snapshot);
    assert_eq!(
        text.matches("map_owned_result(").count(),
        1,
        "one actual mapper stage: {text}"
    );
    assert_eq!(
        text.matches("java_stream_extremum_by_result(").count(),
        1,
        "one terminal: {text}"
    );
    assert_eq!(
        text.matches("__set_static_maps(").count(),
        1,
        "retain each mapper body's effect once: {text}"
    );
    assert!(text.contains("JavaBoxedInteger::value_of("), "{text}");
}

#[test]
fn block_mapper_or_else_boxes_fallback_then_unboxes_only_the_primitive_consumer() {
    let text = method(BLOCK_MAPPER, "MaterializedOptionalProbe");
    assert_eq!(text.matches("map_owned_result(").count(), 1, "{text}");
    assert_eq!(
        text.matches("JavaBoxedInteger::value_of(").count(),
        2,
        "one mapper boxing site and one eager fallback boxing site: {text}"
    );
    assert!(
        text.rsplit("unwrap_or")
            .next()
            .unwrap()
            .contains("primitive_value()"),
        "primitive destination consumes the complete boxed operation: {text}"
    );
    assert!(!text.contains("Ok(Ok("), "{text}");
    assert!(!text.contains("compile_error!"), "{text}");
}

#[test]
fn block_mapper_or_else_reference_consumer_keeps_present_header_without_reboxing() {
    let source = BLOCK_MAPPER
        .replace(
            "static int run(List<Node> values)",
            "static Integer run(List<Node> values, Integer fallback)",
        )
        .replace(".orElse(-100)", ".orElse(fallback)");
    let text = method(&source, "MaterializedOptionalProbe");
    assert!(
        text.split('{').next().unwrap().contains("JavaBoxedInteger"),
        "reference consumer retains native wrapper ABI: {text}"
    );
    assert_eq!(
        text.matches("JavaBoxedInteger::value_of(").count(),
        1,
        "only mapper int return boxes; neither present winner nor existing fallback is reboxed: {text}"
    );
    assert!(
        !text
            .rsplit("unwrap_or")
            .next()
            .unwrap()
            .contains("primitive_value()"),
        "reference return must not unbox/reconstruct selected winner identity: {text}"
    );
    assert_eq!(text.matches("map_owned_result(").count(), 1, "{text}");
    assert!(!text.contains("compile_error!"), "{text}");
}

#[test]
fn primitive_optional_control_keeps_scalar_payload_and_eager_fallback() {
    let source = r#"
        public class PrimitiveOptionalControl {
            static int calls;
            static int fallback() { calls++; return 9; }
            static int run(java.util.OptionalInt value) { return value.orElse(fallback()); }
        }
    "#;
    let (ctx, env, expression) = planned_return(source);
    let Expr::Call {
        receiver: Some(receiver),
        ..
    } = expression
    else {
        panic!("orElse");
    };
    let (_, container) =
        lower_native_optional_receiver_snapshot(receiver, &env, ctx, &ExprRefinements::default())
            .expect("actual primitive Optional parameter");
    let payload = crate::expr_shape::native_optional_get_value_shape_from_container(
        &container,
        ctx.expr_shape_context(),
    )
    .unwrap();
    assert_eq!(payload.java_ty, JavaType::Primitive(PrimitiveType::Int));
    let text = method(source, "PrimitiveOptionalControl");
    assert_eq!(
        text.matches("::fallback(").count(),
        1,
        "eager fallback is evaluated once: {text}"
    );
    assert!(
        !text.contains("JavaBoxedInteger"),
        "primitive Optional is not reference Optional<Integer>: {text}"
    );
    assert!(
        !text.contains("primitive_value()"),
        "scalar control is already a primitive: {text}"
    );
    assert!(
        !text.contains("unwrap_or_else"),
        "orElse must not become lazy fallback execution: {text}"
    );
}

#[test]
fn nullable_boxed_fallback_preserves_outer_receiver_check_and_eager_order() {
    let source = r#"
        public class NullableOptionalOrder {
            static int calls;
            static Integer fallback() { calls++; return null; }
            static Integer run(java.util.Optional<Integer> value) {
                return value.orElse(fallback());
            }
        }
    "#;
    let text = method(source, "NullableOptionalOrder");
    assert_eq!(text.matches("::fallback(").count(), 1, "{text}");
    assert!(
        !text.contains("JavaBoxedInteger::value_of("),
        "existing nullable wrapper fallback and winner are not new boxed allocations: {text}"
    );
    assert!(
        !text.contains("primitive_value()"),
        "nullable reference result stays a reference: {text}"
    );
    assert!(
        !text.contains("unwrap_or_else"),
        "fallback remains eager: {text}"
    );
    if let Some(null_check) = text.find("Java null receiver") {
        assert!(
            text.find("::fallback(").unwrap() < null_check,
            "argument evaluation precedes nullable receiver dereference: {text}"
        );
    }
    assert!(!text.contains("compile_error!"), "{text}");
}

#[test]
fn block_mapper_get_keeps_empty_failure_before_primitive_consumption() {
    let source = BLOCK_MAPPER.replace(".orElse(-100)", ".get()");
    let text = method(&source, "MaterializedOptionalProbe");
    assert_eq!(text.matches("map_owned_result(").count(), 1, "{text}");
    assert_eq!(
        text.matches("JavaBoxedInteger::value_of(").count(),
        1,
        "get has no fallback boxing or replacement present header: {text}"
    );
    assert!(
        text.contains("NoSuchElementException"),
        "a genuine empty Optional still fails at get: {text}"
    );
    assert!(
        text.rsplit("NoSuchElementException")
            .next()
            .unwrap()
            .contains("primitive_value()"),
        "checked get returns the actual boxed payload before primitive consumption: {text}"
    );
    assert!(
        !text.contains("unwrap_or("),
        "get must not invent an empty fallback: {text}"
    );
    assert!(!text.contains("compile_error!"), "{text}");
}

#[test]
fn materialized_optional_requires_the_same_java_payload_descriptor() {
    let (ctx, env, expression) = planned_return(BLOCK_MAPPER);
    let Expr::Call { receiver: Some(extremum), .. } = expression else { panic!("actual orElse"); };
    let produced = lower_stream_expr(extremum, &env, ctx).unwrap().actual().clone().into_slot_shape();
    let inferred = physical_call_value_shape(extremum, &env, ctx);
    assert!(materialized_native_optional_nominal_matches(&inferred, &produced, &env, ctx),
        "same Java Integer permits its actual boxed producer and scalar inference");
    let mut changed = inferred.clone();
    changed.retain_nominal_java_type(&crate::parser::parse_hierarchy_type("java.util.Optional<String>"));
    assert!(!materialized_native_optional_nominal_matches(&changed, &produced, &env, ctx),
        "equal Optional owners cannot authorize a different Java T");
    changed.retain_nominal_java_type(&crate::parser::parse_hierarchy_type("java.util.Optional<java.util.Optional<java.lang.Integer>>"));
    assert!(!materialized_native_optional_nominal_matches(&changed, &produced, &env, ctx),
        "the complete nested descriptor matters too");
}
