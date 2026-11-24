//! Value completion survives ordered SOURCE initialization and header recovery.
use super::*;

const ALLOCATION: &str = r#"
class Cell {
    static int ready = start();
    static int start() { return 1; }
    int number;
    Cell(int number) { this.number = number; }
}
class P {
    static Cell retained;
    static void cleanup() { }
    static Cell run() {
        Cell value;
        try { value = new Cell(8); retained = value; }
        finally { cleanup(); }
        return value;
    }
}
"#;

fn source_method<'a>(rust: &'a str, name: &str) -> &'a str {
    let owner = rust.split("impl P {").nth(1).expect("actual SOURCE P");
    let method = owner.split(&format!("pub fn {name}(")).nth(1).expect("actual SOURCE method");
    &method[..method.find("\n    }").expect("SOURCE method end")]
}

#[test]
fn certified_prefixed_optional_slot_keeps_exact_completion_metadata() {
    let ctx = generic_return_carrier_contracts::prepared(ALLOCATION);
    let owner = ctx.program.types.iter().find(|ty| ty.name == "P").unwrap();
    let method = ctx.current_method_decl.unwrap();
    let signature = ctx.signatures.required_method_signature(owner, method);
    let mut target = signature.locals().iter().find(|local| local.name() == "value")
        .expect("actual try/finally local").shape().clone();
    // This is an isolated metadata contract, not the public planner's local
    // nullability decision. The public translation below exercises that plan.
    target.java_ty = crate::types::nullable_java_type(target.java_ty);
    let env = shape_env_for_method(owner, method, signature, ctx.signatures);
    let tail = RustExpr::shaped_as(RustExprShape::SlotAdapted, Some(target.clone()),
        RustExpr::Var("completed_optional_original_header".into()));
    let initialized = completed_new_initialization_block(
        RustExpr::Try(Box::new(function_call_projection(RustExpr::path(["Cell", "__java_class_init"]), vec![]))), tail);
    assert_eq!(initialized.recorded_slot_shape(), Some(&target));
    assert!(crate::coercion::expr_is_result_propagated(&initialized));
    let fresh = Expr::New { origin: Default::default(), ty: crate::parser::parse_type("Cell"),
        args: vec![Expr::Literal(Literal::Int(8))], qualifier: None, body: None,
        infer_type_arguments: false, resolved: None };
    let kept = wrap_optional_assignment_value_if_needed(&fresh, &env,
        Slot::Assignment(target.clone()), initialized.clone(), ctx);
    assert_eq!(kept, initialized, "the exact completed target, allocation domain and initialization prefix survive");
    let mut other = target.clone(); other.nominal_java_ty = Some(crate::parser::parse_type("foreign.Cell"));
    let mismatched = RustExpr::shaped_as(RustExprShape::ResultPropagated, Some(other),
        RustExpr::Var("different_nominal_value".into()));
    let adapted = wrap_optional_assignment_value_if_needed(&fresh, &env,
        Slot::Assignment(target), mismatched.clone(), ctx);
    assert_ne!(adapted, mismatched, "completion cannot cross a different nominal slot");
}

#[test]
fn public_initialized_assignment_inside_finally_has_one_allocation_and_null_shell() {
    let translated = crate::translate_source(ALLOCATION);
    assert!(!translated.diagnostics.has_errors(), "{:?}", translated.diagnostics);
    let method = source_method(&translated.rust, "run");
    assert_eq!(method.matches("Cell::__java_class_init()").count(), 1, "{method}");
    assert_eq!(method.matches("Cell::new(").count(), 1, "{method}");
    assert_eq!(method.matches("std::sync::Arc::new(").count(), 1, "one fresh source payload allocation: {method}");
    assert!(!method.contains("compile_error!"), "{method}");
}

const NULLABLE_PRODUCER: &str = r#"
interface Producer<T,E extends Throwable> { T apply(String text) throws E; }
class Holder {
    static int ready = start();
    static int start() { return 1; }
    Producer<String,RuntimeException> get() { if (ready == 0) throw new IllegalArgumentException(); return null; }
}
class P { static Producer<String,RuntimeException> run() { return new Holder().get(); } }
"#;

#[test]
fn nullable_source_header_recovery_keeps_its_owned_nullcheck_completion() {
    let base = generic_return_carrier_contracts::prepared(NULLABLE_PRODUCER);
    let ctx = LowerCtx { result_propagation_mode: ResultPropagationMode::Propagate, ..base };
    let owner = ctx.program.types.iter().find(|ty| ty.name == "P").unwrap();
    let method = ctx.current_method_decl.unwrap();
    let signature = ctx.signatures.required_method_signature(owner, method);
    let mut required = signature.return_shape().unwrap().clone();
    required.java_ty = crate::types::without_nullable(&required.java_ty).clone();
    let env = shape_env_for_method(owner, method, signature, ctx.signatures);
    let Stmt::Return(Some(expr)) = &method.body.as_ref().unwrap().statements[0] else { panic!("selected SOURCE call"); };
    let recovered = lower_nullable_trait_object_for_owned_slot(expr, &env,
        &Slot::Assignment(required.clone()), ctx, &ExprRefinements::default())
        .expect("actual nullable SOURCE trait header recovery");
    assert_eq!(recovered.recorded_shape(), Some(RustExprShape::OwnedRecovery));
    assert_eq!(recovered.recorded_slot_shape(), Some(&required));
    assert!(crate::coercion::expr_is_result_propagated(&recovered), "producer owns call/null completion independently of owning-header recovery");
    let propagated = apply_result_propagation_policy_from_ctx(recovered.clone(), expr, &env, ctx);
    assert_eq!(propagated, recovered, "outer call effect cannot add another Result around the cloned header");
    let rust = emit::emit_expr(&propagated);
    assert_eq!(rust.matches("clone_box()").count(), 1, "{rust}");
    assert!(!rust.contains("clone_box()?") && !rust.contains("compile_error!"), "{rust}");
}

#[test]
fn public_new_receiver_nullable_sam_assignment_has_no_result_on_cloned_header() {
    let source = r#"
interface Producer<T,E extends Throwable> {
    Producer<String,RuntimeException> DEFAULT = text -> text;
    T apply(String text) throws E;
}
class Holder {
    static int ready = start();
    static int start() { return 1; }
    Producer<String,RuntimeException> get() { if (ready == 0) throw new IllegalArgumentException(); return null; }
}
class P {
    static String run() {
        Producer<String,RuntimeException> converter = Producer.DEFAULT;
        converter = new Holder().get();
        return converter.apply("text");
    }
}
"#;
    let translated = crate::translate_source(source);
    assert!(!translated.diagnostics.has_errors(), "{:?}", translated.diagnostics);
    let method = source_method(&translated.rust, "run");
    assert_eq!(method.matches("Holder::__java_class_init()").count(), 1, "{method}");
    assert_eq!(method.matches(".get()").count(), 1, "{method}");
    assert!(method.contains(".get()?"), "selected call has its own completed Result ABI: {method}");
    assert!(method.contains("clone_box()") && !method.contains("clone_box()?")
        && !method.contains("compile_error!"), "{method}");
}


#[test]
fn optional_construction_producers_publish_target_and_independent_completion() {
    let actual = RustSlotShape::for_storage(JavaType::String);
    let mut target = actual.clone();
    target.java_ty = crate::types::nullable_java_type(target.java_ty);
    target.nominal_java_ty = Some(JavaType::String);
    for completion in [RustExprShape::ResultPropagated, RustExprShape::ResultPanicRecovered] {
        let construction = crate::conversion_plan::optional_slot_construction_plan_for_actual(
            &actual, &target, &FactSet::default());
        let value = RustExpr::shaped(completion, RustExpr::Var("completed_string".into()));
        for produced in [
            crate::conversion_lowering::construct_optional_value_for_target(value.clone(), construction.clone()),
            crate::conversion_lowering::construct_preconverted_optional_value_for_target(value, construction),
        ] {
            assert_eq!(produced.recorded_shape(), Some(RustExprShape::OptionalConstructed));
            assert_eq!(produced.recorded_slot_shape(), Some(&target),
                "the producer publishes the entire original target, not its required element");
            let completed = match completion {
                RustExprShape::ResultPropagated => crate::coercion::expr_is_result_propagated(&produced),
                _ => crate::coercion::rust_expr_is_result_panic_recovered(&produced),
            };
            assert!(completed, "optional construction preserves input completion independently of target metadata");
            let prefixed = completed_new_initialization_block(
                function_call_projection(RustExpr::path(["ensure_initialized"]), vec![]), produced);
            assert_eq!(prefixed.recorded_slot_shape(), Some(&target),
                "the value-preserving initialization prefix retains the producer's target");
        }
    }
}


#[test]
fn selected_source_birth_publishes_completed_nullable_target_before_initialization_prefix() {
    let source = r#"
class Cell { static int ready = start(); static int start() { return 1; } Cell(int value) {} }
class P { static Cell run() { return new Cell(8); } }
"#;
    let ctx = generic_return_carrier_contracts::prepared(source);
    let owner = ctx.program.types.iter().find(|ty| ty.name == "P").unwrap();
    let method = ctx.current_method_decl.unwrap();
    let signature = ctx.signatures.required_method_signature(owner, method);
    let mut target = signature.return_shape().unwrap().clone();
    // Ask the genuine selected SOURCE-constructor producer for a nullable
    // destination. Public local planning is covered separately by ALLOCATION.
    target.java_ty = crate::types::nullable_java_type(target.java_ty);
    let env = shape_env_for_method(owner, method, signature, ctx.signatures);
    let Stmt::Return(Some(expr)) = &method.body.as_ref().unwrap().statements[0]
        else { panic!("actual selected SOURCE new expression"); };
    assert!(crate::call_plan::new_expression_has_source_constructor_proof(expr));
    let produced = lower_source_constructor_expr_for_concrete_slot(expr, &env,
        &Slot::Assignment(target.clone()), ctx).expect("selected SOURCE constructor slot producer");
    assert_eq!(produced.recorded_shape(), Some(RustExprShape::SlotAdapted));
    assert_eq!(produced.recorded_slot_shape(), Some(&target),
        "the actual SOURCE-birth producer publishes its completed destination");
    let prefixed = completed_new_initialization_block(
        function_call_projection(RustExpr::path(["Cell", "__java_class_init"]), vec![]), produced);
    assert_eq!(prefixed.recorded_slot_shape(), Some(&target));
    let consumed = wrap_optional_assignment_value_if_needed(expr, &env,
        Slot::Assignment(target), prefixed.clone(), ctx);
    assert_eq!(consumed, prefixed, "exact producer receipt prevents duplicate allocation/null shell");
}
