use super::*;
use crate::emit::emit_expr;

const SOURCE: &str = r#"
package probe;
class BorrowedStrings {
    static int calls;
    static String required(String value) throws Exception {
        calls++;
        if (value == null) throw new Exception("missing");
        return value;
    }
    static String nullable(String value) throws Exception { calls++; return value; }
    static String runRequired(String value) throws Exception { return required(value); }
    static String runNullable(String value) throws Exception { return nullable(value); }
    static String propertyRequired(String value) throws Exception { return System.getProperty("native.read.absent", required(value)); }
    static String propertyNullable(String value) throws Exception { return System.getProperty("native.read.absent", nullable(value)); }
}
"#;

fn call(method: &MethodDecl) -> &Expr {
    method.body.as_ref().unwrap().statements.iter().find_map(|stmt| match stmt {
        Stmt::Return(Some(expr)) => Some(expr),
        _ => None,
    }).expect("actual original return call")
}

#[test]
fn original_borrowed_string_call_completes_before_owned_nullable_argument_conversion() {
    let batch = native_path_original_contracts::prepared_original_batch(vec![("probe/BorrowedStrings.java", SOURCE)]);
    for method_name in ["run_required", "run_nullable"] {
        let (ctx, env, method) = native_path_original_contracts::prepared_batch_method(batch, "probe.BorrowedStrings", method_name);
        let expr = call(method);
        let actual = physical_call_value_shape(expr, &env, ctx);
        assert!(matches!(actual.ownership, OwnershipShape::SharedBorrow | OwnershipShape::MutableBorrow), "actual selected SOURCE result must be a header loan: {actual:?}");
        assert!(native_string_materialization_has_header(&actual, ctx), "{actual:?}");
        let (value, owned) = lower_borrowed_native_string_call_owner(expr, &env, ctx, &ExprRefinements::default()).expect("selected native header call");
        assert_eq!(owned.ownership, OwnershipShape::Owned);
        assert_eq!(actual.optional_element_type().is_some(), owned.optional_element_type().is_some());
        let text = emit_expr(&value);
        let callee = if method_name == "run_required" { "::required(" } else { "::nullable(" };
        assert_eq!(text.matches(callee).count(), 1, "producer evaluated once: {text}");
        assert!(!text.contains("JavaString::clone(&"), "the completed SOURCE result already lends its header: {text}");
        assert!(!text.contains("to_string") && !text.contains("JavaString::fresh"), "copy original header: {text}");
        assert_eq!(text, emit_expr(&apply_result_propagation_policy_from_ctx(value.clone(), expr, &env, ctx)), "completion must be idempotent");
        let mut target = owned.clone();
        if target.optional_element_type().is_none() { target.java_ty = crate::types::nullable_java_type(target.java_ty); }
        let argument = lower_expr_for_slot_with_refinements(expr, &env, argument_slot(target), ctx, &ExprRefinements::default());
        let argument_text = emit_expr(&argument);
        assert_eq!(argument_text.matches(callee).count(), 1, "{argument_text}");
        assert!(!argument_text.contains("JavaString::clone(&") && !argument_text.contains("??"), "{argument_text}");
        let (direct, produced) = lower_owned_native_string_reference_value(expr, &actual, &env, ctx, &ExprRefinements::default());
        assert_eq!(produced, owned);
        assert_eq!(emit_expr(&direct), text, "direct snapshot/staging uses the same completed producer");
    }
}

#[test]
fn borrowed_string_call_recovery_refuses_same_rust_backend_and_non_call_places() {
    let batch = native_path_original_contracts::prepared_original_batch(vec![("probe/BorrowedStrings.java", SOURCE)]);
    let (ctx, env, method) = native_path_original_contracts::prepared_batch_method(batch, "probe.BorrowedStrings", "run_required");
    let expr = call(method);
    assert!(lower_borrowed_native_string_call_owner(expr, &env, ctx, &ExprRefinements::default()).is_some());
    for provenance in [crate::facts::FactProvenance::UserOverride, crate::facts::FactProvenance::ExternalLibraryPack] {
        let mut facts = ctx.facts.clone();
        facts.external_crate_type_mapping_facts.push(crate::facts::ExternalCrateTypeMappingFact {
            type_name: "java.lang.String".into(), rust_type_name: "JavaString".into(),
            reference_identity_method: None, provenance,
        });
        assert!(lower_borrowed_native_string_call_owner(expr, &env, LowerCtx { facts: &facts, ..ctx }, &ExprRefinements::default()).is_none());
    }
    let place = Expr::Var("value".into(), Default::default());
    assert!(lower_borrowed_native_string_call_owner(&place, &env, ctx, &ExprRefinements::default()).is_none(), "refined local/place lowering retains its existing recipe");
}

// This goes through the actual facade argument-plan consumer. Calling
// lower_expr_for_slot on the default alone does not exercise that consumer.
#[test]
fn original_system_facade_owns_completed_borrowed_string_defaults() {
    let batch = native_path_original_contracts::prepared_original_batch(vec![("probe/BorrowedStrings.java", SOURCE)]);
    for (method_name, callee) in [("property_required", "::required("), ("property_nullable", "::nullable(")] {
        let (base, env, method) = native_path_original_contracts::prepared_batch_method(batch, "probe.BorrowedStrings", method_name);
        let mut facts = base.facts.clone();
        facts.native_process_launch_profile = Some(crate::facts::NativeProcessLaunchProfile::LinuxGnu64Utf8Classpath);
        crate::native_system_property::install_profile_abis(&mut facts);
        let index = facts.external_lookup_index();
        let ctx = LowerCtx { facts: &facts, external_index: &index, ..base };
        assert!(crate::native_system_property::selected("System", "getProperty", 2, &facts));
        let Expr::Call { args, .. } = call(method) else { panic!("actual original System call") };
        let default = &args[1];
        let actual = physical_call_value_shape(default, &env, ctx);
        assert!(matches!(actual.ownership, OwnershipShape::SharedBorrow | OwnershipShape::MutableBorrow), "test must exercise the measured SOURCE loan: {actual:?}");
        let owner = find_context_type_decl_by_erased_name(ctx, "probe.BorrowedStrings").unwrap();
        let text = emit::emit_file(&RustFile { items: vec![RustItem::Function(lower_method(ctx.program, owner, method, ctx))] });
        assert!(text.contains("java_native_system_get_property_or_default("), "must select the real native facade argument plan: {text}");
        assert_eq!(text.matches(callee).count(), 1, "default producer completes once: {text}");
        let call_at = text.find(callee).unwrap();
        if let Some(clone_at) = text[..call_at].rfind("JavaString::clone(") {
            let operand_prefix = &text[clone_at + "JavaString::clone(".len()..call_at];
            assert!(!operand_prefix.trim_start().starts_with('&'), "never borrow the SOURCE Result before its completion: {text}");
        }
        assert!(!text.contains("??") && !text.contains("to_string()"), "{text}");
        assert!(!text.contains("NullPointerException"), "nullable default transport never unboxes its result: {text}");
    }
}
