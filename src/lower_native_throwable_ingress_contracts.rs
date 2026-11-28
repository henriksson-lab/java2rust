//! Exact native throw storage contracts; runtime/original parity is separate.
use super::native_throwable_ingress::{actual_shape, lower, transport};
use super::*;

fn prepared_throw(source: &str) -> (LowerCtx<'static>, ShapeEnv, &'static Expr) {
    fn find(statements: &[Stmt]) -> Option<(&Stmt, &Expr)> {
        for statement in statements {
            match statement {
                Stmt::Throw(expr) => return Some((statement, expr)),
                Stmt::If {
                    then_block,
                    else_block,
                    ..
                } => {
                    if let Some(found) = find(&then_block.statements) {
                        return Some(found);
                    }
                    if let Some(found) = else_block
                        .as_ref()
                        .and_then(|block| find(&block.statements))
                    {
                        return Some(found);
                    }
                }
                Stmt::Block(block) => {
                    if let Some(found) = find(&block.statements) {
                        return Some(found);
                    }
                }
                _ => {}
            }
        }
        None
    }
    let base = source_throwable::contracts::prepared(source);
    let usage = Box::leak(Box::new(crate::usage::analyze_usage_with_facts(
        base.program,
        base.facts,
    )));
    let callables = Box::leak(Box::new(
        plan_lowering_callable_context_with_original_types(
            base.support_local_type_program,
            base.source_summary_type_program,
            base.context_sources_are_emitted,
            base.facts,
            base.signatures,
            base.representations,
            base.prepared_original_types.cloned(),
        ),
    ));
    let base = LowerCtx {
        call_graph: &callables.call_graph,
        exceptions: &callables.exceptions,
        callable_analysis: Box::leak(Box::new(CallableAnalysis::new(
            usage,
            &callables.exceptions,
            &callables.fallibility,
        ))),
        ..base
    };
    let owner = base.program.types.iter().find(|ty| ty.name == "P").unwrap();
    let method = base.current_method_decl.unwrap();
    let signature = base.signatures.required_method_signature(owner, method);
    let (statement, expr) =
        find(&method.body.as_ref().unwrap().statements).expect("actual SOURCE throw");
    let mut env = shape_env_for_method(owner, method, signature, base.signatures);
    seed_primary_type_fields(&mut env, base.program, base.signatures);
    let ctx = LowerCtx {
        current_method: Some(&method.name),
        current_stmt: Some(statement),
        current_local_shapes: signature.locals(),
        result_propagation_mode: ResultPropagationMode::Propagate,
        ..base
    };
    (ctx, env, expr)
}
fn text(value: &RustExpr) -> String {
    emit::emit_expr(value)
}

#[test]
fn native_throw_uses_exact_bare_and_qualified_static_storage_after_nonnull_branch() {
    for spelling in ["saved", "P.saved"] {
        let source = format!(
            "class P {{ static java.lang.IllegalStateException saved; static void run() {{ if(saved!=null)throw {spelling}; }} }}"
        );
        let (ctx, env, expr) = prepared_throw(&source);
        let owner = ctx.program.types.iter().find(|ty| ty.name == "P").unwrap();
        let field = crate::java_naming::source_static_field_decl(owner, "saved").unwrap();
        let expected = ctx.signatures.required_declared_field_shape(owner, field);
        let actual = actual_shape(expr, &env, ctx);
        assert_eq!(
            actual, expected,
            "same declaration slot used by actual static getter"
        );
        assert!(
            actual.optional_element_type().is_some(),
            "mutable default-null storage remains nullable: {actual:?}"
        );
        let mut refinements = ExprRefinements::default();
        refinements.non_null_locals.insert("saved".into());
        let value =
            lower(expr, &env, ctx, &refinements).expect("actual selected native throwable storage");
        let rendered = text(&value);
        assert_eq!(
            rendered.matches("__static_saved(").count(),
            1,
            "one throw-site read, distinct from earlier branch: {rendered}"
        );
        assert!(
            rendered.contains("Some(")
                && rendered.contains("None =>")
                && rendered.contains("NullPointerException"),
            "fresh null check: {rendered}"
        );
        assert!(
            rendered.contains("<JavaException as std::clone::Clone>::clone"),
            "same header, no reconstructed error: {rendered}"
        );
        assert!(
            !rendered.contains("Into::<JavaException>"),
            "never pass optional carrier to Into: {rendered}"
        );
        assert!(value.is_plain_value());
        assert!(value
            .recorded_slot_shape()
            .unwrap()
            .optional_element_type()
            .is_none());
    }
}

#[test]
fn native_throw_checked_source_getter_runs_once_before_nullable_consumption() {
    let (ctx, env, expr) = prepared_throw(
        r#"
class P {
 static java.lang.IllegalStateException saved;
 static int calls;
 static java.lang.IllegalStateException read() throws java.lang.Exception {
   calls++; if(calls==1)throw new java.lang.Exception("getter"); return saved;
 }
 static void run() throws java.lang.Exception { throw read(); }
}"#,
    );
    let value = lower(expr, &env, ctx, &ExprRefinements::default())
        .expect("checked SOURCE getter produces native header");
    let rendered = text(&value);
    assert_eq!(rendered.matches("::read(").count(), 1, "{rendered}");
    assert!(
        rendered.contains('?'),
        "getter Result must complete: {rendered}"
    );
    assert!(value.is_plain_value());
    assert!(!rendered.contains("Into::<JavaException>"), "{rendered}");
}

#[test]
fn native_throw_null_and_nullable_parameter_produce_native_null_throwable() {
    let (ctx, env, expr) = prepared_throw("class P { static void run() { throw null; } }");
    let value = lower(expr, &env, ctx, &ExprRefinements::default()).unwrap();
    assert!(text(&value).contains("NullPointerException"));
    let (ctx, env, expr) = prepared_throw(
        "class P { static void run(java.lang.IllegalStateException fault) { throw fault; } static void exercise() { run(null); } }",
    );
    assert!(
        actual_shape(expr, &env, ctx)
            .optional_element_type()
            .is_some(),
        "real null ingress must select nullable transport"
    );
    let value = lower(expr, &env, ctx, &ExprRefinements::default()).unwrap();
    assert!(
        text(&value).contains("NullPointerException"),
        "null parameter has Java throw-null semantics"
    );
}

#[test]
fn native_throw_transport_preserves_exact_header_carrier_and_payload_loans() {
    let ctx = tests::lower_test_ctx_with_facts(crate::stdlib::rust_stdlib_signature_facts());
    let env = ShapeEnv::new();
    for nullable in [false, true] {
        for ownership in [
            OwnershipShape::Owned,
            OwnershipShape::SharedBorrow,
            OwnershipShape::MutableBorrow,
        ] {
            for role in [
                crate::slot_shape::BorrowTarget::Carrier,
                crate::slot_shape::BorrowTarget::Payload,
            ] {
                let ty = crate::parser::parse_hierarchy_type("java.lang.IllegalStateException");
                let mut actual = RustSlotShape::for_storage(if nullable {
                    crate::types::nullable_java_type(ty)
                } else {
                    ty
                });
                actual.ownership = ownership;
                actual.borrow_target = role;
                let produced =
                    transport(&actual, &env, ctx).expect("exact native throwable transport");
                assert!(produced.optional_element_type().is_none());
                assert_eq!(
                    rust_type_for_slot_with_facts_and_representations(
                        &produced,
                        ctx.facts,
                        ctx.representations
                    ),
                    RustType::Named("JavaException".into())
                );
            }
        }
    }
}

#[test]
fn native_throw_declines_source_foreign_binder_and_replacement_native_spelling() {
    for source in [
        "class LocalFault extends java.lang.RuntimeException {} class P { static void run(LocalFault fault) { throw fault; } }",
        "class P { static <Fault extends java.lang.RuntimeException> void run(Fault fault) { throw fault; } }",
    ] {
        let (ctx, env, expr) = prepared_throw(source);
        assert!(lower(expr, &env, ctx, &ExprRefinements::default()).is_none());
    }
    let (ctx, env, expr) = prepared_throw(
        "class P { static void run(java.lang.IllegalStateException fault) { throw fault; } }",
    );
    let actual = actual_shape(expr, &env, ctx);
    let mut foreign = actual.clone();
    foreign.nominal_java_ty = Some(crate::parser::parse_hierarchy_type(
        "foreign.IllegalStateException",
    ));
    assert!(transport(&foreign, &env, ctx).is_none());
    let mut copied = actual.clone();
    copied.ownership = OwnershipShape::CopyValue;
    assert!(transport(&copied, &env, ctx).is_none());
    let mut facts = ctx.facts.clone();
    facts
        .external_crate_type_mapping_facts
        .push(crate::facts::ExternalCrateTypeMappingFact {
            type_name: "java.lang.IllegalStateException".into(),
            rust_type_name: "JavaException".into(),
            reference_identity_method: None,
            provenance: crate::facts::FactProvenance::UserOverride,
        });
    assert!(lower(
        expr,
        &env,
        LowerCtx {
            facts: Box::leak(Box::new(facts)),
            ..ctx
        },
        &ExprRefinements::default()
    )
    .is_none());
}

#[test]
fn native_throw_local_parameter_shadows_same_named_static_storage() {
    let (ctx, env, expr) = prepared_throw(
        "class P { static java.lang.IllegalStateException saved; static void run(java.lang.IllegalStateException saved) { throw saved; } }",
    );
    assert!(env.local_type("saved").is_some());
    let value =
        lower(expr, &env, ctx, &ExprRefinements::default()).expect("actual local native header");
    let rendered = text(&value);
    assert!(
        !rendered.contains("__static_saved("),
        "local must win over static declaration: {rendered}"
    );
    assert!(
        rendered.contains("<JavaException as std::clone::Clone>::clone"),
        "{rendered}"
    );
}
