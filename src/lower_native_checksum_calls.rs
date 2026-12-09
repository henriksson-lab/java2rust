//! Checked calls on the selected java.base Checksum interface.
use super::*;
use crate::class_initialization::CHECKSUM_OWNER as OWNER;
use crate::native_checksum_plan::{self, Operation};
use crate::original_java_authority::{
    InvocationMode, PreparedOriginalMethodSelection, ReceiverRole,
};

struct Plan<'a> {
    operation: Operation,
    receiver: Option<&'a Expr>,
    actual: RustSlotShape,
    rust_method: &'static str,
}

fn checksum_owner(selection: &PreparedOriginalMethodSelection) -> bool {
    selection.target_binary_owner() == OWNER
        && selection.target_module() == "java.base"
        && selection.target_origin() == "CLASS"
        && selection.target_source_owner().is_none()
        && selection.target_source_declaration().is_none()
}

fn default_body_name(descriptor: &str) -> Option<&'static str> {
    match descriptor {
        "([B)V" => Some("default_update_array_result"),
        "(Ljava/nio/ByteBuffer;)V" => Some("default_update_buffer_result"),
        _ => None,
    }
}

fn super_receiver(receiver: &Expr) -> bool {
    matches!(receiver, Expr::Super)
        || matches!(receiver, Expr::FieldAccess(_, member, _) if member == "super")
}

pub(super) fn checksum_nominal(java_type: &JavaType, env: &ShapeEnv, ctx: LowerCtx<'_>) -> bool {
    let JavaType::Named { name, args } = crate::types::without_nullable(java_type) else {
        return false;
    };
    let types = env.type_env();
    args.is_empty()
        && !types.is_type_parameter_name(name)
        && !crate::call_plan::java_type_owner_is_parsed_source(name, types, ctx.facts)
        && types.static_type_alias(name).unwrap_or(name) == OWNER
}

fn result_shape(operation: &Operation) -> RustSlotShape {
    RustSlotShape::for_storage(operation.return_type())
}

/// This original-site query is suitable for conservative effect and owning
/// receiver discovery. Runtime lowering additionally seals the current frame.
pub(crate) fn checked_original_operation(
    expr: &Expr,
    prepared: Option<&crate::original_string_type_binding::PreparedOriginalTypeReplay>,
    facts: &crate::facts::FactSet,
) -> Option<Operation> {
    let Expr::Call { args, origin, .. } = expr else {
        return None;
    };
    let original = prepared?
        .method_selections()?
        .selection_for_call_snapshot(origin.original_site()?)
        .ok()
        .flatten()?;
    if !checksum_owner(original)
        || original.declared_varargs()
        || !native_checksum_plan::backend_selected(facts)
        || !matches!(
            original.invocation_mode(),
            InvocationMode::Interface | InvocationMode::Special
        )
        || original.invocation_mode() == InvocationMode::Special
            && default_body_name(original.declared_erasure_descriptor()).is_none()
    {
        return None;
    }
    let operation = Operation::for_original_method(
        original.java_name(),
        original.declared_erasure_descriptor(),
    )?;
    (args.len() == operation.params().len()).then_some(operation)
}

pub(super) fn current_receiver_needs_owner(expr: &Expr, ctx: LowerCtx<'_>) -> bool {
    let Expr::Call { receiver, .. } = expr else {
        return false;
    };
    !ctx.representations.world_plan().is_jvm()
        && receiver
            .as_deref()
            .is_none_or(|receiver| matches!(receiver, Expr::This) || super_receiver(receiver))
        && checked_original_operation(expr, ctx.prepared_original_types, ctx.facts).is_some()
}

fn selected_call<'a>(
    expr: &'a Expr,
    env: &ShapeEnv,
    ctx: LowerCtx<'a>,
) -> Option<Result<Plan<'a>, String>> {
    let Expr::Call {
        receiver,
        name,
        args,
        origin,
        type_args,
        resolved,
        ..
    } = expr
    else {
        return None;
    };
    let receiver = receiver.as_deref();
    let original_name = origin
        .original_site()
        .map(|site| site.original_name())
        .unwrap_or(name);
    if ctx.representations.world_plan().is_jvm()
        || !matches!(original_name, "update" | "getValue" | "get_value" | "reset")
    {
        return None;
    }

    let prepared = ctx.prepared_original_types;
    let original = prepared
        .and_then(|prepared| prepared.method_selections())
        .zip(origin.original_site())
        .and_then(|(selections, site)| selections.selection_for_call_snapshot(site).ok().flatten());
    // Ordinary SOURCE VIRTUAL/SPECIAL calls retain source overload selection.
    // javac reports the inherited platform declarations as INTERFACE, even
    // when the expression's static receiver is a concrete SOURCE class.
    if original.is_some_and(|selection| !checksum_owner(selection)) {
        return None;
    }
    let Some(original) = original else {
        let actual = receiver
            .filter(|receiver| !super_receiver(receiver))
            .map(|receiver| physical_call_value_shape(receiver, env, ctx));
        return actual
            .filter(|shape| checksum_nominal(shape.nominal_java_type(), env, ctx)
                && native_checksum_plan::backend_selected(ctx.facts))
            .map(|_| Err("native Checksum call requires exact original METHOD selection".into()));
    };

    if !native_checksum_plan::backend_selected(ctx.facts) {
        return None;
    }
    let operation = Operation::for_original_method(
        original.java_name(),
        original.declared_erasure_descriptor(),
    )?;
    let params = operation.params();
    Some((|| {
        let prepared =
            prepared.ok_or("native Checksum requires owned original METHOD selection")?;
        let lexical = ctx
            .inherited_method_declaring_type
            .map(|ty| ty.name.as_str())
            .or(ctx.current_type)
            .ok_or("native Checksum lacks its lexical SOURCE owner")?;
        let owner = find_context_type_decl_by_erased_name(ctx, lexical)
            .ok_or("native Checksum lacks its current SOURCE declaration")?;
        // Same complete emitting-frame check used by native coder calls.
        let emitting = native_charset_coders::context(expr, owner, ctx)
            .ok_or("native Checksum operation differs from its current emitting frame")?;
        if origin
            .original_site()
            .is_none_or(|site| site.executable_context() != &emitting)
            || !type_args.is_empty()
            || args.len() != params.len()
            || original.argument_descriptors().len() != args.len()
            || original.declared_varargs()
            || !original
                .modifiers()
                .iter()
                .any(|modifier| modifier == "PUBLIC")
            || original
                .modifiers()
                .iter()
                .any(|modifier| modifier == "STATIC")
            || original.instantiated_descriptor() != original.declared_erasure_descriptor()
            || original
                .declared_erasure_descriptor()
                .split_once(')')
                .is_none_or(|(_, result)| result != original.invocation_result_descriptor())
            || resolved.as_ref().is_some_and(|call| {
                !call.invocation_is_consistent() || call.kind != CallKind::Instance
            })
        {
            return Err("native Checksum differs from the original instance overload".into());
        }

        let mut current = false;
        for program in [ctx.support_local_type_program, ctx.program] {
            if let Some(scope) = prepared.constructor_body_scope(program)?
                && let Some(method) = scope.method_selection(owner, expr)?
                && checksum_owner(method.original_selection())
                && method.original_selection().original_site() == original.original_site()
            {
                current = true;
                break;
            }
        }
        if !current {
            return Err("native Checksum lacks its authenticated current METHOD frame".into());
        }

        let rust_method = match (
            original.invocation_mode(),
            original.receiver_role(),
            receiver,
        ) {
            (InvocationMode::Interface, ReceiverRole::Expression, Some(receiver))
                if !super_receiver(receiver) =>
            {
                operation.rust_name()
            }
            (InvocationMode::Interface, ReceiverRole::None, None)
                if owner
                    .source_names
                    .as_ref()
                    .is_some_and(|owner| owner.binary == original.caller_binary_owner()) =>
            {
                operation.rust_name()
            }
            (InvocationMode::Special, ReceiverRole::Super, Some(receiver))
                if super_receiver(receiver) =>
            {
                default_body_name(original.declared_erasure_descriptor())
                    .ok_or("native Checksum SPECIAL selection has no default body")?
            }
            _ => {
                return Err(
                    "native Checksum invocation mode or receiver differs from javac".into(),
                );
            }
        };
        let current_this = receiver
            .is_none_or(|receiver| matches!(receiver, Expr::This) || super_receiver(receiver));
        let actual = if current_this {
            let this = current_self_java_type(ctx)
                .ok_or("native Checksum call lacks the current owning receiver")?;
            crate::shape_projection::storage_shape_for_java_type(ctx.representations, this)
        } else {
            physical_call_value_shape(receiver.unwrap(), env, ctx)
        };
        Ok(Plan {
            operation,
            receiver,
            actual,
            rust_method,
        })
    })())
}

pub(super) fn shape(expr: &Expr, env: &ShapeEnv, ctx: LowerCtx<'_>) -> Option<RustSlotShape> {
    let plan = selected_call(expr, env, ctx)?.ok()?;
    Some(result_shape(&plan.operation))
}

fn checked_error(expr: &Expr, env: &ShapeEnv, reason: &str) -> (RustExpr, RustSlotShape) {
    (
        crate::unsupported::compile_error_expr(reason),
        RustSlotShape::for_storage(crate::types::infer_expr_type(expr, env.type_env())),
    )
}

/// Clone an already certified owning header or the header behind a loan. Slot
/// conversion owns reference widening and wraps the copied result for nulls.
pub(super) fn copy_header(
    expr: &Expr,
    actual: &RustSlotShape,
    expected: &RustType,
    env: &ShapeEnv,
    ctx: LowerCtx<'_>,
    refinements: &ExprRefinements,
) -> Option<(RustExpr, RustSlotShape)> {
    let actual = refine_equality_operand_shape(expr, actual.clone(), env, ctx, refinements);
    let mut owned = actual.clone();
    owned.ownership = OwnershipShape::Owned;
    owned.borrow_target = crate::slot_shape::BorrowTarget::Carrier;
    let nullable = owned.optional_element_type().is_some();
    let owned_type = if nullable {
        RustType::Option(Box::new(expected.clone()))
    } else {
        expected.clone()
    };
    let render = |shape| {
        rust_type_for_slot_with_facts_and_representations(shape, ctx.facts, ctx.representations)
    };
    if render(&owned) != owned_type {
        return None;
    }
    let physical = render(&actual);
    let value = lower_expr_with_refinements(expr, env, ctx, refinements);
    let value = apply_result_propagation_policy_from_ctx(value, expr, env, ctx);
    let clone = |ty, arg| {
        function_call_projection(
            RustExpr::raw_leaf(format!(
                "<{} as std::clone::Clone>::clone",
                emit::emit_type(ty)
            )),
            vec![arg],
        )
    };
    let copy = if physical == owned_type {
        clone(&owned_type, force_shared_borrow_projection(value))
    } else if matches!(&physical, RustType::Ref { inner, .. } if inner.as_ref() == &owned_type) {
        clone(&owned_type, value)
    } else if nullable
        && matches!(&physical, RustType::Option(inner)
        if matches!(inner.as_ref(), RustType::Ref { inner, .. } if inner.as_ref() == expected))
    {
        let name = env.fresh_local_name("__java_checksum_header_loan");
        let loan = RustExpr::raw_leaf(format!("&**{name}"));
        receiver_method_call_projection_exact(
            receiver_method_call_projection_exact(value, "as_ref", vec![]),
            "map",
            vec![single_untyped_closure_expr(&name, clone(expected, loan))],
        )
    } else {
        return None;
    };
    Some((
        RustExpr::shaped_as(RustExprShape::OwnedRecovery, Some(owned.clone()), copy),
        owned,
    ))
}

fn argument_slot(java_type: &JavaType) -> RustSlotShape {
    let mut slot = RustSlotShape::for_storage(match java_type {
        JavaType::Primitive(_) => java_type.clone(),
        _ => crate::types::nullable_java_type(java_type.clone()),
    });
    if matches!(java_type, JavaType::Array(_)) {
        slot.native_allocation = crate::storage_strategy::StoragePlacement::new(true, true, true);
    }
    slot
}

pub(super) fn lower(
    expr: &Expr,
    env: &ShapeEnv,
    ctx: LowerCtx<'_>,
    refinements: &ExprRefinements,
) -> Option<(RustExpr, RustSlotShape)> {
    let plan = match selected_call(expr, env, ctx)? {
        Ok(plan) => plan,
        Err(reason) => return Some(checked_error(expr, env, &reason)),
    };
    let implicit_this = Expr::This;
    let receiver = plan
        .receiver
        .filter(|expr| !super_receiver(expr))
        .unwrap_or(&implicit_this);
    let header = RustType::Named("JavaChecksum".into());
    let root = JavaType::Named {
        name: OWNER.into(),
        args: vec![],
    };
    let ownership_target =
        RustSlotShape::for_storage(if plan.actual.optional_element_type().is_some() {
            crate::types::nullable_java_type(root)
        } else {
            root
        });
    let selected_receiver = if checksum_nominal(plan.actual.nominal_java_type(), env, ctx) {
        copy_header(receiver, &plan.actual, &header, env, ctx, refinements)
    } else {
        checksum_source_view::lower_for_slot(receiver, env, ctx, refinements, &ownership_target)
    };
    let Some((receiver, receiver_shape)) = selected_receiver else {
        return Some(checked_error(
            expr,
            env,
            "native Checksum cannot materialize the selected owning receiver",
        ));
    };
    let expected_receiver = if receiver_shape.optional_element_type().is_some() {
        RustType::Option(Box::new(header.clone()))
    } else {
        header
    };
    if receiver_shape.ownership != OwnershipShape::Owned
        || rust_type_for_slot_with_facts_and_representations(
            &receiver_shape,
            ctx.facts,
            ctx.representations,
        ) != expected_receiver
    {
        return Some(checked_error(
            expr,
            env,
            "native Checksum receiver conversion changed its physical ABI",
        ));
    }

    let Expr::Call { args, .. } = expr else {
        unreachable!()
    };
    let mut names = env.clone();
    let receiver_name = names.fresh_local_name("__java_checksum_receiver");
    names.insert_local_shape(receiver_name.clone(), receiver_shape.clone());
    let mut stmts = vec![ordered_assignment_let_stmt(&receiver_name, receiver)];
    let mut arguments = vec![];
    for (argument, formal) in args.iter().zip(plan.operation.params()) {
        let target = argument_slot(&formal);
        let target_type = rust_type_for_slot_with_facts_and_representations(
            &target,
            ctx.facts,
            ctx.representations,
        );
        let retained_header = match &target_type {
            RustType::Option(header) => Some(header.as_ref()),
            _ => None,
        };
        let copied = retained_header.and_then(|header| {
            let actual = physical_call_value_shape(argument, env, ctx);
            copy_header(argument, &actual, header, env, ctx, refinements)
        });
        let value = if let Some((copied, actual)) = copied {
            apply_expr_to_slot_via_plan(copied, actual, &Slot::Argument(target.clone()), ctx.facts)
        } else {
            let value = lower_expr_for_slot_with_refinements(
                argument,
                env,
                Slot::Argument(target.clone()),
                ctx,
                refinements,
            );
            apply_result_propagation_policy_from_ctx(value, argument, env, ctx)
        };
        let name = names.fresh_local_name("__java_checksum_argument");
        names.insert_local_shape(name.clone(), target);
        stmts.push(RustStmt::Let {
            mutable: false,
            name: name.clone(),
            ty: Some(target_type),
            value: Some(value),
        });
        let mut value = RustExpr::Var(name);
        if matches!(&formal, JavaType::Named { name, .. } if name == "java.nio.ByteBuffer") {
            value = receiver_method_call_projection_exact(value, "as_ref", vec![]);
        }
        arguments.push(value);
    }

    // Only after every successful argument evaluation does invocation check
    // the staged receiver for null. No provider or array guard is held here.
    let mut receiver = RustExpr::Var(receiver_name);
    if receiver_shape.optional_element_type().is_some() {
        let some = receiver_method_call_projection_exact(receiver, "as_ref", vec![]);
        let error = RustExpr::raw_leaf(
            "|| JavaException::new(\"NullPointerException\", \"Java null receiver\")",
        );
        let check = receiver_method_call_projection_exact(some, "ok_or_else", vec![error]);
        receiver = apply_result_value_policy_from_ctx(check, ctx);
    }
    let call = receiver_method_call_projection_exact(receiver, plan.rust_method, arguments);
    let value = apply_result_value_policy_from_ctx(call, ctx);
    let result = result_shape(&plan.operation);
    let completion = match ctx.result_propagation_mode {
        ResultPropagationMode::Propagate => RustExprShape::ResultPropagated,
        ResultPropagationMode::UncaughtPanic => RustExprShape::ResultPanicRecovered,
    };
    Some((
        RustExpr::shaped_as(
            completion,
            Some(result.clone()),
            RustExpr::Block {
                stmts,
                tail: Some(Box::new(value)),
            },
        ),
        result,
    ))
}
