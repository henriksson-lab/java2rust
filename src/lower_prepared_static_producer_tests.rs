//! Prepared-null SOURCE interface fields retain their authenticated producer header.
use super::*;


const SOURCE: &str = r#"
interface Producer<T,E extends Throwable> {
    int[] CALLS = {0};
    Producer<?,RuntimeException> DEFAULT = text -> { CALLS[0]++; return text; };
    Producer<String,RuntimeException> TEXT = Producer::echo;
    Producer<Integer,NumberFormatException> NUMBER = text -> { CALLS[0]++; return Integer.valueOf(text); };
    T apply(String text) throws E;
    private static String echo(String text) { CALLS[0]++; return text; }
    default int calls() { return CALLS[0]; }
}
class P {
    static Producer<?,? extends Throwable> run() { return Producer.NUMBER; }
    static void store() {
        java.util.Map<String,Producer<?,? extends Throwable>> registry = new java.util.HashMap<>();
        registry.put("number", Producer.NUMBER);
    }
}
"#;

#[test]
fn nullable_static_producer_getter_keeps_exact_current_header_authority() {
    let ctx = generic_return_carrier_contracts::prepared(SOURCE);
    let producer = ctx.program.types.iter().find(|ty| ty.name == "Producer").unwrap();
    let owner = ctx.program.types.iter().find(|ty| ty.name == "P").unwrap();
    let method = ctx.current_method_decl.unwrap();
    let signature = ctx.signatures.required_method_signature(owner, method);
    let target = signature.return_shape().unwrap();
    let field = producer.members.iter().find_map(|member| match member {
        Member::Field(field) if field.name == "NUMBER" => Some(field), _ => None,
    }).unwrap();
    let actual = ctx.signatures.required_declared_field_shape(producer, field);
    assert!(actual.optional_element_type().is_some(), "Java preparation must preserve a physical null field: {actual:?}");
    assert!(ctx.source_emission.contains_declaration(producer), "selected SOURCE declaration is emitted");
    assert_eq!(ctx.representations.current_source_owner_in_program(
        &producer.name, ctx.facts, ctx.support_local_type_program), Some(producer.name.as_str()));
    assert!(ctx.representations.source_producer_declaration(producer,
        ctx.support_local_type_program, ctx.facts).is_some(),
        "canonical field initializers and synthesized clinit must not stale the captured SOURCE declaration");
    let target_recipe = current_source_producer_header_recipe_for_slot(target, ctx)
        .expect("wildcard target retains exact original SOURCE/SAM and final signature authority");
    let actual_recipe = current_source_producer_header_recipe_for_slot(&actual, ctx)
        .unwrap_or_else(|| panic!("prepared-null actual field must retain the selected physical producer recipe: {actual:?}"));
    assert_eq!(actual_recipe.declaration.original_owner(), target_recipe.declaration.original_owner());
    assert_eq!(actual_recipe.header.owned_rust_type, target_recipe.header.owned_rust_type);
    let env = shape_env_for_method(owner, method, signature, ctx.signatures);
    let Stmt::Return(Some(Expr::FieldAccess(receiver, name, origin))) = &method.body.as_ref().unwrap().statements[0]
        else { panic!("exact cross-owner static field read"); };
    let lowered = lower_static_storage_field_access_for_slot(receiver, name, &env,
        &Slot::Return(target.clone()), ctx).expect("selected SOURCE static accessor");
    let rust = emit::emit_expr(&lowered);
    assert_eq!(rust.matches("__static_NUMBER()").count(), 1, "one original field read: {rust}");
    assert!(rust.contains(".as_ref().map(") && rust.contains("std::clone::Clone>::clone"),
        "copy only the retained optional owning header: {rust}");
    assert!(!rust.contains("compile_error!") && !rust.contains("Box::new")
        && !rust.contains("try_downcast") && !rust.contains(".apply("), "{rust}");
    let expr = Expr::FieldAccess(receiver.clone(), name.clone(), origin.clone());
    for value in [
        lower_argument_for_explicit_slot(&expr, &env, Slot::Argument(target.clone()), ctx),
        lower_map_insert_args(std::slice::from_ref(&expr), &env,
            ArgumentLoweringPlan::Shaped(vec![target.clone()]), ctx).remove(0),
    ] {
        let text = emit::emit_expr(&value);
        assert_eq!(text.matches("__static_NUMBER()").count(), 1, "{text}");
        assert!(text.contains(".as_ref().map(") && text.contains("std::clone::Clone>::clone")
            && !text.contains("compile_error!") && !text.contains("Some("),
            "argument entry points preserve the original optional header once: {text}");
    }

}

#[test]
fn prepared_nullable_interface_field_map_argument_copies_original_header() {
    let translated = crate::translate_source(SOURCE);
    assert!(!translated.diagnostics.has_errors(), "{:?}", translated.diagnostics);
    let owner = translated.rust.split("impl P {").nth(1).expect("actual SOURCE owner");
    let method = owner.split("pub fn store(").nth(1).expect("actual SOURCE store");
    let method = &method[..method.find("\n    }").expect("SOURCE method end")];
    assert_eq!(method.matches("__static_NUMBER()").count(), 1, "{method}");
    assert!(method.contains("std::clone::Clone>::clone"), "copy the same authenticated header: {method}");
    assert!(!method.contains("compile_error!") && !method.contains("try_downcast")
        && !method.contains("Box::new") && !method.contains(".apply("), "{method}");
}

#[test]
fn real_map_argument_plan_preserves_representation_owned_producer_child_view() {
    let source = SOURCE.replace("static Producer<?,? extends Throwable> run()",
        "static Producer<?,? extends Throwable> read()")
        .replace("static void store()", "static void run()");
    let ctx = generic_return_carrier_contracts::prepared(&source);
    let owner = ctx.program.types.iter().find(|ty| ty.name == "P").unwrap();
    let method = ctx.current_method_decl.unwrap();
    let signature = ctx.signatures.required_method_signature(owner, method);
    let ctx = LowerCtx { current_method: Some(&method.name), current_receiver: Some(signature.receiver()),
        current_local_shapes: signature.locals(), ..ctx };
    let mut env = shape_env_for_method(owner, method, signature, ctx.signatures);
    let mut selected = 0;
    for statement in &method.body.as_ref().unwrap().statements {
        learn_stmt_shapes(statement, &mut env, ctx.current_local_shapes, ctx.signatures);
        let Stmt::Expr(Expr::Call { receiver: Some(receiver), name, args, resolved, .. }) = statement else { continue; };
        if name != "put" { continue; }
        selected += 1;
        let ctx = LowerCtx { current_stmt: Some(statement), ..ctx };
        let CallExprPlan::Target(target) = plan_call_expr_with_lower_context(
            Some(receiver), name, args, resolved.as_ref(), ctx, &env)
            else { panic!("actual native Map.put"); };
        let ArgumentLoweringPlan::Shaped(shapes) = native_collection_argument_plan_for_target(
            &target, Some(receiver), args, &env, ctx).expect("actual stored child plan")
            else { panic!("shaped collection arguments"); };
        let child = &shapes[1];
        assert_eq!(child.view, ViewShape::DynTraitView, "actual map child view: {child:?}");
        assert!(current_source_producer_header_recipe_for_slot(child, ctx).is_some(),
            "real child plan retains current SOURCE producer authority");
        let mut pending = child.clone();
        pending.view = ViewShape::Native;
        let projected = native_collection_argument_shape_with_representations(pending.clone(), ctx);
        assert_eq!(projected, *child, "storage projector restores only the representation-owned view");
        let unproved = crate::shape_projection::native_collection_storage_value_shape(
            pending.clone(), ctx.facts, &crate::representation::RepresentationPlan::default());
        assert_eq!(unproved.view, ViewShape::Native,
            "a facts-only same-named trait cannot acquire the prepared SOURCE view");
        pending.view = ViewShape::Str;
        assert_eq!(native_collection_argument_shape_with_representations(pending, ctx).view,
            ViewShape::Str, "an explicit/custom view is never replaced");
        let values = lower_map_insert_args(args, &env, ArgumentLoweringPlan::Shaped(shapes), ctx);
        let rust = emit::emit_expr(&values[1]);
        assert_eq!(rust.matches("__static_NUMBER()").count(), 1, "{rust}");
        assert!(rust.contains("std::clone::Clone>::clone") && !rust.contains("compile_error!"), "{rust}");
    }
    assert_eq!(selected, 1, "the actual local-map insertion was exercised");
}
