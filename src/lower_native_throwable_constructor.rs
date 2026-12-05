//! Join selected current constructor bodies to the same state operation used
//! by effect planning. Checked completion is consumed before tags/conversions.
use super::*;
use crate::native_throwable_constructor_operation::{self as operation,
    NativeThrowableConstructorStateOperation, NativeThrowableConstructorStateSelection};
use crate::original_java_authority::ConstructorEdgeKind;

fn with_new_operation<R>(expr: &Expr, ctx: LowerCtx<'_>,
    emit: impl FnOnce(&NativeThrowableConstructorStateOperation<'_>) -> R,
) -> Result<Option<R>, String> {
    let Some(prepared) = ctx.prepared_original_types else { return Ok(None); };
    if prepared.constructor_selections().is_none() { return Ok(None); }
    let scope = prepared.constructor_body_scope(ctx.support_local_type_program)?
        .ok_or("native Throwable constructor requires the current owned program body")?;
    let lexical = ctx.inherited_method_declaring_type.map(|owner| owner.name.as_str()).or(ctx.current_type);
    let Some(owner) = lexical.and_then(|name| find_context_type_by_key(scope.current_program(), name))
        else { return Err("native Throwable constructor has no current lexical source owner".into()); };
    let Some(selected) = scope.new_selection_for_type(owner, expr)? else {
        return Err("native Throwable constructor operands do not match their current owned body; replay requires a controlled substitution receipt".into());
    };
    match operation::select(&selected, ctx.facts, ctx.representations.world_plan()) {
        NativeThrowableConstructorStateSelection::Operation(plan) => Ok(Some(emit(&plan))),
        NativeThrowableConstructorStateSelection::NeedsRepair(reason) => Err(format!(
            "native Throwable constructor requires implementation repair: {reason:?}")),
        NativeThrowableConstructorStateSelection::NotSelected => {
            if operation::native_owner(selected.original_selection().target_binary_owner()).is_some()
                || selected.original_selection().declared_erasure_descriptor() == "(Ljava/lang/Throwable;)V" {
                Err("selected Throwable constructor has no current native backend state contract".into())
            } else { Ok(None) }
        }
    }
}

fn complete(value: RustExpr, plan: &NativeThrowableConstructorStateOperation<'_>) -> RustExpr {
    if plan.requires_virtual_cause_text() {
        RustExpr::shaped(RustExprShape::ResultPropagated, RustExpr::Try(Box::new(value)))
    } else { value }
}

pub(super) fn lower_new(expr: &Expr, _class_name: &str, args: &[Expr], env: &ShapeEnv,
    ctx: LowerCtx<'_>, refinements: &ExprRefinements,
) -> Option<RustExpr> {
    match with_new_operation(expr, ctx, |plan| complete(
        lower_platform_exception_constructor_with_state(plan.native_owner(), args, env, ctx, refinements, Some(plan.role())), plan,
    )) {
        Ok(value) => value,
        Err(reason) => Some(crate::unsupported::compile_error_expr(&reason)),
    }
}

pub(super) fn new_requires_checked_text(expr: &Expr, ctx: LowerCtx<'_>) -> Option<bool> {
    with_new_operation(expr, ctx, |plan| plan.requires_virtual_cause_text()).ok().flatten()
}

pub(super) fn lower_super(_class_name: &str, args: &[Expr], env: &ShapeEnv,
    ctx: LowerCtx<'_>, refinements: &ExprRefinements,
) -> Option<RustExpr> {
    let prepared = ctx.prepared_original_types?;
    let ctor = ctx.current_constructor_decl?;
    let index = ctor.original_type_context.as_ref()?;
    let caller = index.named_declaration_at(ctor.span, "constructor_declaration")?;
    let query = || -> Result<Option<RustExpr>, String> {
        if prepared.constructor_selections().is_none() { return Ok(None); }
        let scope = prepared.constructor_body_scope(ctx.support_local_type_program)?
            .ok_or("native Throwable superclass construction requires the current owned program body")?;
        let kind = if matches!(ctor.body.as_ref().and_then(|body| body.statements.first()),
            Some(Stmt::ConstructorInvocation { kind: crate::java_ir::ConstructorInvocationKind::Super, .. })) {
            ConstructorEdgeKind::Super
        } else { ConstructorEdgeKind::ImplicitSuper };
        let Some(selected) = scope.chain_selection(caller, ctor, kind)? else {
            return Err("native Throwable constructor chain does not match its current original constructor declaration".into());
        };
        match operation::select(&selected, ctx.facts, ctx.representations.world_plan()) {
            NativeThrowableConstructorStateSelection::Operation(plan) => Ok(Some(complete(
                lower_platform_exception_constructor_with_state(plan.native_owner(), args, env, ctx, refinements, Some(plan.role())), &plan,
            ))),
            NativeThrowableConstructorStateSelection::NeedsRepair(reason) => Err(format!(
                "native Throwable superclass constructor requires implementation repair: {reason:?}")),
            NativeThrowableConstructorStateSelection::NotSelected => {
                if operation::native_owner(selected.original_selection().target_binary_owner()).is_some()
                    || selected.original_selection().declared_erasure_descriptor() == "(Ljava/lang/Throwable;)V" {
                    Err("selected Throwable superclass constructor has no current native backend state contract".into())
                } else { Ok(None) }
            }
        }
    };
    match query() {
        Ok(value) => value,
        Err(reason) => Some(crate::unsupported::compile_error_expr(&reason)),
    }
}
