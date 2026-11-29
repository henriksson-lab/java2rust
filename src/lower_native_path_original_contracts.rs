//! Diagnostic-only original-attributed Paths factory reproduction. This tests
//! selection, not emitted execution or the full CLI packet's exact scope.
use super::*;

pub(super) fn prepared_return(source: &str) -> (LowerCtx<'static>, ShapeEnv, &'static Expr) {
    let base = source_throwable::contracts::prepared(source);
    let usage = Box::leak(Box::new(crate::usage::analyze_usage_with_facts(
        base.program,
        base.facts,
    )));
    let callables = Box::leak(Box::new(
        plan_lowering_callable_context_with_original_types(
            base.support_local_type_program,
            base.source_summary_type_program,
            base.context_sources_are_emitted,
            base.facts,
            base.signatures,
            base.representations,
            base.prepared_original_types.cloned(),
        ),
    ));
    let owner = base.program.types.iter().find(|ty| ty.name == "P").unwrap();
    let method = base.current_method_decl.unwrap();
    let signature = base.signatures.required_method_signature(owner, method);
    let statement = &method.body.as_ref().unwrap().statements[0];
    let Stmt::Return(Some(expr)) = statement else {
        panic!("actual original return")
    };
    let mut env = shape_env_for_method(owner, method, signature, base.signatures);
    seed_imported_static_type_aliases(&mut env, base.program);
    seed_primary_type_fields(&mut env, base.program, base.signatures);
    let ctx = LowerCtx {
        call_graph: &callables.call_graph,
        exceptions: &callables.exceptions,
        callable_analysis: Box::leak(Box::new(CallableAnalysis::new(
            usage,
            &callables.exceptions,
            &callables.fallibility,
        ))),
        current_method: Some(&method.name),
        current_stmt: Some(statement),
        current_local_shapes: signature.locals(),
        result_propagation_mode: ResultPropagationMode::Propagate,
        ..base
    };
    (ctx, env, expr)
}
fn lexical_name(expr: &Expr) -> Option<String> {
    match expr {
        Expr::Var(name, _) => Some(name.clone()),
        Expr::FieldAccess(base, name, _) => Some(format!("{}.{name}", lexical_name(base)?)),
        _ => None,
    }
}

/// Mirror the ordered *selection predicates* only, so a failing assertion
/// explains the first refusal without dumping unrelated field observations.
/// The actual factory_shape call below remains the acceptance assertion.
fn first_factory_refusal(expr: &Expr, env: &ShapeEnv, ctx: LowerCtx) -> String {
    let Expr::Call {
        receiver: Some(receiver),
        name,
        args,
        resolved,
        ..
    } = expr
    else {
        return "not receiver call".into();
    };
    if name != "get" || args.is_empty() {
        return "not nonempty get".into();
    }
    let Some(target) = lexical_name(receiver) else {
        return "nonlexical Paths receiver".into();
    };
    let types = env.type_env();
    let first = target.split('.').next().unwrap();
    if types.local_type(first).is_some() {
        return "Paths receiver local VALUE".into();
    }
    if types.is_type_parameter_name(first) {
        return "Paths receiver binder".into();
    }
    if types.local_type_prefix_blocks(&target) {
        return "Paths receiver blocked local TYPE prefix".into();
    }
    if crate::call_plan::java_type_owner_is_parsed_source(&target, types, ctx.facts) {
        return "Paths receiver SOURCE".into();
    }
    let scoped = types
        .scoped_type_prefix_bindings()
        .and_then(|scope| scope.get(first));
    if scoped.is_some_and(|binding| binding.is_none()) {
        return "Paths receiver ambiguous scoped prefix".into();
    }
    let owner = types
        .static_type_alias(&target)
        .or_else(|| scoped.flatten())
        .unwrap_or(&target);
    if !matches!(owner, "Paths" | "java.nio.file.Paths") {
        return format!("Paths receiver selected foreign owner {owner}");
    }
    if crate::call_plan::java_type_owner_is_parsed_source(owner, types, ctx.facts) {
        return "Paths selected owner SOURCE".into();
    }
    let path = crate::parser::parse_hierarchy_type("java.nio.file.Path");
    if java_type_is_in_scope_type_parameter(&path, ctx) {
        return "Path binder".into();
    }
    if crate::stdlib::programs_declare_java_platform_facade_support_type(&[
        ctx.program,
        ctx.support_local_type_program,
        ctx.source_summary_type_program,
    ]) {
        return "SOURCE platform facade support".into();
    }
    if !crate::external_original_reference_provider::selected(&path, types, ctx.facts)
        .is_some_and(|recipe| recipe.is_default_native_unix_path())
    {
        return "default native Unix Path provider receipt absent".into();
    }
    let string = |ty: &JavaType| native_path::native_string_type(ty, env, ctx);
    let array = |ty: &JavaType| matches!(crate::types::without_nullable(ty),JavaType::Array(child)if string(child));
    if let Some(call) = resolved {
        if call.kind != CallKind::Static {
            return "resolved nonstatic".into();
        }
        if !call.invocation_is_consistent() {
            return "inconsistent resolved invocation".into();
        }
        if !matches!(
            call.declaring_type.as_str(),
            "Paths" | "java.nio.file.Paths"
        ) {
            return format!("resolved declaring owner {}", call.declaring_type);
        }
        if crate::call_plan::java_type_owner_is_parsed_source(
            &call.declaring_type,
            types,
            ctx.facts,
        ) {
            return "resolved SOURCE owner".into();
        }
        if let Some(invocation) = &call.invocation {
            let params = &invocation.declaration.declared_params;
            if invocation.declaration.java_name != "get" {
                return "original declaration method name".into();
            }
            if params.len() != 2 {
                return format!("original descriptor arity {}", params.len());
            }
            if !string(&params[0].ty) {
                return format!(
                    "original first descriptor is not selected native String: {:?}",
                    params[0].ty
                );
            }
            if !array(&params[1].ty) {
                return format!(
                    "original second descriptor is not selected native String[]: {:?}",
                    params[1].ty
                );
            }
            if !params[1].is_varargs {
                return "original second descriptor not varargs".into();
            }
            return match &invocation.layout {
                crate::java_ir::InvocationLayout::Fixed if args.len() == 2 => {
                    "accepted fixed".into()
                }
                crate::java_ir::InvocationLayout::ExpandedVarargs {
                    fixed_count: 1,
                    component_type,
                    ..
                } if string(component_type) => "accepted expanded".into(),
                other => format!("original invocation layout/component refusal: {other:?}"),
            };
        }
        if call.arg_target_types.len() != 2 {
            return format!(
                "arity-only selected targets len {}",
                call.arg_target_types.len()
            );
        }
        if !string(&call.arg_target_types[0]) {
            return format!(
                "arity-only first target not selected native String: {:?}",
                call.arg_target_types[0]
            );
        }
        if !array(&call.arg_target_types[1]) {
            return format!(
                "arity-only second target not selected native String[]: {:?}",
                call.arg_target_types[1]
            );
        }
    }
    let first = crate::types::infer_expr_type(&args[0], types);
    if !string(&first) {
        return format!("inferred first operand not selected native String: {first:?}");
    }
    if args.len() == 2
        && (array(&crate::types::infer_expr_type(&args[1], types))
            || matches!(&args[1], Expr::Literal(Literal::Null)))
    {
        return "accepted typed fixed".into();
    }
    for (index, arg) in args.iter().enumerate().skip(1) {
        if !string(&crate::types::infer_expr_type(arg, types))
            && !matches!(arg, Expr::Literal(Literal::Null))
        {
            return format!("expanded tail {index} not selected native String");
        }
    }
    "accepted typed expanded".into()
}

#[test]
fn original_paths_property_factory_reports_its_first_selected_predicate() {
    let (ctx, env, expr) = prepared_return(
        r#"
import java.nio.file.Path;
import java.nio.file.Paths;
class P { static Path run() { return Paths.get(System.getProperty("java.io.tmpdir")); } }
"#,
    );
    let Expr::Call {
        receiver,
        args,
        resolved,
        ..
    } = expr
    else {
        panic!("actual attributed Paths call")
    };
    let first = first_factory_refusal(expr, &env, ctx);
    eprintln!(
        "original_paths_factory first={first}; lexical={:?}; resolved={resolved:#?}; first_inferred={:?}; first_physical={:?}; current_type={:?}; prepared_original={}",
        receiver.as_deref().and_then(lexical_name),
        crate::types::infer_expr_type(&args[0], env.type_env()),
        physical_call_value_shape(&args[0], &env, ctx),
        ctx.current_type,
        ctx.prepared_original_types.is_some()
    );
    assert!(
        native_path::factory_shape(expr, &env, ctx).is_some(),
        "actual original-attributed String factory should select: {first}"
    );
}

#[test]
fn original_paths_method_reference_uses_its_actual_qualified_sam_input() {
    let (ctx, env, expr) = prepared_return(
        r#"
import java.nio.file.Path;
import java.nio.file.Paths;
import java.util.function.Function;
class P { static Function<java.lang.String,Path> run() { return Paths::get; } }
"#,
    );
    assert!(
        matches!(expr, Expr::MethodReference { .. }),
        "original method reference"
    );
    let owner = ctx.program.types.iter().find(|ty| ty.name == "P").unwrap();
    let signature = ctx
        .signatures
        .required_method_signature(owner, ctx.current_method_decl.unwrap());
    let result = signature.return_shape().unwrap();
    let inputs = callback_nominal_input_types(result, ctx)
        .expect("actual selected native Function descriptor");
    eprintln!("original_paths_method_reference inputs={inputs:?}; selected_result={result:?}");
    assert!(
        native_path::method_reference_lambda(expr, &inputs, &env, ctx).is_some(),
        "actual original Function<String,Path> input should select: {inputs:?}"
    );
    for rejected in [
        crate::parser::parse_hierarchy_type("foreign.String"),
        JavaType::Unknown("unprovedInput".into()),
        crate::parser::parse_hierarchy_type("java.lang.Object"),
        crate::parser::parse_hierarchy_type("java.net.URI"),
    ] {
        assert!(
            native_path::method_reference_lambda(expr, &[rejected.clone()], &env, ctx).is_none(),
            "a unary Paths overload is not proof of String input: {rejected:?}"
        );
    }
    let mut bound_method = ctx.current_method_decl.unwrap().clone();
    bound_method.type_params.push("String".into());
    let bound_ctx = LowerCtx {
        current_method_decl: Some(&bound_method),
        ..ctx
    };
    assert!(
        native_path::method_reference_lambda(expr, &inputs, &env, bound_ctx).is_none(),
        "current lexical String binder cannot borrow default JDK owner permission"
    );
    for constructor in [false, true] {
        let mut facts = ctx.facts.clone();
        if constructor {
            facts.external_crate_constructor_mapping_facts.push(
                crate::facts::ExternalCrateConstructorMappingFact {
                    pack_name: None,
                    type_name: "java.lang.String".into(),
                    arg_count: 1,
                    rust_type_name: Some("JavaString".into()),
                    rust_name: "create".into(),
                    provenance: crate::facts::FactProvenance::UserOverride,
                },
            );
        } else {
            facts.external_crate_type_mapping_facts.push(
                crate::facts::ExternalCrateTypeMappingFact {
                    type_name: "java.lang.String".into(),
                    rust_type_name: "JavaString".into(),
                    reference_identity_method: None,
                    provenance: crate::facts::FactProvenance::UserOverride,
                },
            );
        }
        let replaced = LowerCtx {
            facts: &facts,
            ..ctx
        };
        assert!(
            native_path::method_reference_lambda(expr, &inputs, &env, replaced).is_none(),
            "same Rust spelling does not select the default String backend; constructor={constructor}"
        );
    }
}
