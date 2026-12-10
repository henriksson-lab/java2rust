//! Calls on a published checked HashMap keep its own reference header.
use super::*;

pub(super) fn lower(
    expr: &Expr,
    env: &ShapeEnv,
    ctx: LowerCtx,
    refinements: &ExprRefinements,
) -> Option<(RustExpr, RustSlotShape)> {
    let Expr::Call {
        receiver: Some(receiver),
        name,
        args,
        resolved,
        ..
    } = expr
    else {
        return None;
    };
    let parent = physical_call_value_shape(receiver, env, ctx);
    if parent.view != ViewShape::CheckedHashMap {
        return None;
    }
    let refuse = |reason| {
        Some((
            crate::unsupported::compile_error_expr(reason),
            parent.clone(),
        ))
    };
    if crate::call_plan::facade_abi_for_receiver_call(
        receiver,
        name,
        args,
        ctx.facts,
        ctx.external_index,
        env.type_env(),
    )
    .is_some_and(|abi| {
        matches!(
            abi.provenance,
            crate::facts::FactProvenance::UserOverride
                | crate::facts::FactProvenance::ExternalLibraryPack
        )
    }) {
        return refuse("selected Map facade cannot consume the checked HashMap carrier");
    }
    let CallExprPlan::Target(CallTargetPlan::NativeCollectionMethod { method, .. }) =
        plan_call_expr_with_lower_context(Some(receiver), name, args, resolved.as_ref(), ctx, env)
    else {
        return refuse("checked HashMap lacks a selected native Map operation");
    };
    let (endpoint, checked) = match method {
        NativeCollectionMethod::MapGet => ("get_result", true),
        NativeCollectionMethod::MapContainsKey => ("contains_key_result", true),
        NativeCollectionMethod::MapInsert => ("put_result", true),
        NativeCollectionMethod::Len => ("len", false),
        NativeCollectionMethod::IsEmpty => ("is_empty", false),
        _ => return refuse("selected native Map operation lacks a checked HashMap adapter"),
    };
    let mut statements = Vec::new();
    let handle = env.fresh_local_name("__java_checked_map");
    let receiver_value = lower_expr_with_refinements(receiver, env, ctx, refinements);
    let receiver_value =
        materialize_current_self_handle_shared_field_receiver(receiver, receiver_value, env, ctx);
    let receiver_value =
        apply_result_propagation_policy_from_ctx(receiver_value, receiver, env, ctx);
    let mut owned_parent = parent.clone();
    owned_parent.ownership = OwnershipShape::Owned;
    let carrier = emit::emit_type(&rust_type_for_slot_with_facts_and_representations(
        &owned_parent,
        ctx.facts,
        ctx.representations,
    ));
    let receiver_value = if parent.optional_element_type().is_some()
        && matches!(
            parent.ownership,
            OwnershipShape::SharedBorrow | OwnershipShape::MutableBorrow
        ) {
        let borrowed = receiver_method_call_projection_exact(receiver_value, "as_deref", vec![]);
        receiver_method_call_projection_exact(borrowed, "cloned", vec![])
    } else {
        function_call_projection(
            RustExpr::raw_leaf(format!("<{carrier} as std::clone::Clone>::clone")),
            vec![force_shared_borrow_projection(receiver_value)],
        )
    };
    statements.push(ordered_assignment_let_stmt(&handle, receiver_value));
    let mut lowered = Vec::new();
    for (index, argument) in args.iter().enumerate() {
        let mut stored = native_collection_child_result_shape(&parent, index, ctx)?;
        stored.ownership = OwnershipShape::Owned;
        if index == 0 {
            let actual = physical_call_value_shape(argument, env, ctx);
            let key_matches = crate::types::without_nullable(&actual.java_ty)
                == crate::types::without_nullable(&stored.java_ty)
                || (native_string_materialization_has_header(&actual, ctx)
                    && native_string_materialization_has_header(&stored, ctx));
            if !key_matches
                && !(stored.optional_element_type().is_some()
                    && crate::types::is_null_reference_expression(argument))
            {
                return refuse(
                    "checked HashMap requires an original key in its typed reference domain",
                );
            }
        }
        let value = lower_argument_for_explicit_slot(argument, env, Slot::Argument(stored), ctx);
        let argument_name = env.fresh_local_name(&format!("__java_checked_map_arg_{index}"));
        statements.push(ordered_assignment_let_stmt(&argument_name, value));
        let argument = RustExpr::Var(argument_name);
        lowered.push(if method == NativeCollectionMethod::MapInsert {
            argument
        } else {
            force_shared_borrow_projection(argument)
        });
    }
    let mut receiver = RustExpr::Var(handle);
    if parent.optional_element_type().is_some() {
        receiver = unwrap_required_java_value(receiver, ctx);
    }
    let call = receiver_method_call_projection_exact(receiver, endpoint, lowered);
    let call = if checked {
        if ctx.result_propagation_mode == ResultPropagationMode::Propagate {
            propagate_result_projection(call)
        } else {
            unwrap_result_or_panic_uncaught_java_exception(call)
        }
    } else {
        call
    };
    let (call, result) = match method {
        NativeCollectionMethod::MapGet | NativeCollectionMethod::MapInsert => {
            let mut value = native_collection_child_result_shape(&parent, 1, ctx)?;
            value.ownership = OwnershipShape::Owned;
            let call = if value.optional_element_type().is_some() {
                receiver_method_call_projection_exact(call, "flatten", Vec::new())
            } else {
                value.java_ty = crate::types::nullable_java_type(value.java_ty);
                call
            };
            (call, value)
        }
        NativeCollectionMethod::Len => (
            RustExpr::Cast {
                expr: Box::new(call),
                ty: "i32".into(),
            },
            RustSlotShape::for_storage(JavaType::Primitive(PrimitiveType::Int)),
        ),
        _ => (
            call,
            RustSlotShape::for_storage(JavaType::Primitive(PrimitiveType::Boolean)),
        ),
    };
    let value = RustExpr::Block {
        stmts: statements,
        tail: Some(Box::new(call)),
    };
    let need = crate::runtime_support::RuntimeNeeds::one(
        crate::runtime_support::RuntimeNeed::NativeCheckedHashMap,
    );
    Some((need.preserve(value), result))
}
