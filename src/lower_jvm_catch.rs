//! JVM catch-only completion. All protected calls keep the real Error carrier.
use super::*;
fn call(name: &[&str], args: Vec<RustExpr>) -> RustExpr {
    RustExpr::Call {
        function: Box::new(RustExpr::path(name.iter().copied())),
        args,
    }
}
fn borrow(value: RustExpr) -> RustExpr {
    RustExpr::Unary {
        op: "&".into(),
        expr: Box::new(value),
    }
}
fn block(stmts: Vec<RustStmt>, tail: RustExpr) -> RustExpr {
    RustExpr::Block {
        stmts,
        tail: Some(Box::new(tail)),
    }
}
fn ok(value: RustExpr) -> RustExpr {
    call(&["Ok"], vec![value])
}
fn normal() -> RustExpr {
    call(
        &["std", "ops", "ControlFlow", "Continue"],
        vec![RustExpr::Tuple(vec![])],
    )
}
pub(super) fn returned(value: Option<RustExpr>) -> RustExpr {
    call(
        &["std", "ops", "ControlFlow", "Break"],
        vec![value.unwrap_or(RustExpr::Tuple(vec![]))],
    )
}
fn protected(
    body: &Block,
    env: &mut ShapeEnv,
    ctx: LowerCtx,
    refinements: &ExprRefinements,
) -> RustExpr {
    let result = ctx
        .jvm_world_body
        .and_then(|plan| plan.body().return_shape(ctx.representations))
        .map(|shape| {
            rust_type_for_slot_with_facts_and_representations(
                &shape,
                ctx.facts,
                ctx.representations,
            )
        })
        .unwrap_or(RustType::Unit);
    let stmts = lower_statements_with_refinements(
        &body.statements,
        Some(body),
        env,
        true,
        LowerCtx {
            jvm_completion_scope: true,
            ..ctx
        },
        refinements,
    );
    let closure = RustExpr::Closure {
        is_move: false,
        params: vec![],
        return_type: Some(RustType::Raw(format!(
            "java2rust_jvm::Result<'world, std::ops::ControlFlow<{}, ()>>",
            crate::emit::emit_type(&result)
        ))),
        body: RustClosureBody::Expr(Box::new(block(stmts, ok(normal())))),
    };
    RustExpr::Call {
        function: Box::new(RustExpr::Grouped(Box::new(closure))),
        args: vec![],
    }
}
pub(super) fn lower(
    statement: &Stmt,
    env: &mut ShapeEnv,
    ctx: LowerCtx,
    refinements: &ExprRefinements,
) -> RustStmt {
    let attempt = || -> Result<RustStmt, crate::jvm_operation_plan::Frontier> {
        use crate::jvm_operation_plan::Frontier;
        let bound = ctx
            .jvm_world_body
            .ok_or_else(|| Frontier::new("jvm_catch_completion", "missing bound JVM body"))?;
        let plan = bound.body().catch_plan(statement)?;
        let Stmt::Try { body, .. } = statement else {
            return Err(Frontier::new("jvm_catch_completion", "expected exact Try"));
        };
        let mut local = env.clone();
        let result_name = local.fresh_local_name("__jvm_protected_result");
        let completion_name = local.fresh_local_name("__jvm_completion");
        let throwable_name = local.fresh_local_name("__jvm_caught_throwable");
        let error_name = local.fresh_local_name("__jvm_protected_error");
        let return_name = local.fresh_local_name("__jvm_protected_return");
        let mut body_env = local.clone();
        let protected_body = protected(body, &mut body_env, ctx, refinements);
        let java_error = call(
            &["java2rust_jvm", "Error", "Java"],
            vec![RustExpr::Var(throwable_name.clone())],
        );
        let mut handlers = call(&["Err"], vec![java_error]);
        // Build backwards so runtime tests retain original first-match order.
        for handler in plan.handlers().iter().rev() {
            let clause = handler.clause();
            let mut condition = None;
            for class in handler.alternatives() {
                let index = bound.metadata().class_index(class)?;
                let context = RustExpr::Var(bound.body().context_name().into());
                let class = RustExpr::Index(
                    Box::new(field_projection(context.clone(), "classes")),
                    Box::new(RustExpr::Literal(format!("{index}usize"))),
                );
                let test = RustExpr::Try(Box::new(receiver_method_call_projection_exact(
                    field_projection(context, "vm"),
                    "throwable_is_instance",
                    vec![borrow(class), borrow(RustExpr::Var(throwable_name.clone()))],
                )));
                condition = Some(match condition {
                    None => test,
                    Some(left) => RustExpr::Binary {
                        op: "||".into(),
                        left: Box::new(left),
                        right: Box::new(test),
                    },
                });
            }
            let condition = condition.ok_or_else(|| {
                Frontier::new("jvm_catch_completion", "empty catch alternative plan")
            })?;
            let mut catch_env = local.clone();
            let access_name = catch_env.fresh_local_name(&clause.name);
            let shape = ctx
                .representations
                .project_world_slot(&RustSlotShape::conservative(handler.logical_type().clone()));
            catch_env.insert_source_local_shape_with_access_name_java_type_and_binding(
                clause.source_name.clone(),
                clause.name.clone(),
                access_name.clone(),
                shape,
                handler.logical_type().clone(),
                Some(handler.binding().clone()),
            );
            let body = protected(&clause.body, &mut catch_env, ctx, refinements);
            let selected = block(
                vec![RustStmt::Let {
                    mutable: true,
                    name: access_name,
                    ty: None,
                    value: Some(call(&["Some"], vec![RustExpr::Var(throwable_name.clone())])),
                }],
                body,
            );
            handlers = RustExpr::If {
                condition: Box::new(condition),
                then_expr: Box::new(selected),
                else_expr: Box::new(handlers),
            };
        }
        let matched = RustExpr::Match {
            expr: Box::new(RustExpr::Var(result_name.clone())),
            arms: vec![
                RustMatchArm {
                    pattern: format!("Ok({completion_name})"),
                    body: ok(RustExpr::Var(completion_name.clone())),
                },
                RustMatchArm {
                    pattern: format!("Err(java2rust_jvm::Error::Java({throwable_name}))"),
                    body: handlers,
                },
                RustMatchArm {
                    pattern: format!("Err({error_name})"),
                    body: call(&["Err"], vec![RustExpr::Var(error_name)]),
                },
            ],
        };
        let returned = RustExpr::Var(return_name.clone());
        let returned = if ctx.jvm_completion_scope {
            self::returned(Some(returned))
        } else {
            returned
        };
        let propagate = RustExpr::Match {
            expr: Box::new(RustExpr::Var(completion_name.clone())),
            arms: vec![
                RustMatchArm {
                    pattern: "std::ops::ControlFlow::Continue(())".into(),
                    body: RustExpr::Tuple(vec![]),
                },
                RustMatchArm {
                    pattern: format!("std::ops::ControlFlow::Break({return_name})"),
                    body: RustExpr::Block {
                        stmts: vec![RustStmt::Return(Some(ok(returned)))],
                        tail: None,
                    },
                },
            ],
        };
        Ok(RustStmt::Expr(RustExpr::Block {
            stmts: vec![
                RustStmt::Let {
                    mutable: false,
                    name: result_name,
                    ty: None,
                    value: Some(protected_body),
                },
                RustStmt::Let {
                    mutable: false,
                    name: completion_name,
                    ty: None,
                    value: Some(RustExpr::Try(Box::new(matched))),
                },
                RustStmt::Expr(propagate),
            ],
            tail: None,
        }))
    };
    attempt().unwrap_or_else(|error| {
        crate::unsupported::compile_error_stmt(&format!("{}: {}", error.code(), error.detail()))
    })
}
