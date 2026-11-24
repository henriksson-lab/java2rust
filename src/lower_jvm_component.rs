//! Selected JVM callback bodies use the ordinary statement and primitive lowerer.
//! This component alone does not bind the scaffold's callback execution closure.
use super::*;
use crate::jvm_operation_plan::{BodyFragment, BoundBodyPlan};

pub(super) fn emit(plans: &[BoundBodyPlan<'_, '_>], ctx: LowerCtx) -> Result<RustFile, String> {
    if plans.is_empty() {
        return Err("selected JVM body component is empty".into());
    }
    let metadata = plans[0].metadata();
    let mut file = RustFile {
        items: vec![RustItem::Raw(include_str!("java_text.rs").into())],
    };
    for (ordinal, plan) in plans.iter().enumerate() {
        if !std::ptr::eq(metadata, plan.metadata()) || !plan.body().matches_current() {
            return Err("selected JVM bodies require one current metadata plan".into());
        }
        if !plan.body().frontiers().is_empty() {
            return Err(format!(
                "JVM body has unproved operations: {:?}",
                plan.body().frontiers()
            ));
        }
        let owner = plan.body().owner();
        fn contains(types: &[TypeDecl], owner: &TypeDecl) -> bool {
            types.iter().any(|candidate| std::ptr::eq(candidate, owner) || candidate.members.iter().any(|member|matches!(member,Member::Type(child) if contains(std::slice::from_ref(child),owner))))
        }
        if !contains(&ctx.program.types, owner) {
            return Err("JVM body owner belongs to another lowering program".into());
        }
        let (mut env, locals, method, constructor, statements, rhs, is_static) =
            match plan.body().fragment() {
                BodyFragment::Method(method) => {
                    let signature = ctx.signatures.required_method_signature(owner, method);
                    (
                        shape_env_for_method(owner, method, signature, ctx.signatures),
                        signature.locals(),
                        Some(method),
                        None,
                        Some(
                            method
                                .body
                                .as_ref()
                                .ok_or("missing JVM method body")?
                                .statements
                                .as_slice(),
                        ),
                        None,
                        method.modifiers.contains(&Modifier::Static),
                    )
                }
                BodyFragment::ConstructorStatements {
                    constructor,
                    statements,
                    ..
                } => {
                    let signature = ctx
                        .signatures
                        .required_constructor_signature(owner, constructor);
                    (
                        crate::expr_shape::shape_env_for_constructor(
                            owner,
                            constructor,
                            signature,
                            ctx.signatures,
                        ),
                        signature.locals(),
                        None,
                        Some(constructor),
                        Some(statements),
                        None,
                        false,
                    )
                }
                BodyFragment::ConstructorFinalRhs {
                    constructor, value, ..
                } => {
                    let signature = ctx
                        .signatures
                        .required_constructor_signature(owner, constructor);
                    (
                        crate::expr_shape::shape_env_for_constructor(
                            owner,
                            constructor,
                            signature,
                            ctx.signatures,
                        ),
                        signature.locals(),
                        None,
                        Some(constructor),
                        None,
                        Some(value),
                        false,
                    )
                }
                BodyFragment::FieldRhs { field, value } => (
                    crate::expr_shape::shape_env_for_type(owner, ctx.signatures),
                    &[][..],
                    None,
                    None,
                    None,
                    Some(value),
                    field.modifiers.contains(&Modifier::Static),
                ),
                BodyFragment::InitializerStatements { statements, .. } => (
                    crate::expr_shape::shape_env_for_type(owner, ctx.signatures),
                    &[][..],
                    None,
                    None,
                    Some(statements),
                    None,
                    false,
                ),
                BodyFragment::InitializerFinalRhs { value, .. } => (
                    crate::expr_shape::shape_env_for_type(owner, ctx.signatures),
                    &[][..],
                    None,
                    None,
                    None,
                    Some(value),
                    false,
                ),
                BodyFragment::StaticBlock { block, .. } => (
                    crate::expr_shape::shape_env_for_type(owner, ctx.signatures),
                    &[][..],
                    None,
                    None,
                    Some(block.block.statements.as_slice()),
                    None,
                    true,
                ),
            };
        let result_shape = plan.body().return_shape(ctx.representations);
        let mut params = vec![RustParam {
            name: plan.body().context_name().into(),
            ty: RustType::Raw("&JvmContext<'world>".into()),
        }];
        if !is_static {
            params.push(RustParam {
                name: plan.body().receiver_name().into(),
                ty: RustType::Raw("Option<java2rust_jvm::JavaRef<'world>>".into()),
            });
        }
        for parameter in plan.body().parameters() {
            let shape = ctx
                .representations
                .project_world_slot(&RustSlotShape::conservative(parameter.ty.clone()));
            let ty = rust_type_for_slot_with_facts_and_representations(
                &shape,
                ctx.facts,
                ctx.representations,
            );
            params.push(RustParam {
                name: parameter.name.clone(),
                ty,
            });
        }
        let liveness = crate::liveness::LivenessAnalysis::for_statements(statements.unwrap_or(&[]));
        let body_ctx = LowerCtx {
            jvm_world_body: Some(plan),
            current_type: Some(&owner.name),
            current_method: method.map(|m| m.name.as_str()),
            current_method_decl: method,
            current_constructor: constructor.map(|c| c.name.as_str()),
            current_constructor_decl: constructor,
            current_local_shapes: locals,
            current_return_shape: result_shape.as_ref(),
            liveness: &liveness,
            result_propagation_mode: ResultPropagationMode::Propagate,
            current_receiver: (!is_static).then_some(ReceiverPlan::Shared),
            ..ctx
        };
        let mut body = if let Some(statements) = statements {
            lower_statements_with_refinements(
                statements,
                None,
                &mut env,
                true,
                body_ctx,
                &ExprRefinements::default(),
            )
        } else {
            let value = lower_expr_for_slot_with_refinements(
                rhs.ok_or("JVM RHS fragment lacks expression")?,
                &env,
                Slot::Return(
                    result_shape
                        .clone()
                        .ok_or("JVM RHS fragment lacks result type")?,
                ),
                body_ctx,
                &ExprRefinements::default(),
            );
            vec![return_stmt(Some(value), true)]
        };
        if !is_static {
            let original = owner
                .source_names
                .as_ref()
                .and_then(|n| n.original_declaration.as_ref())
                .ok_or("JVM owner lacks original identity")?;
            let class_index = metadata
                .classes()
                .iter()
                .position(|key| key.source_owner() == Some(original))
                .ok_or("JVM callback owner Class was not requested")?;
            let context = RustExpr::Var(plan.body().context_name().into());
            let class = RustExpr::Index(
                Box::new(field_projection(context.clone(), "classes")),
                Box::new(RustExpr::Literal(format!("{class_index}usize"))),
            );
            let receiver = receiver_method_call_projection_exact(
                RustExpr::Var(plan.body().receiver_name().into()),
                "as_ref",
                vec![],
            );
            let checked = RustExpr::Try(Box::new(receiver_method_call_projection_exact(
                field_projection(context, "vm"),
                "check_receiver",
                vec![
                    RustExpr::Unary {
                        op: "&".into(),
                        expr: Box::new(class),
                    },
                    receiver,
                ],
            )));
            body.insert(0, RustStmt::Expr(checked));
        }
        if let Some(method) = method {
            prepend_assigned_parameter_shadows(method, &mut body);
        }
        if let Some(constructor) = constructor {
            prepend_assigned_constructor_parameter_shadows(constructor, &mut body);
        }
        if result_shape.is_none() {
            body.push(return_stmt(None, true));
        }
        let result = result_shape
            .as_ref()
            .map(|shape| {
                rust_type_for_slot_with_facts_and_representations(
                    shape,
                    ctx.facts,
                    ctx.representations,
                )
            })
            .unwrap_or(RustType::Unit);
        file.items.push(RustItem::Function(RustFunction {
            name: format!("__jvm_body_{ordinal}"),
            type_params: vec!["'world".into()],
            params,
            return_type: Some(RustType::Raw(format!(
                "java2rust_jvm::Result<'world, {}>",
                crate::emit::emit_type(&result)
            ))),
            where_bounds: vec![],
            body,
            is_pub: false,
            is_pub_crate: false,
            receiver: None,
        }));
    }
    Ok(file)
}
