//! Checked Java text calls on retained Throwable references. Original method
//! metadata, current body identity, native operation and owning capture are
//! independent joins; a borrowed embedded base is never a virtual receiver.
use super::*;
use crate::native_throwable_text_operation::NativeThrowableTextSlot;

struct Plan {
    slot: NativeThrowableTextSlot,
    lexical_native_body: bool,
    produced: RustSlotShape,
}

fn selection(expr: &Expr, ctx: LowerCtx<'_>) -> Option<Result<Plan, String>> {
    let Expr::Call { origin, .. } = expr else {
        return None;
    };
    let site = origin.original_site()?;
    let prepared = ctx.prepared_original_types?;
    let original = match prepared
        .method_selections()?
        .selection_for_call_snapshot(site)
    {
        Ok(Some(original)) => original,
        Ok(None) => return None,
        Err(reason) => return Some(Err(reason)),
    };
    let (slot, lexical_native_body) =
        crate::resolve::native_throwable_text_operation(original, ctx.facts)?;
    let verify = || {
        if ctx.representations.world_plan().is_jvm() {
            return Err(
                "checked Throwable text requires the selected native execution world".into(),
            );
        }
        if let Some((owner, field)) = ctx.current_field_initializer {
            if !current_field_initializer_origin_is_valid(owner, field, ctx)
                || !matches!(site.executable_context(),
                    crate::original_java_authority::OriginalExecutableContext::FieldInitializer { field: selected, .. }
                    if field.original_type_use.as_ref().map(|origin| origin.declaration()) == Some(selected))
            {
                return Err(
                    "checked Throwable text call belongs to a different emitting field initializer"
                        .into(),
                );
            }
        }
        if let Some(initializer) = ctx.current_initializer_type_scope {
            if initializer
                .proof
                .and_then(|proof| proof.method_call_context(expr))
                .as_ref()
                != Some(site.executable_context())
            {
                return Err(
                    "checked Throwable text call belongs to a different emitting initializer block"
                        .into(),
                );
            }
        }
        // A genuine call node in another saved method cannot donate that
        // method's selection to the current emitting executable.
        let frame = ctx
            .current_method_decl
            .and_then(|method| {
                method
                    .original_type_context
                    .as_ref()
                    .and_then(|index| index.named_declaration_at(method.span, "method_declaration"))
            })
            .or_else(|| {
                ctx.current_constructor_decl.and_then(|constructor| {
                    constructor
                        .original_type_context
                        .as_ref()
                        .and_then(|index| {
                            index.named_declaration_at(constructor.span, "constructor_declaration")
                        })
                })
            });
        if let Some(frame) = frame
            && site.executable_context()
                != &crate::original_java_authority::OriginalExecutableContext::NamedCallable(
                    frame.clone(),
                )
        {
            return Err(
                "checked Throwable text call belongs to a different emitting executable".into(),
            );
        }
        let lexical = ctx
            .inherited_method_declaring_type
            .map(|owner| owner.name.as_str())
            .or(ctx.current_type)
            .ok_or("checked Throwable text lacks its lexical SOURCE owner")?;
        let owner = find_context_type_decl_by_erased_name(ctx, lexical)
            .ok_or("checked Throwable text lacks its current lexical declaration")?;
        let mut current = false;
        for program in [ctx.support_local_type_program, ctx.program] {
            if let Some(scope) = prepared.constructor_body_scope(program)?
                && scope.method_selection(owner, expr)?.is_some()
            {
                current = true;
                break;
            }
        }
        if !current {
            return Err(
                "checked Throwable text call differs from its authenticated current body".into(),
            );
        }
        let nullable = slot.result_nullability(lexical_native_body)
            == crate::facts::NullabilityState::MaybeNull;
        let produced = value_shape(if nullable {
            JavaType::Nullable(Box::new(JavaType::String))
        } else {
            JavaType::String
        });
        Ok(Plan {
            slot,
            lexical_native_body,
            produced,
        })
    };
    Some(verify())
}

pub(super) fn shape(expr: &Expr, ctx: LowerCtx<'_>) -> Option<RustSlotShape> {
    selection(expr, ctx).map(|selection| {
        selection
            .map(|plan| plan.produced)
            .unwrap_or_else(|_| value_shape(JavaType::Nullable(Box::new(JavaType::String))))
    })
}

pub(super) fn lower(
    expr: &Expr,
    env: &ShapeEnv,
    ctx: LowerCtx<'_>,
    refinements: &ExprRefinements,
) -> Option<(RustExpr, RustSlotShape)> {
    let selected = selection(expr, ctx)?;
    let plan = match selected {
        Ok(plan) => plan,
        Err(reason) => {
            return Some((
                crate::unsupported::compile_error_expr(&reason),
                value_shape(JavaType::Nullable(Box::new(JavaType::String))),
            ));
        }
    };
    let repair = |reason: &str| {
        Some((
            crate::unsupported::compile_error_expr(reason),
            plan.produced.clone(),
        ))
    };
    let Expr::Call { receiver, .. } = expr else {
        unreachable!()
    };
    let receiver = receiver.as_deref().unwrap_or(&Expr::This);
    let shape = if matches!(receiver, Expr::This | Expr::Super) {
        let Some(java) = current_self_java_type(ctx) else {
            return repair("checked Throwable text lacks its current receiver type");
        };
        crate::shape_projection::storage_shape_for_java_type(ctx.representations, java)
    } else {
        physical_call_value_shape(receiver, env, ctx)
    };
    if source_throwable::authenticated(crate::types::without_nullable(&shape.java_ty), ctx) {
        let Some(owner) = concrete_java_type_name(crate::types::without_nullable(&shape.java_ty))
            .and_then(|owner| find_context_type_decl_by_erased_name(ctx, owner))
        else {
            return repair("checked Throwable text lacks its exact SOURCE receiver declaration");
        };
        match source_throwable_virtual_text::prepare_current_contract(owner, ctx) {
            Ok(Some(_)) => {}
            _ => {
                return repair(
                    "checked Throwable text SOURCE receiver lacks its exact prepared text contract",
                );
            }
        }
    }
    let Some(captured) =
        native_throwable_init_cause::capture(receiver, &shape, env, ctx, refinements)
    else {
        return repair(
            "checked Throwable text requires its actual canonical owning receiver capture",
        );
    };
    if ctx.result_propagation_mode != ResultPropagationMode::Propagate {
        return repair("checked Throwable text requires its solved fallible completion bridge");
    }
    let local = env.fresh_local_name("__java_throwable_text_receiver");
    let diagnostic = source_parameter_null_diagnostic(expr, env, ctx);
    let message = diagnostic
        .as_ref()
        .map(|diagnostic| diagnostic.message.as_str())
        .unwrap_or("Java null receiver");
    let checked_receiver = apply_result_value_policy_from_ctx(
        receiver_method_call_projection_exact(
            RustExpr::Var(local.clone()),
            "ok_or_else",
            vec![RustExpr::Closure {
                is_move: false,
                params: vec![],
                return_type: None,
                body: RustClosureBody::Expr(Box::new(
                    crate::exception_lowering::new_exception_expr(
                        "NullPointerException",
                        rust_string_literal_projection(message),
                    ),
                )),
            }],
        ),
        ctx,
    );
    let checked = receiver_method_call_projection_exact(
        checked_receiver,
        plan.slot.checked_helper(plan.lexical_native_body),
        vec![],
    );
    let value = RustExpr::Block {
        stmts: vec![ordered_assignment_let_stmt(&local, captured)],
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

/// Resolve Java's implicit instance receiver before a native inherited call
/// can become a free Rust function. This is separate from the text slots:
/// getCause uses the existing native state projection, with no text callback.
pub(super) fn implicit_native_receiver(expr: &Expr, ctx: LowerCtx<'_>) -> Option<Expr> {
    let Expr::Call {
        origin,
        receiver: None,
        name,
        args,
        type_args,
        resolved,
    } = expr
    else {
        return None;
    };
    if !args.is_empty() || !type_args.is_empty() {
        return None;
    }
    let prepared = ctx.prepared_original_types?;
    let lexical = ctx
        .inherited_method_declaring_type
        .map(|owner| owner.name.as_str())
        .or(ctx.current_type)?;
    let owner = find_context_type_decl_by_erased_name(ctx, lexical)?;
    let current = current_self_java_type(ctx)?;
    if !source_throwable::authenticated(&current, ctx) {
        return None;
    }
    let mut selected = None;
    for program in [ctx.support_local_type_program, ctx.program] {
        if let Some(scope) = prepared.constructor_body_scope(program).ok().flatten()
            && let Some(method) = scope.method_selection(owner, expr).ok().flatten()
        {
            selected = Some(method);
            break;
        }
    }
    let selected = selected?;
    let original = selected.original_selection();
    if original.target_origin() != "CLASS"
        || original.target_module() != "java.base"
        || original.target_binary_owner() != "java.lang.Throwable"
        || original.java_name() != "getCause"
        || original.declared_erasure_descriptor() != "()Ljava/lang/Throwable;"
        || original.invocation_mode() != crate::original_java_authority::InvocationMode::Virtual
        || !crate::native_operation_backend::default_owner("java.lang.Throwable", ctx.facts)
        || !crate::native_operation_backend::default_member(
            "java.lang.Throwable",
            "getCause",
            0,
            &[],
            ctx.facts,
        )
    {
        return None;
    }
    // The existing native state projection cannot bypass a compiled virtual
    // override. Retain the unresolved repair rather than inventing dispatch.
    if ctx
        .support_local_type_program
        .types
        .iter()
        .flat_map(type_decl_and_nested_types)
        .any(|ty| {
            source_or_jdk_subtype_reaches_in_lower_ctx(&ty.name, lexical, ctx)
                && ty.members.iter().any(|member| {
                    matches!(member, Member::Method(method)
                if method.name == "getCause" && method.params.is_empty()
                    && !method.modifiers.contains(&Modifier::Static))
                })
        })
    {
        return None;
    }
    Some(Expr::Call {
        origin: origin.clone(),
        receiver: Some(Box::new(Expr::This)),
        name: name.clone(),
        args: args.clone(),
        type_args: type_args.clone(),
        resolved: resolved.clone(),
    })
}

#[cfg(test)]
#[path = "lower_native_throwable_text_tests.rs"]
mod contracts;
