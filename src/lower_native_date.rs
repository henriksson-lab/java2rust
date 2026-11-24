//! Selected actual Date births and the one audited fixed SDF parse expression.
//! Pattern and descriptor proof precede runtime construction; SOURCE/binder and
//! replacement backends do not inherit this finite native implementation.
use super::*;
fn date_type() -> JavaType {
    crate::parser::parse_hierarchy_type("java.util.Date")
}
fn native_string_descriptor(ty: &JavaType, ctx: LowerCtx) -> bool {
    crate::effective_facts::EffectiveFacts::new(ctx.facts)
        .native_jdk_string_owner(crate::types::without_nullable(ty))
        .is_some()
}
fn selected_date(ty: &JavaType, env: &ShapeEnv, ctx: LowerCtx) -> bool {
    !java_type_is_in_scope_type_parameter(ty, ctx)
        && !crate::stdlib::programs_declare_java_platform_facade_support_type(&[
            ctx.program,
            ctx.support_local_type_program,
            ctx.source_summary_type_program,
        ])
        && crate::external_original_reference_provider::selected(ty, env.type_env(), ctx.facts)
            .is_some_and(|recipe| recipe.is_default_native_date())
}
fn lexical_owner(ty: &JavaType, env: &ShapeEnv, ctx: LowerCtx) -> Option<String> {
    let JavaType::Named { name, args } = crate::types::without_nullable(ty) else {
        return None;
    };
    if !args.is_empty() || java_type_is_in_scope_type_parameter(ty, ctx) {
        return None;
    }
    let types = env.type_env();
    let first = name.split('.').next()?;
    if types.local_type_prefix_blocks(first)
        || types.is_type_parameter_name(first)
        || crate::call_plan::java_type_owner_is_parsed_source(name, types, ctx.facts)
    {
        return None;
    }
    let scope = types.scoped_type_prefix_bindings();
    if name.contains('.') && scope.is_some_and(|s| s.get(first).is_some()) {
        return None;
    }
    let scoped = scope.and_then(|s| s.get(name));
    if scoped.is_some_and(|s| s.is_none()) {
        return None;
    }
    let owner = types
        .static_type_alias(name)
        .or_else(|| scoped.flatten())
        .unwrap_or(name);
    (!crate::call_plan::java_type_owner_is_parsed_source(owner, types, ctx.facts))
        .then(|| owner.to_owned())
}
#[derive(Clone, Copy)]
pub(super) enum DateBirth {
    Clock,
    Millis,
}
pub(super) fn constructor_kind(expr: &Expr, env: &ShapeEnv, ctx: LowerCtx) -> Option<DateBirth> {
    if !crate::call_plan::new_expression_is_plain(expr) {
        return None;
    }
    let Expr::New {
        ty, args, resolved, ..
    } = expr
    else {
        return None;
    };
    if !selected_date(ty, env, ctx) {
        return None;
    }
    let kind = match args.as_slice() {
        [] => DateBirth::Clock,
        [arg]
            if matches!(
                crate::types::without_nullable(&crate::types::infer_expr_type(arg, env.type_env())),
                JavaType::Primitive(
                    PrimitiveType::Byte
                        | PrimitiveType::Short
                        | PrimitiveType::Int
                        | PrimitiveType::Long
                        | PrimitiveType::Char
                )
            ) =>
        {
            DateBirth::Millis
        }
        _ => return None,
    };
    if let Some(call) = resolved {
        if !call.invocation_is_consistent()
            || !selected_date(&call.constructed_type, env, ctx)
            || !matches!(call.declaring_type.as_str(), "Date" | "java.util.Date")
            || call.params.len() != args.len()
            || call.params.iter().any(|p| p.is_varargs)
            || call
                .params
                .first()
                .is_some_and(|p| p.ty != JavaType::Primitive(PrimitiveType::Long))
        {
            return None;
        }
    }
    Some(kind)
}
pub(super) fn lower_constructor(expr: &Expr, env: &ShapeEnv, ctx: LowerCtx) -> Option<RustExpr> {
    if let Expr::New { ty, .. } = expr {
        if lexical_owner(ty, env, ctx).is_some_and(|owner| {
            matches!(
                owner.as_str(),
                "SimpleDateFormat" | "java.text.SimpleDateFormat"
            )
        }) && formatter_family_is_current(ctx)
        {
            // The supported literal parse expression is consumed as a whole
            // before this fallback. No standalone formatter/header or arbitrary
            // pattern interpreter is supplied by that finite producer proof.
            return Some(crate::unsupported::compile_error_expr(
                "unsupported native SimpleDateFormat birth: requires the selected fixed-pattern parse expression",
            ));
        }
    }
    let kind = constructor_kind(expr, env, ctx)?;
    let Expr::New { ty, args, .. } = expr else {
        return None;
    };
    let call = match kind {
        DateBirth::Clock => {
            function_call_projection(RustExpr::path(["JavaUtilDate", "new_now"]), vec![])
        }
        DateBirth::Millis => {
            let target = RustSlotShape::for_storage(JavaType::Primitive(PrimitiveType::Long));
            let arg = lower_expr_for_slot(&args[0], env, Slot::Assignment(target), ctx);
            let arg = apply_result_propagation_policy_from_ctx(arg, &args[0], env, ctx);
            function_call_projection(RustExpr::path(["JavaUtilDate", "new"]), vec![arg])
        }
    };
    Some(RustExpr::shaped_as(
        RustExprShape::ResultPropagated,
        Some(crate::shape_projection::value_shape_for_java_type(
            ctx.representations,
            ty.clone(),
        )),
        call,
    ))
}
fn formatter_family_is_current(ctx: LowerCtx) -> bool {
    for (short, full) in [
        ("SimpleDateFormat", "java.text.SimpleDateFormat"),
        ("DateFormat", "java.text.DateFormat"),
    ] {
        let owns = |owner: &str| owner == short || owner == full;
        if ctx.facts.hierarchy_overrides.iter().any(|r| {
            owns(&r.type_name) && r.provenance != crate::facts::FactProvenance::BuiltinExternalModel
        }) || ctx
            .facts
            .external_crate_type_mapping_facts
            .iter()
            .any(|r| owns(&r.type_name))
            || ctx.facts.external_library_packs.iter().any(|r| {
                r.mode == crate::facts::ExternalLibraryMode::RustCrateMapping
                    && (owns(&r.package_prefix)
                        || full
                            .strip_prefix(r.package_prefix.as_str())
                            .is_some_and(|s| s.starts_with('.')))
            })
            || ctx.facts.facade_abi_facts.iter().any(|r| {
                owns(r.key.owner_type())
                    && r.provenance != crate::facts::FactProvenance::BuiltinExternalModel
            })
            || ctx.facts.external_api_effect_facts.iter().any(|r| {
                r.receiver_type.as_deref().is_some_and(&owns)
                    && !matches!(
                        r.provenance,
                        crate::facts::FactProvenance::BuiltinExternalModel
                            | crate::facts::FactProvenance::ConservativeFallback
                    )
            })
            || ctx.facts.external_constructor_facts.iter().any(|r| {
                owns(&r.type_name)
                    && !matches!(
                        r.provenance,
                        crate::facts::FactProvenance::BuiltinExternalModel
                            | crate::facts::FactProvenance::ConservativeFallback
                    )
            })
            || ctx.facts.type_capability_overrides.iter().any(|r| {
                owns(&r.type_name)
                    && !matches!(
                        r.provenance,
                        crate::facts::FactProvenance::BuiltinExternalModel
                            | crate::facts::FactProvenance::ConservativeFallback
                    )
            })
            || ctx
                .facts
                .external_original_reference_provider_facts
                .iter()
                .any(|r| {
                    owns(&r.type_name)
                        && r.provenance != crate::facts::FactProvenance::BuiltinExternalModel
                })
            || ctx
                .facts
                .external_api_argument_effect_facts
                .iter()
                .any(|r| {
                    r.receiver_type.as_deref().is_some_and(&owns)
                        && !matches!(
                            r.provenance,
                            crate::facts::FactProvenance::BuiltinExternalModel
                                | crate::facts::FactProvenance::ConservativeFallback
                        )
                })
            || ctx.facts.external_rust_return_type_facts.iter().any(|r| {
                r.receiver_type.as_deref().is_some_and(&owns)
                    && r.provenance != crate::facts::FactProvenance::BuiltinExternalModel
            })
            || ctx.facts.external_rust_result_facts.iter().any(|r| {
                r.receiver_type.as_deref().is_some_and(&owns)
                    && r.provenance != crate::facts::FactProvenance::BuiltinExternalModel
            })
            || ctx.facts.external_crate_api_mapping_facts.iter().any(|r| {
                owns(&r.receiver_type)
                    && r.provenance != crate::facts::FactProvenance::BuiltinExternalModel
            })
            || ctx
                .facts
                .external_constructor_argument_effect_facts
                .iter()
                .any(|r| {
                    owns(&r.type_name)
                        && r.provenance != crate::facts::FactProvenance::BuiltinExternalModel
                })
            || ctx
                .facts
                .external_constructor_rust_result_facts
                .iter()
                .any(|r| {
                    owns(&r.type_name)
                        && r.provenance != crate::facts::FactProvenance::BuiltinExternalModel
                })
            || ctx
                .facts
                .external_crate_constructor_mapping_facts
                .iter()
                .any(|r| {
                    owns(&r.type_name)
                        && r.provenance != crate::facts::FactProvenance::BuiltinExternalModel
                })
        {
            return false;
        }
    }
    true
}

fn fixed_parse(expr: &Expr, env: &ShapeEnv, ctx: LowerCtx) -> Option<RustSlotShape> {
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
    if name != "parse"
        || args.len() != 1
        || !selected_date(&date_type(), env, ctx)
        || !crate::call_plan::new_expression_is_plain(receiver)
    {
        return None;
    }
    let Expr::New {
        ty,
        args: pattern,
        resolved: birth,
        ..
    } = receiver.as_ref()
    else {
        return None;
    };
    if !matches!(
        lexical_owner(ty, env, ctx)?.as_str(),
        "SimpleDateFormat" | "java.text.SimpleDateFormat"
    ) || !matches!(pattern.as_slice(),[Expr::Literal(Literal::String(value))] if value=="EEE MMM dd HH:mm:ss zzz yyyy")
    {
        return None;
    }
    if !formatter_family_is_current(ctx) {
        return None;
    }
    if let Some(call) = birth {
        if !call.invocation_is_consistent()
            || !matches!(
                call.declaring_type.as_str(),
                "SimpleDateFormat" | "java.text.SimpleDateFormat"
            )
            || !matches!(
                lexical_owner(&call.constructed_type, env, ctx)?.as_str(),
                "SimpleDateFormat" | "java.text.SimpleDateFormat"
            )
            || crate::call_plan::java_type_owner_is_parsed_source(
                &call.declaring_type,
                env.type_env(),
                ctx.facts,
            )
            || call.params.len() != 1
            || !native_string_descriptor(&call.params[0].ty, ctx)
            || call.params[0].is_varargs
        {
            return None;
        }
    }
    if let Some(call) = resolved {
        if call.kind != crate::java_ir::CallKind::Instance
            || !call.invocation_is_consistent()
            || !matches!(
                call.declaring_type.as_str(),
                "DateFormat"
                    | "java.text.DateFormat"
                    | "SimpleDateFormat"
                    | "java.text.SimpleDateFormat"
            )
            || crate::call_plan::java_type_owner_is_parsed_source(
                &call.declaring_type,
                env.type_env(),
                ctx.facts,
            )
            || !selected_date(&call.return_type, env, ctx)
            || call.arg_target_types.len() != 1
            || !native_string_descriptor(&call.arg_target_types[0], ctx)
        {
            return None;
        }
    }
    let arg = crate::types::infer_expr_type(&args[0], env.type_env());
    if !native_string_descriptor(&arg, ctx) && !matches!(args[0], Expr::Literal(Literal::Null)) {
        return None;
    }
    // Native authority is exact, unlike general leaf-alias call discovery.
    let abi = ctx.facts.facade_abi_facts.iter().rev().find(|row| {
        matches!(
            row.key.owner_type(),
            "SimpleDateFormat" | "java.text.SimpleDateFormat"
        ) && row.key.member_name() == "parse"
            && row.key.arity() == 1
    })?;
    if abi.provenance != crate::facts::FactProvenance::BuiltinExternalModel
        || abi.key.kind() != crate::facts::CallableKind::Method
        || abi.key.staticness() != crate::facts::Staticness::Instance
        || abi.key.params() != [crate::facts::TypePattern::exact("String")]
        || abi.rust_path != "JavaSimpleDateFormat::parse_result"
        || abi.receiver != crate::facts::ReceiverAbi::BorrowedSelf
        || abi.args
            != vec![crate::facts::FacadeSlot::Optional(Box::new(
                crate::facts::FacadeSlot::Owned,
            ))]
        || abi.result != crate::facts::ResultAbi::ResultWrapped
        || abi.return_slot != crate::facts::FacadeSlot::Owned
        || abi.borrow_source.is_some()
        || abi.borrowed_return_recovery.is_some()
    {
        return None;
    }
    Some(crate::shape_projection::value_shape_for_java_type(
        ctx.representations,
        date_type(),
    ))
}
pub(super) fn parse_shape(expr: &Expr, env: &ShapeEnv, ctx: LowerCtx) -> Option<RustSlotShape> {
    fixed_parse(expr, env, ctx)
}
pub(super) fn lower_parse(
    expr: &Expr,
    env: &ShapeEnv,
    ctx: LowerCtx,
) -> Option<(RustExpr, RustSlotShape)> {
    let actual = fixed_parse(expr, env, ctx)?;
    let Expr::Call { args, .. } = expr else {
        return None;
    };
    let mut reserved = env.clone();
    let formatter = reserved.fresh_local_name("__java_fixed_date_formatter");
    reserved.insert_local_shape(
        formatter.clone(),
        RustSlotShape::for_storage(crate::parser::parse_type("SimpleDateFormat")),
    );
    let input = reserved.fresh_local_name("__java_fixed_date_input");
    let argument = lower_expr_for_slot(
        &args[0],
        env,
        Slot::Assignment(RustSlotShape::for_storage(
            crate::types::optional_java_type(JavaType::String),
        )),
        ctx,
    );
    let argument = apply_result_propagation_policy_from_ctx(argument, &args[0], env, ctx);
    let call = receiver_method_call_projection_exact(
        RustExpr::Var(formatter.clone()),
        "parse_result",
        vec![RustExpr::Var(input.clone())],
    );
    let block = RustExpr::Block {
        stmts: vec![
            ordered_assignment_let_stmt(
                &formatter,
                function_call_projection(
                    RustExpr::path(["JavaSimpleDateFormat", "new_cli_fixed"]),
                    vec![],
                ),
            ),
            ordered_assignment_let_stmt(&input, argument),
        ],
        tail: Some(Box::new(apply_result_value_policy_from_ctx(call, ctx))),
    };
    Some((
        RustExpr::shaped_as(RustExprShape::ResultPropagated, Some(actual.clone()), block),
        actual,
    ))
}

#[cfg(test)]
#[path = "lower_native_date_tests.rs"]
mod tests;

fn receiver_shape(receiver: &Expr, env: &ShapeEnv, ctx: LowerCtx) -> Option<RustSlotShape> {
    let actual = physical_call_value_shape(receiver, env, ctx);
    if selected_date(&actual.java_ty, env, ctx)
        && external_original_reference::native_builtin_header(&actual, env.type_env(), ctx)
    {
        return Some(actual);
    }
    let source = physical_source_erased_result_shape(receiver, ctx)?;
    if !crate::erased_reference_storage::canonical_header_slot(&source, ctx.facts)
        || !native_object_erasure_uses_default_backend(&source.java_ty, ctx)
        || !selected_date(source.nominal_java_type(), env, ctx)
    {
        return None;
    }
    let mut checked = crate::shape_projection::storage_shape_for_java_type(
        ctx.representations,
        crate::types::without_nullable(source.nominal_java_type()).clone(),
    );
    checked.ownership = OwnershipShape::Owned;
    checked.borrow_target = crate::slot_shape::BorrowTarget::Carrier;
    if source.optional_element_type().is_some() {
        checked.java_ty = crate::types::nullable_java_type(checked.java_ty);
    }
    external_original_reference::native_builtin_header(&checked, env.type_env(), ctx)
        .then_some(checked)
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
    let (method, ty) = match name.as_str() {
        "clone" => ("java_clone", date_type()),
        "getTime" | "get_time" => ("get_time", JavaType::Primitive(PrimitiveType::Long)),
        "hashCode" | "hash_code" => (
            "java_object_hash_code",
            JavaType::Primitive(PrimitiveType::Int),
        ),
        "toString" | "to_string" => ("to_string", JavaType::String),
        "getClass" | "get_class" => (
            "get_class",
            JavaType::Named {
                name: "java.lang.Class".into(),
                args: vec![JavaType::Wildcard(None)],
            },
        ),
        _ => return None,
    };
    if let Some(call) = resolved {
        if call.kind != crate::java_ir::CallKind::Instance
            || !call.invocation_is_consistent()
            || !call.arg_target_types.is_empty()
            || !matches!(
                call.declaring_type.as_str(),
                "Date" | "java.util.Date" | "Object" | "java.lang.Object"
            )
            || crate::call_plan::java_type_owner_is_parsed_source(
                &call.declaring_type,
                env.type_env(),
                ctx.facts,
            )
        {
            return None;
        }
    }
    receiver_shape(receiver, env, ctx)?;
    if method == "java_clone" {
        if let Some(call) = resolved {
            if !matches!(call.declaring_type.as_str(), "Date" | "java.util.Date")
                || !crate::effective_facts::EffectiveFacts::new(ctx.facts).native_erased_object_carrier(&call.return_type)
            { return None; }
        }
        for owner in ["Date", "java.util.Date"] {
            let abi = ctx.facts.facade_abi_for_external_call(owner, "clone", 0, &[])?;
            if abi.provenance != crate::facts::FactProvenance::BuiltinExternalModel
                || abi.key.staticness() != crate::facts::Staticness::Instance
                || abi.rust_path != "JavaUtilDate::java_clone"
                || abi.receiver != crate::facts::ReceiverAbi::BorrowedSelf
                || !abi.args.is_empty() || abi.return_slot != crate::facts::FacadeSlot::Owned
                || abi.result != crate::facts::ResultAbi::Plain
                || abi.borrow_source.is_some() || abi.borrowed_return_recovery.is_some()
            { return None; }
        }
    }
    if method == "get_class" {
        if !source_producer_object_calls::native_provider("java.lang.Object", "getClass", &[], ctx)
        {
            return None;
        }
        crate::native_class_header::selected_in_env(&ty, env.type_env(), ctx.facts)?;
    }
    let mut actual = crate::shape_projection::value_shape_for_java_type(ctx.representations, ty);
    if method == "java_clone" {
        actual.retain_nominal_java_type(&crate::parser::parse_hierarchy_type("java.lang.Object"));
    }
    Some((method, actual))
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
    let checked = receiver_shape(receiver, env, ctx)?;
    let physical = physical_call_value_shape(receiver, env, ctx);
    let (value, source) = if selected_date(&physical.java_ty, env, ctx)
        && external_original_reference::native_builtin_header(&physical, env.type_env(), ctx)
    {
        native_file::materialize_receiver(
            receiver,
            &physical,
            env,
            ctx,
            &ExprRefinements::default(),
        )?
    } else {
        let value = lower_selected_erased_source_result_for_slot(
            receiver,
            env,
            &Slot::Assignment(checked),
            ctx,
            &ExprRefinements::default(),
        )?;
        let source = value.recorded_slot_shape()?.clone();
        (value, source)
    };
    let value = if source.optional_element_type().is_some() {
        unwrap_required_java_value(value, ctx)
    } else {
        value
    };
    let value = if method == "get_class" {
        function_call_projection(
            RustExpr::Var("java_erased_any_class".into()),
            vec![RustExpr::Cast {
                expr: Box::new(force_shared_borrow_projection(value)),
                ty: "&dyn std::any::Any".into(),
            }],
        )
    } else {
        receiver_method_call_projection_exact(value, method, vec![])
    };
    Some((
        RustExpr::shaped_as(
            RustExprShape::ResultPropagated,
            Some(actual.clone()),
            make_java_null_expect_catchable_in_propagating_ctx(value, ctx),
        ),
        actual,
    ))
}
