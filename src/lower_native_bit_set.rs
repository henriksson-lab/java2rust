//! Native BitSet operations selected by an original instance-call receipt.
use super::*;
use crate::original_java_authority::{InvocationMode, ReceiverRole};
use crate::runtime_support::{RuntimeNeed, RuntimeNeeds};
use crate::stdlib::native_bit_set_facts::{self as operations, OWNER, Operation};

pub(super) fn nominal(ty: &JavaType, env: &ShapeEnv, ctx: LowerCtx<'_>) -> bool {
    let JavaType::Named { name, args } = crate::types::without_nullable(ty) else {
        return false;
    };
    args.is_empty()
        && !env.type_env().is_type_parameter_name(name)
        && env.type_env().static_type_alias(name).unwrap_or(name) == OWNER
        && !crate::call_plan::java_type_owner_is_parsed_source(name, env.type_env(), ctx.facts)
}

fn selected<'a>(
    expr: &'a Expr,
    env: &ShapeEnv,
    ctx: LowerCtx<'a>,
) -> Option<(&'a Expr, Operation)> {
    let Expr::Call { receiver: Some(receiver), args, origin, type_args, .. } = expr else {
        return None;
    };
    if ctx.representations.world_plan().is_jvm() || !type_args.is_empty() {
        return None;
    }
    let prepared = ctx.prepared_original_types?;
    let site = origin.original_site()?;
    let original = prepared.method_selections()?.selection_for_call_snapshot(site).ok().flatten()?;
    if original.target_binary_owner() != OWNER
        || original.target_module() != "java.base"
        || original.target_origin() != "CLASS"
        || original.target_source_owner().is_some()
        || original.target_source_declaration().is_some()
        || original.invocation_mode() != InvocationMode::Virtual
        || original.receiver_role() != ReceiverRole::Expression
        || original.declared_varargs()
        || original.instantiated_descriptor() != original.declared_erasure_descriptor()
        || original.argument_descriptors().len() != args.len()
        || !original.modifiers().iter().any(|modifier| modifier == "PUBLIC")
        || original.modifiers().iter().any(|modifier| modifier == "STATIC")
        || !nominal(physical_call_value_shape(receiver, env, ctx).nominal_java_type(), env, ctx)
    {
        return None;
    }
    let operation = operations::selected_operation(original.java_name(), original.declared_erasure_descriptor())?;
    if operation.2.len() != args.len()
        || !crate::native_operation_backend::default_owner(OWNER, ctx.facts)
        || !crate::native_operation_backend::default_member(
            OWNER, original.java_name(), args.len(), &[], ctx.facts,
        )
    {
        return None;
    }
    let lexical = ctx.inherited_method_declaring_type.map(|ty| ty.name.as_str()).or(ctx.current_type)?;
    let owner = find_context_type_decl_by_erased_name(ctx, lexical)?;
    let emitting = native_charset_coders::context(expr, owner, ctx)?;
    if site.executable_context() != &emitting {
        return None;
    }
    let authenticated = [ctx.support_local_type_program, ctx.program].into_iter().any(|program| {
        prepared.constructor_body_scope(program).ok().flatten()
            .and_then(|scope| scope.method_selection(owner, expr).ok().flatten())
            .is_some_and(|method| method.original_selection().original_site() == site)
    });
    authenticated.then_some((receiver, operation))
}

fn selected_value<'a>(
    expr: &'a Expr,
    env: &ShapeEnv,
    ctx: LowerCtx<'a>,
) -> Option<(&'a Expr, &'a Expr, Operation, bool)> {
    if let Expr::Cast { origin, ty, expr: operand } = expr {
        // BitSet.clone's original Object result is proven to carry the
        // exact builtin BitSet allocation. The requested cast must name
        // that same unshadowed owner and be present in original syntax.
        origin.original_site()?;
        if !nominal(ty, env, ctx) {
            return None;
        }
        let (receiver, mut operation) = selected(operand, env, ctx)?;
        if operation.1 != "clone_java" {
            return None;
        }
        operation.3 = JavaType::Named { name: OWNER.into(), args: vec![] };
        return Some((operand, receiver, operation, false));
    }
    let (receiver, operation) = selected(expr, env, ctx)?;
    let erase_clone = operation.1 == "clone_java";
    Some((expr, receiver, operation, erase_clone))
}

pub(super) fn shape(expr: &Expr, env: &ShapeEnv, ctx: LowerCtx<'_>) -> Option<RustSlotShape> {
    let (_, _, operation, _) = selected_value(expr, env, ctx)?;
    Some(RustSlotShape::for_storage(operation.3))
}

pub(super) fn lower(
    expr: &Expr,
    env: &ShapeEnv,
    ctx: LowerCtx<'_>,
    refinements: &ExprRefinements,
) -> Option<(RustExpr, RustSlotShape)> {
    let (call, receiver, (_, method, formals, returns, _), erase_clone) = selected_value(expr, env, ctx)?;
    let shape = RustSlotShape::for_storage(returns);
    let receiver_actual = physical_call_value_shape(receiver, env, ctx);
    let header = RustType::Named("BitSet".into());
    let Some((receiver, receiver_shape)) =
        native_checksum_calls::copy_header(receiver, &receiver_actual, &header, env, ctx, refinements)
    else {
        return Some((crate::unsupported::compile_error_expr(
            "selected native BitSet receiver lacks its owning header"), shape));
    };
    let Expr::Call { args, .. } = call else { unreachable!() };
    let mut names = env.clone();
    let receiver_name = names.fresh_local_name("__java_bit_set_receiver");
    names.insert_local_shape(receiver_name.clone(), receiver_shape.clone());
    let mut stmts = vec![ordered_assignment_let_stmt(&receiver_name, receiver)];
    let mut arguments = vec![];
    for (argument, formal) in args.iter().zip(formals) {
        let ty = match *formal {
            "int" => JavaType::Primitive(PrimitiveType::Int),
            "boolean" => JavaType::Primitive(PrimitiveType::Boolean),
            OWNER => crate::types::nullable_java_type(JavaType::Named { name: OWNER.into(), args: vec![] }),
            _ => unreachable!("selected native BitSet formal"),
        };
        let target = RustSlotShape::for_storage(ty);
        let copied = (*formal == OWNER).then(|| {
            let actual = physical_call_value_shape(argument, env, ctx);
            native_checksum_calls::copy_header(argument, &actual, &header, env, ctx, refinements)
        }).flatten();
        let value = if let Some((value, actual)) = copied {
            apply_expr_to_slot_via_plan(value, actual, &Slot::Argument(target.clone()), ctx.facts)
        } else {
            let value = lower_expr_for_slot_with_refinements(
                argument, env, Slot::Argument(target.clone()), ctx, refinements,
            );
            apply_result_propagation_policy_from_ctx(value, argument, env, ctx)
        };
        let name = names.fresh_local_name("__java_bit_set_argument");
        let target_type = rust_type_for_slot_with_facts_and_representations(
            &target, ctx.facts, ctx.representations,
        );
        names.insert_local_shape(name.clone(), target);
        stmts.push(RustStmt::Let {
            mutable: false, name: name.clone(), ty: Some(target_type), value: Some(value),
        });
        let value = RustExpr::Var(name);
        arguments.push(if *formal == OWNER {
            receiver_method_call_projection_exact(value, "as_ref", vec![])
        } else {
            value
        });
    }
    let mut receiver = RustExpr::Var(receiver_name);
    if receiver_shape.optional_element_type().is_some() {
        let borrowed = receiver_method_call_projection_exact(receiver, "as_ref", vec![]);
        let error = RustExpr::raw_leaf(
            "|| JavaException::new(\"NullPointerException\", \"Java null receiver\")",
        );
        let check = receiver_method_call_projection_exact(borrowed, "ok_or_else", vec![error]);
        receiver = apply_result_value_policy_from_ctx(check, ctx);
    }
    let mut value = receiver_method_call_projection_exact(receiver, method, arguments);
    if method.ends_with("_result") {
        value = apply_result_value_policy_from_ctx(value, ctx);
    }
    if erase_clone {
        value = function_call_projection(
            RustExpr::path(["java_erase_native_reference"]), vec![value],
        );
        value = RuntimeNeeds::one(RuntimeNeed::ErasedObjectCore).preserve(value);
    }
    if method == "stream" {
        value = RuntimeNeeds::one(RuntimeNeed::NativeBitSetStreams).preserve(value);
    }
    let completion = match ctx.result_propagation_mode {
        ResultPropagationMode::Propagate => RustExprShape::ResultPropagated,
        ResultPropagationMode::UncaughtPanic => RustExprShape::ResultPanicRecovered,
    };
    Some((
        RustExpr::shaped_as(completion, Some(shape.clone()), RustExpr::Block {
            stmts, tail: Some(Box::new(value)),
        }),
        shape,
    ))
}
