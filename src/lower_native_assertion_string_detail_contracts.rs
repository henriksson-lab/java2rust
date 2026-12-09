//! The public AssertionError(Object) overload is specialized only for a proved
//! final native String operand. Original constructor/body authority is retained.
use super::super::native_path_original_contracts::{
    prepared_batch_method, prepared_original_batch,
};
use super::*;

const SOURCE: &str = r#"class AssertionStringDetails {
    static int calls;
    static String read(boolean fail) throws Exception {
        calls++; if(fail)throw new Exception("argument"); return null;
    }
    static AssertionError literal() { return new AssertionError("detail"); }
    static AssertionError borrowed(String detail) { return new AssertionError(detail); }
    static AssertionError nullable(boolean present) { return new AssertionError(present ? "detail" : (String)null); }
    static AssertionError checked(boolean fail) throws Exception { return new AssertionError(read(fail)); }
    static AssertionError object(Object detail) { return new AssertionError(detail); }
    static AssertionError throwable(Throwable detail) { return new AssertionError(detail); }
    static AssertionError objectCast(String detail) { return new AssertionError((Object)detail); }
}"#;

fn creation(method: &MethodDecl) -> &Expr {
    let Stmt::Return(Some(expr)) = method.body.as_ref().unwrap().statements.last().unwrap() else {
        panic!("actual return constructor");
    };
    assert!(matches!(expr, Expr::New { .. }));
    expr
}
fn emitted_method(ctx: LowerCtx<'_>, method: &MethodDecl) -> String {
    let owner = find_context_type_decl_by_erased_name(ctx, ctx.current_type.unwrap()).unwrap();
    let function = super::super::lower_method(ctx.program, owner, method, ctx);
    emit::emit_file(&RustFile {
        items: vec![RustItem::Function(function)],
    })
}

#[test]
fn native_assertion_string_detail_uses_exact_constructor_and_retains_string_header_once() {
    let batch = prepared_original_batch(vec![("AssertionStringDetails.java", SOURCE)]);
    let mut failures = Vec::new();
    let mut diagnostics = Vec::new();
    for name in ["literal", "borrowed", "nullable", "checked"] {
        let (ctx, env, method) = prepared_batch_method(batch, "AssertionStringDetails", name);
        let expr = creation(method);
        let Expr::New { args, .. } = expr else {
            unreachable!()
        };
        let declared = crate::types::infer_expr_type(&args[0], env.type_env());
        let actual = physical_call_value_shape(&args[0], &env, ctx);
        let effective = crate::effective_facts::EffectiveFacts::new(ctx.facts);
        let declared_owner =
            crate::native_jdk_string::owner(crate::types::without_nullable(&declared), &effective);
        let physical_owner = crate::native_jdk_string::slot_owner(&actual, &effective);
        let transported = native_string_value_of::transport(&actual, &env, ctx);
        let physical = rust_type_for_slot_with_facts_and_representations(
            &actual,
            ctx.facts,
            ctx.representations,
        );
        let text = emitted_method(ctx, method);
        diagnostics.push(format!("{name}: static={declared:?}; actual={actual:?}; physical={physical:?}; static_owner={declared_owner:?}; slot_owner={physical_owner:?}; transport={transported:?}; lossless={}; JVM={}\nACTUAL METHOD:\n{text}", ctx.facts.java_string_identity_representation, ctx.representations.world_plan().is_jvm()));
        let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let proof = assertion_string_operand(expr, args, &env, ctx)
                .expect("actual final native String header");
            let descriptor = with_new_operation_and_string_detail(expr, ctx, Some(proof), |plan| {
                assert_eq!(
                    plan.role(),
                    operation::ConstructorStateRole::AssertionStringDetailOpenCause
                );
                assert!(
                    !plan.requires_virtual_cause_text(),
                    "final String has no virtual Throwable text callback"
                );
                plan.declared_descriptor().to_string()
            })
            .unwrap()
            .unwrap();
            assert_eq!(
                descriptor, "(Ljava/lang/Object;)V",
                "do not invent the private String constructor"
            );
            assert!(!text.contains("compile_error!"), "{name}: {text}");
            assert!(
                text.contains("JavaException::from_open_cause_constructor"),
                "{name}: {text}"
            );
            assert!(
                text.contains("<JavaString as std::clone::Clone>::clone"),
                "retain message identity {name}: {text}"
            );
            for forbidden in [
                "from_cause_constructor",
                "from_initialized_cause_constructor",
                "java_erased_any_to_string",
                "AsRef::<str>",
                "from_utf8_lossy",
            ] {
                assert!(
                    !text.contains(forbidden),
                    "no cause/display reinterpretation {name}: {text}"
                );
            }
            if matches!(name, "nullable" | "checked") {
                assert!(
                    text.contains("intern_literal(\"null\")"),
                    "nullable String is literal message: {text}"
                );
            }
            if name == "borrowed" {
                let shape = env.local_shape("detail").expect("actual formal header");
                // The authored method name does not select a Rust loan. The
                // actual solver retains an owning header for this escaping use.
                assert_eq!(
                    shape.ownership,
                    OwnershipShape::Owned,
                    "actual solved formal: {shape:?}"
                );
                assert_eq!(
                    rust_type_for_slot_with_facts_and_representations(
                        shape,
                        ctx.facts,
                        ctx.representations
                    ),
                    RustType::Named("JavaString".into()),
                    "the selected constructor consumes the real owning String ABI"
                );
            }
            if name == "checked" {
                assert_eq!(
                    text.matches("::read(").count(),
                    1,
                    "checked producer executes once: {text}"
                );
                let source = text.find("::read(").unwrap();
                let message = text[source..]
                    .find("<JavaString as std::clone::Clone>::clone")
                    .map(|offset| source + offset)
                    .unwrap();
                assert!(
                    text[source..message].contains('?'),
                    "complete producer before header conversion: {text}"
                );
            }
        }));
        if let Err(payload) = outcome {
            let message = payload
                .downcast_ref::<String>()
                .cloned()
                .or_else(|| payload.downcast_ref::<&str>().map(|text| text.to_string()))
                .unwrap_or_else(|| "non-text contract panic".into());
            failures.push(format!("{name}: {message}"));
        }
    }
    assert!(failures.is_empty(), "all original String constructor contracts remain mandatory: {failures:#?}\n{diagnostics:#?}");
    // These are actual Object/Throwable operand declarations, not String
    // values inferred by spelling or a cast that has already erased the proof.
    for name in ["object", "throwable", "object_cast"] {
        let (ctx, env, method) = prepared_batch_method(batch, "AssertionStringDetails", name);
        let expr = creation(method);
        let Expr::New { args, .. } = expr else {
            unreachable!()
        };
        assert!(assertion_string_operand(expr, args, &env, ctx).is_none());
        let text = emitted_method(ctx, method);
        assert!(
            text.contains("AssertionObjectDetail"),
            "unimplemented Object cause projection stays explicit {name}: {text}"
        );
        assert!(!text.contains("from_open_cause_constructor"), "{text}");
    }
}

#[test]
fn native_assertion_string_detail_refuses_stale_frames_source_binders_and_replaced_headers() {
    let batch = prepared_original_batch(vec![("AssertionStringDetails.java", SOURCE)]);
    let (ctx, env, method) = prepared_batch_method(batch, "AssertionStringDetails", "literal");
    let expr = creation(method);
    let Expr::New { args, .. } = expr else {
        unreachable!()
    };
    let proof = assertion_string_operand(expr, args, &env, ctx).unwrap();
    let (other, _, _) = prepared_batch_method(batch, "AssertionStringDetails", "borrowed");
    assert!(with_new_operation_and_string_detail(expr, other, Some(proof), |_| ()).is_err());
    let mut changed = method.clone();
    changed
        .body
        .as_mut()
        .unwrap()
        .statements
        .push(Stmt::Return(None));
    assert!(with_new_operation_and_string_detail(
        expr,
        LowerCtx {
            current_method_decl: Some(&changed),
            ..ctx
        },
        Some(proof),
        |_| ()
    )
    .is_err());
    let mut transplanted = args.clone();
    transplanted[0] = Expr::Literal(Literal::String("different".into()));
    assert!(assertion_string_operand(expr, &transplanted, &env, ctx).is_none());
    let mut facts = ctx.facts.clone();
    facts
        .external_crate_type_mapping_facts
        .push(crate::facts::ExternalCrateTypeMappingFact {
            type_name: "java.lang.String".into(),
            rust_type_name: "ReplacementString".into(),
            reference_identity_method: None,
            provenance: crate::facts::FactProvenance::UserOverride,
        });
    assert!(assertion_string_operand(
        expr,
        args,
        &env,
        LowerCtx {
            facts: &facts,
            ..ctx
        }
    )
    .is_none());
    let mut missing_profile = ctx.facts.clone();
    missing_profile.java_string_identity_representation = false;
    assert!(assertion_string_operand(
        expr,
        args,
        &env,
        LowerCtx {
            facts: &missing_profile,
            ..ctx
        }
    )
    .is_none());

    let (borrowed, mut bad_env, method) =
        prepared_batch_method(batch, "AssertionStringDetails", "borrowed");
    let expr = creation(method);
    let Expr::New { args, .. } = expr else {
        unreachable!()
    };
    let mut wrong_header = bad_env.local_shape("detail").unwrap().clone();
    wrong_header.nominal_java_ty = Some(crate::parser::parse_type("java.lang.Object"));
    bad_env.insert_local_shape("detail", wrong_header);
    assert!(
        assertion_string_operand(expr, args, &bad_env, borrowed).is_none(),
        "nominal Object cannot borrow the final String header proof"
    );

    for (file, source, owner) in [
        ("AssertionSourceString.java", "class String {} class AssertionSourceString {Object make(String detail){return new java.lang.AssertionError(detail);}}", "AssertionSourceString"),
        ("AssertionStringBinder.java", "class AssertionStringBinder<String> {Object make(String detail){return new java.lang.AssertionError(detail);}}", "AssertionStringBinder"),
    ] {
        let batch = prepared_original_batch(vec![(file, source)]);
        let (ctx, env, method) = prepared_batch_method(batch, owner, "make");
        let expr = creation(method); let Expr::New {args,..}=expr else{unreachable!()};
        assert!(assertion_string_operand(expr,args,&env,ctx).is_none(),"SOURCE/binder String is no final native header");
        let text = emitted_method(ctx,method);
        assert!(text.contains("AssertionObjectDetail"),"{text}");
    }
    const TRACE: &str = r#"class AssertionTrace extends AssertionError {
        AssertionTrace(String value){super(value);}
        public synchronized Throwable fillInStackTrace(){return this;}
        static Object context(){return null;}
    }"#;
    let batch = prepared_original_batch(vec![("AssertionTrace.java", TRACE)]);
    let (ctx, _, _) = prepared_batch_method(batch, "AssertionTrace", "context");
    let owner = find_context_type_decl_by_erased_name(ctx, "AssertionTrace").unwrap();
    let ctor = owner
        .members
        .iter()
        .find_map(|m| {
            if let Member::Constructor(c) = m {
                Some(c)
            } else {
                None
            }
        })
        .unwrap();
    let caller = ctor
        .original_type_context
        .as_ref()
        .unwrap()
        .named_declaration_at(ctor.span, "constructor_declaration")
        .unwrap();
    let scope = ctx
        .prepared_original_types
        .unwrap()
        .constructor_body_scope(ctx.program)
        .unwrap()
        .unwrap();
    let selected = scope
        .chain_selection(caller, ctor, ConstructorEdgeKind::Super)
        .unwrap()
        .unwrap();
    let string_owner = crate::native_jdk_string::owner(
        &JavaType::String,
        &crate::effective_facts::EffectiveFacts::new(ctx.facts),
    )
    .unwrap();
    assert!(
        matches!(
            operation::select_string_assertion_detail(
                &selected,
                ctx.facts,
                ctx.representations.world_plan(),
                string_owner
            ),
            NativeThrowableConstructorStateSelection::NeedsRepair(
                operation::NativeThrowableConstructorStateRepair::SourceFillInStackTraceOverride { .. }
            )
        ),
        "String detail cannot bypass native Throwable construction's existing SOURCE hook refusal"
    );
}

#[test]
fn scoped_string_aggregate_producers_keep_return_local_field_and_constructor_headers() {
    const PRODUCERS: &str = r#"class StringAggregateProducer {
        static boolean condition;
        static String field = condition ? "field" : (java.lang.String)null;
        static String result(boolean condition) {return condition ? "return" : (java.lang.String)null;}
        static String local(boolean condition) {String value=condition ? "local" : (java.lang.String)null;return value;}
        static AssertionError constructor(boolean condition) {return new AssertionError(condition ? "detail" : (java.lang.String)null);}
        static Object context(){return null;}
        static Object objectNull(boolean condition){return condition ? "value" : (Object)null;}
        static Object outerObject(boolean condition){return (Object)(condition ? "value" : (java.lang.String)null);}
    }"#;
    let batch = prepared_original_batch(vec![("StringAggregateProducer.java", PRODUCERS)]);
    for name in ["result", "local", "constructor"] {
        let (ctx, env, method) = prepared_batch_method(batch, "StringAggregateProducer", name);
        let initializer = if name == "local" {
            let Stmt::VarDecl {
                initializer: Some(expr),
                ..
            } = &method.body.as_ref().unwrap().statements[0]
            else {
                panic!("actual local initializer")
            };
            expr
        } else if name == "constructor" {
            let Expr::New { args, .. } = creation(method) else {
                unreachable!()
            };
            &args[0]
        } else {
            returned_string_aggregate(method)
        };
        let join = native_string_value_of::aggregate(initializer, &env, ctx)
            .expect("independent producer String aggregate proof");
        assert_eq!(
            join.family,
            crate::reference_aggregate_join::Family::NativeString
        );
        assert!(join.native_string_owner().is_some());
        assert!(join.nullable);
        let actual = physical_call_value_shape(initializer, &env, ctx);
        assert_eq!(
            actual.java_ty,
            crate::types::nullable_java_type(JavaType::String)
        );
        assert_eq!(
            rust_type_for_slot_with_facts_and_representations(
                &actual,
                ctx.facts,
                ctx.representations
            ),
            RustType::Option(Box::new(RustType::Named("JavaString".into())))
        );
        let text = emitted_method(ctx, method);
        assert!(
            !text.contains("compile_error!") && !text.contains("Box<dyn std::any::Any>"),
            "same producer/consumer header {name}: {text}"
        );
        assert!(
            text.contains("if ") && text.contains("Some(") && text.contains("None"),
            "target-aware selected branch {name}: {text}"
        );
        if name == "constructor" {
            assert!(
                text.contains("intern_literal(\"null\")")
                    && text.contains("from_open_cause_constructor"),
                "{text}"
            );
        }
    }
    let (ctx, mut env, _) = prepared_batch_method(batch, "StringAggregateProducer", "context");
    let owner = find_context_type_decl_by_erased_name(ctx, "StringAggregateProducer").unwrap();
    seed_primary_type_fields(&mut env, ctx.program, ctx.signatures);
    let field = owner
        .members
        .iter()
        .find_map(|m| {
            if let Member::Field(f) = m {
                (f.name == "field").then_some(f)
            } else {
                None
            }
        })
        .unwrap();
    let initializer = field.initializer.as_ref().unwrap();
    let field_ctx = LowerCtx {
        current_method: None,
        current_method_decl: None,
        current_field_initializer: Some((owner, field)),
        ..ctx
    };
    let actual = physical_call_value_shape(initializer, &env, field_ctx);
    assert_eq!(
        actual.java_ty,
        crate::types::nullable_java_type(JavaType::String)
    );
    assert!(native_string_value_of::aggregate(initializer, &env, field_ctx).is_some());
    let text = emit::emit_expr(&lower_expr_for_slot_with_refinements(
        initializer,
        &env,
        Slot::Assignment(actual),
        field_ctx,
        &ExprRefinements::default(),
    ));
    assert!(
        !text.contains("compile_error!") && !text.contains("Box::new"),
        "field producer stays native String: {text}"
    );
    for name in ["object_null", "outer_object"] {
        let (ctx, env, method) = prepared_batch_method(batch, "StringAggregateProducer", name);
        assert!(
            native_string_value_of::aggregate(returned_string_aggregate(method), &env, ctx)
                .is_none(),
            "Object static types never acquire String receipts"
        );
    }
}
fn returned_string_aggregate(method: &MethodDecl) -> &Expr {
    let Stmt::Return(Some(expr)) = method.body.as_ref().unwrap().statements.last().unwrap() else {
        panic!("actual aggregate return")
    };
    expr
}

#[test]
fn native_assertion_int_detail_reuses_checked_decimal_message_construction() {
    let source = r#"
        class AssertionIntDetail {
            static int operand() throws Exception { throw new Exception(); }
            static AssertionError make(int value) { return new AssertionError(value); }
            static AssertionError checked() throws Exception { return new AssertionError(operand()); }
        }
    "#;
    let batch = prepared_original_batch(vec![("AssertionIntDetail.java", source)]);
    for name in ["make", "checked"] {
        let (ctx, _, method) = prepared_batch_method(batch, "AssertionIntDetail", name);
        let expr = creation(method);
        let plan = with_new_operation(expr, ctx, |plan| {
            assert_eq!(plan.declared_descriptor(), "(I)V");
            assert_eq!(plan.role(), operation::ConstructorStateRole::MessageOpenCause);
            assert!(!plan.requires_virtual_cause_text());
        }).unwrap();
        assert_eq!(plan, Some(()));
        let text = emitted_method(ctx, method);
        assert!(text.contains("JavaException::from_open_cause_constructor"), "{text}");
        assert!(!text.contains("compile_error!"), "{text}");
        if name == "checked" {
            assert_eq!(text.matches("AssertionIntDetail::operand(").count(), 1, "{text}");
            assert!(text.contains('?'), "{text}");
        }
    }
}
