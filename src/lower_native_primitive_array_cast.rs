//! Checked recovery of the packet's canonical primitive-array header.
//! The source descriptor selects the header; a receiving slot cannot invent it.
use super::*;

struct Plan<'a> {
    descriptor: String,
    source: &'a Expr,
    source_shape: RustSlotShape,
    owner: RustSlotShape,
    produced: RustSlotShape,
}

fn plan<'a>(expr: &'a Expr, env: &ShapeEnv, ctx: LowerCtx) -> Option<Plan<'a>> {
    let Expr::Cast {
        ty: ty @ JavaType::Array(_),
        expr: source,
        ..
    } = expr
    else {
        return None;
    };
    if ctx.representations.world_plan().is_jvm() {
        return None;
    }
    let placement = ctx
        .representations
        .canonical_native_primitive_array_allocation(ty)?;
    let descriptor = reifiable_runtime_type_descriptor(ty, ctx)?;
    if !ctx
        .representations
        .canonical_native_primitive_array_descriptor(&descriptor)
    {
        return None;
    }
    let source_shape = physical_call_value_shape(source, env, ctx);
    if !crate::effective_facts::EffectiveFacts::new(ctx.facts)
        .native_erased_object_carrier(&source_shape.java_ty)
    {
        return None;
    }
    let mut owner = projected_storage_shape_for_java_type(ctx.representations, ty.clone());
    owner.native_allocation = placement;
    owner.ownership = OwnershipShape::Owned;
    owner.borrow_target = crate::slot_shape::BorrowTarget::Carrier;
    owner.view = ViewShape::Native;
    owner.dispatch = DispatchShape::Concrete;
    let mut produced = owner.clone();
    produced.java_ty = crate::types::optional_java_type(ty.clone());
    Some(Plan {
        descriptor,
        source: source.as_ref(),
        source_shape,
        owner,
        produced,
    })
}

pub(super) fn produced_shape(expr: &Expr, env: &ShapeEnv, ctx: LowerCtx) -> Option<RustSlotShape> {
    Some(plan(expr, env, ctx)?.produced)
}

pub(super) fn lower(
    expr: &Expr,
    env: &ShapeEnv,
    ctx: LowerCtx,
    refinements: &ExprRefinements,
) -> Option<(RustExpr, RustSlotShape)> {
    let plan = plan(expr, env, ctx)?;
    let rust_type = rust_type_for_slot_with_facts_and_representations(
        &plan.owner,
        ctx.facts,
        ctx.representations,
    );
    let source = lower_expr_with_refinements(plan.source, env, ctx, refinements);
    let source = apply_result_propagation_policy_from_ctx(source, plan.source, env, ctx);
    // A Java cast observes its operand; it does not consume an Object local.
    // Borrow completed call results here too: the let binding extends their
    // temporary lifetime through the check, which returns an owning array Arc.
    let source = force_shared_borrow_projection(source);
    let name = env.fresh_local_name("__java_primitive_array_cast_source");
    let input = if plan.source_shape.optional_element_type().is_some() {
        receiver_method_call_projection_exact(
            receiver_method_call_projection_exact(RustExpr::Var(name.clone()), "as_ref", vec![]),
            "map",
            vec![single_untyped_closure_expr(
                "value",
                receiver_method_call_projection_exact(
                    RustExpr::Var("value".into()),
                    "as_ref",
                    vec![],
                ),
            )],
        )
    } else {
        option_some_projection(receiver_method_call_projection_exact(
            RustExpr::Var(name.clone()),
            "as_ref",
            vec![],
        ))
    };
    let checked = function_call_projection(
        RustExpr::GenericPath {
            base: vec!["java_erased_array_cast_clone_result".into()],
            args: vec![rust_type],
            member: None,
        },
        vec![input, rust_string_literal_projection(&plan.descriptor)],
    );
    // Return the owning Option<Arc<Mutex<Vec<T>>>>. A consumer's loan is made
    // outside this block, so the owner survives the complete call expression.
    let value = RustExpr::Block {
        stmts: vec![ordered_assignment_let_stmt(&name, source)],
        tail: Some(Box::new(apply_result_value_policy_from_ctx(checked, ctx))),
    };
    Some((
        RustExpr::shaped_as(
            RustExprShape::ResultPropagated,
            Some(plan.produced.clone()),
            value,
        ),
        plan.produced,
    ))
}

fn canonical_owner(ty: JavaType, ctx: LowerCtx) -> Option<RustSlotShape> {
    let placement = ctx
        .representations
        .canonical_native_primitive_array_allocation(&ty)?;
    let mut shape = projected_storage_shape_for_java_type(ctx.representations, ty);
    shape.native_allocation = placement;
    shape.ownership = OwnershipShape::Owned;
    shape.borrow_target = crate::slot_shape::BorrowTarget::Carrier;
    shape.view = ViewShape::Native;
    shape.dispatch = DispatchShape::Concrete;
    Some(shape)
}

pub(super) fn creation_shape(expr: &Expr, ctx: LowerCtx) -> Option<RustSlotShape> {
    let array = plan_array_expr(expr)?;
    let element = match array {
        crate::array_plan::ArrayExprPlan::Creation {
            element_type,
            dimensions,
        } if dimensions.len() == 1 => element_type,
        crate::array_plan::ArrayExprPlan::TypedInitializer { element_type, .. } => element_type,
        _ => return None,
    };
    canonical_owner(JavaType::Array(Box::new(element.clone())), ctx)
}

pub(super) fn lower_creation(
    expr: &Expr,
    env: &ShapeEnv,
    ctx: LowerCtx,
    refinements: &ExprRefinements,
) -> Option<(RustExpr, RustSlotShape)> {
    let owner = creation_shape(expr, ctx)?;
    let array = plan_array_expr(expr)?;
    let slot = Slot::Assignment(owner.clone());
    let value = match array {
        crate::array_plan::ArrayExprPlan::Creation { .. } => {
            let raw =
                lower_array_creation_with_negative_size_result(&array, env, ctx, refinements)?;
            let mut payload = owner.clone();
            payload.native_allocation = Default::default();
            // Erasure removes the receiving slot's element-type constraint.
            // Bind the raw allocation before constructing its Any-retained
            // header, so unsuffixed defaults cannot select Vec<i32>/Vec<f64>
            // for a different Java primitive-array class.
            let completed = if crate::coercion::expr_is_result_propagated(&raw) {
                Some(RustExprShape::ResultPropagated)
            } else if crate::coercion::rust_expr_is_result_panic_recovered(&raw) {
                Some(RustExprShape::ResultPanicRecovered)
            } else {
                None
            };
            let name = env.fresh_local_name("__java_primitive_array_payload");
            let raw = RustExpr::Block {
                stmts: vec![RustStmt::Let {
                    mutable: false,
                    name: name.clone(),
                    ty: Some(rust_type_for_slot_with_facts_and_representations(
                        &payload,
                        ctx.facts,
                        ctx.representations,
                    )),
                    value: Some(raw),
                }],
                tail: Some(Box::new(RustExpr::Var(name))),
            };
            let raw = match completed {
                Some(completed) => RustExpr::shaped(completed, raw),
                None => raw,
            };
            fresh_java_array_value_with_class_for_slot(
                raw,
                payload,
                created_array_runtime_class(&array, ctx),
                &slot,
                ctx,
            )
        }
        _ => lower_array_expr_for_slot(expr, env, &slot, ctx, refinements)?,
    };
    Some((value, owner))
}

struct FactoryPlan {
    actual: RustSlotShape,
    owner: RustSlotShape,
}

fn factory_plan(expr: &Expr, env: &ShapeEnv, ctx: LowerCtx) -> Option<FactoryPlan> {
    if ctx.representations.world_plan().is_jvm() {
        return None;
    }
    if let Some(raw) = fresh_native_array_result_shape(expr, env, ctx)
        && let Some(owner) = canonical_owner(raw.java_ty.clone(), ctx)
    {
        return Some(FactoryPlan { actual: raw, owner });
    }
    let Expr::Call {
        receiver,
        name,
        args,
        resolved,
        ..
    } = expr
    else {
        return None;
    };
    if !matches!(
        (name.as_str(), args.len()),
        ("getBytes" | "get_bytes", 0 | 1)
    ) {
        return None;
    }
    // Both getBytes runtime overloads already allocate Arc<Mutex<Vec<i8>>>.
    // They need their class registered, never a second payload allocation.
    if let CallExprPlan::Target(
        target @ CallTargetPlan::NativeJavaInstance {
            method:
                NativeJavaInstanceMethod::StringGetBytes
                | NativeJavaInstanceMethod::StringGetBytesWithCharset,
            ..
        },
    ) = plan_call_expr_with_lower_context(
        receiver.as_deref(),
        name,
        args,
        resolved.as_ref(),
        ctx,
        env,
    ) {
        let actual = crate::call_plan::native_java_call_lowered_type(&target)?.into_slot_shape();
        // The native producer owns this header even in a typed-only packet
        // with no [B] cast/erasure participation. No payload wrapping is due.
        return Some(FactoryPlan {
            owner: actual.clone(),
            actual,
        });
    }
    None
}

pub(super) fn factory_shape(expr: &Expr, env: &ShapeEnv, ctx: LowerCtx) -> Option<RustSlotShape> {
    Some(factory_plan(expr, env, ctx)?.owner)
}

pub(super) fn lower_factory(
    expr: &Expr,
    env: &ShapeEnv,
    ctx: LowerCtx,
    refinements: &ExprRefinements,
) -> Option<(RustExpr, RustSlotShape)> {
    let FactoryPlan { actual, owner } = factory_plan(expr, env, ctx)?;
    // Bypass only this completed-factory hook, not the selected native call's
    // receiver/argument staging, provider checks or checked exception policy.
    let value = lower_call_expr_variant_with_refinements(expr, env, ctx, refinements);
    let value = apply_result_propagation_policy_from_ctx(value, expr, env, ctx);
    let class = reifiable_runtime_type_descriptor(&actual.java_ty, ctx);
    let value = fresh_java_array_value_with_class_for_slot(
        value,
        actual,
        class,
        &Slot::Assignment(owner.clone()),
        ctx,
    );
    Some((value, owner))
}

pub(super) fn copy_shape(expr: &Expr, env: &ShapeEnv, ctx: LowerCtx) -> Option<RustSlotShape> {
    let Expr::Call {
        receiver,
        name,
        args,
        resolved,
        ..
    } = expr
    else {
        return None;
    };
    let input = if name == "clone" && args.is_empty() {
        receiver.as_deref()?
    } else {
        if !matches!(
            (name.as_str(), args.len()),
            ("copyOf" | "copy_of", 2) | ("copyOfRange" | "copy_of_range", 3)
        ) {
            return None;
        }
        let CallExprPlan::Target(target @ CallTargetPlan::NativeCollectionStatic { method }) =
            plan_call_expr_with_lower_context(
                receiver.as_deref(),
                name,
                args,
                resolved.as_ref(),
                ctx,
                env,
            )
        else {
            return None;
        };
        if !matches!(
            method,
            crate::call_plan::NativeCollectionStaticMethod::ArraysCopyOf
                | crate::call_plan::NativeCollectionStaticMethod::ArraysCopyOfRange
        ) || emitted_source_resolved_call_argument_plan(resolved.as_ref(), args.len(), ctx)
            .is_some()
            || emitted_source_method_declared_arg_plan(&target, args.len(), ctx).is_some()
        {
            return None;
        }
        &args[0]
    };
    let input = physical_call_value_shape(input, env, ctx);
    canonical_owner(input.optional_element_type().unwrap_or(input.java_ty), ctx)
}

pub(super) fn lower_copy(
    expr: &Expr,
    env: &ShapeEnv,
    ctx: LowerCtx,
    refinements: &ExprRefinements,
) -> Option<(RustExpr, RustSlotShape)> {
    let owner = copy_shape(expr, env, ctx)?;
    let Expr::Call {
        receiver,
        name,
        args,
        ..
    } = expr
    else {
        return None;
    };
    if name == "clone" {
        lower_java_array_clone_call_with_shape(
            receiver.as_deref(),
            name,
            args,
            env,
            ctx,
            refinements,
            Some(&owner),
        )
    } else {
        lower_java_arrays_copy_call_with_shape(expr, env, ctx, refinements, Some(&owner))
    }
}

#[cfg(test)]
#[path = "lower_native_primitive_array_cast_tests.rs"]
mod contracts;
