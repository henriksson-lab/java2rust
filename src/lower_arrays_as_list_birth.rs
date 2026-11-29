//! Actual nullable varargs child of a selected default Arrays.asList birth.
//! Shape publication only: no evaluation, backing allocation or root promotion.
use super::*;

pub(super) fn nullable_varargs_shape(
    expr: &Expr,
    env: &ShapeEnv,
    ctx: LowerCtx,
) -> Option<RustSlotShape> {
    if ctx.representations.world_plan().is_jvm() {
        return None;
    }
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
    if args.is_empty() || matches!(args.as_slice(), [Expr::Literal(Literal::Null)]) {
        return None;
    }
    if let [arg] = args.as_slice() {
        let ty = crate::types::infer_expr_type(arg, env.type_env());
        if matches!(crate::types::without_nullable(&ty), JavaType::Array(child)
            if !matches!(child.as_ref(), JavaType::Primitive(_)))
        {
            return None;
        }
    }
    let written = static_value_of_owner_name(receiver)?;
    let owner = env
        .type_env()
        .static_type_alias(&written)
        .unwrap_or(&written);
    if !matches!(owner, "Arrays" | "java.util.Arrays")
        || env.local_type(&written).is_some()
        || env.type_env().is_type_parameter_name(&written)
        || crate::call_plan::java_type_owner_is_parsed_source(owner, env.type_env(), ctx.facts)
        || static_owner_receiver_is_emitted_program_type(Some(receiver), env, ctx)
    {
        return None;
    }
    if !matches!(
        plan_call_expr_with_lower_context(Some(receiver), name, args, resolved.as_ref(), ctx, env),
        CallExprPlan::Target(CallTargetPlan::NativeCollectionStatic {
            method: crate::call_plan::NativeCollectionStaticMethod::ArraysAsList,
        })
    ) {
        return None;
    }
    let types = args
        .iter()
        .map(|arg| crate::types::infer_expr_type(arg, env.type_env()))
        .collect::<Vec<_>>();
    for owner in ["Arrays", "java.util.Arrays"] {
        if !crate::native_operation_backend::default_owner(owner, ctx.facts)
            || !crate::native_operation_backend::default_member(
                owner,
                "asList",
                args.len(),
                &types,
                ctx.facts,
            )
        {
            return None;
        }
    }
    if !arrays_as_list_args_contain_null_literal(args, env, ctx) {
        return None;
    }
    let child = arrays_as_list_selected_nullable_child(args, env, ctx);
    if crate::types::nullable_element_type(&child).is_none() {
        return None;
    }
    let mut produced = infer_expr_shape_with_context(expr, env, ctx.expr_shape_context());
    let JavaType::Named {
        name: list,
        args: children,
    } = &mut produced.java_ty
    else {
        return None;
    };
    if !matches!(list.as_str(), "List" | "java.util.List") || children.len() != 1 {
        return None;
    }
    for owner in ["List", "java.util.List"] {
        if !crate::native_operation_backend::default_owner(owner, ctx.facts)
            || crate::call_plan::java_type_owner_is_parsed_source(owner, env.type_env(), ctx.facts)
        {
            return None;
        }
    }
    let nominal = produced
        .nominal_java_ty
        .clone()
        .unwrap_or_else(|| produced.java_ty.clone());
    let JavaType::Named { args: children, .. } = &mut produced.java_ty else {
        unreachable!()
    };
    children[0] = child;
    produced.nominal_java_ty = Some(nominal);
    Some(produced)
}

#[cfg(test)]
mod contracts {
    use super::*;
    const SOURCE: &str = r#"
import java.util.ArrayList; import java.util.List; import java.util.Arrays;
class P {
 static final List<String> values=new ArrayList<>();
 static List<String> get(){return values;}
 static boolean compare(){return get().equals(Arrays.asList("tail",null));}
 static List<String> birth(){return Arrays.asList("tail",null);}
 static List<String> nonnull(){return Arrays.asList("tail","end");}
 static List<String> nullArray(){return Arrays.asList(null);}
 static List<String> backed(String[] input){return Arrays.asList(input);}
 static void demand(){values.add("tail");values.add(null);}
}
"#;
    fn prepared(name: &str) -> (LowerCtx<'static>, ShapeEnv, &'static MethodDecl) {
        let batch =
            native_path_original_contracts::prepared_original_batch(vec![("P.java", SOURCE)]);
        native_path_original_contracts::prepared_batch_method(batch, "P", name)
    }
    fn returned(method: &MethodDecl) -> &Expr {
        let Stmt::Return(Some(expr)) = &method.body.as_ref().unwrap().statements[0] else {
            panic!("original return")
        };
        expr
    }
    #[test]
    fn original_nullable_varargs_birth_preserves_actual_child_and_nominal_descriptor() {
        let (ctx, env, method) = prepared("birth");
        let expr = returned(method);
        let prior = infer_expr_shape_with_context(expr, &env, ctx.expr_shape_context());
        let actual =
            nullable_varargs_shape(expr, &env, ctx).expect("selected actual nullable birth");
        assert_eq!(
            actual.nominal_java_ty.as_ref(),
            Some(prior.nominal_java_ty.as_ref().unwrap_or(&prior.java_ty))
        );
        assert_eq!(actual.native_allocation, prior.native_allocation);
        let child = crate::shape_projection::native_collection_stored_child_shape(
            &actual,
            0,
            ctx.facts,
            ctx.representations,
        )
        .unwrap();
        assert!(child.optional_element_type().is_some(), "{actual:?}");
        let owner = ctx
            .program
            .types
            .iter()
            .find(|ty| Some(ty.name.as_str()) == ctx.current_type)
            .unwrap();
        let text = emit::emit_file(&RustFile {
            items: vec![RustItem::Function(lower_method(
                ctx.program,
                owner,
                method,
                ctx,
            ))],
        });
        assert!(text.contains("None::<JavaString>"), "{text}");
        assert!(!text.contains("Default::default()"), "{text}");
    }
    #[test]
    fn original_inline_nullable_list_equals_uses_actual_nullable_factory_storage() {
        let (ctx, _, method) = prepared("compare");
        let owner = ctx
            .program
            .types
            .iter()
            .find(|ty| Some(ty.name.as_str()) == ctx.current_type)
            .unwrap();
        let text = emit::emit_file(&RustFile {
            items: vec![RustItem::Function(lower_method(
                ctx.program,
                owner,
                method,
                ctx,
            ))],
        });
        assert!(
            text.contains("java_native_string_list_snapshot_equals"),
            "{text}"
        );
        assert!(text.contains("None::<JavaString>"), "{text}");
        assert!(
            !text.contains("Default::default()") && !text.contains("compile_error!"),
            "{text}"
        );
    }
    #[test]
    fn original_nullable_varargs_birth_refuses_array_backing_null_array_and_backend_replacement() {
        for name in ["nonnull", "null_array", "backed"] {
            let (ctx, env, method) = prepared(name);
            assert!(
                nullable_varargs_shape(returned(method), &env, ctx).is_none(),
                "{name}"
            );
        }
        let (ctx, env, method) = prepared("birth");
        for provenance in [
            crate::facts::FactProvenance::UserOverride,
            crate::facts::FactProvenance::ExternalLibraryPack,
        ] {
            let mut facts = ctx.facts.clone();
            facts.external_crate_api_mapping_facts.push(
                crate::facts::ExternalCrateApiMappingFact {
                    receiver_type: "java.util.Arrays".into(),
                    method_name: "asList".into(),
                    arg_count: Some(1),
                    rust_name: "as_list".into(),
                    provenance,
                },
            );
            assert!(
                nullable_varargs_shape(
                    returned(method),
                    &env,
                    LowerCtx {
                        facts: &facts,
                        ..ctx
                    }
                )
                .is_none()
            );
        }
        let source = "class Arrays { static Object asList(Object a,Object b){return a;} } class P {static Object birth(){return Arrays.asList(\"tail\",null);}}";
        let batch =
            native_path_original_contracts::prepared_original_batch(vec![("P.java", source)]);
        let (ctx, env, method) =
            native_path_original_contracts::prepared_batch_method(batch, "P", "birth");
        assert!(nullable_varargs_shape(returned(method), &env, ctx).is_none());
    }
}
