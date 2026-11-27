//! Live JVM iteration through a bound statement plan; no collection snapshot.
use super::*;

pub(super) fn lower(
    statement: &Stmt,
    env: &ShapeEnv,
    wrap_returns_in_ok: bool,
    ctx: LowerCtx,
    refinements: &ExprRefinements,
    label: Option<&str>,
) -> RustStmt {
    let attempt = || -> Result<RustStmt, crate::jvm_operation_plan::Frontier> {
        use crate::jvm_operation_plan::Frontier;
        let bound = ctx
            .jvm_world_body
            .ok_or_else(|| Frontier::new("jvm_iteration", "missing bound body"))?;
        let plan = bound.iteration(statement)?;
        let Stmt::EnhancedFor {
            var_name,
            source_var_name,
            ..
        } = statement
        else {
            return Err(Frontier::new(
                "jvm_iteration",
                "not an enhanced-for statement",
            ));
        };
        let mut loop_env = env.clone();
        let access_name = env
            .binding_access_name(source_var_name)
            .map(str::to_owned)
            .unwrap_or_else(|| var_name.clone());
        let iterable_name = loop_env.fresh_local_name("__jvm_live_iterable");
        let iterator_name = loop_env.fresh_local_name("__jvm_live_iterator");
        let raw_name = loop_env.fresh_local_name("__jvm_live_element");
        let binding_shape = ctx
            .representations
            .project_world_slot(&RustSlotShape::conservative(plan.logical_element().clone()));
        if ctx
            .signatures
            .local_plan_by_binding(ctx.current_local_shapes, plan.binding())
            .is_some_and(|local| {
                local.shape().native_allocation != Default::default()
                    || !local.shape().nested_native_allocations.is_empty()
            })
        {
            return Err(Frontier::new(
                "jvm_iteration",
                "loop binding retains a Native allocation contract",
            ));
        }
        insert_enhanced_for_binding_shape(
            ctx,
            &mut loop_env,
            var_name,
            source_var_name,
            &access_name,
            Some(plan.binding()),
            binding_shape,
        );
        let mutable =
            enhanced_for_var_is_assigned(var_name, Some(plan.binding()), plan.body(), ctx)
                || ctx
                    .signatures
                    .local_plan_by_binding(ctx.current_local_shapes, plan.binding())
                    .is_some_and(|plan| plan.binding_mutable());
        let iterable = lower_expr_with_refinements(plan.iterable(), env, ctx, refinements);
        let iterator = jvm_world_ops::iteration_invoke(
            &bound,
            plan.iterator(),
            RustExpr::Var(iterable_name.clone()),
        )?;
        let has_next = jvm_world_ops::iteration_invoke(
            &bound,
            plan.has_next(),
            RustExpr::Var(iterator_name.clone()),
        )?;
        let next = jvm_world_ops::iteration_invoke(
            &bound,
            plan.next(),
            RustExpr::Var(iterator_name.clone()),
        )?;
        let item = jvm_world_ops::iteration_complete(
            &bound,
            plan.element_helpers(),
            RustExpr::Var(raw_name.clone()),
            &loop_env,
        )?;
        let mut body = vec![
            RustStmt::If {
                condition: RustExpr::Unary {
                    op: "!".into(),
                    expr: Box::new(has_next),
                },
                then_body: vec![RustStmt::Break(None)],
                else_body: vec![],
            },
            RustStmt::Let {
                mutable: false,
                name: raw_name,
                ty: None,
                value: Some(next),
            },
            RustStmt::Let {
                mutable,
                name: access_name,
                ty: None,
                value: Some(item),
            },
        ];
        body.extend(lower_block_with_refinements(
            plan.body(),
            &mut loop_env,
            wrap_returns_in_ok,
            ctx,
            refinements,
        ));
        Ok(render_block_stmt(&[
            RustStmt::Let {
                mutable: false,
                name: iterable_name,
                ty: None,
                value: Some(iterable),
            },
            RustStmt::Let {
                mutable: false,
                name: iterator_name,
                ty: None,
                value: Some(iterator),
            },
            RustStmt::Loop {
                label: label.map(str::to_owned),
                body,
            },
        ]))
    };
    attempt().unwrap_or_else(|reason| {
        crate::unsupported::compile_error_stmt(&format!("{}: {}", reason.code(), reason.detail()))
    })
}
