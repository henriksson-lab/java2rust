use super::*;

#[test]
fn escaping_supplier_retains_native_header_at_creation_and_each_invocation() {
    let ctx = source_throwable::contracts::prepared(
        "class P { static java.util.function.Supplier<Object> run() { final java.lang.IllegalStateException original = new java.lang.IllegalStateException(\"original\"); return () -> { throw original; }; } }",
    );
    let owner = ctx.program.types.iter().find(|ty| ty.name == "P").unwrap();
    let method = ctx.current_method_decl.unwrap();
    let signature = ctx.signatures.required_method_signature(owner, method);
    let mut env = shape_env_for_method(owner, method, signature, ctx.signatures);
    crate::expr_shape::learn_stmt_shapes_with_context(
        &method.body.as_ref().unwrap().statements[0],
        &mut env,
        signature.locals(),
        ctx.signatures,
        Some(ctx.expr_shape_context()),
    );
    let actual = env.local_shape("original").unwrap();
    assert!(
        native_throwable_callback_capture_reference(actual, &env, ctx),
        "{actual:?}"
    );
    let Stmt::Return(Some(lambda)) = &method.body.as_ref().unwrap().statements[1] else {
        panic!("lambda return")
    };
    let lowered = lower_functional_callback_with_contract(
        lambda,
        signature.return_shape().unwrap(),
        true,
        &env,
        ctx,
    );
    let RustExpr::Block {
        stmts,
        tail: Some(callback),
    } = lowered
    else {
        panic!("capture creation block")
    };
    let capture = stmts
        .iter()
        .find(|stmt| matches!(stmt, RustStmt::Let { name, .. } if name == "original"))
        .expect("clone before the move closure leaves caller's original available");
    let creation = emit::emit_expr(&RustExpr::Block {
        stmts: vec![capture.clone()],
        tail: None,
    });
    assert!(creation.contains("Clone::clone(&original)"), "{creation}");
    let invocation = emit::emit_expr(&callback);
    assert!(invocation.contains("move ||"), "{invocation}");
    assert!(
        invocation.contains("let mut original = std::clone::Clone::clone(&original)"),
        "each invocation owns a header and leaves the reusable closure's capture intact: {invocation}"
    );
}

#[test]
fn throwable_capture_requires_default_native_owner_and_actual_owned_header() {
    let ctx = tests::lower_test_ctx_with_facts(crate::stdlib::rust_stdlib_signature_facts());
    let env = ShapeEnv::new();
    let base =
        RustSlotShape::for_storage(crate::parser::parse_hierarchy_type("java.lang.Exception"));
    assert!(native_throwable_callback_capture_reference(
        &base, &env, ctx
    ));
    let mut nullable = base.clone();
    nullable.java_ty = crate::types::nullable_java_type(base.java_ty.clone());
    assert!(native_throwable_callback_capture_reference(
        &nullable, &env, ctx
    ));
    for name in ["foreign.Exception", "java.lang.Object", "SourceFault"] {
        let mut wrong = base.clone();
        wrong.java_ty = crate::parser::parse_hierarchy_type(name);
        assert!(
            !native_throwable_callback_capture_reference(&wrong, &env, ctx),
            "{name}"
        );
    }
    let mut loan = base.clone();
    loan.ownership = OwnershipShape::SharedBorrow;
    assert!(
        !native_throwable_callback_capture_reference(&loan, &env, ctx),
        "this admission certifies owned headers only"
    );
    let mut wrong = base.clone();
    wrong.nominal_java_ty = Some(crate::parser::parse_hierarchy_type("SourceFault"));
    assert!(!native_throwable_callback_capture_reference(
        &wrong, &env, ctx
    ));
    for provenance in [
        crate::facts::FactProvenance::UserOverride,
        crate::facts::FactProvenance::ExternalLibraryPack,
    ] {
        let mut facts = ctx.facts.clone();
        facts
            .external_crate_type_mapping_facts
            .push(crate::facts::ExternalCrateTypeMappingFact {
                type_name: "java.lang.Exception".into(),
                rust_type_name: "JavaException".into(),
                reference_identity_method: None,
                provenance,
            });
        assert!(
            !native_throwable_callback_capture_reference(
                &base,
                &env,
                tests::lower_test_ctx_with_facts(facts)
            ),
            "{provenance:?}"
        );
    }
    let mut facts = ctx.facts.clone();
    let mut source = facts.type_capability_overrides[0].clone();
    source.type_name = "Exception".into();
    source.provenance = crate::facts::FactProvenance::ParsedSource;
    facts.type_capability_overrides.push(source);
    let source_ctx = tests::lower_test_ctx_with_facts(facts);
    let source = RustSlotShape::for_storage(crate::parser::parse_hierarchy_type("Exception"));
    assert!(!native_throwable_callback_capture_reference(
        &source, &env, source_ctx
    ));
    let mut binder_env = ShapeEnv::new();
    binder_env.insert_type_param_declaration("Exception", None);
    assert!(!native_throwable_callback_capture_reference(
        &source,
        &binder_env,
        ctx
    ));
}
