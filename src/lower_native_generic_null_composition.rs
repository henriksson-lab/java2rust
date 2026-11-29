//! A selected default composition with a literal null argument is abrupt at
//! creation. Its unobserved generic result requires no fabricated callable ABI.
use super::*;

pub(super) fn lower(expr: &Expr, env: &ShapeEnv, ctx: LowerCtx) -> Option<RustExpr> {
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
    if args.len() != 1
        || reference_cast_null_literal(&args[0]).is_none()
        || source_call_has_declared_implementation(expr, env, ctx)
    {
        return None;
    }
    let operation = crate::stdlib::NativeFunctionalComposition::for_call(name, 1)?;
    let actual = physical_call_value_shape(receiver, env, ctx);
    let source_view = crate::expr_shape::source_native_sam_view_shape(
        &actual,
        name,
        env,
        ctx.expr_shape_context(),
    );
    let native = source_view.as_ref().unwrap_or(&actual);
    let owner = native_functional_adapter_owner(&native.java_ty, env, ctx)?;
    if native_functional_adapter_owner(native.nominal_java_type(), env, ctx)? != owner {
        return None;
    }
    let receiver_ty = crate::types::without_nullable(native.nominal_java_type());
    crate::stdlib::NativeGenericCompositionContract::for_call(receiver_ty, name, 1)?;
    // The JDK contract supplies the instantiated declaring parent, including
    // UnaryOperator<T> -> Function<T,T> and BinaryOperator<T> -> BiFunction<T,T,T>.
    let declaring = crate::stdlib::native_functional_parent_type(receiver_ty)
        .unwrap_or_else(|| receiver_ty.clone());
    let declaring_owner = native_functional_adapter_owner(&declaring, env, ctx)?;
    let mut keys = vec![
        owner.clone(),
        format!("java.util.function.{owner}"),
        declaring_owner.clone(),
        format!("java.util.function.{declaring_owner}"),
    ];
    if let Some(call) = resolved {
        keys.push(call.declaring_type.clone());
    }
    for key in keys {
        if !crate::native_operation_backend::default_owner(&key, ctx.facts)
            || !crate::native_operation_backend::default_member(
                &key,
                name,
                1,
                &[crate::types::infer_expr_type(&args[0], env.type_env())],
                ctx.facts,
            )
        {
            return None;
        }
    }
    if let Some(call) = resolved {
        if call.kind != crate::java_ir::CallKind::Instance
            || crate::call_plan::java_type_owner_is_parsed_source(
                &call.declaring_type,
                env.type_env(),
                ctx.facts,
            )
            || crate::stdlib::NativeFunctionalComposition::generic_for_call(
                &call.declaring_type,
                name,
                1,
            ) != Some(operation)
        {
            return None;
        }
    }
    if source_view.is_none()
        && (!matches!(actual.dispatch, DispatchShape::Concrete) || actual.view != ViewShape::Native)
    {
        return None;
    }
    let mut required = actual.clone();
    required.ownership = OwnershipShape::Owned;
    let value = lower_expr_for_slot(receiver, env, Slot::Argument(required.clone()), ctx);
    let value = apply_result_propagation_policy_from_ctx(value, receiver, env, ctx);
    let value = adapt_reused_owned_argument(value, receiver, &required, Some(&actual), env, ctx);
    let name = env.fresh_local_name("__java_null_composition_receiver");
    let mut statements = vec![ordered_assignment_let_stmt(&name, value)];
    if actual.optional_element_type().is_some() {
        statements.push(RustStmt::Expr(unwrap_required_java_value(
            RustExpr::Var(name),
            ctx,
        )));
    }
    // Function's default composition uses Objects.requireNonNull(other),
    // whose exception has no message; receiver-null checking above is separate.
    let error = function_call_projection(
        RustExpr::path(["JavaException", "from_constructor"]),
        vec![
            rust_string_literal_projection("NullPointerException"),
            RustExpr::path(["None"]),
            RustExpr::path(["None"]),
        ],
    );
    if ctx.result_propagation_mode == ResultPropagationMode::Propagate {
        statements.push(RustStmt::Return(Some(function_call_projection(
            RustExpr::path(["Err"]),
            vec![error],
        ))));
        Some(RustExpr::shaped(
            RustExprShape::ResultPropagated,
            RustExpr::Block {
                stmts: statements,
                tail: None,
            },
        ))
    } else {
        // Same uncaught Java exception convention as existing Result consumers.
        // The panic is divergent; it never supplies a fake Function value.
        let error_name = env.fresh_local_name("__java_null_composition_error");
        statements.push(ordered_assignment_let_stmt(&error_name, error));
        Some(RustExpr::shaped(
            RustExprShape::ResultPanicRecovered,
            RustExpr::Block {
                stmts: statements,
                tail: Some(Box::new(RustExpr::Raw(format!(
                    "panic!(\"uncaught Java exception: {{:?}}\", {error_name})"
                )))),
            },
        ))
    }
}

#[cfg(test)]
mod contracts {
    use super::*;
    const SOURCE: &str = r#"
import java.util.function.Function;
class P {
 static Function<String,String> get() throws Exception { return null; }
 static void discarded(Function<String,String> f) throws Exception { f.compose(null); f.andThen(null); }
 static Function<String,String> assigned(Function<String,String> f) throws Exception { return f.compose((Function<String,String>)null); }
 static void effect() throws Exception { get().compose(null); }
 static Function<String,String> local(Function<String,String> f) throws Exception { Function<String,String> result=f.compose((Function<String,String>)null); return result; }
}
"#;
    fn prepared(method: &str) -> (LowerCtx<'static>, ShapeEnv, &'static MethodDecl) {
        let batch =
            native_path_original_contracts::prepared_original_batch(vec![("P.java", SOURCE)]);
        native_path_original_contracts::prepared_batch_method(batch, "P", method)
    }
    fn expression(method: &MethodDecl) -> &Expr {
        match &method.body.as_ref().unwrap().statements[0] {
            Stmt::Expr(expr)
            | Stmt::Return(Some(expr))
            | Stmt::VarDecl {
                initializer: Some(expr),
                ..
            } => expr,
            _ => panic!("original composition"),
        }
    }
    #[test]
    fn original_discarded_null_composition_is_abrupt_without_result_type_guess() {
        let (ctx, env, method) = prepared("discarded");
        for stmt in &method.body.as_ref().unwrap().statements {
            let Stmt::Expr(expr) = stmt else {
                panic!("call")
            };
            let rust =
                emit::emit_expr(&lower(expr, &env, ctx).expect("selected default null creation"));
            assert!(
                rust.contains("NullPointerException") && rust.contains("return Err"),
                "{rust}"
            );
            assert!(
                !rust.contains("Box<dyn")
                    && !rust.contains(".compose(")
                    && !rust.contains(".and_then("),
                "{rust}"
            );
        }
    }
    #[test]
    fn original_typed_null_and_effectful_receiver_preserve_single_completion() {
        for method_name in ["assigned", "effect"] {
            let (ctx, env, method) = prepared(method_name);
            let rust = emit::emit_expr(&lower(expression(method), &env, ctx).unwrap());
            assert!(rust.contains("return Err"), "{rust}");
            if method_name == "effect" {
                assert_eq!(rust.matches("P::get(").count(), 1, "{rust}");
                assert!(
                    rust.find("P::get(").unwrap() < rust.find("NullPointerException").unwrap(),
                    "{rust}"
                );
                assert!(rust.contains('?'), "{rust}");
            }
        }
    }
    #[test]
    fn null_composition_declines_nonliteral_argument_and_replacement_backend() {
        let (ctx, env, method) = prepared("discarded");
        let original = expression(method);
        let mut changed = original.clone();
        let Expr::Call { args, .. } = &mut changed else {
            unreachable!()
        };
        args[0] = Expr::Var("f".into(), Default::default());
        assert!(lower(&changed, &env, ctx).is_none());
        let mut binder = env.clone();
        binder.insert_type_param_declaration("Function", None);
        assert!(lower(original, &binder, ctx).is_none());
        let mut facts = ctx.facts.clone();
        facts
            .external_crate_type_mapping_facts
            .push(crate::facts::ExternalCrateTypeMappingFact {
                type_name: "java.util.function.Function".into(),
                rust_type_name: "Function".into(),
                reference_identity_method: None,
                provenance: crate::facts::FactProvenance::UserOverride,
            });
        assert!(
            lower(
                original,
                &env,
                LowerCtx {
                    facts: &facts,
                    ..ctx
                }
            )
            .is_none()
        );
    }
    #[test]
    fn original_source_composition_method_is_not_native_abrupt_creation() {
        let source = r#"
class Function { Function compose(Object other){return this;} }
class P { static void run(Function f){f.compose(null);} }
"#;
        let batch =
            native_path_original_contracts::prepared_original_batch(vec![("P.java", source)]);
        let (ctx, env, method) =
            native_path_original_contracts::prepared_batch_method(batch, "P", "run");
        assert!(lower(expression(method), &env, ctx).is_none());
    }
    #[test]
    fn abrupt_creation_completion_is_idempotent_in_full_methods_and_outer_policy() {
        for method_name in ["discarded", "assigned", "local", "effect"] {
            let (ctx, env, method) = prepared(method_name);
            let expr = expression(method);
            let lowered = lower(expr, &env, ctx).unwrap();
            assert_eq!(
                lowered.recorded_shape(),
                Some(RustExprShape::ResultPropagated)
            );
            let before = emit::emit_expr(&lowered);
            let after = apply_result_propagation_policy_from_ctx(lowered, expr, &env, ctx);
            assert_eq!(before, emit::emit_expr(&after));
            let owner = ctx.program.types.iter().find(|ty| ty.name == "P").unwrap();
            let rust = emit::emit_file(&RustFile {
                items: vec![RustItem::Function(lower_method(
                    ctx.program,
                    owner,
                    method,
                    ctx,
                ))],
            });
            assert!(
                !rust.contains("None::<Box<dyn") && !rust.contains("})??"),
                "{rust}"
            );
            let panic_ctx = LowerCtx {
                result_propagation_mode: ResultPropagationMode::UncaughtPanic,
                ..ctx
            };
            assert_eq!(
                lower(expr, &env, panic_ctx).unwrap().recorded_shape(),
                Some(RustExprShape::ResultPanicRecovered)
            );
        }
    }

    #[test]
    fn inherited_generic_composition_rejects_declaring_parent_member_replacements() {
        let source = r#"
import java.util.function.UnaryOperator;
class P { static void run(UnaryOperator<String> f) throws Exception { f.compose(null); } }
"#;
        let batch =
            native_path_original_contracts::prepared_original_batch(vec![("P.java", source)]);
        let (ctx, env, method) =
            native_path_original_contracts::prepared_batch_method(batch, "P", "run");
        let expr = expression(method);
        assert!(lower(expr, &env, ctx).is_some());
        for provenance in [
            crate::facts::FactProvenance::UserOverride,
            crate::facts::FactProvenance::ExternalLibraryPack,
        ] {
            let mut facts = ctx.facts.clone();
            facts
                .external_rust_result_facts
                .push(crate::facts::ExternalRustResultFact {
                    receiver_type: Some("java.util.function.Function".into()),
                    method_name: "compose".into(),
                    arg_count: Some(1),
                    returns_result: true,
                    provenance,
                });
            assert!(
                lower(
                    expr,
                    &env,
                    LowerCtx {
                        facts: &facts,
                        ..ctx
                    }
                )
                .is_none()
            );
            let mut facts = ctx.facts.clone();
            facts
                .external_api_effect_facts
                .push(crate::facts::ExternalApiEffectFact {
                    method_name: "compose".into(),
                    receiver_type: Some("java.util.function.Function".into()),
                    arg_count: Some(1),
                    parameter_patterns: None,
                    role: crate::facts::ExternalApiRole::Getter,
                    receiver_mutability: crate::facts::ReceiverMutabilityFact::ReadOnly,
                    return_type: None,
                    return_nullability: NullabilityState::Unknown,
                    thrown: vec![],
                    provenance,
                });
            assert!(
                lower(
                    expr,
                    &env,
                    LowerCtx {
                        facts: &facts,
                        ..ctx
                    }
                )
                .is_none()
            );
        }
    }
}
