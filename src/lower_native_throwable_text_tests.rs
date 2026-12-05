use super::*;

fn frame(
    source: &str,
    owner_name: &str,
    method_name: &str,
) -> (
    LowerCtx<'static>,
    &'static TypeDecl,
    &'static MethodDecl,
    ShapeEnv,
    Expr,
) {
    let base = source_throwable::contracts::prepared(source);
    let owner = find_context_type_decl_by_erased_name(base, owner_name).unwrap();
    let method = owner
        .members
        .iter()
        .find_map(|member| match member {
            Member::Method(method) if method.name == method_name => Some(method),
            _ => None,
        })
        .unwrap();
    let signature = base.signatures.required_method_signature(owner, method);
    let env = shape_env_for_method(owner, method, signature, base.signatures);
    let Stmt::Return(Some(call)) = &method.body.as_ref().unwrap().statements[0] else {
        panic!("return call");
    };
    (
        LowerCtx {
            current_type: Some(&owner.name),
            current_method: Some(&method.name),
            current_method_decl: Some(method),
            current_receiver: Some(signature.receiver()),
            current_self_handle: Some("__java_self"),
            result_propagation_mode: ResultPropagationMode::Propagate,
            ..base
        },
        owner,
        method,
        env,
        call.clone(),
    )
}

#[test]
fn native_envelope_getter_uses_nullable_checked_owner_capture_and_callback_effect() {
    let (ctx, owner, method, env, call) = frame(
        "class P { static String run(Throwable value) { return value.getMessage(); } }",
        "P",
        "run",
    );
    let (value, actual) = lower(&call, &env, ctx, &ExprRefinements::default()).unwrap();
    let text = emit::emit_expr(&value);
    assert!(
        text.contains("get_message_result()") && text.contains("ok_or_else"),
        "{text}"
    );
    assert!(actual.optional_element_type().is_some(), "{actual:?}");
    assert!(
        !text.contains(".get_message()") && !text.contains(".lock("),
        "{text}"
    );
    assert!(ctx.callable_analysis.callable_returns_result(
        &crate::usage::CallableKey::source_method_for_type(owner, method)
    ));
    let mut changed = call.clone();
    let Expr::Call { receiver, .. } = &mut changed else {
        unreachable!()
    };
    *receiver = Some(Box::new(Expr::Literal(Literal::Null)));
    let changed = emit::emit_expr(
        &lower(&changed, &env, ctx, &ExprRefinements::default())
            .unwrap()
            .0,
    );
    assert!(
        changed.contains("compile_error!") && changed.contains("current body"),
        "{changed}"
    );
}

#[test]
fn lexical_super_keeps_nullable_base_message_and_requires_original_owning_header() {
    let (ctx, _, _, env, call) = frame(
        "class Fault extends Exception { Fault(){super(\"stored\");} public String getMessage(){return null;} String base(){return super.getMessage();} } class P {static Fault run(){return new Fault();}}",
        "Fault",
        "base",
    );
    let (value, actual) = lower(&call, &env, ctx, &ExprRefinements::default()).unwrap();
    let text = emit::emit_expr(&value);
    assert!(
        text.contains("Into::<JavaException>::into") && text.contains("base_get_message_result()"),
        "{text}"
    );
    assert!(actual.optional_element_type().is_some());
    assert!(
        !text.contains(".__java_super") && !text.contains(".get_message_result()"),
        "{text}"
    );
    let missing = LowerCtx {
        current_self_handle: None,
        ..ctx
    };
    let text = emit::emit_expr(
        &lower(&call, &env, missing, &ExprRefinements::default())
            .unwrap()
            .0,
    );
    assert!(
        text.contains("compile_error!") && text.contains("canonical owning receiver"),
        "{text}"
    );
}

#[test]
fn text_callback_error_is_not_absorbed_by_exception_catch() {
    for (caught, expected) in [("Exception", true), ("Throwable", false)] {
        let source = format!(
            "class P {{ static void run(Throwable value) {{ try {{value.getLocalizedMessage();}} catch ({caught} handled) {{}} }} }}"
        );
        let ctx = source_throwable::contracts::prepared(&source);
        let owner = find_context_type_decl_by_erased_name(ctx, "P").unwrap();
        let method = ctx.current_method_decl.unwrap();
        let effects = crate::exception_plan::plan_program_fallibility_with_constructor_context(
            ctx.program,
            ctx.call_graph,
            ctx.facts,
            Some(ctx.signatures),
            Some(ctx.representations),
            ctx.prepared_original_types,
        );
        let key = crate::usage::CallableKey::source_method_for_type(owner, method);
        assert_eq!(
            effects
                .callable(&key)
                .is_some_and(|effect| effect.reasons().contains(
                    &crate::exception_plan::FallibilityReason::NativeThrowableVirtualTextThrow
                )),
            expected,
            "catch {caught}"
        );
    }
}

#[test]
fn text_call_cannot_borrow_another_current_field_initializer_frame() {
    let base = source_throwable::contracts::prepared(
        "class P { String first = new Exception(\"first\").getMessage(); String second = new Exception(\"second\").getMessage(); static P run(){return new P();} }",
    );
    let owner = find_context_type_decl_by_erased_name(base, "P").unwrap();
    let field = |name| {
        owner
            .members
            .iter()
            .find_map(|member| match member {
                Member::Field(field) if field.name == name => Some(field),
                _ => None,
            })
            .unwrap()
    };
    let first = field("first");
    let second = field("second");
    let call = first.initializer.as_ref().unwrap();
    let env = crate::expr_shape::shape_env_for_type(owner, base.signatures);
    let ctx = LowerCtx {
        current_method_decl: None,
        current_constructor_decl: None,
        current_field_initializer: Some((owner, first)),
        result_propagation_mode: ResultPropagationMode::Propagate,
        ..base
    };
    let valid = emit::emit_expr(
        &lower(call, &env, ctx, &ExprRefinements::default())
            .unwrap()
            .0,
    );
    assert!(
        valid.contains("get_message_result()") && !valid.contains("compile_error!"),
        "{valid}"
    );
    let wrong = LowerCtx {
        current_field_initializer: Some((owner, second)),
        ..ctx
    };
    let invalid = emit::emit_expr(
        &lower(call, &env, wrong, &ExprRefinements::default())
            .unwrap()
            .0,
    );
    assert!(
        invalid.contains("compile_error!")
            && invalid.contains("different emitting field initializer"),
        "{invalid}"
    );
}

#[test]
fn text_call_cannot_borrow_another_current_instance_initializer_block() {
    let base = source_throwable::contracts::prepared(
        "class P { static { int before = 1; } { String first = new Exception(\"first\").getMessage(); } { String second = new Exception(\"second\").getMessage(); } static P run(){return new P();} }",
    );
    let owner = find_context_type_decl_by_erased_name(base, "P").unwrap();
    let blocks = owner
        .members
        .iter()
        .filter_map(|member| match member {
            Member::InstanceInitializer(block) => Some(block),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(blocks.len(), 2);
    let mut calls = Vec::new();
    crate::semantic_analysis::walk_block_exprs(blocks[0].body(), &mut |expr| {
        if matches!(expr, Expr::Call { .. }) {
            calls.push(expr.clone());
        }
    });
    let call = &calls[0];
    let context =
        |block: &'static crate::java_ir::InstanceInitializerDecl| InitializerLowerTypeScope {
            owner,
            frame: block.analysis_frame(),
            proof: crate::original_java_authority::current_initializer_scope(
                base.program,
                owner,
                block,
            ),
        };
    let env = crate::expr_shape::shape_env_for_type(owner, base.signatures);
    let ctx = LowerCtx {
        current_method_decl: None,
        current_constructor_decl: None,
        current_initializer_type_scope: Some(context(blocks[0])),
        result_propagation_mode: ResultPropagationMode::Propagate,
        ..base
    };
    let valid = emit::emit_expr(
        &lower(call, &env, ctx, &ExprRefinements::default())
            .unwrap()
            .0,
    );
    assert!(
        valid.contains("get_message_result()") && !valid.contains("compile_error!"),
        "{valid}"
    );
    let wrong = LowerCtx {
        current_initializer_type_scope: Some(context(blocks[1])),
        ..ctx
    };
    let invalid = emit::emit_expr(
        &lower(call, &env, wrong, &ExprRefinements::default())
            .unwrap()
            .0,
    );
    assert!(
        invalid.contains("compile_error!")
            && invalid.contains("different emitting initializer block"),
        "{invalid}"
    );
}

#[test]
fn native_text_common_shape_precedes_facade_required_summary() {
    for method in ["toString", "getLocalizedMessage", "getMessage"] {
        let source = format!(
            "class P {{ static String run(Throwable value) {{ return value.{method}(); }} }}"
        );
        let (ctx, _, _, env, call) = frame(&source, "P", "run");
        let common = infer_expr_shape_with_context(&call, &env, ctx.expr_shape_context());
        assert!(
            common.optional_element_type().is_some(),
            "{method}: {common:?}"
        );
        let selected =
            crate::expr_shape::native_throwable_text_result_shape(&call, ctx.expr_shape_context())
                .unwrap();
        assert_eq!(common.java_ty, selected.java_ty);
        assert!(
            preferred_planned_or_external_call_result_shape(&call, &env, ctx)
                .unwrap()
                .optional_element_type()
                .is_some()
        );
        let mut missing = call.clone();
        let Expr::Call { origin, .. } = &mut missing else {
            unreachable!()
        };
        *origin = Default::default();
        assert!(
            crate::expr_shape::native_throwable_text_result_shape(
                &missing,
                ctx.expr_shape_context()
            )
            .is_none()
        );
    }
}

#[test]
fn native_text_actual_nullable_argument_does_not_add_second_option_shell() {
    for receiver in ["value", "value.getCause()"] {
        let source = format!(
            "class P {{ static String run(Throwable value) {{ return {receiver}.toString(); }} }}"
        );
        let (ctx, _, _, env, call) = frame(&source, "P", "run");
        let target = value_shape(crate::types::optional_java_type(JavaType::String));
        let argument = lower_argument_for_explicit_slot(&call, &env, argument_slot(target), ctx);
        let text = emit::emit_expr(&argument);
        assert!(text.contains(".to_string_result()?"), "{receiver}: {text}");
        assert!(
            !text.trim_start().starts_with("Some("),
            "no Some(Option) argument: {text}"
        );
        assert!(
            !text.contains(".expect(") && !text.contains("compile_error!"),
            "nullable producer must remain nullable: {text}"
        );
    }
}

#[test]
fn native_text_common_shape_keeps_lexical_required_and_source_selected_contracts() {
    let (ctx, _, _, env, call) = frame(
        "class Fault extends Exception {String base(){return super.toString();}} class P {static Fault run(){return new Fault();}}",
        "Fault",
        "base",
    );
    let common = infer_expr_shape_with_context(&call, &env, ctx.expr_shape_context());
    assert!(
        common.optional_element_type().is_none(),
        "native super body is required: {common:?}"
    );
    let selected =
        crate::expr_shape::native_throwable_text_result_shape(&call, ctx.expr_shape_context())
            .unwrap();
    assert!(selected.optional_element_type().is_none());
    let target = value_shape(crate::types::optional_java_type(JavaType::String));
    let text = emit::emit_expr(&lower_argument_for_explicit_slot(
        &call,
        &env,
        argument_slot(target),
        ctx,
    ));
    assert!(
        text.contains("base_to_string_result()?") && text.trim_start().starts_with("Some("),
        "required native body adds exactly its destination shell: {text}"
    );

    let (ctx, _, _, env, call) = frame(
        "class Fault extends Exception {public String toString(){return \"source\";}} class P {static String run(Fault value){return value.toString();}}",
        "P",
        "run",
    );
    assert!(
        crate::expr_shape::native_throwable_text_result_shape(&call, ctx.expr_shape_context())
            .is_none()
    );
    assert!(
        infer_expr_shape_with_context(&call, &env, ctx.expr_shape_context())
            .optional_element_type()
            .is_none(),
        "actual required SOURCE override keeps its ABI"
    );
}
