use super::*;
fn selected(source: &str) -> (LowerCtx<'static>, Expr, ShapeEnv) {
    let ctx = source_throwable::contracts::prepared(source);
    let owner = ctx.program.types.iter().find(|ty| ty.name == "P").unwrap();
    let method = ctx.current_method_decl.unwrap();
    let env = shape_env_for_method(owner, method, ctx.signatures.required_method_signature(owner, method), ctx.signatures);
    let Stmt::Return(Some(expr)) = &method.body.as_ref().unwrap().statements[0] else { panic!("return"); };
    (ctx, expr.clone(), env)
}
#[test]
fn native_cast_checks_dynamic_class_and_preserves_actual_nullable_header() {
    let (ctx, expr, env) = selected("class P{static java.text.ParseException run(Throwable value){return (java.text.ParseException)value;}}");
    let (value, actual) = native_throwable_cast::lower(&expr, &env, ctx, &ExprRefinements::default()).expect("native cast");
    let text = emit::emit_expr(&value);
    assert!(text.contains("is_instance(&[\"java.text.ParseException\"]") , "{text}");
    assert!(!text.contains("default()") && !text.contains("downcast"), "{text}");
    assert!(text.contains("ClassCastException"), "{text}");
    let header = emit::emit_type(&rust_type_for_slot_with_facts_and_representations(&actual,ctx.facts,ctx.representations));
    assert!(matches!(header.as_str(), "JavaException" | "Option<JavaException>"), "{header}");
}
#[test]
fn native_cast_rejects_source_shadow_generic_target_and_non_throwable_source() {
    for source in [
        "class ParseException extends Exception{} class P{static ParseException run(Throwable value){return (ParseException)value;}}",
        "class P{static <Throwable> Throwable run(Exception value){return (Throwable)value;}}",
        "class P{static Exception run(Object value){return (Exception)value;}}",
    ] {
        let (ctx,expr,env)=selected(source);
        assert!(native_throwable_cast::lower(&expr,&env,ctx,&ExprRefinements::default()).is_none(), "{source}");
    }
}
#[test]
fn native_cause_cast_keeps_null_until_receiver_dereference() {
    let (ctx,expr,env)=selected("class P{static java.text.ParseException run(Exception value){return (java.text.ParseException)value.getCause();}}");
    let (value,actual)=native_throwable_cast::lower(&expr,&env,ctx,&ExprRefinements::default()).unwrap();
    assert!(actual.optional_element_type().is_some());
    let text=emit::emit_expr(&value);
    assert!(text.contains(".map(") && text.contains(".transpose()"), "{text}");
    assert!(!text.contains("Java null receiver"),"{text}");
}
