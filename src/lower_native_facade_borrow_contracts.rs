//! Exercise native alias borrowing with original source, solved signatures and
//! actual local storage, rather than independently constructed slot shapes.
use super::native_path_original_contracts::{prepared_batch_method, prepared_original_batch};
use super::*;

#[test]
fn original_native_getter_argument_retains_checked_borrowed_header() {
    let batch = prepared_original_batch(vec![(
        "NativeFacadeBorrowProbe.java",
        include_str!("../tests/fixtures/NativeFacadeBorrowProbe.java"),
    )]);
    let (ctx, mut env, method) =
        prepared_batch_method(batch, "NativeFacadeBorrowProbe", "from_map");
    let owner = find_preferred_emitted_context_type_by_key(ctx, ctx.current_type.unwrap()).unwrap();
    assert_eq!(owner.name, "NativeFacadeBorrowProbe");
    let callee = owner
        .members
        .iter()
        .find_map(|member| match member {
            Member::Method(found) if found.name == "requiredRemaining" => Some(found),
            _ => None,
        })
        .unwrap();
    let formal = ctx
        .signatures
        .required_method_signature(owner, callee)
        .params()[0]
        .shape();
    let signature = ctx.signatures.required_method_signature(owner, method);
    let Stmt::Return(Some(Expr::Call { args, resolved, .. })) =
        &method.body.as_ref().unwrap().statements[0]
    else {
        panic!("original SOURCE caller");
    };
    assert_eq!(resolved.as_ref().unwrap().declaring_type, owner.name);
    let Expr::Call {
        receiver: Some(receiver),
        name,
        ..
    } = &args[0]
    else {
        panic!("actual getter");
    };
    assert_eq!(name, "get");
    let actual =
        native_collection_lowered_type(receiver, NativeCollectionMethod::MapGet, env.type_env())
            .unwrap();
    assert!(
        matches!(actual, LoweredType::OptionalElementBorrow { .. }),
        "{actual:?}"
    );
    assert_eq!(formal.ownership, OwnershipShape::SharedBorrow);
    let requires_checked_reference = formal.optional_element_type().is_none();
    let ctx = LowerCtx {
        current_return_shape: signature.return_shape(),
        ..ctx
    };
    let lowered = lower_block(method.body.as_ref().unwrap(), &mut env, true, ctx);
    let text = emit::emit_expr(&RustExpr::Block {
        stmts: lowered,
        tail: None,
    });
    assert!(
        !text.contains("let _java_value") && !text.contains("compile_error!"),
        "actual={actual:?}; formal={formal:?}; {text}"
    );
    if requires_checked_reference {
        assert!(
            text.contains("Java null") || text.contains("NullPointerException"),
            "required native value must retain lookup/null recovery: {text}"
        );
    }
    assert_eq!(text.matches("::required_remaining(").count(), 1, "{text}");
}

#[test]
fn original_native_facade_arguments_borrow_their_completed_temporary_headers() {
    let batch = prepared_original_batch(vec![(
        "NativeFacadeBorrowProbe.java",
        include_str!("../tests/fixtures/NativeFacadeBorrowProbe.java"),
    )]);
    let (ctx, mut env, method) = prepared_batch_method(batch, "NativeFacadeBorrowProbe", "run");
    // Select the real SOURCE implementation before looking up its signature;
    // runtime helpers may also have methods with these names.
    let owner = find_preferred_emitted_context_type_by_key(ctx, ctx.current_type.unwrap()).unwrap();
    assert_eq!(owner.name, "NativeFacadeBorrowProbe");
    assert!(
        owner
            .members
            .iter()
            .any(|member| matches!(member, Member::Method(found) if std::ptr::eq(found, method)))
    );
    let signature = ctx.signatures.required_method_signature(owner, method);
    let inspect = owner
        .members
        .iter()
        .find_map(|member| match member {
            Member::Method(found) if found.name == "inspect" => Some(found),
            _ => None,
        })
        .unwrap();
    let inspect_signature = ctx.signatures.required_method_signature(owner, inspect);
    let formal = inspect_signature.params()[1].shape();
    assert!(
        formal.optional_element_type().is_some(),
        "actual nullable formal: {formal:?}"
    );
    assert_eq!(formal.ownership, OwnershipShape::SharedBorrow, "{formal:?}");
    let body = method.body.as_ref().unwrap();

    // Diagnostics retain the authentic solved nominal descriptor and physical
    // factory shape. Do not repair either axis in the test. In particular a
    // nullable formal may retain Some(nonnull nominal), while a native factory
    // has no separate nominal override.
    let mut diagnostic_env = env.clone();
    for statement in &body.statements {
        learn_stmt_shapes(
            statement,
            &mut diagnostic_env,
            signature.locals(),
            ctx.signatures,
        );
    }
    let mut snapshots = Vec::new();
    crate::semantic_analysis::walk_block_exprs(body, &mut |expr| {
        if let Expr::Call {
            name,
            args,
            resolved,
            ..
        } = expr
        {
            if name != "inspect" {
                return;
            }
            let selected = resolved
                .as_ref()
                .expect("actual original SOURCE invocation");
            assert_eq!(
                selected.declaring_type, owner.name,
                "callee must be the source inspect declaration"
            );
            snapshots.push(format!(
                "actual={:?}; physical={:?}; formal={formal:?}",
                infer_expr_shape_with_context(&args[1], &diagnostic_env, ctx.expr_shape_context()),
                physical_call_value_shape(&args[1], &diagnostic_env, ctx)
            ));
        }
    });
    assert_eq!(
        snapshots.len(),
        5,
        "all original run inspect calls: {snapshots:#?}"
    );
    let ctx = LowerCtx {
        current_return_shape: signature.return_shape(),
        ..ctx
    };
    // lower_block installs the actual statement, local binding and liveness
    // context at each step, including the throwing factory inside try/catch.
    let lowered = lower_block(body, &mut env, true, ctx);
    let text = emit::emit_expr(&RustExpr::Block {
        stmts: lowered,
        tail: None,
    });
    let diagnostic = format!("inspect={inspect_signature:?}\n{snapshots:#?}\n{text}");
    assert!(
        !text.contains("let _java_value") && !text.contains("compile_error!"),
        "{diagnostic}"
    );
    assert_eq!(
        text.matches(".as_read_only_buffer()").count(),
        1,
        "{diagnostic}"
    );
    assert_eq!(
        text.matches("::allocate_direct(").count(),
        2,
        "{diagnostic}"
    );
    assert_eq!(text.matches("::inspect(").count(), 5, "{diagnostic}");
    assert_eq!(text.matches("::mark(").count(), 10, "{diagnostic}");
    assert_eq!(
        text.matches("Some(&__java_self_field_arg_1)").count(),
        3,
        "all three produced headers are borrowed from their bound values: {diagnostic}"
    );
    assert!(
        text.contains("Some(&heap)") && text.contains("None::<&ByteBuffer>"),
        "existing and null headers retain their nullable argument ABI: {diagnostic}"
    );
    assert_eq!(text.matches("::nested(").count(), 2, "{diagnostic}");
    for factory in [".as_read_only_buffer()", "::allocate_direct("] {
        for (position, _) in text.match_indices(factory) {
            let before = text[..position]
                .rfind("::mark(1)")
                .expect("first argument precedes factory");
            let after = text[position..]
                .find("::mark(2)")
                .expect("last argument follows factory")
                + position;
            assert!(
                !text[before..position].contains("::mark(2)"),
                "factory must precede the last argument: {diagnostic}"
            );
            assert!(before < position && position < after, "{diagnostic}");
        }
    }
    assert!(
        text.contains("::allocate_direct(1i32.wrapping_neg())?"),
        "throwing producer completes before the final argument: {diagnostic}"
    );

    let (ctx, mut env, nested) = prepared_batch_method(batch, "NativeFacadeBorrowProbe", "nested");
    let owner = find_preferred_emitted_context_type_by_key(ctx, ctx.current_type.unwrap()).unwrap();
    let signature = ctx.signatures.required_method_signature(owner, nested);
    assert_eq!(
        signature.params()[0].shape().ownership,
        OwnershipShape::SharedBorrow
    );
    assert!(
        signature.params()[0]
            .shape()
            .optional_element_type()
            .is_some()
    );
    let ctx = LowerCtx {
        current_return_shape: signature.return_shape(),
        ..ctx
    };
    let lowered = lower_block(nested.body.as_ref().unwrap(), &mut env, true, ctx);
    let text = emit::emit_expr(&RustExpr::Block {
        stmts: lowered,
        tail: None,
    });
    assert!(
        text.contains("::mark(1), view,") && text.contains("::mark(2)"),
        "forward the same borrowed nullable header: {text}"
    );
    assert!(
        !text.contains("let _java_value")
            && !text.contains("Some(view)")
            && !text.contains("compile_error!"),
        "{text}"
    );
}
