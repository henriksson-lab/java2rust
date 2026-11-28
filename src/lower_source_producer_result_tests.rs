use super::*;

fn source_method<'a>(rust: &'a str, name: &str) -> &'a str {
    let owner = rust.split("impl P {").nth(1).expect("actual SOURCE owner");
    let start = owner.find(&format!("pub fn {name}")).expect("actual SOURCE method");
    let method = &owner[start..];
    &method[..method.find("\n    }").expect("method end")]
}

#[test]
fn numeric_operands_check_the_instantiated_source_wrapper_before_promotion() {
    for (wrapper, rust_wrapper, expression) in [
        ("Integer", "JavaBoxedInteger", "producer.apply(\"value\") == 41"),
        ("Byte", "JavaBoxedByte", "producer.apply(\"value\") < 128"),
        ("Short", "JavaBoxedShort", "producer.apply(\"value\") + 1 == -32767"),
    ] {
        let source = format!(r#"
interface Producer<T,E extends Throwable> {{ T apply(java.lang.String text) throws E; }}
class P {{
    static boolean run(Producer<java.lang.{wrapper},RuntimeException> producer) {{
        return {expression};
    }}
}}"#);
        let translated = crate::translate_source(&source);
        assert!(!translated.diagnostics.has_errors(), "{:?}", translated.diagnostics);
        let method = source_method(&translated.rust, "run");
        let cast = method.find(&format!("try_downcast_clone::<{rust_wrapper}>"))
            .unwrap_or_else(|| panic!("check the original inferred wrapper: {method}"));
        let unbox = method.find("primitive_value()")
            .unwrap_or_else(|| panic!("unbox at the numeric use: {method}"));
        assert!(cast < unbox, "checkcast before unboxing/promotion: {method}");
        assert_eq!(method.matches(".apply(").count(), 1, "one original invocation: {method}");
        assert!(!method.contains("compile_error!"), "{method}");
        if wrapper != "Integer" {
            assert!(!method.contains("try_downcast_clone::<JavaBoxedInteger>"),
                "promotion must not change the checked wrapper: {method}");
        }
    }
}

#[test]
fn numeric_operand_recovery_does_not_eagerly_cast_object_uses() {
    let translated = crate::translate_source(r#"
interface Producer<T,E extends Throwable> { T apply(java.lang.String text) throws E; }
class P {
    static Object run(Producer<java.lang.Integer,RuntimeException> producer) {
        return producer.apply("value");
    }
}"#);
    assert!(!translated.diagnostics.has_errors(), "{:?}", translated.diagnostics);
    let method = source_method(&translated.rust, "run");
    assert_eq!(method.matches(".apply(").count(), 1, "{method}");
    assert!(!method.contains("try_downcast") && !method.contains("primitive_value()"),
        "Object consumption keeps the canonical reference: {method}");
}

#[test]
fn block_lambda_nullable_erasure_preserves_completed_numeric_conversion() {
    let translated = crate::translate_source(r#"
interface Producer<T,E extends Throwable> { T apply(java.lang.String text) throws E; }
class P {
    static Producer<java.lang.Integer,RuntimeException> make(int[] calls, int[] delta) {
        return text -> {
            calls[0]++;
            if (text == null) return null;
            return Integer.valueOf(text) + delta[0];
        };
    }
}"#);
    assert!(!translated.diagnostics.has_errors(), "{:?}", translated.diagnostics);
    let mut parser = tree_sitter::Parser::new();
    parser.set_language(&tree_sitter_rust::LANGUAGE.into()).unwrap();
    let tree = parser.parse(&translated.rust, None).unwrap();
    assert!(!tree.root_node().has_error(), "generated Rust must parse");
    let mut methods = Vec::new();
    let mut cursor = tree.root_node().walk();
    for item in tree.root_node().named_children(&mut cursor) {
        if item.kind() != "impl_item"
            || item.child_by_field_name("type").map(|ty| &translated.rust[ty.byte_range()]) != Some("P")
        { continue; }
        let Some(body) = item.child_by_field_name("body") else { continue; };
        let mut body_cursor = body.walk();
        for method in body.named_children(&mut body_cursor) {
            if method.kind() == "function_item"
                && method.child_by_field_name("name").map(|name| &translated.rust[name.byte_range()]) == Some("make")
            { methods.push(method); }
        }
    }
    assert_eq!(methods.len(), 1, "actual source owner's factory");
    let method = methods[0];
    let text = &translated.rust[method.byte_range()];
    assert!(text.contains("Result<Option<JavaErasedValue>, JavaException>"), "{text}");
    assert!(text.contains("Some(JavaErasedValue::from_java_boxed_integer_with_object_equals("), "{text}");
    fn has_try_on_some(node: tree_sitter::Node<'_>, rust: &str) -> bool {
        if node.kind() == "try_expression"
            && let Some(call) = node.named_child(0)
            && call.kind() == "call_expression"
            && call.child_by_field_name("function").is_some_and(|function| &rust[function.byte_range()] == "Some")
        { return true; }
        let mut cursor = node.walk();
        node.named_children(&mut cursor).any(|child| has_try_on_some(child, rust))
    }
    assert!(!has_try_on_some(method, &translated.rust),
        "nullable conversion produces a value, not another Result: {text}");
    assert_eq!(text.matches("java_integral_parse_text(").count(), 1, "original operand once: {text}");
}

#[test]
fn erased_supplier_forwarders_keep_selected_physical_result_without_reerasing_or_checking() {
    let translated = crate::translate_source(r#"
class P {
    static <T> T core(java.util.function.Supplier<T> supplier) { return supplier.get(); }
    static <T> T first(java.util.function.Supplier<T> supplier) { return core(supplier); }
    static <T> T second(java.util.function.Supplier<T> supplier) { return first(supplier); }
}"#);
    assert!(!translated.diagnostics.has_errors(), "{:?}", translated.diagnostics);
    for (name, callee) in [("first", "core"), ("second", "first")] {
        let method = source_method(&translated.rust, name);
        assert!(method.contains("JavaErasedValue"), "final physical result must stay canonical: {method}");
        assert_eq!(method.matches(&format!("P::{callee}(")).count(), 1, "selected callee invoked once: {method}");
        assert!(!method.contains("compile_error!") && !method.contains("try_downcast")
            && !method.contains("JavaErasedValue::new") && !method.contains("T: Clone"),
            "forwarding must preserve the existing result header: {method}");
    }
}

#[test]
fn ordinary_map_arguments_copy_typed_producer_header_into_wildcard_view() {
    let translated = crate::translate_source(r#"
interface Producer<T,E extends Throwable> { T apply(java.lang.String text) throws E; }
class P {
    static Producer<java.lang.String,RuntimeException> TEXT = text -> text;
    static java.util.Map<java.lang.String,Producer<?,?>> values = new java.util.HashMap<>();
    static void store() {
        values.put("direct", TEXT);
        Producer<?,?> alias = TEXT;
        values.put("alias", alias);
    }
}"#);
    assert!(!translated.diagnostics.has_errors(), "{:?}", translated.diagnostics);
    let method = source_method(&translated.rust, "store");
    assert!(method.contains("std::clone::Clone>::clone"), "ordinary arguments must copy the original owning header: {method}");
    assert!(!method.contains("compile_error!") && !method.contains("try_downcast")
        && !method.contains(".apply(") && !method.contains("Box::new"),
        "nominal wildcard adaptation must not replace/invoke the callback: {method}");
}


/// Cross-owner `Producer.TEXT` remains a FieldAccess after preparation. The
/// older same-owner TEXT regression exercises a Var and misses the selected
/// static-storage getter fast path used by TypeHandler.putDefaultMap.
#[test]
fn cross_owner_static_producer_fields_keep_headers_in_map_arguments_and_aliases() {
    let translated = crate::translate_source(r#"
interface Producer<T,E extends Throwable> {
    T apply(java.lang.String text) throws E;
    Producer<java.lang.String,RuntimeException> TEXT = text -> text;
}
class P {
    static java.util.Map<java.lang.String,Producer<?,?>> values = new java.util.HashMap<>();
    static void storeDirect() { values.put("direct", Producer.TEXT); }
    static void storeAlias() {
        Producer<?,?> alias = Producer.TEXT;
        values.put("alias", alias);
    }
}"#);
    assert!(!translated.diagnostics.has_errors(), "{:?}", translated.diagnostics);
    for name in ["store_direct", "store_alias"] {
        let method = source_method(&translated.rust, name);
        assert_eq!(method.matches("__static_TEXT()").count(), 1,
            "the original SOURCE static getter must be evaluated once: {method}");
        assert!(method.contains("std::clone::Clone>::clone"),
            "the selected owning header is copied, including the wildcard view: {method}");
        assert!(!method.contains("compile_error!") && !method.contains("try_downcast")
            && !method.contains("Box::new") && !method.contains(".apply(")
            && !method.contains("::apply("),
            "a static producer reference must not be replaced, recovered, or invoked while copied: {method}");
    }
}

#[test]
fn cross_owner_static_producer_default_and_stored_map_read_copy_original_headers() {
    let translated = crate::translate_source(r#"
interface Producer<T,E extends Throwable> {
    T apply(java.lang.String text) throws E;
    Producer<java.lang.String,RuntimeException> TEXT = text -> text;
}
class P {
    static java.util.Map<java.lang.String,Producer<?,?>> values = new java.util.HashMap<>();
    static Producer<?,?> read(java.lang.String key) {
        return values.getOrDefault(key, Producer.TEXT);
    }
}"#);
    assert!(!translated.diagnostics.has_errors(), "{:?}", translated.diagnostics);
    let method = source_method(&translated.rust, "read");
    assert_eq!(method.matches("__static_TEXT()").count(), 1,
        "Java evaluates the original default getter exactly once before lookup: {method}");
    assert!(method.contains("std::clone::Clone>::clone"),
        "both stored/default views require an authenticated owning-header copy: {method}");
    assert!(!method.contains("compile_error!") && !method.contains("try_downcast")
        && !method.contains("Box::new") && !method.contains(".apply(")
        && !method.contains("::apply("),
        "Map.getOrDefault must copy the selected original header without invoking or replacing it: {method}");
}

#[test]
fn same_header_copy_requires_current_source_emission_even_with_a_settled_signature() {
    let ctx = super::generic_return_carrier_contracts::prepared(r#"
interface Producer<T,E extends Throwable> { T apply(java.lang.String text) throws E; }
class P {
    static Producer<?,?> run(Producer<java.lang.String,RuntimeException> original) {
        return original;
    }
}"#);
    let owner = ctx.program.types.iter().find(|owner| owner.name == "P").unwrap();
    let signature = ctx.signatures.required_method_signature(owner, ctx.current_method_decl.unwrap());
    let actual = signature.params()[0].shape().clone();
    let slot = Slot::Return(signature.return_shape().unwrap().clone());
    assert!(lower_source_producer_same_header_value_for_slot(
        RustExpr::Var("original".into()), &actual, &slot, ctx,
    ).is_some(), "the genuine prepared/emitted context supplies the positive control");
    let missing = LowerCtx {
        source_emission: Box::leak(Box::new(std::sync::Arc::new(
            crate::source_emission::SourceEmissionPlan::default(),
        ))),
        ..ctx
    };
    assert!(lower_source_producer_same_header_value_for_slot(
        RustExpr::Var("original".into()), &actual, &slot, missing,
    ).is_none(), "equal Rust header spelling and settled signatures alone cannot authorize a missing SOURCE emitter");
}

#[test]
fn same_header_copy_keeps_completed_panic_recovery_and_evaluates_operand_once() {
    let ctx = super::generic_return_carrier_contracts::prepared(r#"
interface Producer<T,E extends Throwable> { T apply(java.lang.String text) throws E; }
class P {
    static Producer<java.lang.String,RuntimeException> run(Producer<java.lang.String,RuntimeException> original) {
        return original;
    }
}"#);
    let owner = ctx.program.types.iter().find(|owner| owner.name == "P").unwrap();
    let signature = ctx.signatures.required_method_signature(owner, ctx.current_method_decl.unwrap());
    let actual = signature.params()[0].shape().clone();
    let target = signature.return_shape().unwrap().clone();
    let value = RustExpr::shaped_as(RustExprShape::ResultPanicRecovered, Some(actual.clone()),
        RustExpr::Raw("completed_producer_header()".into()));
    let copied = lower_source_producer_same_header_value_for_slot(value, &actual, &Slot::Return(target), ctx)
        .expect("exact authenticated SOURCE producer header");
    assert!(crate::coercion::rust_expr_is_result_panic_recovered(&copied),
        "header adaptation must not replay a completed recovery: {copied:?}");
    assert_eq!(emit::emit_expr(&copied).matches("completed_producer_header()").count(), 1);
}

#[test]
fn late_checked_result_preserves_null_and_evaluates_producer_once() {
    let base = tests::lower_test_ctx_with_facts(crate::stdlib::rust_stdlib_signature_facts());
    let ctx = LowerCtx { result_propagation_mode: ResultPropagationMode::Propagate, ..base };
    let mut actual = RustSlotShape::for_storage(crate::types::nullable_java_type(crate::parser::parse_type("java.lang.Object")));
    actual.erased_reference_storage.require_canonical_at(&[]);
    let target = RustSlotShape::for_storage(crate::types::nullable_java_type(crate::parser::parse_type("Token")));
    let value = lower_checked_erased_source_result_value(
        RustExpr::Raw("invoke_original_producer()".into()), &actual, &target,
        &crate::parser::parse_type("Token"), &ShapeEnv::new(), ctx,
    );
    let text = emit::emit_expr(&value);
    assert_eq!(text.matches("invoke_original_producer()").count(), 1, "{text}");
    assert_eq!(text.matches("try_downcast_clone").count(), 1, "{text}");
    assert!(text.contains(".map(|__java_erased|") && text.contains(".transpose()"), "null must bypass the concrete check: {text}");
    assert!(!text.contains("NullPointerException") && !text.contains(".expect("), "a reference checkcast accepts null: {text}");
    assert!(value.recorded_slot_shape().is_some_and(|shape| shape.optional_element_type().is_some()));
}

#[test]
fn primitive_checkcast_recovers_exact_boxed_header_before_unboxing() {
    let ctx = tests::lower_test_ctx_with_facts(crate::stdlib::rust_stdlib_signature_facts());
    for primitive in [PrimitiveType::Byte, PrimitiveType::Short, PrimitiveType::Int,
        PrimitiveType::Long, PrimitiveType::Float, PrimitiveType::Double] {
        let ty = JavaType::Primitive(primitive);
        let shape = RustSlotShape::for_storage(ty.clone());
        let projection = erased_producer_result_projection(&ty, &shape, "forbidden_raw_primitive", &ShapeEnv::new(), ctx);
        assert!(projection.contains("try_downcast_clone::<JavaBoxed"), "{projection}");
        assert!(projection.contains(".primitive_value()"), "{projection}");
        assert!(!projection.contains("forbidden_raw_primitive"), "must check the Java wrapper, not unlabelled bits: {projection}");
    }
}

#[test]
fn generic_result_checks_instantiated_wrapper_before_primitive_widening() {
    for cast in ["", "(long) "] {
    let source = r#"
interface Producer<T,E extends Throwable> { T apply(java.lang.String text) throws E; }
class P {
    static long run(Producer<Integer,RuntimeException> producer) throws RuntimeException {
        return CASTproducer.apply("value");
    }
}"#.replace("CAST", cast);
    let translated = crate::translate_source(&source);
    assert!(!translated.diagnostics.has_errors(), "{:?}", translated.diagnostics);
    let owner = translated.rust.split("impl P {").nth(1).expect("actual source owner");
    let method = owner.split("pub fn run(").nth(1).expect("actual consumer");
    let method = &method[..method.find("\n    }").expect("method end")];
    assert!(method.contains("try_downcast_clone::<JavaBoxedInteger>"), "selected generic Integer result must be checked before widening to long: {method}");
    assert!(!method.contains("try_downcast_clone::<JavaBoxedLong>"), "{method}");
    assert!(method.contains("primitive_value()") && method.contains("as i64"), "{method}");
    }
}

#[test]
fn raw_producer_cast_copies_original_header_without_invoking_the_sam() {
    let translated = crate::translate_source(r#"
interface Producer<T,E extends Throwable> { T apply(java.lang.String text) throws E; }
class Token { int state; }
class P {
    static Producer<Token,RuntimeException> forward(Producer original) {
        return (Producer<Token,RuntimeException>) original;
    }
}"#);
    assert!(!translated.diagnostics.has_errors(), "{:?}", translated.diagnostics);
    let owner = translated.rust.split("impl P {").nth(1).expect("actual source owner");
    let method = owner.split("pub fn forward(").nth(1).expect("actual cast consumer");
    let method = &method[..method.find("\n    }").expect("method end")];
    assert!(method.contains("std::clone::Clone>::clone"), "cast must retain the original owning header: {method}");
    assert!(!method.contains(".apply(") && !method.contains("try_downcast") && !method.contains("Box::new"), "cast must not create a new callback or check its eventual result: {method}");
}

#[test]
fn cached_producer_transport_cannot_construct_a_callback_after_current_snapshot_changes() {
    let ctx = super::generic_return_carrier_contracts::prepared(r#"
interface Producer<T,E extends Throwable> { T apply(java.lang.String text) throws E; }
class P {
    static Producer<java.lang.String,RuntimeException> run() { return text -> text; }
}"#);
    let owner = ctx.program.types.iter().find(|owner| owner.name == "P").unwrap();
    let method = ctx.current_method_decl.unwrap();
    let signature = ctx.signatures.required_method_signature(owner, method);
    let target = signature.return_shape().unwrap().clone();
    let Stmt::Return(Some(expr)) = &method.body.as_ref().unwrap().statements[0] else {
        panic!("actual returned callback");
    };
    assert!(matches!(expr, Expr::Lambda { .. }));
    let env = shape_env_for_method(owner, method, signature, ctx.signatures);
    let mut stale = ctx.support_local_type_program.clone();
    let interface = stale.types.iter_mut().find(|ty| ty.kind == TypeKind::Interface).unwrap();
    let sam = interface.members.iter_mut().find_map(|member| match member {
        Member::Method(method) if method.name == "apply" => Some(method), _ => None,
    }).unwrap();
    sam.return_type = JavaType::String;
    let stale_ctx = LowerCtx { support_local_type_program: Box::leak(Box::new(stale)), ..ctx };
    let JavaType::Named { name, .. } = crate::types::without_nullable(&target.java_ty) else {
        panic!("original SOURCE producer target");
    };
    for args in [vec![], vec![JavaType::Wildcard(None), JavaType::Wildcard(None)],
        vec![crate::parser::parse_type("java.lang.String"), crate::parser::parse_type("RuntimeException")]] {
        let mut view = target.clone();
        view.java_ty = JavaType::Named { name: name.clone(), args };
        assert!(ctx.representations.has_source_producer_result_transport(&view.java_ty));
        assert!(ctx.representations.uses_erased_producer_result(&view.java_ty),
            "grounding is not a descent for this immutable transport classification");
        let lowered = lower_functional_slot_lambda(expr, &env, &Slot::Return(view), stale_ctx)
            .expect("missing current proof is an explicit unsupported diagnostic");
        let text = emit::emit_expr(&lowered);
        assert!(text.contains("compile_error!") && text.contains("current declaration proof"), "{text}");
        assert!(!text.contains("__JavaEraseProducer") && !text.contains("Box::new"),
            "a cached physical view cannot grant callback construction: {text}");
    }
}

#[test]
fn current_producer_transport_keeps_typed_raw_and_wildcard_views_distinct_from_permission() {
    let ctx = super::generic_return_carrier_contracts::prepared(r#"
interface Producer<T,E extends Throwable> { T apply(java.lang.String text) throws E; }
class P {
    static Producer<java.lang.String,RuntimeException> run(Producer<java.lang.String,RuntimeException> original) {
        return original;
    }
}"#);
    let interface = ctx.program.types.iter().find(|ty| ty.kind == TypeKind::Interface).unwrap();
    assert!(ctx.representations.source_producer_declaration(
        interface, ctx.support_local_type_program, ctx.facts,
    ).is_some());
    let owner = ctx.program.types.iter().find(|owner| owner.name == "P").unwrap();
    let signature = ctx.signatures.required_method_signature(owner, ctx.current_method_decl.unwrap());
    let target = signature.return_shape().unwrap();
    for args in [vec![], vec![JavaType::Wildcard(None), JavaType::Wildcard(None)],
        vec![crate::parser::parse_type("java.lang.String"), crate::parser::parse_type("RuntimeException")]] {
        let mut view = target.clone();
        view.java_ty = JavaType::Named { name: interface.name.clone(), args };
        assert!(ctx.representations.has_source_producer_result_transport(&view.java_ty));
        assert!(current_source_producer_header_recipe_for_slot(&view, ctx).is_some(),
            "the genuine declaration/signature/emission context supplies the independent permission: {view:?}");
    }
    let malformed = JavaType::Named { name: interface.name.clone(), args: vec![JavaType::Wildcard(None)] };
    assert!(!ctx.representations.has_source_producer_result_transport(&malformed));
}
