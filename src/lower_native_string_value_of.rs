//! Identity-preserving String.valueOf for selected native String arguments.
//! The caller owns selection of the native String.valueOf operation itself.
use super::*;

fn owner(ty: &JavaType, env: &ShapeEnv, ctx: LowerCtx) -> bool {
    let ty = crate::types::without_nullable(ty);
    if java_type_is_in_scope_type_parameter(ty, ctx) {
        return false;
    }
    if let JavaType::Named { name, .. } = ty {
        if env.type_env().is_type_parameter_name(name)
            || crate::call_plan::java_type_owner_is_parsed_source(name, env.type_env(), ctx.facts)
            || ctx.source_symbols.has_source_type(name)
        {
            return false;
        }
    }
    crate::effective_facts::EffectiveFacts::new(ctx.facts)
        .native_jdk_string_owner(ty)
        .is_some()
}

/// Prove the actual transport is the selected immutable String header. A
/// nullable carrier loan and a nullable payload loan are distinct Rust ABIs.
pub(super) fn transport(
    actual: &RustSlotShape,
    env: &ShapeEnv,
    ctx: LowerCtx,
) -> Option<(RustSlotShape, bool)> {
    if ctx.representations.world_plan().is_jvm()
        || !ctx.facts.java_string_identity_representation
        || matches!(&actual.java_ty, JavaType::Nullable(inner) if matches!(inner.as_ref(), JavaType::Nullable(_)))
        || !owner(&actual.java_ty, env, ctx)
        || !owner(actual.nominal_java_type(), env, ctx)
        || crate::native_jdk_string::slot_owner(
            actual,
            &crate::effective_facts::EffectiveFacts::new(ctx.facts),
        )
        .is_none()
        || actual.dispatch != DispatchShape::Concrete
        || !matches!(actual.view, ViewShape::Native | ViewShape::Str)
        || !actual.nested_native_allocations.is_empty()
        || !actual.nested_collection_views.is_empty()
        || actual.erased_reference_storage.paths().next().is_some()
    {
        return None;
    }
    let nullable = actual.optional_element_type().is_some();
    let header = RustType::Named("JavaString".into());
    let full = if nullable {
        RustType::Option(Box::new(header.clone()))
    } else {
        header.clone()
    };
    let mut owned = actual.clone();
    owned.ownership = OwnershipShape::Owned;
    owned.borrow_target = crate::slot_shape::BorrowTarget::Carrier;
    owned.view = ViewShape::Native;
    if rust_type_for_slot_with_facts_and_representations(&owned, ctx.facts, ctx.representations)
        != full
    {
        return None;
    }
    let physical =
        rust_type_for_slot_with_facts_and_representations(actual, ctx.facts, ctx.representations);
    let loan = |ty: &RustType, payload: &RustType| {
        matches!(ty, RustType::Ref { mutable, inner, .. }
        if *mutable == (actual.ownership == OwnershipShape::MutableBorrow) && inner.as_ref() == payload)
    };
    let borrowed = match actual.ownership {
        OwnershipShape::Owned if physical == full => false,
        OwnershipShape::SharedBorrow | OwnershipShape::MutableBorrow
            if loan(&physical, &full)
                || (nullable
                    && matches!(&physical, RustType::Option(inner) if loan(inner, &header))) =>
        {
            true
        }
        _ => return None,
    };
    owned.java_ty = actual
        .optional_element_type()
        .unwrap_or_else(|| actual.java_ty.clone());
    if let Some(nominal) = owned.nominal_java_ty.as_ref() {
        owned.nominal_java_ty = Some(crate::types::without_nullable(nominal).clone());
    }
    Some((owned, borrowed))
}

/// A shared producer/static-owner receipt, never inferred from the requested
/// String destination. Every branch is independently checked in full scope.
pub(super) fn aggregate(
    arg: &Expr,
    env: &ShapeEnv,
    ctx: LowerCtx,
) -> Option<crate::reference_aggregate_join::PlannedJoin> {
    let joined = crate::reference_aggregate_join::plan(
        arg,
        env.type_env(),
        ctx.facts,
        ctx.representations,
        |leaf| {
            let actual = physical_call_value_shape(leaf, env, ctx);
            transport(&actual, env, ctx)?;
            Some(actual)
        },
    )?;
    joined.native_string_owner()?;
    Some(joined)
}

pub(super) fn lower(
    arg: &Expr,
    env: &ShapeEnv,
    ctx: LowerCtx,
    refinements: &ExprRefinements,
) -> Option<RustExpr> {
    let actual = physical_call_value_shape(arg, env, ctx);
    let (produced, _) = transport(&actual, env, ctx)?;
    let value = if let Some(joined) = aggregate(arg, env, ctx) {
        // Reuse the established destination-aware branch/Result protocol.
        // Untyped lowering would join Header and Option<Header> incorrectly.
        lower_owned_native_string_reference_value(arg, &joined.owning_shape, env, ctx, refinements)
            .0
    } else {
        lower_expr_with_refinements(arg, env, ctx, refinements)
    };
    let value = apply_result_propagation_policy_from_ctx(value, arg, env, ctx);
    // Loan the complete transport, including Option<&mut Header>: moving a
    // mutable loan into this match would prevent a later use of its local.
    // Matching through a shared loan yields a header loan in every admitted ABI.
    let value = force_shared_borrow_projection(value);
    let snapshot = env.fresh_local_name("__java_string_value_of_argument");
    let header_name = env.fresh_local_name("__java_string_value_of_header");
    let clone_header = |value| {
        function_call_projection(
            RustExpr::raw_leaf("<JavaString as std::clone::Clone>::clone"),
            vec![value],
        )
    };
    let header = |name: &str| RustExpr::Var(name.into());
    let result = if actual.optional_element_type().is_some() {
        RustExpr::Match {
            expr: Box::new(RustExpr::Var(snapshot.clone())),
            arms: vec![
                RustMatchArm {
                    pattern: format!("Some({header_name})"),
                    body: clone_header(header(&header_name)),
                },
                RustMatchArm {
                    pattern: "None".into(),
                    body: function_call_projection(
                        RustExpr::path(["JavaString", "intern_literal"]),
                        vec![rust_string_literal_projection("null")],
                    ),
                },
            ],
        }
    } else {
        clone_header(header(&snapshot))
    };
    Some(RustExpr::shaped_as(
        RustExprShape::PlainValue,
        Some(produced),
        RustExpr::Block {
            stmts: vec![ordered_assignment_let_stmt(&snapshot, value)],
            tail: Some(Box::new(result)),
        },
    ))
}
