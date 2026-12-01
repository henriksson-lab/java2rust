use super::*;

const SOURCE: &str = include_str!(
    "../tests/fixtures/native_nullable_trait_reborrow/NativeNullableTraitReborrowProbe.java"
);

fn assert_selected_argument(
    stmt: &Stmt,
    env: &ShapeEnv,
    ctx: LowerCtx,
    borrowed_formal: bool,
    declared: Option<&RustType>,
) -> bool {
    let Stmt::VarDecl {
        initializer:
            Some(Expr::Call {
                name,
                args,
                resolved: Some(call),
                ..
            }),
        ..
    } = stmt
    else {
        return false;
    };
    if name != "helper" {
        return false;
    }
    assert!(
        call.invocation_is_consistent(),
        "actual selected SOURCE call"
    );
    let argument = args.first().expect("original provider argument");
    let Expr::Var(local_name, _) = argument else {
        panic!("original provider variable")
    };
    let committed = env
        .local_shape(local_name)
        .expect("committed provider")
        .clone();
    let actual = physical_call_value_shape(argument, env, ctx);
    let target = ctx
        .signatures
        .method_arg_shape_by_rust_name(&call.declaring_type, &call.rust_name, 0)
        .expect("actual selected helper formal");
    let rust_type = |shape: &RustSlotShape| {
        rust_type_for_slot_with_facts_and_representations(shape, ctx.facts, ctx.representations)
    };
    let actual_rust = rust_type(&actual);
    let target_rust = rust_type(&target);
    let actual_text = emit::emit_type(&actual_rust);
    let target_text = emit::emit_type(&target_rust);
    let projection = actual.optional_element_type().and_then(|element| {
        optional_argument_borrow_lowered_type_for_target(&actual, element, &target, ctx)
    });
    let projected_plan = projection.as_ref().map(|projection| {
        crate::conversion_plan::lowered_slot_conversion_plan_with_facts(
            projection,
            &argument_slot(target.clone()),
            ctx.facts,
        )
    });
    let raw = lower_expr_for_slot(argument, env, argument_slot(target.clone()), ctx);
    let converted =
        lower_argument_for_explicit_slot(argument, env, Slot::Argument(target.clone()), ctx);
    let rendered = emit::emit_expr(&converted);
    eprintln!(
        "NULLABLE_TRAIT_REBORROW_METADATA borrowed_formal={borrowed_formal} \
         declared={declared:?} committed={committed:?} actual={actual:?} target={target:?} \
         actual_rust={actual_rust:?} target_rust={target_rust:?} actual_text={actual_text} \
         target_text={target_text} projection={projection:?} projected_plan={projected_plan:?} \
         raw_slot={} actual_argument={rendered}",
        emit::emit_expr(&raw),
    );
    assert_eq!(
        emit::emit_type(&rust_type(&committed)),
        actual_text,
        "physical query must preserve committed storage"
    );
    if let Some(declared) = declared {
        assert_eq!(
            emit::emit_type(declared),
            actual_text,
            "committed/physical shape must preserve emitted local carrier"
        );
    }
    let source_ty = actual
        .optional_element_type()
        .expect("nullable Source input");
    let JavaType::Named {
        name: source_name, ..
    } = source_ty
    else {
        panic!("original provider is a named Source interface")
    };
    assert!(
        ctx.representations
            .current_source_owner_in_program(
                &source_name,
                ctx.facts,
                ctx.support_local_type_program,
            )
            .is_some(),
        "actual header retains current SOURCE identity"
    );
    assert!(
        matches!(&target_rust, RustType::Option(inner)
        if matches!(inner.as_ref(), RustType::Ref { mutable: true, .. })),
        "helper must borrow its real nullable mutable Source header: {target_rust:?}"
    );
    if borrowed_formal {
        assert!(
            matches!(&actual_rust, RustType::Option(inner)
            if matches!(inner.as_ref(), RustType::Ref { mutable: true, .. })),
            "forwarding formal must retain its genuine loan: {actual_rust:?}"
        );
        assert_eq!(actual_text, target_text);
        assert!(
            !rendered.contains("value.as_mut()"),
            "borrowed payload must not use boxed AsMut: {rendered}"
        );
        assert!(
            rendered.contains("as_deref_mut") || rendered.contains("**value"),
            "non-Copy nullable mutable formal needs a reborrow: {rendered}"
        );
    } else {
        assert_eq!(
            actual.ownership,
            OwnershipShape::Owned,
            "converted local must own its completed interface header: {actual:?}"
        );
        assert!(
            matches!(&actual_rust, RustType::Option(inner)
            if !matches!(inner.as_ref(), RustType::Ref { .. })),
            "local stores an owning optional header: {actual_rust:?}"
        );
        assert!(
            rendered.contains("as_mut") || rendered.contains("&mut"),
            "call borrows the owning local header: {rendered}"
        );
    }
    true
}

fn run_case(method_name: &str, borrowed_formal: bool) {
    let batch = native_path_original_contracts::prepared_original_batch(vec![(
        "NativeNullableTraitReborrowProbe.java",
        SOURCE,
    )]);
    let (ctx, mut env, method) = native_path_original_contracts::prepared_batch_method(
        batch,
        "NativeNullableTraitReborrowProbe",
        method_name,
    );
    let mut statements = Vec::new();
    let mut declared_local = None;
    let mut measured = 0;
    for stmt in &method.body.as_ref().expect("original body").statements {
        let stmt_ctx = LowerCtx {
            current_stmt: Some(stmt),
            ..ctx
        };
        if assert_selected_argument(
            stmt,
            &env,
            stmt_ctx,
            borrowed_formal,
            declared_local.as_ref(),
        ) {
            measured += 1;
        }
        lower_stmt(
            stmt,
            &mut env,
            true,
            stmt_ctx,
            &ExprRefinements::default(),
            &mut statements,
        );
        if let Stmt::VarDecl { name, .. } = stmt
            && name == "p"
        {
            declared_local = statements
                .iter()
                .rev()
                .find_map(|statement| match statement {
                    RustStmt::Let { name, ty, .. } if name == "p" => ty.clone(),
                    _ => None,
                });
            assert!(declared_local.is_some(), "actual p declaration");
            eprintln!(
                "NULLABLE_TRAIT_REBORROW_DECL emitted={declared_local:?} committed={:?}",
                env.local_shape(name)
            );
        }
    }
    assert_eq!(measured, 2, "both actual helper calls must be inspected");
    let owner = ctx
        .program
        .types
        .iter()
        .find(|ty| ty.name == "NativeNullableTraitReborrowProbe")
        .expect("original root");
    let rust = emit::emit_file(&RustFile {
        items: vec![RustItem::Function(lower_method(
            ctx.program,
            owner,
            method,
            ctx,
        ))],
    });
    assert!(!rust.contains("compile_error!"), "{rust}");
    if borrowed_formal {
        assert!(!rust.contains("value.as_mut()"), "{rust}");
        assert!(
            rust.contains("as_deref_mut") || rust.contains("**value"),
            "{rust}"
        );
    }
}

#[test]
fn original_nullable_trait_local_reports_committed_carrier_and_reborrows_arguments() {
    run_case("exercise", false);
}

#[test]
fn original_nullable_source_formal_forwarding_reborrows_without_relabeling_carrier() {
    run_case("forward", true);
}

#[test]
fn guarded_nullable_source_conversion_copies_the_physical_optional_header() {
    let batch = native_path_original_contracts::prepared_original_batch(vec![(
        "NativeNullableTraitReborrowProbe.java",
        SOURCE,
    )]);
    let (ctx, mut env, method) = native_path_original_contracts::prepared_batch_method(
        batch,
        "NativeNullableTraitReborrowProbe",
        "nullable_conversion",
    );
    let mut prefix = Vec::new();
    let mut inspected = false;
    for stmt in &method
        .body
        .as_ref()
        .expect("actual original body")
        .statements
    {
        let stmt_ctx = LowerCtx {
            current_stmt: Some(stmt),
            ..ctx
        };
        if let Stmt::If {
            condition,
            then_block,
            ..
        } = stmt
        {
            let (then_refinements, _) = branch_refinements(condition, &ExprRefinements::default());
            let local = then_block
                .statements
                .iter()
                .find(|stmt| {
                    matches!(
                        stmt,
                        Stmt::VarDecl {
                            initializer: Some(Expr::Var(_, _)),
                            ..
                        }
                    )
                })
                .expect("original interface declaration from the named nullable source");
            let Stmt::VarDecl {
                name,
                initializer: Some(source),
                ..
            } = local
            else {
                unreachable!()
            };
            let Expr::Var(source_name, _) = source else {
                unreachable!()
            };
            assert!(
                then_refinements.non_null_locals.contains(source_name),
                "the actual Java condition must refine this Source read"
            );
            let actual = physical_call_value_shape(source, &env, stmt_ctx);
            let physical = rust_type_for_slot_with_facts_and_representations(
                &actual,
                ctx.facts,
                ctx.representations,
            );
            assert!(
                matches!(&physical, RustType::Option(_)),
                "branch proof does not remove stored Option: {actual:?} {physical:?}"
            );
            let mut branch_env = env.clone();
            let mut lowered = Vec::new();
            lower_stmt(
                local,
                &mut branch_env,
                true,
                LowerCtx {
                    current_stmt: Some(local),
                    ..ctx
                },
                &then_refinements,
                &mut lowered,
            );
            let (declared, initializer) = lowered
                .iter()
                .find_map(|stmt| match stmt {
                    RustStmt::Let {
                        name: emitted,
                        ty: Some(ty),
                        value: Some(value),
                        ..
                    } if emitted == name => Some((ty, value)),
                    _ => None,
                })
                .expect("actual emitted interface local");
            let rendered = emit::emit_expr(initializer);
            let stored = branch_env
                .local_shape(name)
                .expect("committed converted interface");
            eprintln!(
                "GUARDED_NULLABLE_SOURCE_LOCAL physical={physical:?} \
                source={actual:?} declared={declared:?} committed={stored:?} \
                initializer={rendered}"
            );
            assert_eq!(stored.ownership, OwnershipShape::Owned);
            assert_eq!(
                emit::emit_type(declared),
                emit::emit_type(&rust_type_for_slot_with_facts_and_representations(
                    stored,
                    ctx.facts,
                    ctx.representations,
                )),
                "declaration and committed interface carrier must agree"
            );
            assert!(
                rendered.contains(&format!("{source_name}.as_ref().map("))
                    || rendered.contains(&format!(
                        "std::clone::Clone::clone(&{source_name}).map("
                    )),
                "copy must map the actual physical Option, not a branch-unwrapped Rc: {rendered}"
            );
            assert!(!rendered.contains(".unwrap(") && !rendered.contains(".expect("),
                "the stored optional header must remain optional: {rendered}");
            inspected = true;
            break;
        }
        lower_stmt(
            stmt,
            &mut env,
            true,
            stmt_ctx,
            &ExprRefinements::default(),
            &mut prefix,
        );
    }
    assert!(
        inspected,
        "actual original guarded conversion was not inspected"
    );
    let owner = ctx
        .program
        .types
        .iter()
        .find(|ty| ty.name == "NativeNullableTraitReborrowProbe")
        .expect("original root");
    let rust = emit::emit_file(&RustFile {
        items: vec![RustItem::Function(lower_method(
            ctx.program,
            owner,
            method,
            ctx,
        ))],
    });
    assert!(!rust.contains("compile_error!"), "{rust}");
}
