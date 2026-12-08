use super::*;

#[test]
fn init_cause_callback_effect_survives_validation_catches_but_not_throwable_catch() {
    for (caught, expected) in [("IllegalStateException | IllegalArgumentException | NullPointerException", true), ("Throwable", false)] {
        let source = format!("class P {{ static void run(Exception receiver, Throwable cause) {{ try {{ receiver.initCause(cause); }} catch ({caught} handled) {{ }} }} }}");
        let ctx = source_throwable::contracts::prepared(&source);
        let owner = ctx.program.types.iter().find(|ty| ty.name == "P").unwrap();
        let method = ctx.current_method_decl.unwrap();
        let effects = crate::exception_plan::plan_program_fallibility_with_constructor_context(
            ctx.support_local_type_program, ctx.call_graph, ctx.facts, Some(ctx.signatures),
            Some(ctx.representations), ctx.prepared_original_types,
        );
        let key = crate::usage::CallableKey::source_method_for_type(owner, method);
        let callback = effects.callable(&key).is_some_and(|effect| effect.reasons().contains(
            &crate::exception_plan::FallibilityReason::NativeThrowableVirtualTextThrow));
        assert_eq!(callback, expected, "catch {caught}: {:?}", effects.callable(&key));
    }
}

fn selected(source: &str) -> (LowerCtx<'static>, Expr, ShapeEnv) {
    let ctx = source_throwable::contracts::prepared(source);
    let owner = ctx.program.types.iter().find(|ty| ty.name == "P").unwrap();
    let method = ctx.current_method_decl.unwrap();
    let env = shape_env_for_method(
        owner,
        method,
        ctx.signatures.required_method_signature(owner, method),
        ctx.signatures,
    );
    let Stmt::Return(Some(expr)) = &method.body.as_ref().unwrap().statements[0] else {
        panic!("selected SOURCE return");
    };
    (
        LowerCtx {
            result_propagation_mode: ResultPropagationMode::Propagate,
            ..ctx
        },
        expr.clone(),
        env,
    )
}

#[test]
fn native_init_cause_stages_argument_before_null_check_and_returns_exact_envelope() {
    let (ctx, expr, env) = selected(
        "class P { static Throwable run(Exception original, Throwable cause) { return original.initCause(cause); } }",
    );
    let (value, actual) =
        lower(&expr, &env, ctx, &ExprRefinements::default()).expect("selected native initCause");
    assert_eq!(actual, produced_shape(&expr, &env, ctx).unwrap());
    assert_eq!(
        rust_type_for_slot_with_facts_and_representations(&actual, ctx.facts, ctx.representations),
        RustType::Named("JavaException".into())
    );
    assert!(actual.optional_element_type().is_none());
    let output = emit::emit_expr(&value);
    let receiver = output.find("let __java_init_cause_receiver").unwrap();
    let argument = output.find("let __java_init_cause_argument").unwrap();
    let check = output.find(".ok_or_else(").unwrap();
    let invocation = output.find(".init_cause_result(").unwrap();
    assert!(
        receiver < argument && argument < check && check < invocation,
        "{output}"
    );
    assert_eq!(output.matches(".init_cause_result(").count(), 1, "{output}");
    assert!(
        !output.contains("compile_error!") && !output.contains("unwrap_or_else(|ex| panic!"),
        "{output}"
    );
}

#[test]
fn init_cause_original_receiver_diagnostic_survives_owning_capture() {
    let (ctx, expr, env) = selected(
        "class P { static Throwable run(Exception original, Throwable cause) { return original.initCause(cause); } }",
    );
    let ctx = LowerCtx {
        parameter_null_diagnostics_enabled: true,
        ..ctx
    };
    let diagnostic = source_parameter_null_diagnostic(&expr, &env, ctx).unwrap_or_else(|| crate::null_diagnostic::ParameterNullDiagnostic {
        rust_name: env.binding_access_name("original").unwrap_or("original").into(),
        message: "Cannot invoke \"java.lang.Exception.initCause(java.lang.Throwable)\" because \"<parameter1>\" is null".into(),
    });
    let ctx = LowerCtx {
        null_diagnostic: Some(&diagnostic),
        ..ctx
    };
    let (value, _) = lower(&expr, &env, ctx, &ExprRefinements::default()).unwrap();
    let output = emit::emit_expr(&value);
    assert!(
        output.contains(&format!("{:?}", diagnostic.message)),
        "{output}"
    );
    assert!(!output.contains("\"Java null receiver\""), "{output}");
    assert!(
        output.find("let __java_init_cause_argument").unwrap()
            < output.find(".ok_or_else(").unwrap(),
        "{output}"
    );
}

#[test]
fn init_cause_shape_publication_requires_both_representable_captures() {
    let (ctx, expr, mut env) = selected(
        "class P { static Throwable run(Exception original, Throwable cause) { return original.initCause(cause); } }",
    );
    assert!(produced_shape(&expr, &env, ctx).is_some());
    env.insert_local_shape("cause", RustSlotShape::for_storage(JavaType::String));
    assert!(produced_shape(&expr, &env, ctx).is_none());
    assert!(lower(&expr, &env, ctx, &ExprRefinements::default()).is_none());
    let (ctx, expr, env) = selected(
        "final class P extends Exception { Throwable run() { return this.initCause(this); } static P make() { return new P(); } }",
    );
    assert!(ctx.current_self_handle.is_none());
    assert!(
        produced_shape(&expr, &env, ctx).is_none(),
        "a SOURCE payload frame cannot invent its unavailable owning header"
    );
    assert!(lower(&expr, &env, ctx, &ExprRefinements::default()).is_none());
}

#[test]
fn source_init_cause_exports_existing_owner_before_calling_native_state() {
    let (ctx, expr, env) = selected(
        "class Fault extends Exception {} class P { static Throwable run(Fault original, Throwable cause) { return original.initCause(cause); } }",
    );
    let (value, _) = lower(&expr, &env, ctx, &ExprRefinements::default())
        .expect("inherited SOURCE Throwable initCause");
    let output = emit::emit_expr(&value);
    assert!(
        output.contains("Into::<JavaException>::into") && output.contains(".init_cause_result("),
        "{output}"
    );
    assert!(
        !output.contains(".__java_super")
            && !output.contains("Arc::new(")
            && !output.contains("Rc::new("),
        "export original SOURCE header: {output}"
    );
}

#[test]
fn source_capture_materializes_fallible_birth_before_exporting_its_original_owner() {
    let (ctx, expr, env) = selected(
        "class Fault extends Exception { Fault(Throwable cause) { super(cause); } } class P { static Fault run(Throwable cause) { return new Fault(cause); } }",
    );
    assert!(matches!(expr, Expr::New { .. }));
    let actual = physical_call_value_shape(&expr, &env, ctx);
    assert!(source_throwable::authenticated(&actual.java_ty, ctx));
    assert!(capture_supported(&expr, &actual, &env, ctx));
    let placement = shared_assignment_slot_storage_placement(&actual, ctx)
        .expect("fresh SOURCE payload requires its solved canonical storage");
    let handle = placement.handle_path().expect("owning SOURCE reference");
    let value = capture(&expr, &actual, &env, ctx, &ExprRefinements::default())
        .expect("authenticated SOURCE capture");
    let output = emit::emit_expr(&value);
    let handle_call = format!("{handle}::new(");
    assert_eq!(output.matches(handle_call.as_str()).count(), 1, "{output}");
    let constructor = output.find("Fault::new").expect("SOURCE constructor");
    let allocation = output.find(&handle_call).unwrap();
    assert!(allocation < constructor, "constructor Result belongs inside allocation: {output}");
    let completion = constructor
        + output[constructor..].find('?').expect("fallible cause constructor");
    let open = allocation + handle_call.len() - 1;
    let mut depth = 0;
    let close = output[open..]
        .char_indices()
        .find_map(|(offset, ch)| {
            if ch == '(' { depth += 1; }
            if ch == ')' {
                depth -= 1;
                if depth == 0 { return Some(open + offset); }
            }
            None
        })
        .expect("complete canonical allocation expression");
    assert!(completion < close, "propagate the constructor Result before allocation: {output}");
    assert!(output.contains("Into::<JavaException>::into(&"), "{output}");
    assert!(
        !output.contains("Into::<JavaException>::into(&Fault::new")
            && !output.contains(".__java_super")
            && !output.contains("compile_error!"),
        "only the original owning header may be exported: {output}"
    );
}

#[test]
fn source_capture_keeps_existing_header_alias_without_a_second_allocation() {
    let (ctx, expr, env) = selected(
        "class Fault extends Exception {} class P { static Fault run(Fault original) { return original; } }",
    );
    let actual = physical_call_value_shape(&expr, &env, ctx);
    assert!(capture_supported(&expr, &actual, &env, ctx));
    let value = capture(&expr, &actual, &env, ctx, &ExprRefinements::default())
        .expect("retain existing SOURCE owner");
    let output = emit::emit_expr(&value);
    assert!(output.contains("Into::<JavaException>::into("), "{output}");
    assert!(output.contains("original"), "{output}");
    assert!(
        !output.contains("Arc::new(")
            && !output.contains("Rc::new(")
            && !output.contains("Fault::new")
            && !output.contains(".__java_super")
            && !output.contains("compile_error!"),
        "capture must retain the original alias, not allocate a payload copy: {output}"
    );
}

#[test]
fn source_capture_does_not_wrap_a_constructor_that_already_owns_its_header() {
    let (ctx, expr, env) = selected(
        "class Fault extends Exception { static Fault last; Fault() { last = this; } } class P { static Fault run() { return new Fault(); } }",
    );
    let fault = find_context_type_decl_by_erased_name(ctx, "Fault").unwrap();
    assert!(
        ctx.facts.constructor_self_escapes_for("Fault")
            || source_constructor_owns_canonical_header(fault, ctx),
        "escaping this requires the constructor to publish its own canonical header"
    );
    let actual = physical_call_value_shape(&expr, &env, ctx);
    let value = capture(&expr, &actual, &env, ctx, &ExprRefinements::default())
        .expect("already owning SOURCE construction");
    let output = emit::emit_expr(&value);
    assert!(output.contains("Fault::new"), "{output}");
    assert!(output.contains("Into::<JavaException>::into("), "{output}");
    assert!(
        !output.contains("Arc::new(")
            && !output.contains("Rc::new(")
            && !output.contains(".__java_super")
            && !output.contains("compile_error!"),
        "the constructor already owns the original header: {output}"
    );
}

#[test]
fn source_init_cause_override_and_foreign_mapping_keep_their_selected_contract() {
    let (ctx, expr, env) = selected(
        "class Fault extends Exception { public Throwable initCause(Throwable cause) { return cause; } } class P { static Throwable run(Fault original, Throwable cause) { return original.initCause(cause); } }",
    );
    assert!(produced_shape(&expr, &env, ctx).is_none());
    assert!(lower(&expr, &env, ctx, &ExprRefinements::default()).is_none());
    let (ctx, expr, env) = selected(
        "class P { static Throwable run(Exception original, Throwable cause) { return original.initCause(cause); } }",
    );
    let mut facts = ctx.facts.clone();
    facts
        .external_api_effect_facts
        .push(crate::facts::ExternalApiEffectFact {
            receiver_type: Some("java.lang.Throwable".into()),
            method_name: "initCause".into(),
            arg_count: Some(1),
            parameter_patterns: None,
            role: crate::facts::ExternalApiRole::Getter,
            receiver_mutability: crate::facts::ReceiverMutabilityFact::ReadOnly,
            return_type: Some(JavaType::String),
            return_nullability: crate::facts::NullabilityState::MaybeNull,
            thrown: vec![],
            provenance: crate::facts::FactProvenance::UserOverride,
        });
    let ctx = LowerCtx {
        facts: &facts,
        ..ctx
    };
    assert!(produced_shape(&expr, &env, ctx).is_none());
}

#[test]
fn super_init_cause_preserves_intervening_source_override_with_or_without_resolution() {
    let (ctx, mut expr, env) = selected(
        "class Parent extends Exception { public Throwable initCause(Throwable cause) { return cause; } } final class P extends Parent { Throwable run(Throwable cause) { return super.initCause(cause); } static P make() { return new P(); } }",
    );
    let java_ty = crate::parser::parse_hierarchy_type("P");
    assert!(source_throwable::authenticated(&java_ty, ctx));
    assert!(
        source_throwable::recovery_shape(&java_ty, ctx).is_some(),
        "owning source transport is independently ready"
    );
    assert!(!inherits_native_declaration("Parent", &env, ctx));
    assert!(
        produced_shape(&expr, &env, ctx).is_none(),
        "super selects the actual Parent body"
    );
    assert!(lower(&expr, &env, ctx, &ExprRefinements::default()).is_none());
    let Expr::Call { resolved, .. } = &mut expr else {
        panic!("super call");
    };
    *resolved = None;
    assert!(
        produced_shape(&expr, &env, ctx).is_none(),
        "legacy unresolved super must replay the immediate superclass chain"
    );
    assert!(lower(&expr, &env, ctx, &ExprRefinements::default()).is_none());
}

#[test]
fn throwable_constructor_overload_not_runtime_null_decides_initialization_state() {
    for (expression, selected) in [
        ("new Exception()", "from_open_cause_constructor"),
        ("new Exception((String)null)", "from_open_cause_constructor"),
        ("new Exception((Throwable)null)", "from_cause_constructor"),
        (
            "new Exception((String)null,(Throwable)null)",
            "from_initialized_cause_constructor",
        ),
    ] {
        let (ctx, expr, env) = selected_context_for_constructor(expression);
        let Expr::New { args, .. } = expr else {
            panic!("constructor");
        };
        let output = emit::emit_expr(&lower_platform_exception_constructor(
            "Exception",
            &args,
            &env,
            ctx,
            &ExprRefinements::default(),
        ));
        assert!(output.contains(selected), "{expression}: {output}");
        assert!(
            !output.contains("JavaException::from_constructor("),
            "{output}"
        );
    }
}

fn selected_context_for_constructor(expression: &str) -> (LowerCtx<'static>, Expr, ShapeEnv) {
    selected(&format!(
        "class P {{ static Exception run() {{ return {expression}; }} }}"
    ))
}

#[test]
fn implicit_source_throwable_birth_and_inherited_text_keep_dynamic_class() {
    let (ctx, _, _) = selected(
        "class Fault extends Exception {} class P { static Exception run() { return new Fault(); } }",
    );
    let fault = ctx
        .program
        .types
        .iter()
        .find(|ty| ty.name == "Fault")
        .unwrap();
    let mut items = vec![];
    collect_source_object_to_string_fallback_items(fault, &BTreeSet::new(), ctx, &mut items);
    let text = emit::emit_file(&RustFile {
        items,
        ..RustFile::default()
    });
    assert!(text.contains("__java_super.to_string()"), "{text}");
    let constructor = lower_implicit_default_constructor(ctx.program, fault, ctx);
    let text = format!("{:?}", constructor.body);
    assert!(
        text.contains("from_open_cause_constructor")
            && text.contains("with_runtime_class_info")
            && text.contains("Fault"),
        "{text}"
    );
}

#[test]
fn init_cause_missing_source_virtual_text_projection_is_explicit_repair() {
    for (java_method, body) in [
        ("toString", "calls++;return \"virtual-text\";"),
        (
            "getLocalizedMessage",
            "calls++;return \"virtual-localized\";",
        ),
        ("getMessage", "calls++;return \"virtual-message\";"),
    ] {
        let source = format!(
            "class Cause extends Exception {{static int calls;public String {java_method}(){{{body}}}}} class P{{static Throwable run(Exception receiver,Throwable cause){{return receiver.initCause(cause);}}}}"
        );
        let (ctx, expr, env) = selected(&source);
        assert!(source_throwable::authenticated(
            &crate::parser::parse_hierarchy_type("Cause"),
            ctx
        ));
        // A current semantic contract admits the native call, independently
        // of the later mandatory exact companion emission gate.
        assert!(produced_shape(&expr, &env, ctx).is_some());
        let (value, _) = lower(&expr, &env, ctx, &ExprRefinements::default()).unwrap();
        assert!(emit::emit_expr(&value).contains(".init_cause_result("));

        let mut changed = ctx.support_local_type_program.clone();
        let cause = changed
            .types
            .iter_mut()
            .find(|ty| ty.name == "Cause")
            .unwrap();
        let method = cause
            .members
            .iter_mut()
            .find_map(|member| {
                if let Member::Method(method) = member {
                    (method.name == java_method).then_some(method)
                } else {
                    None
                }
            })
            .unwrap();
        let donor = crate::parser::parse_java_source(
            "class Donor { public String text(){ return \"changed body\"; } }",
        );
        let donor_body = donor.program.types[0]
            .members
            .iter()
            .find_map(|member| {
                if let Member::Method(method) = member {
                    method.body.clone()
                } else {
                    None
                }
            })
            .unwrap();
        method.body = Some(donor_body);
        let changed = Box::leak(Box::new(changed));
        let ctx = LowerCtx {
            program: changed,
            support_local_type_program: changed,
            ..ctx
        };
        assert!(produced_shape(&expr, &env, ctx).is_none());
        let (value, _) = lower(&expr, &env, ctx, &ExprRefinements::default())
            .expect("a stale current body produces an explicit repair diagnostic");
        let text = emit::emit_expr(&value);
        assert!(
            text.contains("compile_error!")
                && text.contains("current SOURCE virtual text contract")
                && text.contains("Cause"),
            "{text}"
        );
        assert!(
            !text.contains(".init_cause_result(") && !text.contains("JavaException::new("),
            "no successful call or fake Java exception: {text}"
        );
    }
}

#[test]
fn source_child_cause_inherited_text_and_native_cast_keep_known_callback_domain() {
    for argument in ["cause", "(Throwable)cause"] {
        let source = format!(
            "class ParentCause extends Exception{{public String getMessage(){{return \"virtual\";}}}} final class ChildCause extends ParentCause{{}} class P{{static Throwable run(Exception receiver,ChildCause cause){{return receiver.initCause({argument});}}}}"
        );
        let (ctx, expr, env) = selected(&source);
        assert!(produced_shape(&expr, &env, ctx).is_some());
        let (value, _) = lower(&expr, &env, ctx, &ExprRefinements::default()).unwrap();
        let text = emit::emit_expr(&value);
        assert!(
            text.contains(".init_cause_result(") && !text.contains("compile_error!"),
            "{text}"
        );
    }
}

#[test]
fn init_cause_current_text_contract_still_requires_later_exact_companion_emission() {
    let (ctx, expr, env) = selected(
        "class Cause extends Exception { public String toString(){return \"virtual\";} } class P { static Throwable run(Exception receiver,Throwable cause){return receiver.initCause(cause);} }",
    );
    let cause = ctx
        .support_local_type_program
        .types
        .iter()
        .find(|ty| ty.name == "Cause")
        .unwrap();
    assert!(
        source_throwable_virtual_text::prepare_current_contract(cause, ctx)
            .unwrap()
            .is_some()
    );
    assert!(produced_shape(&expr, &env, ctx).is_some());
    let empty = ctx
        .source_emission
        .callable_inventory_for_type(cause, shared_storage_handle_rust_type(cause, ctx))
        .unwrap();
    let error = source_throwable_virtual_text::emit(cause, ctx, &empty)
        .err()
        .expect("semantic preparation cannot donate an emitted endpoint");
    assert!(error.contains("exact emitted owning companion"), "{error}");
}

#[test]
fn init_cause_current_text_contract_rejects_replaced_native_getter_backend() {
    let (ctx, expr, env) = selected(
        "class Cause extends Exception { public String toString(){return \"virtual\";} } class P { static Throwable run(Exception receiver,Throwable cause){return receiver.initCause(cause);} }",
    );
    let mut facts = ctx.facts.clone();
    facts
        .external_rust_result_facts
        .push(crate::facts::ExternalRustResultFact {
            receiver_type: Some("java.lang.Throwable".into()),
            method_name: "getMessage".into(),
            arg_count: Some(0),
            returns_result: true,
            provenance: crate::facts::FactProvenance::UserOverride,
        });
    let ctx = LowerCtx {
        facts: Box::leak(Box::new(facts)),
        ..ctx
    };
    assert!(produced_shape(&expr, &env, ctx).is_none());
    let (value, _) = lower(&expr, &env, ctx, &ExprRefinements::default()).unwrap();
    let text = emit::emit_expr(&value);
    assert!(
        text.contains("compile_error!") && text.contains("text/getter backend is replaced"),
        "{text}"
    );
}

#[test]
fn null_cause_does_not_require_virtual_text_projection_even_with_known_overrides() {
    for argument in ["null", "(Throwable)null"] {
        let source = format!(
            "class Cause extends Exception{{public String toString(){{return \"virtual\";}}}} class P{{static Throwable run(Exception receiver){{return receiver.initCause({argument});}}}}"
        );
        let (ctx, expr, env) = selected(&source);
        assert!(produced_shape(&expr, &env, ctx).is_some());
        let (value, _) = lower(&expr, &env, ctx, &ExprRefinements::default()).unwrap();
        let text = emit::emit_expr(&value);
        assert!(
            text.contains(".init_cause_result(") && !text.contains("compile_error!"),
            "{text}"
        );
    }
}

#[test]
fn unrelated_text_methods_and_disjoint_throwable_domain_do_not_block_codec_shape() {
    for declaration in [
        "class Other{public String toString(){return \"unrelated\";}}",
        "class Root{} class Other extends Root{public String toString(){return \"unrelated SOURCE parent\";}}",
        "class Other extends java.lang.Object{public String toString(){return \"explicit Object\";}}",
        "class Other extends Error{public String toString(){return \"disjoint\";}}",
        "class Other extends Exception{public String to_string(){return \"different Java name\";} public String getMessage(int ignored){return \"overload\";}}",
        "class Other extends Exception{}",
    ] {
        let source = format!(
            "{declaration} class P{{static Throwable run(Exception receiver,Exception cause){{return receiver.initCause(cause);}}}}"
        );
        let (ctx, expr, env) = selected(&source);
        assert!(produced_shape(&expr, &env, ctx).is_some());
        let (value, _) = lower(&expr, &env, ctx, &ExprRefinements::default()).unwrap();
        assert!(emit::emit_expr(&value).contains(".init_cause_result("));
    }
}

#[test]
fn init_cause_unknown_source_ancestry_never_proves_callback_absence() {
    let (ctx, expr, env) = selected(
        "class Other extends java.util.Date {} class P{static Throwable run(Exception receiver,Throwable cause){return receiver.initCause(cause);}}",
    );
    let other = ctx
        .program
        .types
        .iter()
        .find(|ty| ty.name == "Other")
        .unwrap();
    assert!(!source_throwable::authenticated(
        &crate::parser::parse_hierarchy_type("Other"),
        ctx
    ));
    assert!(
        !positive_non_throwable_source_ancestry(other, ctx),
        "an unclassified external superclass cannot prove disjointness by absence from the native Throwable table"
    );
    assert!(produced_shape(&expr, &env, ctx).is_none());
    let (value, _) = lower(&expr, &env, ctx, &ExprRefinements::default())
        .expect("selected native invocation reports missing ancestry classification");
    let text = emit::emit_expr(&value);
    assert!(
        text.contains("compile_error!")
            && text.contains("Other")
            && text.contains("cannot classify current SOURCE cause-domain ancestry"),
        "{text}"
    );
    let ctx = LowerCtx {
        prepared_original_types: None,
        ..ctx
    };
    assert!(produced_shape(&expr, &env, ctx).is_none());
    let (value, _) = lower(&expr, &env, ctx, &ExprRefinements::default())
        .expect("missing TYPE is not an empty callback domain");
    assert!(emit::emit_expr(&value).contains("complete current SOURCE cause-domain TYPE census"));
}

#[test]
fn original_charset_roots_are_disjoint_from_the_throwable_cause_domain() {
    let source = r#"
        import java.nio.charset.Charset;
        import java.nio.charset.CharsetEncoder;
        import java.nio.charset.CharsetDecoder;
        abstract class UnrelatedCharset extends Charset {
            UnrelatedCharset() { super("test", null); }
        }
        abstract class UnrelatedCharsetLeaf extends UnrelatedCharset {}
        abstract class UnrelatedEncoder extends CharsetEncoder {
            UnrelatedEncoder() { super(null, 1, 1); }
        }
        abstract class UnrelatedDecoder extends CharsetDecoder {
            UnrelatedDecoder() { super(null, 1, 1); }
        }
        class P {
            static Throwable run(Exception receiver, Throwable cause) {
                return receiver.initCause(cause);
            }
        }
    "#;
    let (ctx, expr, env) = selected(source);
    let unrelated = ctx.program.types.iter()
        .filter(|ty| ty.name.starts_with("Unrelated"))
        .collect::<Vec<_>>();
    assert_eq!(unrelated.len(), 4);
    for declaration in unrelated {
        assert!(
            positive_non_throwable_source_ancestry(declaration, ctx),
            "missing positive original disjointness for {}", declaration.name,
        );
    }
    assert!(produced_shape(&expr, &env, ctx).is_some());
    let (value, _) = lower(&expr, &env, ctx, &ExprRefinements::default()).unwrap();
    assert!(emit::emit_expr(&value).contains(".init_cause_result("));
}
