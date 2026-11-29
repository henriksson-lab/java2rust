use super::*;

const SOURCE: &str = r#"
package probe;
class P {
    interface Action { void run() throws Exception; }
    static void sink(java.lang.String value) throws Exception {
        if (value != null && value.length() == 0) throw new Exception("empty");
    }
    static java.lang.String checked() throws Exception { return null; }
    static int nullable() throws Exception {
        java.lang.String missing = checked();
        Action action = () -> sink(missing);
        action.run();
        action.run();
        return missing == null ? 0 : 1;
    }
    static int run() throws Exception {
        java.lang.String missing = new java.lang.String("retained");
        Action action = () -> sink(missing);
        action.run();
        action.run();
        return missing.length();
    }
}
"#;

#[test]
fn attributed_string_capture_retains_the_callers_header_before_move() {
    let batch = native_path_original_contracts::prepared_original_batch(vec![("probe/P.java", SOURCE)]);
    let (ctx, mut env, method) = native_path_original_contracts::prepared_batch_method(batch, "probe.P", "run");
    crate::expr_shape::learn_stmt_shapes_with_context(
        &method.body.as_ref().unwrap().statements[0], &mut env,
        ctx.current_local_shapes, ctx.signatures, Some(ctx.expr_shape_context()),
    );
    let actual = env.local_shape("missing").unwrap();
    assert!(env.binding_id("missing").is_some(), "original local binding");
    assert!(native_string_callback_capture_reference(actual, ctx), "{actual:?}");
    let owner = find_context_type_decl_by_erased_name(ctx, "probe.P").unwrap();
    let text = emit::emit_file(&RustFile { items: vec![RustItem::Function(lower_method(ctx.program, owner, method, ctx))] });
    let closure = text.find("move ||").expect("actual escaping SOURCE Action");
    let retained = text[..closure].rfind("let missing = std::clone::Clone::clone(&missing)");
    assert!(retained.is_some(), "the caller reuses missing after the callback, so its header must be retained before capture: {text}");
    assert!(text[closure..].contains("let mut missing = std::clone::Clone::clone(&missing)"), "each invocation retains the reusable callback's header: {text}");
}

#[test]
fn nullable_checked_string_capture_completes_once_and_retains_null() {
    let batch = native_path_original_contracts::prepared_original_batch(vec![("probe/P.java", SOURCE)]);
    let (ctx, _, method) = native_path_original_contracts::prepared_batch_method(batch, "probe.P", "nullable");
    let owner = find_context_type_decl_by_erased_name(ctx, "probe.P").unwrap();
    let text = emit::emit_file(&RustFile { items: vec![RustItem::Function(lower_method(ctx.program, owner, method, ctx))] });
    assert_eq!(text.matches("::checked(").count(), 1, "{text}");
    let closure = text.find("move ||").expect("escaping SOURCE Action");
    assert!(text[..closure].contains("let missing = std::clone::Clone::clone(&missing)"), "{text}");
    assert!(!text.contains("NullPointerException") && !text.contains("JavaString::fresh"), "capture never dereferences null or recreates a String: {text}");
}

#[test]
fn string_capture_requires_the_default_nominal_owner_and_actual_header() {
    let batch = native_path_original_contracts::prepared_original_batch(vec![("probe/P.java", SOURCE)]);
    let (ctx, mut env, method) = native_path_original_contracts::prepared_batch_method(batch, "probe.P", "run");
    crate::expr_shape::learn_stmt_shapes_with_context(
        &method.body.as_ref().unwrap().statements[0], &mut env,
        ctx.current_local_shapes, ctx.signatures, Some(ctx.expr_shape_context()),
    );
    let base = env.local_shape("missing").unwrap();
    assert!(native_string_callback_capture_reference(base, ctx));
    let mut wrong = base.clone();
    wrong.nominal_java_ty = Some(crate::parser::parse_hierarchy_type("foreign.String"));
    assert!(!native_string_callback_capture_reference(&wrong, ctx));
    let mut copied = base.clone();
    copied.ownership = OwnershipShape::CopyValue;
    assert!(!native_string_callback_capture_reference(&copied, ctx), "a Java reference header is not a Copy scalar");
    for provenance in [crate::facts::FactProvenance::UserOverride, crate::facts::FactProvenance::ExternalLibraryPack] {
        let mut facts = ctx.facts.clone();
        facts.external_crate_type_mapping_facts.push(crate::facts::ExternalCrateTypeMappingFact {
            type_name: "java.lang.String".into(), rust_type_name: "JavaString".into(),
            reference_identity_method: None, provenance,
        });
        assert!(!native_string_callback_capture_reference(base, LowerCtx { facts: &facts, ..ctx }), "same rendered name cannot certify {provenance:?}");
    }
}
