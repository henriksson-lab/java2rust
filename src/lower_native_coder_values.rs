//! Checked native result/action operations. No constructor or coder export grant.
use super::*;
use crate::native_coder_value_provider::{self as provider, Kind, Operation};
use crate::original_java_authority::{
    FieldReceiverRole, InvocationMode, OriginalExecutableContext, ReceiverRole,
};
struct Plan<'a> {
    kind: Kind,
    operation: Option<Operation>,
    constant: Option<&'static str>,
    receiver: Option<&'a Expr>,
    evaluate_receiver: bool,
    actual: Option<RustSlotShape>,
}
fn spelling(expr: &Expr) -> Option<String> {
    match expr {
        Expr::Var(n, _) => Some(n.clone()),
        Expr::FieldAccess(p, n, _) => Some(format!("{}.{}", spelling(p)?, n)),
        _ => None,
    }
}
fn hint(expr: &Expr, env: &ShapeEnv, ctx: LowerCtx<'_>) -> Option<Kind> {
    let (receiver, member) = match expr {
        Expr::Call { receiver, name, .. } => (receiver.as_deref(), name.as_str()),
        Expr::FieldAccess(r, n, _) => (Some(r.as_ref()), n.as_str()),
        Expr::Var(n, _) => (None, n.as_str()),
        _ => return None,
    };
    if let Some(receiver) = receiver {
        if let Some(name) = spelling(receiver) {
            let ty = JavaType::Named { name, args: vec![] };
            if let Some(recipe) = provider::selected_in_env(&ty, env.type_env(), ctx.facts) {
                return Some(recipe.kind());
            }
        }
        if matches!(expr, Expr::Call { .. }) {
            let actual = physical_call_value_shape(receiver, env, ctx);
            if let Some(recipe) =
                provider::selected_in_env(&actual.java_ty, env.type_env(), ctx.facts)
            {
                return Some(recipe.kind());
            }
        }
    } else if let Some(owner) = env.type_env().static_member_import_owner(member) {
        return provider::selected(owner, ctx.facts).map(|p| p.kind());
    }
    None
}
fn context(expr: &Expr, owner: &TypeDecl, ctx: LowerCtx<'_>) -> Option<OriginalExecutableContext> {
    let same_body = |a: &Option<Block>, b: &Option<Block>| match (a, b) {
        (Some(a), Some(b)) => crate::original_java_authority::exact_block_image(a, b),
        (None, None) => true,
        _ => false,
    };
    let mut actual = false;
    crate::semantic_analysis::walk_type_exprs(owner, &mut |e| {
        actual |= std::ptr::eq(e, expr);
    });
    if !actual {
        return None;
    }
    if let Some((field_owner, field)) = ctx.current_field_initializer {
        if !std::ptr::eq(field_owner, owner)
            || !current_field_initializer_origin_is_valid(field_owner, field, ctx)
        {
            return None;
        }
        let selected = match expr {
            Expr::Call { origin, .. } => origin.original_site()?.executable_context(),
            Expr::Var(_, origin) | Expr::FieldAccess(_, _, origin) => {
                origin.field_selection_site()?.executable_context()
            }
            _ => return None,
        };
        let OriginalExecutableContext::FieldInitializer {
            field: selected_field,
            ..
        } = selected
        else {
            return None;
        };
        return (field.original_type_use.as_ref()?.declaration() == selected_field)
            .then(|| selected.clone());
    }
    if let Some(init) = ctx.current_initializer_type_scope {
        if !std::ptr::eq(init.owner,owner)||!owner.members.iter().any(|m|matches!(m,Member::InstanceInitializer(i) if std::ptr::eq(i.analysis_frame(),init.frame)))
            ||ctx.current_method_decl.is_none_or(|m|m!=init.frame||!same_body(&m.body,&init.frame.body)){return None;}
        let proof = init.proof?;
        return match expr {
            Expr::Call { .. } => proof.method_call_context(expr),
            _ => proof.field_selection_context(expr),
        };
    }
    if let Some(m) = ctx.current_method_decl {
        if !owner.members.iter().any(
            |a| matches!(a,Member::Method(actual) if actual==m&&same_body(&actual.body,&m.body)),
        ) {
            return None;
        }
        return m
            .original_type_context
            .as_ref()?
            .named_declaration_at(m.span, "method_declaration")
            .cloned()
            .map(OriginalExecutableContext::NamedCallable);
    }
    let c = ctx.current_constructor_decl?;
    if !owner.members.iter().any(
        |a| matches!(a,Member::Constructor(actual) if actual==c&&same_body(&actual.body,&c.body)),
    ) {
        return None;
    }
    c.original_type_context
        .as_ref()?
        .named_declaration_at(c.span, "constructor_declaration")
        .cloned()
        .map(OriginalExecutableContext::NamedCallable)
}
fn selection<'a>(
    expr: &'a Expr,
    env: &ShapeEnv,
    ctx: LowerCtx<'a>,
) -> Option<(RustSlotShape, Result<Plan<'a>, String>)> {
    if ctx.representations.world_plan().is_jvm() {
        return None;
    }
    let field = matches!(expr,Expr::Var(n,_)|Expr::FieldAccess(_,n,_) if Kind::ALL.into_iter().any(|k|k.constants().contains(&n.as_str())));
    let call = matches!(expr,Expr::Call{name,..} if Kind::ALL.into_iter().any(|k|k.operation(name).is_some()));
    if !field && !call {
        return None;
    }
    let prepared = ctx.prepared_original_types;
    let method_original = if let (Some(p), Expr::Call { origin, .. }) = (prepared, expr) {
        origin.original_site().and_then(|site| {
            p.method_selections()?
                .selection_for_call_snapshot(site)
                .ok()
                .flatten()
        })
    } else {
        None
    };
    let field_original = if let (Some(p), Expr::Var(_, origin) | Expr::FieldAccess(_, _, origin)) =
        (prepared, expr)
    {
        origin.field_selection_site().and_then(|site| {
            p.field_selections()?
                .selection_for_field_snapshot(site)
                .ok()
                .flatten()
        })
    } else {
        None
    };
    // A genuine SOURCE/foreign observation is authoritative even when its
    // default-package binary leaf has the same spelling as a platform alias.
    if method_original.is_some_and(|m| {
        m.target_origin() != "CLASS"
            || m.target_module() != "java.base"
            || m.target_source_owner().is_some()
            || m.target_source_declaration().is_some()
    }) || field_original.is_some_and(|f| {
        f.target_origin() != "CLASS"
            || f.target_module() != "java.base"
            || f.target_source_owner().is_some()
            || f.target_source_declaration().is_some()
    }) {
        return None;
    }
    let selected_kind = method_original
        .and_then(|m| {
            Kind::ALL
                .into_iter()
                .find(|k| k.owner() == m.target_binary_owner())
        })
        .or_else(|| {
            field_original.and_then(|f| {
                Kind::ALL
                    .into_iter()
                    .find(|k| k.owner() == f.target_binary_owner())
            })
        });
    let kind = selected_kind.or_else(|| hint(expr, env, ctx))?;
    // A real foreign/SOURCE selection is not a missing native observation.
    if method_original.is_some_and(|m| {
        Kind::ALL
            .into_iter()
            .find(|k| k.owner() == m.target_binary_owner())
            .is_none()
    }) || field_original.is_some_and(|f| {
        Kind::ALL
            .into_iter()
            .find(|k| k.owner() == f.target_binary_owner())
            .is_none()
    }) {
        return None;
    }
    // A selected replacement owns its own executable recipe. Original Java
    // declaration metadata must not seize that call/field for the native ABI.
    if provider::selected(kind.owner(), ctx.facts).is_none() {
        return None;
    }
    if let Some(selected) = field_original {
        if !provider::constant_current(kind, selected.name(), ctx.facts) {
            return None;
        }
    }
    let operation = if let Expr::Call { name, .. } = expr {
        kind.operation(name)
    } else {
        None
    };
    let produced = RustSlotShape::for_storage(
        operation
            .map(|op| op.returned())
            .unwrap_or_else(|| kind.java_type()),
    );
    let checked = (|| -> Result<Plan<'a>, String> {
        let prepared =
            prepared.ok_or("native coder value requires its owned original selection")?;
        let lexical = ctx
            .inherited_method_declaring_type
            .map(|t| t.name.as_str())
            .or(ctx.current_type)
            .ok_or("native coder value lacks lexical owner")?;
        let owner = find_context_type_decl_by_erased_name(ctx, lexical)
            .ok_or("native coder value lacks current SOURCE owner")?;
        let emitting = context(expr, owner, ctx)
            .ok_or("native coder value differs from its current emitting frame")?;
        if provider::selected(kind.owner(), ctx.facts).is_none() {
            return Err("native coder value lost its current native provider".into());
        }
        for program in [ctx.support_local_type_program, ctx.program] {
            let Some(scope) = prepared
                .constructor_body_scope(program)
                .map_err(|e| e.to_string())?
            else {
                continue;
            };
            if field {
                let Some(current) = scope
                    .field_selection_in_context(owner, &emitting, expr)
                    .map_err(|e| e.to_string())?
                else {
                    continue;
                };
                let s = current.original_selection();
                let descriptor = format!("L{};", kind.owner().replace('.', "/"));
                if s.target_binary_owner() != kind.owner()
                    || s.target_canonical_owner() != kind.owner()
                    || s.target_origin() != "CLASS"
                    || s.target_module() != "java.base"
                    || s.target_source_owner().is_some()
                    || s.target_source_declaration().is_some()
                    || !s.is_static()
                    || !s.is_final()
                    || !s.modifiers().iter().any(|m| m == "PUBLIC")
                    || s.declared_erasure_descriptor() != descriptor
                    || s.use_erasure_descriptor() != descriptor
                    || !provider::constant_current(kind, s.name(), ctx.facts)
                {
                    return Err(
                        "native coder constant differs from its original public static final field"
                            .into(),
                    );
                }
                let constant = kind
                    .constants()
                    .iter()
                    .copied()
                    .find(|n| *n == s.name())
                    .ok_or("unknown native coder constant")?;
                let receiver = if let Expr::FieldAccess(r, _, _) = expr {
                    Some(r.as_ref())
                } else {
                    None
                };
                return Ok(Plan {
                    kind,
                    operation: None,
                    constant: Some(constant),
                    receiver,
                    evaluate_receiver: s.receiver_role() == FieldReceiverRole::Value,
                    actual: None,
                });
            }
            let Some(current) = scope
                .method_selection(owner, expr)
                .map_err(|e| e.to_string())?
            else {
                continue;
            };
            let s = current.original_selection();
            let op = operation.ok_or("unimplemented native coder operation")?;
            let Expr::Call {
                receiver,
                args,
                type_args,
                resolved,
                origin,
                ..
            } = expr
            else {
                unreachable!()
            };
            if origin
                .original_site()
                .is_none_or(|site| site.executable_context() != &emitting)
                || !type_args.is_empty()
                || s.target_binary_owner() != kind.owner()
                || s.target_origin() != "CLASS"
                || s.target_module() != "java.base"
                || s.target_source_owner().is_some()
                || s.target_source_declaration().is_some()
                || s.java_name() != op.java
                || s.declared_erasure_descriptor() != op.descriptor
                || s.instantiated_descriptor() != op.descriptor
                || s.invocation_result_descriptor() != op.result
                || !s.modifiers().iter().any(|m| m == "PUBLIC")
                || args.len() != op.params().len()
                || resolved.as_ref().is_some_and(|r| {
                    !r.invocation_is_consistent()
                        || r.rust_name != crate::parser::to_snake_case(op.java)
                        || r.arg_target_types != op.params()
                        || provider::kind(&r.declaring_type) != Some(kind)
                        || r.kind
                            != if op.is_static {
                                CallKind::Static
                            } else {
                                CallKind::Instance
                            }
                })
            {
                return Err("native coder method differs from its exact original operation".into());
            }
            if op.is_static {
                if s.invocation_mode() != InvocationMode::Static {
                    return Err("native coder factory is not a static invocation".into());
                }
                return Ok(Plan {
                    kind,
                    operation: Some(op),
                    constant: None,
                    receiver: receiver.as_deref(),
                    evaluate_receiver: s.receiver_role() == ReceiverRole::Expression,
                    actual: None,
                });
            }
            let receiver = receiver
                .as_deref()
                .ok_or("native coder accessor requires its actual receiver")?;
            if s.invocation_mode() != InvocationMode::Virtual
                || s.receiver_role() != ReceiverRole::Expression
            {
                return Err("native coder accessor receiver role changed".into());
            }
            let actual = physical_call_value_shape(receiver, env, ctx);
            if provider::selected_in_env(&actual.java_ty, env.type_env(), ctx.facts)
                .is_none_or(|p| p.kind() != kind)
                || actual.view != ViewShape::Native
                || actual.dispatch != DispatchShape::Concrete
                || actual.native_allocation.shared()
            {
                return Err("native coder accessor lacks its canonical reference carrier".into());
            }
            return Ok(Plan {
                kind,
                operation: Some(op),
                constant: None,
                receiver: Some(receiver),
                evaluate_receiver: false,
                actual: Some(actual),
            });
        }
        Err("native coder value has no exact current original field/method selection".into())
    })();
    Some((produced, checked))
}
pub(super) fn shape(expr: &Expr, env: &ShapeEnv, ctx: LowerCtx<'_>) -> Option<RustSlotShape> {
    let (shape, plan) = selection(expr, env, ctx)?;
    plan.ok().map(|_| shape)
}
pub(super) fn lower(
    expr: &Expr,
    env: &ShapeEnv,
    ctx: LowerCtx<'_>,
    refinements: &ExprRefinements,
) -> Option<(RustExpr, RustSlotShape)> {
    let (produced, plan) = selection(expr, env, ctx)?;
    let plan = match plan {
        Ok(p) => p,
        Err(e) => return Some((crate::unsupported::compile_error_expr(&e), produced)),
    };
    let mut stmts = Vec::new();
    if plan.evaluate_receiver {
        let source = plan.receiver?;
        let value = lower_expr_with_refinements(source, env, ctx, refinements);
        let value = apply_result_propagation_policy_from_ctx(value, source, env, ctx);
        stmts.push(RustStmt::Let {
            mutable: false,
            name: env.fresh_local_name("__java_coder_static_receiver"),
            ty: None,
            value: Some(value),
        });
    }
    let value = if let Some(constant) = plan.constant {
        RustExpr::path([plan.kind.physical(), constant])
    } else {
        let op = plan.operation?;
        let Expr::Call { args, .. } = expr else {
            unreachable!()
        };
        let mut arguments = Vec::new();
        for (arg, ty) in args.iter().zip(op.params()) {
            let value = lower_expr_for_slot_with_refinements(
                arg,
                env,
                Slot::Argument(RustSlotShape::for_storage(ty)),
                ctx,
                refinements,
            );
            let name = env.fresh_local_name("__java_coder_argument");
            stmts.push(RustStmt::Let {
                mutable: false,
                name: name.clone(),
                ty: None,
                value: Some(value),
            });
            arguments.push(RustExpr::Var(name));
        }
        let value = if op.is_static {
            function_call_projection(RustExpr::path([plan.kind.physical(), op.rust]), arguments)
        } else {
            let receiver = plan.receiver?;
            let value =
                lower_expr_with_refinements(receiver, env, ctx, &ExprRefinements::default());
            let value = apply_result_propagation_policy_from_ctx(value, receiver, env, ctx);
            let value = if plan.actual.as_ref()?.optional_element_type().is_some() {
                let checked = receiver_method_call_projection_exact(
                    receiver_method_call_projection_exact(value, "as_ref", vec![]),
                    "ok_or_else",
                    vec![RustExpr::Closure {
                        is_move: false,
                        params: vec![],
                        return_type: None,
                        body: RustClosureBody::Expr(Box::new(
                            crate::exception_lowering::new_exception_expr(
                                "NullPointerException",
                                rust_string_literal_projection("Java null receiver"),
                            ),
                        )),
                    }],
                );
                apply_result_value_policy_from_ctx(checked, ctx)
            } else {
                value
            };
            receiver_method_call_projection_exact(value, op.rust, arguments)
        };
        if op.checked {
            apply_result_value_policy_from_ctx(value, ctx)
        } else {
            value
        }
    };
    let value = if stmts.is_empty() {
        value
    } else {
        RustExpr::Block {
            stmts,
            tail: Some(Box::new(value)),
        }
    };
    Some((
        RustExpr::shaped_as(
            if plan.operation.is_some_and(|op| op.checked) {
                if ctx.result_propagation_mode == ResultPropagationMode::Propagate {
                    RustExprShape::ResultPropagated
                } else {
                    RustExprShape::ResultPanicRecovered
                }
            } else {
                RustExprShape::PlainValue
            },
            Some(produced.clone()),
            value,
        ),
        produced,
    ))
}
#[cfg(test)]
#[path = "lower_native_coder_value_contracts.rs"]
mod contracts;
