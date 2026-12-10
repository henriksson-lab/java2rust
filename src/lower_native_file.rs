//! Default native File consumers retain the actual immutable owner and String header.
use super::*;

pub(super) fn lower_constructor(expr: &Expr, env: &ShapeEnv, ctx: LowerCtx) -> Option<RustExpr> {
    if !crate::call_plan::new_expression_is_plain(expr) {
        return None;
    }
    let Expr::New {
        ty, args, resolved, ..
    } = expr
    else {
        return None;
    };
    let provider =
        crate::external_original_reference_provider::selected(ty, env.type_env(), ctx.facts)?;
    if !provider.is_default_native_file() {
        return None;
    }
    if crate::call_plan::native_file_string_constructor(
        ty,
        resolved.as_ref(),
        args,
        env.type_env(),
        ctx.facts,
    )
    .is_none()
    {
        // The existing parent overloads have a separate runtime resolution
        // contract. URI is not String merely because both Rust names are new_1.
        if let [parent, child] = args.as_slice() {
            let effective = crate::effective_facts::EffectiveFacts::new(ctx.facts);
            let parent_type = crate::types::infer_expr_type(parent, env.type_env());
            let child_type = crate::types::infer_expr_type(child, env.type_env());
            let parent_supported = effective
                .native_jdk_string_owner(crate::types::without_nullable(&parent_type))
                .is_some()
                || external_original_reference::native_file_header(
                    &physical_call_value_shape(parent, env, ctx),
                    env.type_env(),
                    ctx,
                );
            if parent_supported
                && effective
                    .native_jdk_string_owner(crate::types::without_nullable(&child_type))
                    .is_some()
            {
                return None;
            }
        }
        return Some(crate::unsupported::compile_error_expr(
            "unsupported native File constructor descriptor: no selected String or parent overload",
        ));
    }
    if external_original_reference::constructor_shape(expr, env, ctx).is_none() {
        return Some(crate::unsupported::compile_error_expr(
            "unsupported native File constructor: current runtime owner is not available",
        ));
    }
    let input = RustSlotShape::for_storage(crate::types::optional_java_type(JavaType::String));
    // String construction is not a filename-encoding/Path validation boundary.
    // The actual argument executes once; its null failure belongs to invocation.
    let argument = lower_expr_for_slot(&args[0], env, Slot::Assignment(input), ctx);
    let argument = apply_result_propagation_policy_from_ctx(argument, &args[0], env, ctx);
    let result = function_call_projection(
        RustExpr::path(["File", "from_java_string_result"]),
        vec![argument],
    );
    let actual =
        crate::shape_projection::value_shape_for_java_type(ctx.representations, ty.clone());
    Some(RustExpr::shaped_as(
        RustExprShape::ResultPropagated,
        Some(actual),
        apply_result_value_policy_from_ctx(result, ctx),
    ))
}

fn getter(expr: &Expr, env: &ShapeEnv, ctx: LowerCtx) -> Option<(&'static str, RustSlotShape)> {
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
    if !args.is_empty() {
        return None;
    }
    let method = match name.as_str() {
        "getPath" | "get_path" => "get_path",
        "toString" | "to_string" => "to_string",
        "getAbsolutePath" | "get_absolute_path" => "get_absolute_path",
        "getAbsoluteFile" | "get_absolute_file" => "get_absolute_file",
        "getClass" | "get_class" => "get_class",
        "toPath" | "to_path" => "to_path_result",
        _ => return None,
    };
    let actual = physical_call_value_shape(receiver, env, ctx);
    if !external_original_reference::native_file_header(&actual, env.type_env(), ctx) {
        return None;
    }
    if let Some(call) = resolved {
        if !call.invocation_is_consistent()
            || !(matches!(call.declaring_type.as_str(), "File" | "java.io.File")
                || (matches!(method, "to_string" | "get_class")
                    && matches!(call.declaring_type.as_str(), "Object" | "java.lang.Object")))
            || call.kind != crate::java_ir::CallKind::Instance
            || !call.arg_target_types.is_empty()
            || crate::call_plan::java_type_owner_is_parsed_source(
                &call.declaring_type,
                env.type_env(),
                ctx.facts,
            )
        {
            return None;
        }
    }
    if method == "get_class" {
        let shape = value_shape(JavaType::Named {
            name: "java.lang.Class".into(),
            args: vec![JavaType::Wildcard(None)],
        });
        crate::native_class_header::selected_in_env(&shape.java_ty, env.type_env(), ctx.facts)?;
        if !source_producer_object_calls::native_provider("java.lang.Object", "getClass", &[], ctx)
        {
            return None;
        }
        external_original_reference::native_file_class_path(&actual, env.type_env(), ctx)?;
        return Some((method, shape));
    }
    let abi = crate::call_plan::facade_abi_for_receiver_call(
        receiver,
        name,
        args,
        ctx.facts,
        ctx.external_index,
        env.type_env(),
    )?;
    let result_abi = if method == "to_path_result" {
        crate::external_original_reference_provider::selected(
            &crate::parser::parse_type("java.nio.file.Path"), env.type_env(), ctx.facts)
            .filter(|recipe| recipe.is_default_native_unix_path())?;
        if abi.receiver != crate::facts::ReceiverAbi::BorrowedSelf || !abi.args.is_empty()
            || abi.key.staticness() != crate::facts::Staticness::Instance
            || ctx.facts.external_api_effect_for_call(Some("java.io.File"), name, &[])
                .is_some_and(|row| !matches!(row.provenance,
                    crate::facts::FactProvenance::BuiltinExternalModel | crate::facts::FactProvenance::ConservativeFallback))
            || ctx.facts.external_rust_return_type_for_receiver(Some("java.io.File"), name, Some(0))
                .is_some_and(|row| row.provenance != crate::facts::FactProvenance::BuiltinExternalModel)
            || ctx.facts.external_rust_result_for_receiver(Some("java.io.File"), name, Some(0))
                .is_some_and(|row| row.provenance != crate::facts::FactProvenance::BuiltinExternalModel)
            || ctx.facts.external_crate_api_mapping_for_receiver("java.io.File", name, Some(0))
                .is_some_and(|row| row.provenance != crate::facts::FactProvenance::BuiltinExternalModel)
        { return None; }
        crate::facts::ResultAbi::ResultWrapped
    } else { crate::facts::ResultAbi::Plain };
    if abi.provenance != crate::facts::FactProvenance::BuiltinExternalModel
        || abi.rust_path != format!("File::{method}")
        || abi.result != result_abi
        || abi.return_slot != crate::facts::FacadeSlot::Owned
    {
        return None;
    }
    let shape = if method == "to_path_result" {
        value_shape(crate::parser::parse_type("java.nio.file.Path"))
    } else if method == "get_absolute_file" {
        value_shape(JavaType::Named {
            name: "java.io.File".into(),
            args: vec![],
        })
    } else {
        value_shape(JavaType::String)
    };
    Some((method, shape))
}

pub(super) fn getter_shape(expr: &Expr, env: &ShapeEnv, ctx: LowerCtx) -> Option<RustSlotShape> {
    getter(expr, env, ctx).map(|(_, shape)| shape)
}

pub(super) fn lower_getter(
    expr: &Expr,
    env: &ShapeEnv,
    ctx: LowerCtx,
) -> Option<(RustExpr, RustSlotShape)> {
    let (method, actual) = getter(expr, env, ctx)?;
    let Expr::Call {
        receiver: Some(receiver),
        ..
    } = expr
    else {
        return None;
    };
    let source = physical_call_value_shape(receiver, env, ctx);
    let (value, source) =
        materialize_receiver(receiver, &source, env, ctx, &ExprRefinements::default())?;
    let value = if source.optional_element_type().is_some() {
        unwrap_required_java_value(value, ctx)
    } else {
        value
    };
    let result = if method == "get_class" {
        let path =
            external_original_reference::native_file_class_path(&source, env.type_env(), ctx)?;
        function_call_projection(
            RustExpr::path([path]),
            vec![force_shared_borrow_projection(value)],
        )
    } else {
        let result = receiver_method_call_projection_exact(value, method, vec![]);
        if method == "to_path_result" { apply_result_value_policy_from_ctx(result, ctx) } else { result }
    };
    Some((
        RustExpr::shaped_as(
            RustExprShape::ResultPropagated,
            Some(actual.clone()),
            result,
        ),
        actual,
    ))
}

/// Copy the header of a selected owning Native reference.
/// An owning requested slot alone does not copy a live local or nullable slot.
pub(super) fn materialize_receiver(
    receiver: &Expr,
    actual: &RustSlotShape,
    env: &ShapeEnv,
    ctx: LowerCtx,
    refinements: &ExprRefinements,
) -> Option<(RustExpr, RustSlotShape)> {
    let actual = refine_equality_operand_shape(receiver, actual.clone(), env, ctx, refinements);
    if !external_original_reference::native_builtin_header(&actual, env.type_env(), ctx)
        && !native_stream::physical_base_header(&actual, env, ctx)
        && !native_utc_calendar::retained_slot(&actual, env, ctx) {
        return None;
    }
    materialize_retained_receiver(receiver, &actual, env, ctx, refinements)
}

/// Copy a selected physical header before evaluating any invocation arguments.
/// The caller proves that Clone retains this exact Java allocation.
fn materialize_retained_receiver(
    receiver: &Expr,
    actual: &RustSlotShape,
    env: &ShapeEnv,
    ctx: LowerCtx,
    refinements: &ExprRefinements,
) -> Option<(RustExpr, RustSlotShape)> {
    let mut owned = actual.clone();
    owned.ownership = OwnershipShape::Owned;
    owned.borrow_target = crate::slot_shape::BorrowTarget::Carrier;
    let value = lower_expr_with_refinements(receiver, env, ctx, refinements);
    let value = apply_result_propagation_policy_from_ctx(value, receiver, env, ctx);
    let completion = if crate::coercion::expr_is_result_propagated(&value) {
        Some(RustExprShape::ResultPropagated)
    } else if crate::coercion::rust_expr_is_result_panic_recovered(&value) {
        Some(RustExprShape::ResultPanicRecovered)
    } else {
        None
    };
    let owned_type = rust_type_for_slot_with_facts_and_representations(&owned, ctx.facts, ctx.representations);
    let physical = rust_type_for_slot_with_facts_and_representations(&actual, ctx.facts, ctx.representations);
    let mut element = owned.clone();
    element.java_ty = element.optional_element_type().unwrap_or_else(||element.java_ty.clone());
    let header = rust_type_for_slot_with_facts_and_representations(&element, ctx.facts, ctx.representations);
    let copy = if physical == owned_type {
        function_call_projection(
            RustExpr::raw_leaf(format!("<{} as std::clone::Clone>::clone", emit::emit_type(&owned_type))),
            vec![force_shared_borrow_projection(value)],
        )
    } else if matches!(&physical, RustType::Ref { inner, .. } if inner.as_ref() == &owned_type) {
        function_call_projection(
            RustExpr::raw_leaf(format!("<{} as std::clone::Clone>::clone", emit::emit_type(&owned_type))),
            vec![value],
        )
    } else if owned.optional_element_type().is_some()
        && matches!(&physical, RustType::Option(inner)
            if matches!(inner.as_ref(), RustType::Ref { inner, .. } if inner.as_ref() == &header))
    {
        // Option<&Header> is a nullable header loan, not Option<Header>.
        // Borrow the shell once, then clone the actual contained owner. The
        // double dereference also safely reborrows an admitted &mut Header.
        let name = env.fresh_local_name("__java_builtin_header_loan");
        let loan = RustExpr::Unary { op: "&".into(), expr: Box::new(RustExpr::Unary {
            op: "*".into(), expr: Box::new(RustExpr::Unary {
                op: "*".into(), expr: Box::new(RustExpr::Var(name.clone())),
            }),
        }) };
        let copy = function_call_projection(
            RustExpr::raw_leaf(format!("<{} as std::clone::Clone>::clone", emit::emit_type(&header))), vec![loan]);
        receiver_method_call_projection_exact(
            receiver_method_call_projection_exact(value, "as_ref", vec![]), "map", vec![RustExpr::Closure {
                is_move: false, params: vec![RustClosureParam { pattern: name, ty: None }], return_type: None,
                body: RustClosureBody::Expr(Box::new(copy)),
            }])
    } else { return None; };
    let copy = if let Some(completion) = completion {
        RustExpr::shaped(completion, copy)
    } else {
        copy
    };
    Some((
        RustExpr::shaped_as(RustExprShape::OwnedRecovery, Some(owned.clone()), copy),
        owned,
    ))
}

#[cfg(test)]
mod cast_source_contracts {
    use super::*;
    #[test]
    fn explicit_object_string_cast_materializes_current_owned_canonical_header() {
        let mut facts = crate::stdlib::rust_stdlib_signature_facts();
        facts.java_string_identity_representation = true;
        let ctx = tests::lower_test_ctx_with_facts(facts);
        let mut env = ShapeEnv::new();
        env.insert_local_shape(
            "text",
            RustSlotShape::for_storage(crate::types::nullable_java_type(JavaType::String)),
        );
        let source = crate::parser::parse_expr("(Object)text");
        let (value, shape) = external_original_reference::materialize_string_object_cast_source(
            &source,
            &env,
            ctx,
            &ExprRefinements::default(),
        )
        .unwrap();
        assert!(crate::erased_reference_storage::canonical_header_slot(
            &shape, ctx.facts
        ));
        assert!(shape.optional_element_type().is_some());
        assert!(emit::emit_expr(&value).contains("from_java_string_with_object_equals"));
        let mut shadowed = env.clone();
        shadowed.insert_type_param_declaration("Object", None);
        assert!(
            external_original_reference::materialize_string_object_cast_source(
                &source,
                &shadowed,
                ctx,
                &ExprRefinements::default()
            )
            .is_none()
        );
        let mut replaced = ctx.facts.clone();
        replaced.external_crate_type_mapping_facts.push(
            crate::facts::ExternalCrateTypeMappingFact {
                type_name: "java.lang.String".into(),
                rust_type_name: "JavaString".into(),
                reference_identity_method: None,
                provenance: crate::facts::FactProvenance::UserOverride,
            },
        );
        let replaced = tests::lower_test_ctx_with_facts(replaced);
        assert!(
            external_original_reference::materialize_string_object_cast_source(
                &source,
                &env,
                replaced,
                &ExprRefinements::default()
            )
            .is_none()
        );
    }
}
