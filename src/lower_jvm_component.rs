//! Selected JVM callback bodies use the ordinary statement and primitive lowerer.
//! Audited functions retain per-body metadata indices and are not an executable aggregate.
use super::*;
use crate::jvm_operation_plan::{BodyFragment, BoundBodyPlan};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct JvmBodyLoweringError {
    pub(crate) code: &'static str,
    pub(crate) detail: String,
}

pub(super) fn emit(plans: &[BoundBodyPlan<'_, '_>], ctx: LowerCtx) -> Result<RustFile, String> {
    if plans.is_empty() {
        return Err("selected JVM body component is empty".into());
    }
    let metadata = plans[0].metadata();
    let mut file = RustFile {
        items: vec![RustItem::Raw(include_str!("java_text.rs").into())],
    };
    for (ordinal, plan) in plans.iter().enumerate() {
        // Only strict emission permits an aggregate. Audit rows may each use
        // their own metadata plan, so their functions cannot share this file.
        if !std::ptr::eq(metadata, plan.metadata()) {
            return Err("selected JVM bodies require one current metadata plan".into());
        }
        let function = emit_one(plan, ordinal, ctx).map_err(|error| error.detail)?;
        file.items.push(RustItem::Function(strict_body(function)?));
    }
    Ok(file)
}

pub(super) fn emit_one(
    plan: &BoundBodyPlan<'_, '_>,
    ordinal: usize,
    ctx: LowerCtx,
) -> Result<RustFunction, JvmBodyLoweringError> {
    if !plan.body().matches_current() {
        return Err(JvmBodyLoweringError {
            code: "jvm_stale_body",
            detail: "selected JVM bodies require one current metadata plan".into(),
        });
    }
    if !plan.body().frontiers().is_empty() {
        return Err(JvmBodyLoweringError {
            code: "jvm_body_frontiers",
            detail: format!(
                "JVM body has unproved operations: {:?}",
                plan.body().frontiers()
            ),
        });
    }
    emit_one_inner(plan, ordinal, ctx).map_err(|detail| JvmBodyLoweringError {
        code: "jvm_body_lowering",
        detail,
    })
}

fn emit_one_inner(
    plan: &BoundBodyPlan<'_, '_>,
    ordinal: usize,
    ctx: LowerCtx,
) -> Result<RustFunction, String> {
    let metadata = plan.metadata();
    let owner = plan.body().owner();
    fn contains(types: &[TypeDecl], owner: &TypeDecl) -> bool {
        types.iter().any(|candidate| std::ptr::eq(candidate, owner) || candidate.members.iter().any(|member|matches!(member,Member::Type(child) if contains(std::slice::from_ref(child),owner))))
    }
    if !contains(&ctx.program.types, owner) {
        return Err("JVM body owner belongs to another lowering program".into());
    }
    let (mut env, locals, method, constructor, statements, rhs, _is_static) =
        match plan.body().fragment() {
            BodyFragment::LambdaBody { lambda } => {
                let Expr::Lambda {body,..}=lambda else {return Err("unsupported JVM lambda body form".into())};
                let mut env = crate::expr_shape::shape_env_for_type(owner, ctx.signatures);
                for parameter in plan.body().parameters() {
                    let shape = ctx
                        .representations
                        .project_world_slot(&RustSlotShape::conservative(parameter.ty.clone()));
                    env.insert_source_local_shape_with_access_name_java_type_and_binding(
                        parameter.source_name.clone(),
                        parameter.name.clone(),
                        parameter.name.clone(),
                        shape,
                        parameter.ty.clone(),
                        parameter.binding.clone(),
                    );
                }
                let (statements,rhs)=match body {
                    LambdaBody::Expr(value)=>(None,Some(value.as_ref())),
                    LambdaBody::Block(block)=>(Some(block.statements.as_slice()),None),
                };
                (env, &[][..], None, None, statements, rhs, true)
            }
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
            BodyFragment::ConstructorArgument {
                constructor, value, ..
            }
            | BodyFragment::ConstructorFinalRhs {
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
    let requires_receiver = plan.body().receiver_frame().requires_receiver();
    let result_shape = plan.body().return_shape(ctx.representations);
    let mut params = vec![RustParam {
        name: plan.body().context_name().into(),
        ty: RustType::Raw("&JvmContext<'world>".into()),
    }];
    if requires_receiver {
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
        current_receiver: requires_receiver.then_some(ReceiverPlan::Shared),
        ..ctx
    };
    // Context/receiver headers remain immutable. Only exact callable binding
    // writes require mutable Rust parameter bindings; mutating an object field
    // or an array element does not reassign its Java reference parameter.
    let parameter_offset = 1 + usize::from(requires_receiver);
    for (parameter, rust_parameter) in plan
        .body()
        .parameters()
        .iter()
        .zip(params.iter_mut().skip(parameter_offset))
    {
        let written = matches!(plan.body().fragment(),BodyFragment::LambdaBody{..}) || parameter.binding.as_ref().is_some_and(|binding| {
            current_callable_binding_facts(binding, body_ctx).is_some_and(|facts| {
                facts
                    .uses()
                    .iter()
                    .any(|use_| matches!(use_, BindingUse::Mutated))
            })
        });
        if written {
            rust_parameter.name = format!("mut {}", rust_parameter.name);
        }
    }
    let mut body = if matches!(plan.body().fragment(), BodyFragment::LambdaBody { .. }) {
        if let Some(statements)=statements {
            lower_statements_with_refinements(statements,None,&mut env,true,body_ctx,&ExprRefinements::default())
        } else if let Some(result)=result_shape.as_ref() {
            let value=lower_expr_for_slot_with_refinements(rhs.ok_or("lambda lacks expression body")?,&env,
                Slot::Return(result.clone()),body_ctx,&ExprRefinements::default());
            vec![return_stmt(Some(value),true)]
        } else {
            let value=lower_expr_with_refinements(rhs.ok_or("lambda lacks expression body")?,&env,body_ctx,&ExprRefinements::default());
            vec![RustStmt::Expr(value)]
        }
    } else if let Some(statements) = statements {
        lower_statements_with_refinements(
            statements,
            None,
            &mut env,
            true,
            body_ctx,
            &ExprRefinements::default(),
        )
    } else if let Some(conversion) = plan.body().constructor_argument_conversion() {
        let value = lower_expr_with_refinements(
            rhs.ok_or("JVM constructor argument lacks expression")?,
            &env,
            body_ctx,
            &ExprRefinements::default(),
        );
        let value = super::jvm_world_ops::converted_argument(plan, conversion, value)
            .map_err(|error| format!("{}: {}", error.code(), error.detail()))?;
        vec![return_stmt(Some(value), true)]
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
    if requires_receiver {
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
    } else if method.is_some() && plan.body().has_scoped_completion()
        || result_shape.is_some() && matches!(plan.body().fragment(),BodyFragment::LambdaBody {lambda:Expr::Lambda {body:LambdaBody::Block(_),..}}) {
        // The zero-error original javac epoch and certified unchanged method
        // or nonvoid-compatible block lambda prove no normal completion. Rust cannot
        // infer that Continue is impossible across our protected IIFE boundary.
        // Never fabricate a return value for this unreachable completion.
        body.push(RustStmt::Expr(RustExpr::MacroCall {
            macro_name: "unreachable".into(),
            args: vec![RustExpr::Literal(format!("{:?}", "nonvoid Java method completed normally after checked completion lowering"))],
        }));
    }
    let result = result_shape
        .as_ref()
        .map(|shape| {
            rust_type_for_slot_with_facts_and_representations(shape, ctx.facts, ctx.representations)
        })
        .unwrap_or(RustType::Unit);
    Ok(RustFunction {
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
    })
}

/// Diagnostic findings in a single original SOURCE callback function, never in
/// shared runtime text or signature RustType::Raw. Paths are deterministic
/// child ordinals in the typed RustIR walk, not invented Java source spans.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct JvmBodyIrIssue {
    pub(crate) code: &'static str,
    pub(crate) path: Vec<usize>,
    pub(crate) evidence: JvmBodyIrEvidence,
}
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum JvmBodyIrEvidence {
    CompileErrorArguments(Vec<RustExpr>),
    OpaqueExpression(String),
    OpaqueStatement(String),
    UnsupportedArray(String),
    NativeExceptionCarrier(RustExpr),
}
#[derive(Debug, Clone)]
pub(crate) struct JvmBodyAuditResult {
    pub(crate) id: u32,
    pub(crate) lowered: Result<RustFunction, JvmBodyLoweringError>,
    pub(crate) issues: Vec<JvmBodyIrIssue>,
}
impl JvmBodyAuditResult {
    /// A false result means only that this inspection tier detected no frontier.
    /// It is not Rust typechecking, callback admission or behavioral acceptance.
    pub(crate) fn has_detected_frontier(&self) -> bool {
        self.lowered.is_err() || !self.issues.is_empty()
    }
}

pub(super) fn audit(
    plans: &[BoundBodyPlan<'_, '_>],
    ids: &[u32],
    ctx: LowerCtx,
) -> Result<Vec<JvmBodyAuditResult>, JvmBodyLoweringError> {
    if plans.len() != ids.len() || ids.iter().collect::<HashSet<_>>().len() != ids.len() {
        return Err(JvmBodyLoweringError {
            code: "jvm_audit_inventory",
            detail: "audit requires exactly one distinct ID per supplied bound body".into(),
        });
    }
    Ok(plans
        .iter()
        .zip(ids)
        .enumerate()
        .map(|(ordinal, (plan, &id))| {
            let lowered = emit_one(plan, ordinal, ctx);
            let issues = lowered.as_ref().map(inspect_body).unwrap_or_default();
            JvmBodyAuditResult {
                id,
                lowered,
                issues,
            }
        })
        .collect())
}

/// Strict publication inspects only a selected function's typed body. Shared
/// runtime text and signature spelling are not body IR and are not inspected.
fn strict_body(function: RustFunction) -> Result<RustFunction, String> {
    let issues = inspect_body(&function);
    if !issues.is_empty() {
        return Err(format!(
            "selected JVM body {} contains unpublished lowering frontiers: {:?}",
            function.name, issues
        ));
    }
    Ok(function)
}

fn native_exception_type(ty: &RustType) -> bool {
    match ty {
        RustType::Named(name) | RustType::Raw(name) => name == "JavaException",
        RustType::Generic {base,args} => base == "JavaException" || args.iter().any(native_exception_type),
        RustType::Vec(inner) | RustType::Array2(inner) | RustType::Slice(inner)
        | RustType::Option(inner) | RustType::Ref {inner,..} => native_exception_type(inner),
        RustType::Tuple(items) => items.iter().any(native_exception_type),
        _ => false,
    }
}

fn inspect_body(function: &RustFunction) -> Vec<JvmBodyIrIssue> {
    use crate::rust_ir::visit_mut::{self, VisitMut};
    struct Inspect {
        issues: Vec<JvmBodyIrIssue>,
        path: Vec<usize>,
        next_child: Vec<usize>,
    }
    impl Inspect {
        fn enter(&mut self) {
            let next = self.next_child.last_mut().expect("root traversal frame");
            let index = *next;
            *next += 1;
            self.path.push(index);
            self.next_child.push(0);
        }
        fn leave(&mut self) {
            self.next_child.pop();
            self.path.pop();
        }
        fn record(&mut self, code: &'static str, evidence: JvmBodyIrEvidence) {
            self.issues.push(JvmBodyIrIssue {
                code,
                path: self.path.clone(),
                evidence,
            });
        }
    }
    impl VisitMut for Inspect {
        fn visit_expr(&mut self, expr: &mut RustExpr) {
            self.enter();
            match expr {
                RustExpr::MacroCall { macro_name, args }
                    if macro_name.rsplit("::").next() == Some("compile_error") =>
                {
                    self.record(
                        "jvm_lowered_compile_error",
                        JvmBodyIrEvidence::CompileErrorArguments(args.clone()),
                    )
                }
                RustExpr::GenericPath { args, .. } if args.iter().any(native_exception_type) =>
                    self.record("jvm_native_exception_carrier", JvmBodyIrEvidence::NativeExceptionCarrier(expr.clone())),
                RustExpr::Path(path) if path.iter().any(|part| part == "JavaException") =>
                    self.record("jvm_native_exception_carrier", JvmBodyIrEvidence::NativeExceptionCarrier(expr.clone())),
                RustExpr::Raw(raw) => self.record(
                    "jvm_opaque_lowered_expression",
                    JvmBodyIrEvidence::OpaqueExpression(raw.clone()),
                ),
                RustExpr::UnsupportedJavaArrayCreation { element_type, .. } => self.record(
                    "jvm_lowered_unsupported_array",
                    JvmBodyIrEvidence::UnsupportedArray(element_type.clone()),
                ),
                _ => {}
            }
            visit_mut::walk_expr(self, expr);
            self.leave();
        }
        fn visit_stmt(&mut self, stmt: &mut RustStmt) {
            self.enter();
            if let RustStmt::Raw(raw) = stmt {
                self.record(
                    "jvm_opaque_lowered_statement",
                    JvmBodyIrEvidence::OpaqueStatement(raw.clone()),
                );
            }
            visit_mut::walk_stmt(self, stmt);
            self.leave();
        }
    }
    let mut visitor = Inspect {
        issues: vec![],
        path: vec![],
        next_child: vec![0],
    };
    // Inspect a clone to avoid changing the actual emitted function or borrowed
    // original AST. Deferred closure bodies are traversed by the shared walker.
    for mut statement in function.body.clone() {
        visitor.visit_stmt(&mut statement);
    }
    visitor.issues
}

#[cfg(test)]
mod audit_contracts {
    use super::*;

    fn function(body: Vec<RustStmt>) -> RustFunction {
        RustFunction {
            name: "audit_fixture".into(),
            type_params: vec!["'world".into()],
            params: vec![],
            return_type: Some(RustType::Raw("java2rust_jvm::Result<'world, ()>".into())),
            where_bounds: vec![],
            body,
            is_pub: false,
            is_pub_crate: false,
            receiver: None,
        }
    }

    #[test]
    fn typed_inspection_finds_all_nested_errors_without_changing_function() {
        let original = function(vec![RustStmt::Return(Some(RustExpr::Block {
            stmts: vec![RustStmt::Expr(RustExpr::If {
                condition: Box::new(RustExpr::Literal("true".into())),
                then_expr: Box::new(crate::unsupported::compile_error_expr("first frontier")),
                else_expr: Box::new(RustExpr::Closure {
                    is_move: false,
                    params: vec![],
                    return_type: None,
                    body: RustClosureBody::Expr(Box::new(RustExpr::MacroCall {
                        macro_name: "core::compile_error".into(),
                        args: vec![RustExpr::Literal("\"second frontier\"".into())],
                    })),
                }),
            })],
            tail: None,
        }))]);
        let unchanged = original.clone();
        let issues = inspect_body(&original);
        assert_eq!(original, unchanged);
        assert_eq!(issues.len(), 2);
        assert!(
            issues
                .iter()
                .all(|issue| issue.code == "jvm_lowered_compile_error")
        );
        assert_ne!(issues[0].path, issues[1].path);
        assert!(
            matches!(&issues[0].evidence, JvmBodyIrEvidence::CompileErrorArguments(arguments)
            if arguments == &vec![RustExpr::Literal("\"first frontier\"".into())])
        );
        assert_eq!(issues, inspect_body(&original));
        let rejected = strict_body(original).unwrap_err();
        assert!(rejected.contains("jvm_lowered_compile_error"));
        assert!(rejected.contains("first frontier"));
        assert!(rejected.contains("second frontier"));
    }

    #[test]
    fn opaque_body_leaves_are_incomplete_even_without_compile_error() {
        let original = function(vec![
            RustStmt::Raw("opaque_statement();".into()),
            RustStmt::Return(Some(RustExpr::Block {
                stmts: vec![],
                tail: Some(Box::new(RustExpr::Raw("opaque_expression()".into()))),
            })),
        ]);
        let issues = inspect_body(&original);
        assert_eq!(issues.len(), 2);
        assert_eq!(issues[0].code, "jvm_opaque_lowered_statement");
        assert_eq!(issues[1].code, "jvm_opaque_lowered_expression");
        let rejected = strict_body(original).unwrap_err();
        assert!(rejected.contains("jvm_opaque_lowered_statement"));
        assert!(rejected.contains("jvm_opaque_lowered_expression"));
    }

    #[test]
    fn native_exception_turbofish_and_factory_are_rejected_before_publication() {
        let original = function(vec![
            RustStmt::Expr(crate::exception_lowering::java_exception_ok_path(RustType::Bool)),
            RustStmt::Expr(RustExpr::Path(vec!["JavaException".into(), "new".into()])),
        ]);
        let issues = inspect_body(&original);
        assert_eq!(issues.len(), 2);
        assert!(issues.iter().all(|issue|issue.code=="jvm_native_exception_carrier"));
        assert!(strict_body(original).unwrap_err().contains("jvm_native_exception_carrier"));
        assert!(inspect_body(&function(vec![RustStmt::Expr(RustExpr::Literal(
            "\"JavaException\"".into()))])).is_empty());
    }

    #[test]
    fn raw_signature_and_literal_error_text_are_not_body_frontiers() {
        let original = function(vec![RustStmt::Expr(RustExpr::Literal(
            "\"not an actual compile_error!() or raw body\"".into(),
        ))]);
        assert!(inspect_body(&original).is_empty());
        assert_eq!(strict_body(original.clone()).unwrap(), original);
    }
}
