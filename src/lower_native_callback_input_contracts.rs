//! Focused lowering contracts for selected native callback invocation inputs.
//! These are source-aware compiler units, not original/native corpus acceptance.
use super::native_callback_inputs::SelectedCallbackInputs;
use super::*;
use crate::facts::FactProvenance;

fn native_context() -> LowerCtx<'static> {
    let mut facts = crate::stdlib::rust_stdlib_signature_facts();
    facts.java_string_identity_representation = true;
    tests::lower_test_ctx_with_facts(facts)
}
fn named(owner: &str, args: Vec<JavaType>) -> JavaType {
    JavaType::Named {
        name: owner.into(),
        args,
    }
}
fn carrier(owner: &str, args: Vec<JavaType>) -> RustSlotShape {
    RustSlotShape::for_storage(named(owner, args))
}
fn nullable(ty: JavaType) -> JavaType {
    crate::types::nullable_java_type(ty)
}
fn source_context() -> LowerCtx<'static> {
    tests::planned_source_header_test_ctx(
        r#"
        class CallbackInputs {
            static final class Node { int value; int read() { return value; } }
            static Node saved;
            static void consume(Node node) { if (node != null) node.value++; }
            static void run() {}
        }
    "#,
    )
}
fn parameterized_closure(expr: &RustExpr) -> Option<(&[RustClosureParam], &RustClosureBody)> {
    match expr {
        RustExpr::Shaped { expr, .. } | RustExpr::WithRuntime { expr, .. } => {
            parameterized_closure(expr)
        }
        RustExpr::Block {
            tail: Some(tail), ..
        } => parameterized_closure(tail),
        RustExpr::Closure { params, body, .. } => Some((params, body)),
        _ => None,
    }
}
fn closure_body_text(body: &RustClosureBody) -> String {
    match body {
        RustClosureBody::Expr(expr) => emit::emit_expr(expr),
        _ => panic!("native callback lowering returns an expression closure"),
    }
}

#[test]
fn default_inline_source_callable_primitive_and_supplier_axes_remain_separate() {
    let ctx = native_context();
    let plain = carrier("java.util.function.Consumer", vec![JavaType::String]);
    let inline = functional_interface_input_shapes_for_slot(&plain, ctx).unwrap();
    assert_eq!(inline[0].java_ty, JavaType::String);
    let primitive = carrier("java.util.function.IntUnaryOperator", vec![]);
    assert_eq!(
        functional_interface_input_shapes_for_slot(&primitive, ctx).unwrap()[0].java_ty,
        JavaType::Primitive(PrimitiveType::Int)
    );
    let supplier = carrier("java.util.function.Supplier", vec![JavaType::String]);
    assert!(
        functional_interface_input_shapes_for_slot(&supplier, ctx)
            .unwrap()
            .is_empty()
    );
    let primitive_selected =
        SelectedCallbackInputs::retained(&primitive, &ShapeEnv::new(), ctx).unwrap();
    assert_eq!(
        primitive_selected
            .inputs(&primitive, &ShapeEnv::new(), ctx)
            .unwrap()[0]
            .java_ty,
        JavaType::Primitive(PrimitiveType::Int)
    );
    let supplier_selected =
        SelectedCallbackInputs::retained(&supplier, &ShapeEnv::new(), ctx).unwrap();
    assert!(
        supplier_selected
            .inputs(&supplier, &ShapeEnv::new(), ctx)
            .unwrap()
            .is_empty()
    );
    let source = tests::planned_source_header_test_ctx(
        "class SourceInputs { static void run() {} } interface Action { void accept(String text); }",
    );
    let action = carrier("Action", vec![]);
    assert!(
        source_lambda_contract(&action, source).is_some(),
        "SOURCE callable keeps its declaration-owned input contract"
    );
    assert!(
        functional_interface_input_shapes_for_slot(&action, source).is_none(),
        "SOURCE declaration is not a native input receipt"
    );
}

#[test]
fn retained_inputs_keep_root_nullability_and_parent_domain_out_of_child_schema() {
    let ctx = native_context();
    let env = ShapeEnv::new();
    let mut parent = carrier(
        "java.util.function.Consumer",
        vec![nullable(JavaType::String)],
    );
    parent.native_allocation = crate::storage_strategy::StoragePlacement::new(true, false, true);
    let selected = SelectedCallbackInputs::retained(&parent, &env, ctx)
        .expect("actual selected retained header");
    let inputs = selected.inputs(&parent, &env, ctx).unwrap();
    assert_eq!(inputs.len(), 1);
    assert_eq!(inputs[0].java_ty, nullable(JavaType::String));
    assert!(
        !inputs[0].native_allocation.sync(),
        "callback header Sync is not input-domain evidence"
    );
    assert_eq!(inputs[0].ownership, OwnershipShape::Owned);
    let mut optional_parent = parent.clone();
    optional_parent.java_ty = nullable(optional_parent.java_ty);
    let optional = SelectedCallbackInputs::retained(&optional_parent, &env, ctx).unwrap();
    assert_eq!(
        optional.inputs(&optional_parent, &env, ctx).unwrap(),
        inputs,
        "nullable facade root is separate from its already-nullable input"
    );
}

#[test]
fn selected_retained_inputs_refuse_replaced_source_binder_arity_and_changed_parent() {
    let ctx = native_context();
    let env = ShapeEnv::new();
    let parent = carrier(
        "java.util.function.Consumer",
        vec![nullable(JavaType::String)],
    );
    let selected = SelectedCallbackInputs::retained(&parent, &env, ctx).unwrap();
    let mut wrong = parent.clone();
    wrong.java_ty = named(
        "java.util.function.BiConsumer",
        vec![nullable(JavaType::String), nullable(JavaType::String)],
    );
    assert!(
        selected.inputs(&wrong, &env, ctx).is_none(),
        "selected unary receipt cannot authorize another SAM"
    );
    wrong = parent.clone();
    wrong.java_ty = named(
        "java.util.function.Consumer",
        vec![JavaType::Primitive(PrimitiveType::Int)],
    );
    assert!(
        selected.inputs(&wrong, &env, ctx).is_none(),
        "changed physical input cannot borrow the previous schema"
    );
    wrong = parent.clone();
    wrong.require_native_allocation_at(
        &[0],
        crate::storage_strategy::StoragePlacement::new(true, false, true),
    );
    assert!(
        selected.inputs(&wrong, &env, ctx).is_none(),
        "same logical type with changed physical child domain invalidates the receipt"
    );
    assert!(
        SelectedCallbackInputs::retained(
            &carrier("java.util.function.Consumer", vec![]),
            &env,
            ctx
        )
        .is_none()
    );
    let source = tests::planned_source_header_test_ctx(
        "class SourceInputs { static void run() {} } interface Consumer<T> { void accept(T value); }",
    );
    assert!(
        SelectedCallbackInputs::retained(
            &carrier("Consumer", vec![JavaType::String]),
            &env,
            source
        )
        .is_none()
    );
    let mut bound = ShapeEnv::new();
    bound.insert_type_param_bound("Consumer", named("java.lang.Object", vec![]));
    assert!(
        SelectedCallbackInputs::retained(&carrier("Consumer", vec![JavaType::String]), &bound, ctx)
            .is_none()
    );
    let mut custom = ctx.facts.clone();
    custom
        .external_crate_type_mapping_facts
        .push(crate::facts::ExternalCrateTypeMappingFact {
            type_name: "java.util.function.Consumer".into(),
            rust_type_name: "__JavaConsumer".into(),
            reference_identity_method: None,
            provenance: FactProvenance::UserOverride,
        });
    let custom = tests::lower_test_ctx_with_facts(custom);
    assert!(
        SelectedCallbackInputs::retained(&parent, &env, custom).is_none(),
        "same Rust spelling is no native backend authority"
    );
    assert!(
        selected.inputs(&parent, &env, custom).is_none(),
        "a changed backend invalidates previous input selection"
    );
}

fn stream_case(callback: &str) -> (ShapeEnv, Expr, RustSlotShape, RustSlotShape) {
    let input = nullable(named("CallbackInputs.Node", vec![]));
    let source = carrier("java.util.stream.Stream", vec![input]);
    let output = named("java.lang.Integer", vec![]);
    let target = carrier("java.util.stream.Stream", vec![output.clone()]);
    let callback_shape = RustSlotShape::for_storage(
        crate::stream::owned_stream_stage_callback_type("map", &source.java_ty, &output).unwrap(),
    );
    let mut env = ShapeEnv::new();
    env.insert_local_shape("values", source);
    let stage = crate::parser::parse_expr(&format!("values.map({callback})"));
    (env, stage, target, callback_shape)
}

#[test]
fn reference_stream_input_is_the_actual_nullable_item_and_is_replayed() {
    let ctx = source_context();
    let (env, stage, target, callback) = stream_case("node -> node == null ? 0 : node.value");
    let selected = SelectedCallbackInputs::reference_stream(&stage, &target, &env, ctx).unwrap();
    let input = &selected.inputs(&callback, &env, ctx).unwrap()[0];
    assert_eq!(
        input.java_ty,
        nullable(named("CallbackInputs.Node", vec![]))
    );
    assert_eq!(input.ownership, OwnershipShape::Owned);
    let mut changed_env = env.clone();
    changed_env.insert_local_shape(
        "values",
        carrier("java.util.stream.Stream", vec![JavaType::String]),
    );
    assert!(
        selected.inputs(&callback, &changed_env, ctx).is_none(),
        "the actual source item changed after selection"
    );
    for call in [
        "values.peek(node -> node.value)",
        "values.map()",
        "values.map(node -> node.value, node -> node.value)",
    ] {
        assert!(
            SelectedCallbackInputs::reference_stream(
                &crate::parser::parse_expr(call),
                &target,
                &env,
                ctx
            )
            .is_none(),
            "{call}"
        );
    }
}

#[test]
fn stream_closure_parameter_and_body_share_nullable_input_and_checked_dereference() {
    let ctx = source_context();
    for (source, null_branch) in [
        ("node -> node == null ? 0 : node.value", true),
        ("node -> node.value", false),
    ] {
        let (env, stage, target, callback_shape) = stream_case(source);
        let selected =
            SelectedCallbackInputs::reference_stream(&stage, &target, &env, ctx).unwrap();
        let Expr::Call { args, .. } = &stage else {
            panic!("map stage");
        };
        let lowered = lower_functional_callback_with_selected_inputs(
            &args[0],
            &callback_shape,
            true,
            &env,
            ctx,
            Some(&selected),
        );
        let (params, body) =
            parameterized_closure(&lowered).expect("actual lowered callback closure");
        let input = &selected.inputs(&callback_shape, &env, ctx).unwrap()[0];
        assert_eq!(params.len(), 1);
        assert_eq!(
            params[0].ty.as_deref(),
            Some(render_callback_param_type(input, ctx).as_str())
        );
        let body = closure_body_text(body);
        assert!(!body.contains("compile_error!"), "{body}");
        assert!(
            body.contains("value"),
            "the SOURCE field read remains in the callback body: {body}"
        );
        if null_branch {
            assert!(
                body.contains("if ")
                    && (body.contains("is_none")
                        || body.contains("is_some")
                        || body.contains("java_reference_equals")),
                "null-safe source branch must survive before the field operation: {body}"
            );
        } else {
            assert!(
                body.contains("NullPointerException") && body.contains("ok_or_else"),
                "unguarded null dereference must be a checked body operation, not an input unwrap: {body}"
            );
        }
    }
}

#[test]
fn retained_nullable_input_survives_capture_wrapper_without_changing_result_boundary() {
    let ctx = native_context();
    let mut env = ShapeEnv::new();
    env.insert_local_shape("captured", RustSlotShape::for_storage(JavaType::String));
    let parent = carrier(
        "java.util.function.Consumer",
        vec![nullable(JavaType::String)],
    );
    let selected = SelectedCallbackInputs::retained(&parent, &env, ctx).unwrap();
    let lambda = crate::parser::parse_expr("value -> { if (value != null) captured.length(); }");
    let lowered = lower_functional_callback_with_selected_inputs(
        &lambda,
        &parent,
        true,
        &env,
        ctx,
        Some(&selected),
    );
    let RustExpr::Block { stmts, .. } = &lowered else {
        panic!("owning capture wrapper: {}", emit::emit_expr(&lowered));
    };
    assert!(
        stmts
            .iter()
            .any(|statement| matches!(statement, RustStmt::Let { name, .. } if name == "captured")),
        "capture header must be copied before the reusable closure is created"
    );
    let (params, body) = parameterized_closure(&lowered).unwrap();
    let input = &selected.inputs(&parent, &env, ctx).unwrap()[0];
    assert_eq!(
        params[0].ty.as_deref(),
        Some(render_callback_param_type(input, ctx).as_str())
    );
    let body = closure_body_text(body);
    assert!(
        body.contains("captured") && body.contains("Ok("),
        "capture and checked callback completion remain independent: {body}"
    );
    assert!(!body.contains("compile_error!"), "{body}");
}

#[test]
fn selected_retained_input_reaches_static_source_method_reference_normalization() {
    let ctx = source_context();
    let env = ShapeEnv::new();
    let mut parent = carrier(
        "java.util.function.Consumer",
        vec![nullable(named("CallbackInputs.Node", vec![]))],
    );
    // Java overload selection uses the declared Node input. Nullable(Node)
    // is the retained header's physical slot, not a Java descriptor type.
    parent.retain_nominal_java_type(&named(
        "java.util.function.Consumer", vec![named("CallbackInputs.Node", vec![])],
    ));
    let selected = SelectedCallbackInputs::retained(&parent, &env, ctx).unwrap();
    let reference = crate::parser::parse_expr("CallbackInputs::consume");
    let lowered = lower_functional_callback_with_selected_inputs(
        &reference,
        &parent,
        true,
        &env,
        ctx,
        Some(&selected),
    );
    let rendered = emit::emit_expr(&lowered);
    assert!(!rendered.contains("compile_error!"), "{rendered}");
    let (params, body) =
        parameterized_closure(&lowered).expect("selected method-reference closure");
    let input = &selected.inputs(&parent, &env, ctx).unwrap()[0];
    assert_eq!(
        params[0].ty.as_deref(),
        Some(render_callback_param_type(input, ctx).as_str())
    );
    assert!(
        closure_body_text(body).contains("consume"),
        "ordinary selected SOURCE call remains in the callback"
    );
}

#[test]
fn selected_input_mismatch_cannot_silently_reenter_default_inline_lowering() {
    let ctx = native_context();
    let env = ShapeEnv::new();
    let parent = carrier(
        "java.util.function.Consumer",
        vec![nullable(JavaType::String)],
    );
    let selected = SelectedCallbackInputs::retained(&parent, &env, ctx).unwrap();
    for lambda in ["(left, right) -> left.length()", "(int value) -> value + 1"] {
        let lowered = lower_functional_callback_with_selected_inputs(
            &crate::parser::parse_expr(lambda),
            &parent,
            true,
            &env,
            ctx,
            Some(&selected),
        );
        assert!(
            emit::emit_expr(&lowered).contains("compile_error!"),
            "selected physical input must not be discarded for {lambda}"
        );
    }
    let changed = carrier(
        "java.util.function.Consumer",
        vec![JavaType::Primitive(PrimitiveType::Int)],
    );
    let lowered = lower_functional_callback_with_selected_inputs(
        &crate::parser::parse_expr("value -> value + 1"),
        &changed,
        true,
        &env,
        ctx,
        Some(&selected),
    );
    assert!(emit::emit_expr(&lowered).contains("compile_error!"));
}
