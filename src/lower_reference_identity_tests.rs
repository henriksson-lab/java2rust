use super::*;

fn prepared_binary(source: &str) -> (LowerCtx<'static>, &'static Expr, &'static Expr, ShapeEnv) {
    let ctx = super::super::generic_return_carrier_contracts::prepared_with_original_facts(source);
    assert!(
        ctx.facts.original_object_equals_context.is_some()
            && ctx.facts.original_object_hash_context.is_some()
            && ctx.facts.original_raw_collection_context.is_some()
            && ctx.facts.java_string_identity_representation,
        "all positive identity permissions originate before solving the exact unit"
    );
    let owner = ctx.program.types.iter().find(|ty| ty.name == "P").unwrap();
    let method = ctx.current_method_decl.unwrap();
    let signature = ctx.signatures.required_method_signature(owner, method);
    let env = shape_env_for_method(owner, method, signature, ctx.signatures);
    let Stmt::Return(Some(Expr::Binary { left, right, .. })) =
        &method.body.as_ref().unwrap().statements[0]
    else {
        panic!("actual prepared binary return")
    };
    (ctx, left, right, env)
}
fn rendered(left: &Expr, right: &Expr, env: &ShapeEnv, ctx: LowerCtx) -> String {
    emit::emit_expr(
        &lower(
            BinaryOp::Eq,
            left,
            right,
            env,
            ctx,
            &ExprRefinements::default(),
        )
        .expect("positive physical identity operands"),
    )
}

#[test]
fn selected_generic_t_result_is_compared_as_actual_header_without_token_recovery() {
    let (ctx, left, right, env) = prepared_binary(
        r#"
interface Producer<T,E extends Throwable>{T apply(String text)throws E;}
class Token { int value; }
class P {
 static Token token = new Token();
 static final Producer<Object,RuntimeException> HEADER=text->text;
 static <T>T pick(){return(T)HEADER;}
 static boolean run(){return P.<Token>pick()==token;}
}"#,
    );
    let actual = physical_call_value_shape(left, &env, ctx);
    assert!(
        crate::erased_reference_storage::canonical_header_slot(&actual, ctx.facts),
        "real selected physical result: {actual:?}"
    );
    let output = rendered(left, right, &env, ctx);
    assert!(output.contains("java_reference_equals"), "{output}");
    assert!(
        output.contains("JavaErasedValue as std::clone::Clone"),
        "{output}"
    );
    assert_eq!(
        output.matches("P::pick(").count() + output.matches("Self::pick(").count(),
        1,
        "{output}"
    );
    assert!(
        !output.contains("ptr_eq") && !output.contains("downcast") && !output.contains("retarget"),
        "identity must not demand nominal Token: {output}"
    );
}

#[test]
fn string_field_and_legacy_object_retain_original_headers_without_dereference() {
    let (ctx, left, right, env) = prepared_binary(
        r#"
class P {
 String value = new String("same");
 static P keep = new P();
 static boolean run(Object object){return object==keep.value;}
}"#,
    );
    let actual = physical_call_value_shape(right, &env, ctx);
    assert!(
        native_string_identity_header(&actual, ctx),
        "actual String header: {actual:?}"
    );
    let output = rendered(left, right, &env, ctx);
    assert!(
        output.contains("java_try_retain_reference_identity"),
        "legacy Object retains its real reference: {output}"
    );
    assert!(
        output.contains("JavaString as std::clone::Clone")
            && output.contains("java_reference_equals"),
        "{output}"
    );
    assert!(
        !output.contains("&*{")
            && !output.contains("java_text_equals")
            && !output.contains(".to_string()"),
        "{output}"
    );
    assert_eq!(
        output.matches("java_try_retain_reference_identity").count(),
        1,
        "{output}"
    );
}

#[test]
fn snapshots_sequence_effectful_nullable_calls_and_keep_negation_at_comparison() {
    let (ctx, left, right, env) = prepared_binary(
        r#"
class P {
 static String value;
 static String first(){return value;}
 static String second()throws Exception{value=new String("changed");return value;}
 static boolean run()throws Exception{return first()==second();}
}"#,
    );
    let output = rendered(left, right, &env, ctx);
    assert_eq!(
        output.matches("P::first(").count() + output.matches("Self::first(").count(),
        1,
        "{output}"
    );
    assert_eq!(
        output.matches("P::second(").count() + output.matches("Self::second(").count(),
        1,
        "{output}"
    );
    let first = output.find("first(").unwrap();
    let second = output.find("second(").unwrap();
    let comparison = output.find("java_reference_equals").unwrap();
    assert!(
        first < second && second < comparison,
        "left then right then pure kernel: {output}"
    );
    assert!(
        output[..second].contains("__java_reference_snapshot"),
        "left short-block snapshot completes before right: {output}"
    );
    let different = emit::emit_expr(
        &lower(
            BinaryOp::Ne,
            left,
            right,
            &env,
            ctx,
            &ExprRefinements::default(),
        )
        .unwrap(),
    );
    assert!(
        different.contains("!java_reference_equals")
            || different.contains("!(java_reference_equals"),
        "{different}"
    );
}

#[test]
fn null_peer_still_evaluates_retained_read_and_primitive_operands_decline() {
    let (ctx, left, right, env) = prepared_binary(
        "class P{static String read(){return null;}static boolean run(){return read()==null;}}",
    );
    let output = rendered(left, right, &env, ctx);
    assert_eq!(output.matches("read(").count(), 1, "{output}");
    assert!(
        output.contains("None") && output.contains("java_reference_equals"),
        "{output}"
    );
    let (ctx, left, right, env) =
        prepared_binary("class P{static boolean run(int left,int right){return left==right;}}");
    assert!(
        lower(
            BinaryOp::Eq,
            left,
            right,
            &env,
            ctx,
            &ExprRefinements::default()
        )
        .is_none(),
        "primitive/unboxing belongs to numeric lowering"
    );
}

#[test]
fn native_exception_operands_retain_the_same_runtime_identity_header() {
    let (ctx, left, right, env) = prepared_binary(
        "class P{static boolean run(Exception left,Exception right){return left==right;}}",
    );
    let output = rendered(left, right, &env, ctx);
    assert!(output.contains("java_reference_equals"), "{output}");
    assert!(
        output.contains("JavaException as std::clone::Clone"),
        "{output}"
    );
}

#[test]
fn foreign_throwable_leaf_name_cannot_grant_native_reference_identity() {
    let (ctx, left, _, env) = prepared_binary(
        "class P{static boolean run(Exception left,Exception right){return left==right;}}",
    );
    let mut actual = physical_call_value_shape(left, &env, ctx);
    actual.java_ty = JavaType::Named {
        name: "foreign.Exception".into(),
        args: vec![],
    };
    assert!(
        plan(&actual, &env, ctx).is_none(),
        "a native Rust spelling cannot authenticate a foreign Java owner"
    );
}

#[test]
fn source_interface_snapshot_replays_original_operation_and_emitter_receipt() {
    let (ctx, left, right, env) = prepared_binary(
        r#"
interface Producer<T,E extends Throwable>{T apply(String text)throws E;}
class P{static boolean run(Producer<?,?> left,Producer<?,?> right){return left==right;}}
"#,
    );
    let actual = physical_call_value_shape(left, &env, ctx);
    let invocation =
        crate::source_callbacks::source_producer_original_reference_invocation_recipe_for_slot(
            &actual,
            ctx.support_local_type_program,
            ctx.facts,
            ctx.representations,
            ctx.signatures,
        )
        .expect("actual prepared original-reference invocation");
    let output = rendered(left, right, &env, ctx);
    assert_eq!(
        output
            .matches(&format!(".{}(", invocation.original.method_name))
            .count(),
        2,
        "one original-owner operation per Java read: {output}"
    );
    assert!(
        !output.contains(".apply(")
            && !output.contains("Box::new")
            && !output.contains("as_any")
            && !output.contains("clone_any"),
        "never copy a trait payload; a qualified owning Box header clone may retain the same owner: {output}"
    );
    let missing = LowerCtx {
        source_emission: Box::leak(Box::new(std::sync::Arc::new(
            crate::source_emission::SourceEmissionPlan::default(),
        ))),
        ..ctx
    };
    assert!(
        lower(
            BinaryOp::Eq,
            left,
            right,
            &env,
            missing,
            &ExprRefinements::default()
        )
        .is_none(),
        "original operation requires actual source emitter"
    );
}

#[test]
fn default_preparation_cannot_acquire_original_object_capability_from_leaf_names() {
    let ctx = super::super::generic_return_carrier_contracts::prepared(
        "interface Producer<T,E extends Throwable>{T apply(String text)throws E;}class P{static boolean run(Producer<?,?> value){return value==value;}}",
    );
    assert!(ctx.facts.original_object_equals_context.is_none());
    assert!(ctx.facts.original_object_hash_context.is_none());
    assert!(!crate::source_callbacks::source_producer_original_reference_enabled(ctx.facts));
}

#[test]
fn native_throwable_operands_retain_runtime_identity_envelopes() {
    let (ctx, left, right, env) = prepared_binary(
        "class P { static boolean run(Throwable first, Exception second) { return first == second; } }",
    );
    let output = rendered(left, right, &env, ctx);
    assert!(output.contains("java_reference_equals"), "{output}");
    assert!(
        output.contains("JavaException as std::clone::Clone"),
        "{output}"
    );
    assert!(
        !output.contains("ptr_eq") && !output.contains("downcast"),
        "{output}"
    );
}

#[test]
fn native_throwable_clone_proof_does_not_admit_generic_any_subtype_cast() {
    let ctx = super::super::generic_return_carrier_contracts::prepared_with_original_facts(
        "class P { static Exception run(Object object) { return (Exception)object; } }",
    );
    let owner = ctx.program.types.iter().find(|ty| ty.name == "P").unwrap();
    let method = ctx.current_method_decl.unwrap();
    let signature = ctx.signatures.required_method_signature(owner, method);
    let env = shape_env_for_method(owner, method, signature, ctx.signatures);
    let Stmt::Return(Some(Expr::Cast { ty, expr, .. })) = &method.body.as_ref().unwrap().statements[0]
    else {
        panic!("prepared native Throwable cast");
    };
    assert!(
        crate::effective_facts::EffectiveFacts::new(ctx.facts)
            .native_throwable_reference_carrier(ty)
    );
    let actual = infer_expr_shape_with_context(expr, &env, ctx.expr_shape_context());
    assert!(
        lower_erased_object_cast_to_reference_carrier(
            ty,
            expr,
            &actual,
            &env,
            ctx,
            &ExprRefinements::default()
        )
        .is_none()
    );
}
