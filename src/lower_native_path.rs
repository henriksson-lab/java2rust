//! Selected default-Unix Path births and consumers. The logical Path interface
//! does not supply authority for arbitrary filesystem implementations.
use super::*;

fn path_type() -> JavaType { crate::parser::parse_hierarchy_type("java.nio.file.Path") }
pub(super) fn native_string_type(ty: &JavaType, env: &ShapeEnv, ctx: LowerCtx) -> bool {
    let ty = crate::types::without_nullable(ty);
    if java_type_is_in_scope_type_parameter(ty, ctx) { return false; }
    if let JavaType::Named { name, .. } = ty
        && crate::call_plan::java_type_owner_is_parsed_source(name, env.type_env(), ctx.facts)
    { return false; }
    crate::native_jdk_string::owner(
        ty, &crate::effective_facts::EffectiveFacts::new(ctx.facts),
    ).is_some()
}
fn selected(ty: &JavaType, env: &ShapeEnv, ctx: LowerCtx) -> bool {
    !java_type_is_in_scope_type_parameter(ty, ctx)
        && !crate::stdlib::programs_declare_java_platform_facade_support_type(&[
            ctx.program, ctx.support_local_type_program, ctx.source_summary_type_program,
        ])
        && crate::external_original_reference_provider::selected(ty, env.type_env(), ctx.facts)
            .is_some_and(|recipe| recipe.is_default_native_unix_path())
}
fn lexical_name(expr: &Expr) -> Option<String> {
    match expr {
        Expr::Var(name, _) => Some(name.clone()),
        Expr::FieldAccess(base, name, _) => Some(format!("{}.{}", lexical_name(base)?, name)),
        _ => None,
    }
}
fn paths_target(target: &str, env: &ShapeEnv, ctx: LowerCtx) -> bool {
    let types = env.type_env();
    let first = target.split('.').next().unwrap_or(target);
    if types.local_type(first).is_some() || types.is_type_parameter_name(first)
        || types.local_type_prefix_blocks(target)
        || crate::call_plan::java_type_owner_is_parsed_source(target, types, ctx.facts)
    { return false; }
    let scoped = types.scoped_type_prefix_bindings().and_then(|scope| scope.get(first));
    if scoped.is_some_and(|binding| binding.is_none()) { return false; }
    let owner = types.static_type_alias(target).or_else(|| scoped.flatten()).unwrap_or(target);
    matches!(owner, "Paths" | "java.nio.file.Paths")
        && !crate::call_plan::java_type_owner_is_parsed_source(owner, types, ctx.facts)
        && selected(&path_type(), env, ctx)
}

/// Synthetic ordinary Java call: all selected SOURCE callback result coercions
/// remain in the existing lambda boundary, including canonical erasure.
pub(super) fn method_reference_lambda(arg: &Expr, inputs: &[JavaType], env: &ShapeEnv, ctx: LowerCtx) -> Option<Expr> {
    let Expr::MethodReference { target, method, receiver, .. } = arg else { return None; };
    if method != "get" || inputs.len() != 1
        || !native_string_type(&inputs[0], env, ctx)
        || !paths_target(target, env, ctx)
        || receiver.as_deref().is_some_and(|value| lexical_name(value).as_deref() != Some(target.as_str()))
    { return None; }
    let name = "__java_paths_reference_first".to_string();
    Some(Expr::Lambda { origin: Default::default(), params: vec![crate::java_ir::LambdaParam {
        binding: None, source_name: name.clone(), name: name.clone(), ty: Some(inputs[0].clone()),
    }], body: LambdaBody::Expr(Box::new(Expr::Call { origin: Default::default(),
        receiver: Some(Box::new(crate::parser::parse_expr(target))), name: "get".into(),
        type_args: vec![], args: vec![Expr::Var(name, Default::default())], resolved: None,
    })) })
}

#[derive(Clone, Copy)]
enum Tail { Expanded, Fixed }
fn factory(expr: &Expr, env: &ShapeEnv, ctx: LowerCtx) -> Option<Tail> {
    let Expr::Call { receiver: Some(receiver), name, args, resolved, .. } = expr else { return None; };
    if name != "get" || args.is_empty() || !paths_target(&lexical_name(receiver)?, env, ctx) { return None; }
    let string = |ty: &JavaType| native_string_type(ty, env, ctx);
    let array = |ty: &JavaType| matches!(crate::types::without_nullable(ty), JavaType::Array(child) if string(child));
    if let Some(call) = resolved {
        if call.kind != crate::java_ir::CallKind::Static || !call.invocation_is_consistent()
            || !matches!(call.declaring_type.as_str(), "Paths" | "java.nio.file.Paths")
            || crate::call_plan::java_type_owner_is_parsed_source(&call.declaring_type, env.type_env(), ctx.facts)
        { return None; }
        if let Some(invocation) = &call.invocation {
            let params = &invocation.declaration.declared_params;
            if invocation.declaration.java_name != "get" || params.len() != 2
                || !string(&params[0].ty) || !array(&params[1].ty) || !params[1].is_varargs { return None; }
            return match &invocation.layout {
                crate::java_ir::InvocationLayout::Fixed if args.len() == 2 => Some(Tail::Fixed),
                crate::java_ir::InvocationLayout::ExpandedVarargs { fixed_count: 1, component_type, .. }
                    if string(component_type) => Some(Tail::Expanded),
                _ => None,
            };
        }
        // An arity-only selection must still identify the exact factory descriptor.
        if call.arg_target_types.len() != 2 || !string(&call.arg_target_types[0])
            || !array(&call.arg_target_types[1]) { return None; }
    }
    // The selected builtin recipe proves the only String factory descriptor.
    // URI is a distinct unary overload; unknown/null scalar types are not String.
    if !string(&crate::types::infer_expr_type(&args[0], env.type_env())) { return None; }
    if args.len() == 2 && (array(&crate::types::infer_expr_type(&args[1], env.type_env())) || matches!(args[1], Expr::Literal(Literal::Null))) { return Some(Tail::Fixed); }
    args[1..].iter().all(|arg| string(&crate::types::infer_expr_type(arg, env.type_env()))
        || matches!(arg, Expr::Literal(Literal::Null))).then_some(Tail::Expanded)
}

pub(super) fn factory_shape(expr: &Expr, env: &ShapeEnv, ctx: LowerCtx) -> Option<RustSlotShape> {
    factory(expr, env, ctx)?;
    Some(crate::shape_projection::value_shape_for_java_type(ctx.representations, path_type()))
}

pub(super) fn lower_factory(expr: &Expr, env: &ShapeEnv, ctx: LowerCtx) -> Option<(RustExpr, RustSlotShape)> {
    let tail = factory(expr, env, ctx)?;
    let Expr::Call { args, .. } = expr else { return None; };
    let actual = factory_shape(expr, env, ctx)?;
    let text = RustSlotShape::for_storage(crate::types::optional_java_type(JavaType::String));
    let mut statements = vec![];
    let mut arguments = vec![];
    // fresh_local_name queries an immutable environment. Reserve every staged
    // binding in a private copy so later arguments cannot overwrite an earlier
    // value (including when the caller already occupies the preferred name).
    let mut reserved = env.clone();
    for (index, arg) in args.iter().enumerate() {
        let shape = if index == 1 && matches!(tail, Tail::Fixed) {
            if matches!(arg, Expr::Literal(Literal::Null)) {
                RustSlotShape::for_storage(crate::types::nullable_java_type(JavaType::Array(Box::new(crate::types::nullable_java_type(JavaType::String)))))
            } else { physical_call_value_shape(arg, env, ctx) }
        } else { text.clone() };
        if index == 1 && matches!(tail, Tail::Fixed) && shape.view == ViewShape::ReferenceArray {
            return Some((crate::unsupported::compile_error_expr("selected Paths.get String[] requires typed reference-array snapshot transport"), actual));
        }
        let annotation = (index == 1 && matches!(tail, Tail::Fixed)
            && matches!(arg, Expr::Literal(Literal::Null))).then(||
                rust_type_for_slot_with_facts_and_representations(&shape, ctx.facts, ctx.representations));
        let name = reserved.fresh_local_name("__java_paths_argument");
        reserved.insert_local_shape(name.clone(), shape.clone());
        let value = lower_expr_for_slot(arg, env, Slot::Assignment(shape), ctx);
        let value = apply_result_propagation_policy_from_ctx(value, arg, env, ctx);
        statements.push(if let Some(ty) = annotation {
            RustStmt::Let { mutable: false, name: name.clone(), ty: Some(ty), value: Some(value) }
        } else { ordered_assignment_let_stmt(&name, value) });
        arguments.push(RustExpr::Var(name));
    }
    let more = if matches!(tail, Tail::Expanded) {
        function_call_projection(RustExpr::Var("Some".into()), vec![RustExpr::VecLiteral(arguments[1..].to_vec())])
    } else {
        let shape = if matches!(args[1], Expr::Literal(Literal::Null)) {
            RustSlotShape::for_storage(crate::types::nullable_java_type(JavaType::Array(Box::new(crate::types::nullable_java_type(JavaType::String)))))
        } else { physical_call_value_shape(&args[1], env, ctx) };
        let mut payload = shape.clone();
        payload.java_ty = payload.optional_element_type().unwrap_or_else(|| payload.java_ty.clone());
        payload.ownership = OwnershipShape::Owned;
        let items = native_allocation_sequence_receiver(RustExpr::Var("__java_paths_array".into()), &payload, false, ctx);
        let items = receiver_method_call_projection_exact(items, "iter", vec![]);
        let child_optional = matches!(crate::types::without_nullable(&payload.java_ty), JavaType::Array(child) if crate::types::optional_element_type(child).is_some());
        let items = receiver_method_call_projection_exact(items, "cloned", vec![]);
        let items = if child_optional { items } else {
            receiver_method_call_projection_exact(items, "map", vec![RustExpr::Var("Some".into())])
        };
        let snapshot = receiver_method_call_projection_exact(items, "collect::<Vec<_>>", vec![]);
        let closure = RustExpr::Closure { is_move: false, params: vec![RustClosureParam { pattern: "__java_paths_array".into(), ty: None }], return_type: None,
            body: RustClosureBody::Expr(Box::new(snapshot)) };
        if shape.optional_element_type().is_some() {
            receiver_method_call_projection_exact(arguments[1].clone(), "map", vec![closure])
        } else {
            function_call_projection(RustExpr::Var("Some".into()), vec![function_call_projection(closure, vec![arguments[1].clone()])])
        }
    };
    let call = function_call_projection(RustExpr::path(["Path", "from_java_strings_result"]), vec![arguments[0].clone(), more]);
    let result = RustExpr::Block { stmts: statements, tail: Some(Box::new(apply_result_value_policy_from_ctx(call, ctx))) };
    Some((RustExpr::shaped_as(RustExprShape::ResultPropagated, Some(actual.clone()), result), actual))
}

fn receiver_shape(receiver: &Expr, env: &ShapeEnv, ctx: LowerCtx) -> Option<RustSlotShape> {
    let actual = physical_call_value_shape(receiver, env, ctx);
    if selected(&actual.java_ty, env, ctx)
        && external_original_reference::native_builtin_header(&actual, env.type_env(), ctx)
    { return Some(actual); }
    let source = physical_source_erased_result_shape(receiver, ctx)?;
    if !crate::erased_reference_storage::canonical_header_slot(&source, ctx.facts)
        || !native_object_erasure_uses_default_backend(&source.java_ty, ctx)
        || !selected(source.nominal_java_type(), env, ctx) { return None; }
    let mut checked = crate::shape_projection::storage_shape_for_java_type(ctx.representations,
        crate::types::without_nullable(source.nominal_java_type()).clone());
    checked.ownership = OwnershipShape::Owned;
    checked.borrow_target = crate::slot_shape::BorrowTarget::Carrier;
    if source.optional_element_type().is_some() { checked.java_ty = crate::types::nullable_java_type(checked.java_ty); }
    external_original_reference::native_builtin_header(&checked, env.type_env(), ctx).then_some(checked)
}

fn getter(expr: &Expr, env: &ShapeEnv, ctx: LowerCtx) -> Option<(&'static str, RustSlotShape)> {
    let Expr::Call { receiver: Some(receiver), name, args, resolved, .. } = expr else { return None; };
    if !args.is_empty() { return None; }
    let (method, ty) = match name.as_str() {
        "toString" | "to_string" => ("to_string", JavaType::String),
        "hashCode" | "hash_code" => ("java_object_hash_code", JavaType::Primitive(PrimitiveType::Int)),
        "getClass" | "get_class" => ("get_class", JavaType::Named { name: "java.lang.Class".into(), args: vec![JavaType::Wildcard(None)] }),
        "getFileName" | "get_file_name" => ("get_file_name", crate::types::nullable_java_type(path_type())),
        "getParent" | "get_parent" => ("get_parent", crate::types::nullable_java_type(path_type())),
        "getRoot" | "get_root" => ("get_root", crate::types::nullable_java_type(path_type())),
        "normalize" => ("normalize", path_type()),
        "toAbsolutePath" | "to_absolute_path" => ("to_absolute_path", path_type()),
        "toFile" | "to_file" => ("to_file", crate::parser::parse_hierarchy_type("java.io.File")),
        _ => return None,
    };
    if let Some(call) = resolved {
        if call.kind != crate::java_ir::CallKind::Instance || !call.invocation_is_consistent()
            || !call.arg_target_types.is_empty()
            || !matches!(call.declaring_type.as_str(), "Path" | "java.nio.file.Path" | "Object" | "java.lang.Object" | "sun.nio.fs.UnixPath")
            || crate::call_plan::java_type_owner_is_parsed_source(&call.declaring_type, env.type_env(), ctx.facts)
        { return None; }
    }
    receiver_shape(receiver, env, ctx)?;
    if matches!(method, "get_class" | "java_object_hash_code") {
        if !source_producer_object_calls::native_provider("java.lang.Object", if method == "get_class" {"getClass"} else {"hashCode"}, &[], ctx) { return None; }
        if method == "get_class" { crate::native_class_header::selected_in_env(&ty, env.type_env(), ctx.facts)?; }
    } else {
        let abi = crate::call_plan::facade_abi_for_receiver_call(receiver, name, args, ctx.facts, ctx.external_index, env.type_env())?;
        if abi.provenance != crate::facts::FactProvenance::BuiltinExternalModel
            || abi.rust_path != format!("Path::{method}")
            || abi.result != if matches!(method,"get_file_name"|"get_parent"|"get_root") {
                crate::facts::ResultAbi::OptionWrapped
            } else { crate::facts::ResultAbi::Plain }
            || abi.receiver != crate::facts::ReceiverAbi::BorrowedSelf || !abi.args.is_empty()
            || abi.return_slot != crate::facts::FacadeSlot::Owned
        { return None; }
        if method == "to_file" {
            crate::external_original_reference_provider::selected(&ty, env.type_env(), ctx.facts)
                .filter(|recipe| recipe.is_default_native_file())?;
        }
    }
    Some((method, crate::shape_projection::value_shape_for_java_type(ctx.representations, ty)))
}

pub(super) fn getter_shape(expr: &Expr, env: &ShapeEnv, ctx: LowerCtx) -> Option<RustSlotShape> {
    getter(expr, env, ctx).map(|(_, shape)| shape)
}
pub(super) fn lower_getter(expr: &Expr, env: &ShapeEnv, ctx: LowerCtx) -> Option<(RustExpr, RustSlotShape)> {
    let (method, actual) = getter(expr, env, ctx)?;
    let Expr::Call { receiver: Some(receiver), .. } = expr else { return None; };
    let checked = receiver_shape(receiver, env, ctx)?;
    let physical = physical_call_value_shape(receiver, env, ctx);
    let (value, source) = if selected(&physical.java_ty, env, ctx)
        && external_original_reference::native_builtin_header(&physical, env.type_env(), ctx) {
        native_file::materialize_receiver(receiver, &physical, env, ctx, &ExprRefinements::default())?
    } else {
        let value = lower_selected_erased_source_result_for_slot(receiver, env, &Slot::Assignment(checked), ctx, &ExprRefinements::default())?;
        let source = value.recorded_slot_shape()?.clone(); (value, source)
    };
    let value = if source.optional_element_type().is_some() { unwrap_required_java_value(value, ctx) } else { value };
    let value = if method == "get_class" {
        function_call_projection(RustExpr::Var("java_erased_any_class".into()), vec![RustExpr::Cast {
            expr: Box::new(force_shared_borrow_projection(value)), ty: "&dyn std::any::Any".into(),
        }])
    } else { receiver_method_call_projection_exact(value, method, vec![]) };
    Some((RustExpr::shaped_as(RustExprShape::ResultPropagated, Some(actual.clone()),
        make_java_null_expect_catchable_in_propagating_ctx(value, ctx)), actual))
}

#[cfg(test)]
mod contracts {
    use super::*;
    fn context() -> LowerCtx<'static> {
        let mut facts = crate::stdlib::rust_stdlib_signature_facts();
        facts.java_string_identity_representation = true;
        LowerCtx { result_propagation_mode: ResultPropagationMode::Propagate,
            ..super::super::tests::lower_test_ctx_with_facts(facts) }
    }
    fn string_env() -> ShapeEnv {
        let mut env = ShapeEnv::new();
        for name in ["first", "last"] {
            env.insert_local_shape(name, RustSlotShape::for_storage(crate::types::nullable_java_type(JavaType::String)));
        }
        env
    }
    #[test]
    fn selected_string_factory_evaluates_all_arguments_before_path_validation() {
        let ctx = context(); let mut env = string_env();
        env.insert_local_shape("__java_paths_argument",
            RustSlotShape::for_storage(crate::types::nullable_java_type(JavaType::String)));
        let expr = crate::parser::parse_expr("Paths.get(first, last)");
        let (value, shape) = lower_factory(&expr, &env, ctx).expect("selected String varargs");
        let text = emit::emit_expr(&value);
        assert!(selected(&shape.java_ty, &env, ctx));
        let RustExpr::Block { stmts, tail: Some(tail) } = value.unshaped() else { panic!("ordered argument block: {text}"); };
        assert_eq!(stmts.len(), 2, "{text}");
        let RustStmt::Let { name: first_name, value: Some(first_value), .. } = &stmts[0] else { panic!("first binding: {text}"); };
        let RustStmt::Let { name: last_name, value: Some(last_value), .. } = &stmts[1] else { panic!("last binding: {text}"); };
        assert_ne!(first_name, last_name, "each evaluated argument needs its own retained value: {text}");
        assert_ne!(first_name, "__java_paths_argument", "caller binding remains distinct: {text}");
        assert_ne!(last_name, "__java_paths_argument", "caller binding remains distinct: {text}");
        assert!(emit::emit_expr(first_value).contains("first"), "{text}");
        assert!(emit::emit_expr(last_value).contains("last"), "{text}");
        fn factory_arguments(expr: &RustExpr) -> &[RustExpr] {
            match expr.unshaped() {
                RustExpr::Call { function, args } if emit::emit_expr(function) == "Path::from_java_strings_result" => args,
                RustExpr::Try(inner) | RustExpr::Grouped(inner) | RustExpr::WithRuntime { expr: inner, .. } => factory_arguments(inner),
                other => panic!("expected factory completion, got {other:?}"),
            }
        }
        let arguments = factory_arguments(tail);
        assert_eq!(arguments[0].unshaped(), &RustExpr::Var(first_name.clone()), "first Java argument reaches first factory slot: {text}");
        let RustExpr::Call { function, args: more } = arguments[1].unshaped() else { panic!("nonnull expanded tail: {text}"); };
        assert_eq!(emit::emit_expr(function), "Some", "{text}");
        assert_eq!(more.as_slice(), &[RustExpr::VecLiteral(vec![RustExpr::Var(last_name.clone())])],
            "last Java argument reaches the tail exactly once: {text}");
        assert_eq!(text.matches("Path::from_java_strings_result").count(), 1, "{text}");
        assert!(text.find("first").unwrap() < text.find("last").unwrap(), "{text}");
        assert!(text.find("last").unwrap() < text.find("Path::from_java_strings_result").unwrap(), "{text}");
        assert!(!text.contains("Java null receiver"), "factory must receive nulls: {text}");
    }
    #[test]
    fn selected_unary_method_reference_is_an_ordinary_factory_lambda_with_empty_tail() {
        let ctx = context(); let env = string_env();
        let reference = crate::parser::parse_expr("Paths::get");
        let lambda = method_reference_lambda(&reference, &[JavaType::String], &env, ctx).expect("String SAM");
        let Expr::Lambda { params, body: LambdaBody::Expr(body), .. } = lambda else { panic!("ordinary lambda"); };
        let mut local = env.clone(); local.insert_local_shape(&params[0].name,
            RustSlotShape::for_storage(crate::types::nullable_java_type(JavaType::String)));
        let (value, _) = lower_factory(&body, &local, ctx).expect("ordinary selected factory");
        let text = emit::emit_expr(&value);
        assert!(text.contains("Path::from_java_strings_result") && text.contains("Some(vec![])"), "{text}");
        assert!(!text.contains("JavaErasedValue"), "SOURCE boundary owns canonical erasure: {text}");
    }
    #[test]
    fn native_factory_does_not_claim_uri_foreign_or_value_receiver_authority() {
        let ctx = context(); let mut env = string_env();
        env.insert_local_shape("uri", RustSlotShape::for_storage(crate::parser::parse_type("URI")));
        for java in ["Paths.get(uri)", "q.Paths.get(first)", "Paths.get(null)"] {
            assert!(factory_shape(&crate::parser::parse_expr(java), &env, ctx).is_none(), "{java}");
        }
        env.insert_local_shape("Paths", RustSlotShape::for_storage(crate::parser::parse_type("q.Paths")));
        assert!(factory_shape(&crate::parser::parse_expr("Paths.get(first)"), &env, ctx).is_none());
        assert!(method_reference_lambda(&crate::parser::parse_expr("Paths::get"), &[JavaType::String], &env, ctx).is_none());
    }
    #[test]
    fn selected_optional_path_getters_retain_nullable_results() {
        let ctx = context(); let mut env = ShapeEnv::new();
        env.insert_local_shape("path", RustSlotShape::for_storage(path_type()));
        for method in ["getFileName", "getParent", "getRoot"] {
            let expr = crate::parser::parse_expr(&format!("path.{method}()"));
            let actual = getter_shape(&expr, &env, ctx).expect("exact optional native getter ABI");
            assert!(actual.optional_element_type().is_some(), "{method}: {actual:?}");
        }
        assert!(getter_shape(&crate::parser::parse_expr("path.toUri()"), &env, ctx).is_none());
    }
}
