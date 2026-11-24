//! Finite stream casts and consumers keep original checks before dereferences.
use super::*;

fn context() -> LowerCtx<'static> {
    let mut facts = crate::stdlib::rust_stdlib_signature_facts();
    facts.java_string_identity_representation = true;
    LowerCtx { result_propagation_mode: ResultPropagationMode::Propagate,
        ..tests::lower_test_ctx_with_facts(facts) }
}
fn prepare(source: &str) -> LowerCtx<'static> {
    LowerCtx { result_propagation_mode: ResultPropagationMode::Propagate,
        ..generic_return_carrier_contracts::prepared_with_original_facts(source) }
}
fn input(ctx: LowerCtx<'static>) -> (&'static Expr, ShapeEnv) {
    let owner = ctx.program.types.iter().find(|owner| owner.name == "P").unwrap();
    let method = ctx.current_method_decl.unwrap();
    let env = shape_env_for_method(owner, method,
        ctx.signatures.required_method_signature(owner, method), ctx.signatures);
    let Stmt::Return(Some(expr)) = &method.body.as_ref().unwrap().statements[0]
        else { panic!("actual owner return expression"); };
    (expr, env)
}
fn optional(name: &str) -> RustSlotShape {
    RustSlotShape::for_storage(crate::types::nullable_java_type(crate::parser::parse_type(name)))
}

#[test]
fn explicit_nullable_stream_casts_use_finite_original_projection_and_preserve_null() {
    let ctx = context();
    let mut env = ShapeEnv::new();
    env.insert_local_shape("erased", optional("Object"));
    env.insert_local_shape("base", optional("InputStream"));
    for (java, helper) in [
        ("(InputStream)erased", "__java_native_input_stream_cast"),
        ("(FileInputStream)base", "__java_provider_6a6176612e696f2e46696c65496e70757453747265616d_cast"),
    ] {
        let expr = crate::parser::parse_expr(java);
        let (value, actual) = native_stream::lower_cast(&expr, &env, ctx, &ExprRefinements::default())
            .expect("selected nullable reference cast");
        let text = emit::emit_expr(&value);
        assert!(actual.optional_element_type().is_some(), "reference casts preserve Java null: {actual:?}");
        assert_eq!(text.matches(helper).count(), 1, "{text}");
        assert!(text.contains(".map(") && text.contains(".transpose()"), "null bypasses the checked projection: {text}");
        assert!(!text.contains("NullPointerException") && !text.contains("expect(\"Java null receiver\")"),
            "a reference cast itself does not dereference null: {text}");
        assert!(!text.contains("downcast_ref::<InputStream>") && !text.contains("<FileInputStream as std::clone::Clone>::clone(__java_stream_cast)"),
            "distinct physical owners require the actual checked adapter: {text}");
    }
    for java in ["(InputStream)null", "(FileInputStream)null"] {
        let (value, actual) = native_stream::lower_cast(&crate::parser::parse_expr(java), &env, ctx, &ExprRefinements::default()).unwrap();
        let text = emit::emit_expr(&value);
        assert!(actual.optional_element_type().is_some() && text.contains("None"), "{text}");
        assert!(!text.contains("_cast(") && !text.contains("NullPointerException"), "{text}");
    }
}

#[test]
fn selected_generic_stream_reads_check_the_original_result_before_one_dereference() {
    for (java_type, cast) in [
        ("InputStream", "__java_native_input_stream_cast"),
        ("FileInputStream", "__java_provider_6a6176612e696f2e46696c65496e70757453747265616d_cast"),
    ] {
        let source = format!(r#"
import java.io.InputStream;
import java.io.FileInputStream;
interface Converter<T,E extends Throwable> {{ T apply(String text) throws E; }}
class P {{ static int run(Converter<{java_type},?> value) throws Throwable {{ return value.apply("/dev/null").read(); }} }}
"#);
        let ctx = prepare(&source); let (expr, env) = input(ctx);
        let Expr::Call { receiver: Some(producer), .. } = expr else { panic!("actual read receiver"); };
        let produced = physical_source_erased_result_shape(producer, ctx).expect("selected SOURCE result proof");
        assert!(crate::erased_reference_storage::canonical_header_slot(&produced, ctx.facts));
        let (value, actual) = native_stream::lower_getter(expr, &env, ctx).expect("finite concrete receiver completion");
        let text = emit::emit_expr(&value);
        assert_eq!(actual.java_ty, JavaType::Primitive(PrimitiveType::Int));
        assert_eq!(text.matches(".apply(").count(), 1, "producer is evaluated once: {text}");
        assert_eq!(text.matches(cast).count(), 1, "the selected original is checked once: {text}");
        let checked = text.find(cast).unwrap();
        let read = text.rfind(".read_0()").expect("actual concrete stream read");
        assert!(checked < read, "CCE belongs to result adaptation before receiver dereference: {text}");
        assert!(!text.contains("Box::new(") && !text.contains("try_downcast_clone::<InputStream>"),
            "the member is never selected on Any or by exact physical base downcast: {text}");
    }
}

#[test]
fn native_base_metadata_uses_dynamic_original_registry_and_null_is_catchable() {
    let ctx = context(); let mut env = ShapeEnv::new();
    env.insert_local_shape("base", optional("InputStream"));
    for (java, registry) in [("base.getClass()", "java_erased_any_class"),
                              ("base.hashCode()", "java_erased_any_hash_code_result")] {
        let (value, _) = native_stream::lower_getter(&crate::parser::parse_expr(java), &env, ctx).unwrap();
        let text = emit::emit_expr(&value);
        assert_eq!(text.matches(registry).count(), 1, "{text}");
        assert!(text.contains("as &dyn std::any::Any"), "query the actual operation view's finite original registry: {text}");
        assert!(text.contains("NullPointerException") && !text.contains("expect(\"Java null receiver\")"), "{text}");
        assert!(!text.contains(".get_class()") && !text.contains(".hash_code()"), "no fabricated base facade metadata: {text}");
    }
}

#[test]
fn stream_equals_finishes_receiver_then_argument_before_null_failure() {
    let ctx = prepare(r#"
import java.io.InputStream;
class P {
 static InputStream left;
 static Object right;
 static InputStream receiver() { return left; }
 static Object argument() { return right; }
 static boolean run() { return receiver().equals(argument()); }
}
"#);
    let (expr, env) = input(ctx);
    let (value, _) = native_stream::lower_getter(expr, &env, ctx).expect("selected native stream equals");
    let text = emit::emit_expr(&value);
    let receiver = text.find("P::receiver(").expect("actual receiver producer");
    let argument = text.find("P::argument(").expect("actual argument producer");
    let null = text.find("NullPointerException").expect("nullable receiver check");
    let dispatch = text.find("java_erased_any_equals_result").expect("dynamic finite original equality");
    assert!(receiver < argument && argument < null && argument < dispatch, "both producers finish before invocation arguments dereference the receiver: {text}");
    assert_eq!(text.matches("P::receiver(").count(), 1, "{text}");
    assert_eq!(text.matches("P::argument(").count(), 1, "{text}");
}

#[test]
fn finite_stream_consumers_reject_unproved_namespace_storage_and_backend() {
    let ctx = context(); let mut env = ShapeEnv::new();
    env.insert_local_shape("base", optional("InputStream"));
    let expr = crate::parser::parse_expr("base.read()");
    let mut binder = env.clone(); binder.insert_type_param_declaration("InputStream", None);
    assert!(native_stream::getter_shape(&expr, &binder, ctx).is_none());
    for name in ["java.io.InputStream", "JavaIoInputStream", "q.InputStream", "BufferedInputStream"] {
        let mut env = ShapeEnv::new(); env.insert_local_shape("base", optional(name));
        assert!(native_stream::getter_shape(&expr, &env, ctx).is_none(), "{name} cannot borrow the physical simple native carrier proof");
    }
    for owner in ["java.io.InputStream", "java.io.FileInputStream"] {
        let mut facts = ctx.facts.clone();
        facts.external_crate_type_mapping_facts.push(crate::facts::ExternalCrateTypeMappingFact {
            type_name: owner.into(), rust_type_name: "InputStream".into(), reference_identity_method: None,
            provenance: crate::facts::FactProvenance::UserOverride,
        });
        let facts = Box::leak(Box::new(facts));
        let replaced = LowerCtx { facts, external_index: Box::leak(Box::new(facts.external_lookup_index())), ..ctx };
        assert!(native_stream::getter_shape(&expr, &env, replaced).is_none(), "{owner}");
    }
    let mut shape = optional("InputStream");
    shape.native_allocation = crate::storage_strategy::StoragePlacement::new(true, true, true);
    assert!(!native_stream::physical_base_header(&shape, &env, ctx), "a local operation view has no Sync header proof");
}

#[test]
fn negated_stream_equals_uses_original_dispatch_before_operator_shortcuts() {
    let ctx=context();let mut env=ShapeEnv::new();
    env.insert_local_shape("base",optional("InputStream"));
    env.insert_local_shape("first",optional("FileInputStream"));
    let value=lower_java_equality_call_expr_for_op(BinaryOp::Ne,Some(&Expr::Var("base".into(), Default::default())),"equals",
        &[Expr::Var("first".into(), Default::default())],None,&env,ctx,&ExprRefinements::default()).unwrap();
    let text=emit::emit_expr(&value);
    assert!(text.contains("java_erased_any_equals_result"),"{text}");
    assert!(!text.contains("base != first") && !text.contains("base == first"),"{text}");
    assert!(text.contains("NullPointerException"),"the nullable receiver still fails at invocation: {text}");
}
