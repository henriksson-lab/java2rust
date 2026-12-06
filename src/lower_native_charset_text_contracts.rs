//! Actual original-selected SOURCE Charset calls. Native execution is checked
//! separately; these tests inspect selection, physical completion and refusals.
use super::*;
use super::super::native_path_original_contracts::{prepared_batch_method, prepared_original_batch, PreparedOriginalBatch};

const SOURCE: &str = r#"import java.nio.charset.*;
    class Known extends Charset {
        Known(String name) { super(name, null); }
        public boolean contains(Charset other) { throw new IllegalStateException("unused"); }
        public CharsetEncoder newEncoder() { throw new IllegalStateException("unused"); }
        public CharsetDecoder newDecoder() { throw new IllegalStateException("unused"); }
        String implicit() { return name(); }
        String explicitThis() { return this.name(); }
        String special() { return super.toString(); }
        public String to_string() { return "distinct"; }
    }
class P {
    static int evaluations;
    static String name(Known value) { return value.name(); }
    static String text(Known value) { return value.toString(); }
    static String another(Known value) { return value.name(); }
    static String ordinary(Known value) { return value.to_string(); }
    static String builtin(Charset value) { return value.name(); }
    static Known read(Known value) throws Exception {
        evaluations++;
        if (evaluations < 0) throw new Exception("sentinel");
        if (value == null) return null;
        return value;
    }
    static String checked(Known value) throws Exception { return read(value).name(); }
    static boolean same(Known left, Known right) { return left == right; }
}"#;

fn returned<'a>(method: &'a MethodDecl) -> &'a Expr {
    let Stmt::Return(Some(expr)) = &method.body.as_ref().unwrap().statements[0] else {
        panic!("actual original return expression")
    };
    expr
}

fn emitted(batch: &'static PreparedOriginalBatch, owner: &str, name: &str) -> String {
    let (ctx, env, method) = prepared_batch_method(batch, owner, name);
    let expr = returned(method);
    let result = lower(expr, &env, ctx, &ExprRefinements::default())
        .unwrap_or_else(|| panic!("original SOURCE Charset call must select: {expr:#?}"));
    assert_eq!(result.1, value_shape(JavaType::String));
    assert_eq!(shape(expr, &env, ctx), Some(result.1));
    emit::emit_expr(&result.0)
}

#[test]
fn original_source_charset_final_accessors_project_retained_name_header() {
    let batch = prepared_original_batch(vec![("P.java", SOURCE)]);
    for (owner, name) in [("P", "name"), ("P", "text"), ("Known", "implicit"),
        ("Known", "explicit_this"), ("Known", "special")]
    {
        let text = emitted(batch, owner, name);
        assert!(text.contains(".__java_super.name()"), "stored-header native projection: {text}");
        assert_eq!(text.matches(".__java_super.name()").count(), 1, "one accessor operation: {text}");
        assert!(!text.contains("compile_error!"), "{text}");
        for forbidden in ["JavaString::fresh", "JavaString::from_units", "JavaString::from_payload", "java_codec_name", "java_default_object_string_result"] {
            assert!(!text.contains(forbidden), "header-preserving accessor cannot rebuild text: {text}");
        }
    }
    for name in ["ordinary", "builtin"] {
        let (ctx, env, method) = prepared_batch_method(batch, "P", name);
        assert!(lower(returned(method), &env, ctx, &ExprRefinements::default()).is_none(),
            "unrelated Java to_string and builtin Charset use their own paths");
        assert!(shape(returned(method), &env, ctx).is_none());
    }
}

#[test]
fn original_source_charset_accessor_completes_fallible_receiver_once_before_null_check() {
    let batch = prepared_original_batch(vec![("P.java", SOURCE)]);
    let (ctx, env, method) = prepared_batch_method(batch, "P", "checked");
    let Expr::Call { receiver: Some(receiver), .. } = returned(method) else { unreachable!() };
    assert!(physical_call_value_shape(receiver, &env, ctx).optional_element_type().is_some(),
        "exercise an actually nullable producer ABI, not a required reference specialization");
    let text = emitted(batch, "P", "checked");
    assert_eq!(text.matches("P::read(").count(), 1, "effectful receiver is emitted once: {text}");
    assert_eq!(text.matches("ok_or_else").count(), 1, "null conversion follows producer completion: {text}");
    assert!(text.find("P::read(").unwrap() < text.find("ok_or_else").unwrap(), "{text}");
    assert!(text.find("ok_or_else").unwrap() < text.find(".__java_super.name()").unwrap(), "{text}");
    assert!(!text.contains("??"), "fallible producer is completed exactly once: {text}");
    assert!(!text.contains("compile_error!"), "{text}");
}

#[test]
fn source_charset_accessor_rejects_changed_body_emitting_frame_and_backend() {
    let batch = prepared_original_batch(vec![("P.java", SOURCE)]);
    let (ctx, env, method) = prepared_batch_method(batch, "P", "name");
    let expr = returned(method);
    let (_, _, other) = prepared_batch_method(batch, "P", "another");
    let wrong = LowerCtx { current_method_decl: Some(other), current_method: Some(&other.name), ..ctx };
    let text = emit::emit_expr(&lower(expr, &env, wrong, &ExprRefinements::default()).unwrap().0);
    assert!(text.contains("different emitting executable"), "a genuine saved site cannot donate another frame: {text}");
    let mut changed = expr.clone();
    let Expr::Call { args, .. } = &mut changed else { unreachable!() };
    args.push(Expr::Literal(Literal::Null));
    let text = emit::emit_expr(&lower(&changed, &env, ctx, &ExprRefinements::default()).unwrap().0);
    assert!(text.contains("compile_error!"), "an unchanged original site is not current-body authority: {text}");
    let mut changed = expr.clone();
    let Expr::Call { receiver: Some(receiver), .. } = &mut changed else { unreachable!() };
    let original_receiver = receiver.as_ref().clone();
    // Same expression type and immutable origin, but the actual body operand
    // differs. This must reach the current-body gate rather than a spelling
    // or descriptor-only acceptance path.
    *receiver = Box::new(Expr::Ternary { origin: Default::default(),
        condition: Box::new(Expr::Literal(Literal::Bool(true))),
        then_expr: Box::new(original_receiver.clone()), else_expr: Box::new(original_receiver),
    });
    let text = emit::emit_expr(&lower(&changed, &env, ctx, &ExprRefinements::default()).unwrap().0);
    assert!(text.contains("authenticated current body"), "{text}");
    let mut facts = ctx.facts.clone();
    let mut replaced = facts.external_api_effect_facts.iter()
        .find(|row| row.receiver_type.as_deref() == Some("java.nio.charset.Charset") && row.method_name == "name")
        .expect("actual native name operation").clone();
    replaced.provenance = crate::facts::FactProvenance::UserOverride;
    facts.external_api_effect_facts.push(replaced);
    let replaced = LowerCtx { facts: &facts, ..ctx };
    let text = emit::emit_expr(&lower(expr, &env, replaced, &ExprRefinements::default()).unwrap().0);
    assert!(text.contains("current default java.nio.charset.Charset.name operation"), "{text}");
    let Expr::Call { receiver: Some(receiver), .. } = expr else { unreachable!() };
    let actual = physical_call_value_shape(receiver, &env, ctx);
    let source = find_context_type_decl_by_erased_name(ctx,
        concrete_java_type_name(crate::types::without_nullable(&actual.java_ty)).unwrap()).unwrap();
    assert!(selected(source, replaced), "recognized physical base stays diagnostic after replacement");
    assert!(emit::emit_expr(&inherited_expr(source, replaced).unwrap()).contains("compile_error!"));
    let mut changed_owner = source.clone();
    changed_owner.extends = Some("java.lang.Object".into());
    assert!(selected(&changed_owner, ctx), "stale signature remains recognized");
    assert!(emit::emit_expr(&inherited_expr(&changed_owner, ctx).unwrap()).contains("compile_error!"));
    let mut changed_body = source.clone();
    let method = changed_body.members.iter_mut().find_map(|member| match member {
        Member::Method(method) if method.name == "to_string" => Some(method),
        _ => None,
    }).unwrap();
    method.body.as_mut().unwrap().statements[0] = Stmt::Return(Some(Expr::Literal(Literal::String("edited".into()))));
    assert_eq!(changed_body.extends, source.extends, "retain the genuine hierarchy header");
    let text = emit::emit_expr(&inherited_expr(&changed_body, ctx).unwrap());
    assert!(text.contains("declaration differs from its authenticated current body"),
        "an original header/layout cannot certify edited SOURCE member bodies: {text}");
}

#[test]
fn source_charset_text_does_not_publish_default_object_equals_or_hash() {
    let batch = prepared_original_batch(vec![("P.java", SOURCE)]);
    let (ctx, env, method) = prepared_batch_method(batch, "P", "name");
    let Expr::Call { receiver: Some(receiver), .. } = returned(method) else { unreachable!() };
    let actual = physical_call_value_shape(receiver, &env, ctx);
    let source = find_context_type_decl_by_erased_name(ctx,
        concrete_java_type_name(crate::types::without_nullable(&actual.java_ty)).unwrap()).unwrap();
    assert!(selected(source, ctx));
    let fragments = crate::runtime_support::FragmentBuilder::new(ctx.runtime_frame);
    let display = source_java_display_impl_item_for_type(source, ctx, &fragments)
        .expect("certified owning SOURCE text protocol");
    assert!(display.contains(".__java_super.name()"), "{display}");
    assert!(!display.contains("JavaHashCode::java_hash_code_result") && !display.contains("format!"),
        "inherited Charset text cannot become Object identity text: {display}");
    assert!(source_java_hash_impl_item_for_type(source, ctx, &fragments).is_none(),
        "Charset.hashCode is inherited content hash, never Object allocation hash");
    assert!(source_java_object_equals_impl_item_for_type(source, ctx, None, false, &fragments).is_none(),
        "Charset.equals is inherited name comparison, never Object allocation equality");
    assert!(source_java_map_key_impl_item_for_type(source, ctx, &fragments).is_none());
    assert!(!source_java_canonical_equals_factory_eligible(source, ctx));
    let (ctx, _, method) = prepared_batch_method(batch, "P", "same");
    let owner = find_context_type_decl_by_erased_name(ctx, ctx.current_type.unwrap()).unwrap();
    let function = lower_method(ctx.program, owner, method, ctx);
    let text = emit::emit_file(&RustFile { items: vec![RustItem::Function(function)] });
    assert!(text.contains("java_reference_equals("), "Java == retains reference identity: {text}");
    assert!(!text.contains("compile_error!"), "{text}");
}

#[test]
fn source_charset_erased_text_registries_use_checked_unshared_header_projection() {
    let source = r#"import java.nio.charset.*;
class U extends Charset {
    U(String name) { super(name, null); }
    String to_string() { return "unrelated"; }
    public boolean contains(Charset other) { throw new IllegalStateException("unused"); }
    public CharsetEncoder newEncoder() { throw new IllegalStateException("unused"); }
    public CharsetDecoder newDecoder() { throw new IllegalStateException("unused"); }
}
class P { static String run() { U value = new U("x-probe"); return value.name(); } }
"#;
    let batch = prepared_original_batch(vec![("P.java", source)]);
    let (ctx, _, _) = prepared_batch_method(batch, "P", "run");
    let source = find_context_type_decl_by_erased_name(ctx, "U").unwrap();
    assert!(ctx.facts.native_charset_base_layouts.lookup(source, ctx.facts).is_some());
    assert!(!source_shared_storage_placement(&source.name, ctx).shared(),
        "this regression must exercise an unshared payload, not the existing shared text branch");
    let item = crate::stdlib::java_erased_object_runtime_support_item_with_source_programs_facts_and_representations(
        &[ctx.program], &[ctx.program], ctx.facts, Some(ctx.representations), true,
    );
    let text = emit::emit_file(&RustFile { items: vec![item] });
    let checked = "if let Some(value) = value.downcast_ref::<U>() { return Some((JavaArraysDeepToStringElement::java_object_display_result(value)).into_java_erased_object_string_result()); }";
    let display = "if let Some(value) = value.downcast_ref::<U>() { return java_erased_display_unwrap(JavaArraysDeepToStringElement::java_object_display_result(value)); }";
    assert!(text.contains(checked), "checked Object text requests the actual header-preserving companion");
    assert!(text.contains(display), "display text uses that same executable companion");
    assert!(!text.contains("ordinary Java to_string collides with borrowed Rust display"),
        "a certified inherited Charset accessor is independent of the ordinary method name");
    assert!(!text.contains("value.downcast_ref::<U>() { return Some((std::string::ToString::to_string(value))"),
        "scalar Rust formatting must not reconstruct the original Java String header");
}

#[test]
fn source_charset_facade_discovery_does_not_invent_native_text_stubs() {
    let source = r#"import java.nio.charset.*;
class Known extends Charset {
    Known(String name) { super(name, null); }
    public boolean contains(Charset other) { throw new IllegalStateException("unused"); }
    public CharsetEncoder newEncoder() { throw new IllegalStateException("unused"); }
    public CharsetDecoder newDecoder() { throw new IllegalStateException("unused"); }
}
class P {
    static String name(Known value) { return value.name(); }
    static String text(Known value) { return value.toString(); }
}
"#;
    let batch = prepared_original_batch(vec![("P.java", source)]);
    let (ctx, _, _) = prepared_batch_method(batch, "P", "name");
    let known = find_context_type_decl_by_erased_name(ctx, "Known").unwrap();
    assert!(ctx.facts.native_charset_base_layouts.lookup(known, ctx.facts).is_some());
    assert!(!known.members.iter().any(|member| matches!(member,
        Member::Method(method) if matches!(method.name.as_str(), "name" | "toString" | "to_string"))),
        "no SOURCE declaration may accidentally suppress the native placeholder in this regression");
    let inputs = crate::stdlib::ExternalFacadeInvariantInputs::new(ctx.facts);
    let facade = crate::stdlib::external_api_facade_support_items_with_semantic_plans(
        ctx.program, ctx.facts, ctx.support_local_type_program, ctx.source_summary_type_program,
        true, ctx.representations, None, ctx.source_emission, &inputs, &[],
    );
    let text = emit::emit_file(&RustFile { items: facade.items });
    for placeholder in ["Charset.name is not modelled", "Charset.toString is not modelled"] {
        assert!(!text.contains(placeholder),
            "certified native text cannot acquire an invented inherited facade body: {placeholder}");
    }
    // Test the actual native fallback supplier too: excluding the facade is
    // not permission to erase a declaration or leave the text operation absent.
    let inherited = emit::emit_expr(&inherited_expr(known, ctx).unwrap());
    assert!(inherited.contains(".__java_super.name()"), "{inherited}");
    assert!(!inherited.contains("compile_error!"), "{inherited}");
}
