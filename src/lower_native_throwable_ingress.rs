//! Consume the actual selected native throwable transport at Java `throw`.
use super::*;

fn owner(ty: &JavaType, env: &ShapeEnv, ctx: LowerCtx) -> bool {
    let ty = crate::types::without_nullable(ty);
    let JavaType::Named { name, args } = ty else {
        return false;
    };
    args.is_empty()
        && !java_type_is_in_scope_type_parameter(ty, ctx)
        && !env.type_env().is_type_parameter_name(name)
        && !crate::call_plan::java_type_owner_is_parsed_source(name, env.type_env(), ctx.facts)
        && !ctx.source_symbols.has_source_type(name)
        && crate::effective_facts::EffectiveFacts::new(ctx.facts)
            .native_throwable_reference_carrier(ty)
}

/// Static getter storage is authoritative even when nominal expression
/// inference loses the field's null shell. Locals still precede fields.
pub(super) fn actual_shape(expr: &Expr, env: &ShapeEnv, ctx: LowerCtx) -> RustSlotShape {
    if let Some((owner, field)) = static_storage_field_decl_for_expr(expr, env, ctx) {
        return ctx.signatures.required_declared_field_shape(owner, field);
    }
    current_instance_field_shape_with_env(expr, env, ctx)
        .unwrap_or_else(|| physical_call_value_shape(expr, env, ctx))
}

pub(super) fn transport(
    actual: &RustSlotShape,
    env: &ShapeEnv,
    ctx: LowerCtx,
) -> Option<RustSlotShape> {
    if ctx.representations.world_plan().is_jvm()
        || matches!(&actual.java_ty,JavaType::Nullable(inner) if matches!(inner.as_ref(),JavaType::Nullable(_)))
        || !owner(&actual.java_ty, env, ctx)
        || !owner(actual.nominal_java_type(), env, ctx)
        || actual.dispatch != DispatchShape::Concrete
        || actual.view != ViewShape::Native
        || !actual.nested_native_allocations.is_empty()
        || !actual.nested_collection_views.is_empty()
        || actual.erased_reference_storage.paths().next().is_some()
    {
        return None;
    }
    let nullable = actual.optional_element_type().is_some();
    let header = RustType::Named("JavaException".into());
    let full = if nullable {
        RustType::Option(Box::new(header.clone()))
    } else {
        header.clone()
    };
    let mut produced = actual.clone();
    produced.ownership = OwnershipShape::Owned;
    produced.borrow_target = crate::slot_shape::BorrowTarget::Carrier;
    if rust_type_for_slot_with_facts_and_representations(&produced, ctx.facts, ctx.representations)
        != full
    {
        return None;
    }
    let physical =
        rust_type_for_slot_with_facts_and_representations(actual, ctx.facts, ctx.representations);
    let loan = |ty: &RustType, payload: &RustType| {
        matches!(ty,RustType::Ref{mutable,inner,..}
        if *mutable==(actual.ownership==OwnershipShape::MutableBorrow)&&inner.as_ref()==payload)
    };
    let valid = match actual.ownership {
        OwnershipShape::Owned => physical == full,
        OwnershipShape::SharedBorrow | OwnershipShape::MutableBorrow => {
            loan(&physical, &full)
                || (nullable && matches!(&physical,RustType::Option(inner) if loan(inner,&header)))
        }
        OwnershipShape::CopyValue => false,
    };
    if !valid {
        return None;
    }
    produced.java_ty = actual
        .optional_element_type()
        .unwrap_or_else(|| actual.java_ty.clone());
    if let Some(nominal) = produced.nominal_java_ty.as_ref() {
        produced.nominal_java_ty = Some(crate::types::without_nullable(nominal).clone());
    }
    Some(produced)
}

fn null_throwable() -> RustExpr {
    crate::exception_lowering::new_exception_expr(
        "NullPointerException",
        rust_string_literal_projection("Java null throwable"),
    )
}

pub(super) fn lower(
    expr: &Expr,
    env: &ShapeEnv,
    ctx: LowerCtx,
    _refinements: &ExprRefinements,
) -> Option<RustExpr> {
    if ctx.representations.world_plan().is_jvm() {
        return None;
    }
    if matches!(expr, Expr::Literal(Literal::Null)) {
        return Some(RustExpr::shaped_as(
            RustExprShape::PlainValue,
            Some(value_shape(crate::parser::parse_hierarchy_type(
                "java.lang.NullPointerException",
            ))),
            null_throwable(),
        ));
    }
    let actual = actual_shape(expr, env, ctx);
    let produced = transport(&actual, env, ctx)?;
    // Each throw reads its storage afresh. A previous branch's non-null fact
    // cannot unwrap a second mutable static or instance field read.
    let value = lower_expr_with_refinements(expr, env, ctx, &ExprRefinements::default());
    let value = apply_result_propagation_policy_from_ctx(value, expr, env, ctx);
    let name = env.fresh_local_name("__java_native_throwable_ingress");
    let header = env.fresh_local_name("__java_native_throwable_header");
    let clone_header = |name: &str| {
        function_call_projection(
            RustExpr::raw_leaf("<JavaException as std::clone::Clone>::clone"),
            vec![RustExpr::Var(name.into())],
        )
    };
    let payload = if actual.optional_element_type().is_some() {
        RustExpr::Match {
            expr: Box::new(RustExpr::Var(name.clone())),
            arms: vec![
                RustMatchArm {
                    pattern: format!("Some({header})"),
                    body: clone_header(&header),
                },
                RustMatchArm {
                    pattern: "None".into(),
                    body: null_throwable(),
                },
            ],
        }
    } else {
        clone_header(&name)
    };
    Some(RustExpr::shaped_as(
        RustExprShape::PlainValue,
        Some(produced),
        RustExpr::Block {
            stmts: vec![ordered_assignment_let_stmt(
                &name,
                force_shared_borrow_projection(value),
            )],
            tail: Some(Box::new(payload)),
        },
    ))
}
