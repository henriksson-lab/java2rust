//! Finite owning FIS and local InputStream consumers. An operation view is
//! not itself an original Object provider: dynamic Object operations still
//! use the selected original-owner registry.
use super::*;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind { File, Base }

fn available(ctx: LowerCtx) -> bool {
    crate::external_original_reference_runtime::native_input_stream_cast_path(ctx.facts).is_some()
        && !crate::stdlib::programs_declare_java_platform_facade_support_type(&[
            ctx.program, ctx.support_local_type_program, ctx.source_summary_type_program,
        ])
}

fn selected_kind(ty: &JavaType, env: &ShapeEnv, ctx: LowerCtx) -> Option<Kind> {
    let JavaType::Named { name, args } = crate::types::without_nullable(ty) else { return None; };
    if !args.is_empty() || !matches!(name.as_str(), "InputStream" | "FileInputStream" | "java.io.FileInputStream")
        || java_type_is_in_scope_type_parameter(ty, ctx) || !available(ctx) { return None; }
    if crate::native_stream_reference_plan::selected_base(ty, env.type_env(), ctx.facts) {
        return Some(Kind::Base);
    }
    crate::external_original_reference_provider::selected(ty, env.type_env(), ctx.facts)
        .filter(|recipe| recipe.is_default_native_file_input_stream()).map(|_| Kind::File)
}

/// Exact storage proof of the local native operation-view carrier, including
/// whole/header loans. This grants cloning its state, not Object metadata.
pub(super) fn physical_base_header(actual: &RustSlotShape, env: &ShapeEnv, ctx: LowerCtx) -> bool {
    if actual.view != ViewShape::Native || actual.dispatch != DispatchShape::Concrete
        || actual.native_allocation.sync() || !actual.nested_native_allocations.is_empty()
        || !actual.nested_collection_views.is_empty() || actual.erased_reference_storage.has_nested()
        || actual.nominal_java_ty.as_ref().is_some_and(|ty| java_type_is_in_scope_type_parameter(ty, ctx))
        || !matches!(actual.ownership, OwnershipShape::Owned | OwnershipShape::SharedBorrow | OwnershipShape::MutableBorrow)
        || selected_kind(&actual.java_ty, env, ctx) != Some(Kind::Base)
    { return false; }
    let mut owned = actual.clone(); owned.ownership = OwnershipShape::Owned;
    owned.borrow_target = crate::slot_shape::BorrowTarget::Carrier;
    let rust = rust_type_for_slot_with_facts_and_representations(&owned, ctx.facts, ctx.representations);
    let header = RustType::Named("InputStream".into());
    let expected = if actual.optional_element_type().is_some() { RustType::Option(Box::new(header.clone())) } else { header.clone() };
    if rust != expected { return false; }
    let physical = rust_type_for_slot_with_facts_and_representations(actual, ctx.facts, ctx.representations);
    physical == expected
        || matches!(&physical, RustType::Ref { inner, .. } if inner.as_ref() == &expected)
        || actual.optional_element_type().is_some()
            && matches!(&physical, RustType::Option(inner) if matches!(inner.as_ref(), RustType::Ref { inner, .. } if inner.as_ref() == &header))
}

fn direct_kind(actual: &RustSlotShape, env: &ShapeEnv, ctx: LowerCtx) -> Option<Kind> {
    if physical_base_header(actual, env, ctx) { return Some(Kind::Base); }
    if selected_kind(&actual.java_ty, env, ctx) == Some(Kind::File)
        && external_original_reference::native_builtin_header(actual, env.type_env(), ctx)
    { return Some(Kind::File); }
    None
}

fn receiver_shape(receiver: &Expr, env: &ShapeEnv, ctx: LowerCtx) -> Option<(Kind, RustSlotShape)> {
    let physical = physical_call_value_shape(receiver, env, ctx);
    if let Some(kind) = direct_kind(&physical, env, ctx) { return Some((kind, physical)); }
    let source = physical_source_erased_result_shape(receiver, ctx)?;
    if !crate::erased_reference_storage::canonical_header_slot(&source, ctx.facts)
        || !native_object_erasure_uses_default_backend(&source.java_ty, ctx)
    { return None; }
    let kind = selected_kind(source.nominal_java_type(), env, ctx)?;
    let mut checked = crate::shape_projection::storage_shape_for_java_type(
        ctx.representations, crate::types::without_nullable(source.nominal_java_type()).clone());
    checked.ownership = OwnershipShape::Owned;
    checked.borrow_target = crate::slot_shape::BorrowTarget::Carrier;
    if source.optional_element_type().is_some() { checked.java_ty = crate::types::nullable_java_type(checked.java_ty); }
    (direct_kind(&checked, env, ctx) == Some(kind)).then_some((kind, checked))
}

fn materialize(receiver: &Expr, env: &ShapeEnv, ctx: LowerCtx, refinements: &ExprRefinements)
    -> Option<(RustExpr, RustSlotShape)>
{
    let physical = physical_call_value_shape(receiver, env, ctx);
    if direct_kind(&physical, env, ctx).is_some() {
        return native_file::materialize_receiver(receiver, &physical, env, ctx, refinements);
    }
    let (_, checked) = receiver_shape(receiver, env, ctx)?;
    let value = lower_selected_erased_source_result_for_slot(receiver, env, &Slot::Assignment(checked), ctx, refinements)?;
    let actual = value.recorded_slot_shape()?.clone(); Some((value, actual))
}

fn getter(expr: &Expr, env: &ShapeEnv, ctx: LowerCtx) -> Option<(&'static str, RustSlotShape)> {
    let Expr::Call { receiver: Some(receiver), name, args, resolved, .. } = expr else { return None; };
    if !args.is_empty() { return None; }
    let (method, ty) = match name.as_str() {
        "read" | "read_0" => ("read_0", JavaType::Primitive(PrimitiveType::Int)),
        "close" => ("close", JavaType::Void),
        "getClass" | "get_class" => ("get_class", JavaType::Named { name: "java.lang.Class".into(), args: vec![JavaType::Wildcard(None)] }),
        "hashCode" | "hash_code" => ("hash_code", JavaType::Primitive(PrimitiveType::Int)),
        _ => return None,
    };
    if let Some(call) = resolved {
        if !call.invocation_is_consistent() || call.kind != crate::java_ir::CallKind::Instance
            || !call.arg_target_types.is_empty()
            || !matches!(call.declaring_type.as_str(), "FileInputStream" | "java.io.FileInputStream" | "InputStream" | "java.io.InputStream" | "Object" | "java.lang.Object" | "Closeable" | "java.io.Closeable" | "AutoCloseable" | "java.lang.AutoCloseable")
            || crate::call_plan::java_type_owner_is_parsed_source(&call.declaring_type, env.type_env(), ctx.facts)
        { return None; }
    }
    receiver_shape(receiver, env, ctx)?;
    if matches!(method, "get_class" | "hash_code")
        && !source_producer_object_calls::native_provider("java.lang.Object", if method == "get_class" { "getClass" } else { "hashCode" }, &[], ctx)
    { return None; }
    if method == "get_class" {
        crate::native_class_header::selected_in_env(&ty, env.type_env(), ctx.facts)?;
    }
    Some((method, value_shape(ty)))
}

pub(super) fn getter_shape(expr: &Expr, env: &ShapeEnv, ctx: LowerCtx) -> Option<RustSlotShape> {
    if equals_selected(expr, env, ctx) { return Some(value_shape(JavaType::Primitive(PrimitiveType::Boolean))); }
    getter(expr, env, ctx).map(|(_, shape)| shape)
}

pub(super) fn lower_getter(expr: &Expr, env: &ShapeEnv, ctx: LowerCtx) -> Option<(RustExpr, RustSlotShape)> {
    if let Some(value) = lower_equals(expr, env, ctx) { return Some(value); }
    let (method, actual) = getter(expr, env, ctx)?;
    let Expr::Call { receiver: Some(receiver), .. } = expr else { return None; };
    let (value, source) = materialize(receiver, env, ctx, &ExprRefinements::default())?;
    let value = if source.optional_element_type().is_some() { unwrap_required_java_value(value, ctx) } else { value };
    let result = if method == "get_class" || method == "hash_code" {
        let borrowed = RustExpr::Cast { expr: Box::new(force_shared_borrow_projection(value)), ty: "&dyn std::any::Any".into() };
        let call = function_call_projection(RustExpr::Var(if method == "get_class" {
            "java_erased_any_class"
        } else { "java_erased_any_hash_code_result" }.into()), vec![borrowed]);
        if method == "hash_code" { apply_result_value_policy_from_ctx(call, ctx) } else { call }
    } else {
        apply_result_value_policy_from_ctx(receiver_method_call_projection_exact(value, method, vec![]), ctx)
    };
    Some((RustExpr::shaped_as(RustExprShape::ResultPropagated, Some(actual.clone()), result), actual))
}

fn equals_selected(expr: &Expr, env: &ShapeEnv, ctx: LowerCtx) -> bool {
    let Expr::Call { receiver: Some(receiver), name, args, resolved, .. } = expr else { return false; };
    if name != "equals" || args.len() != 1 || receiver_shape(receiver, env, ctx).is_none() { return false; }
    if !source_producer_object_calls::native_provider("java.lang.Object", "equals",
        &[JavaType::Named { name: "java.lang.Object".into(), args: vec![] }], ctx) { return false; }
    resolved.as_ref().is_none_or(|call| call.invocation_is_consistent()
        && call.kind == crate::java_ir::CallKind::Instance && call.arg_target_types.len() == 1
        && matches!(call.declaring_type.as_str(), "Object" | "java.lang.Object" | "InputStream" | "java.io.InputStream" | "FileInputStream" | "java.io.FileInputStream")
        && !crate::call_plan::java_type_owner_is_parsed_source(&call.declaring_type, env.type_env(), ctx.facts))
}

fn lower_equals(expr: &Expr, env: &ShapeEnv, ctx: LowerCtx) -> Option<(RustExpr, RustSlotShape)> {
    if !equals_selected(expr, env, ctx) { return None; }
    let Expr::Call { receiver: Some(receiver), args, .. } = expr else { return None; };
    let (left, source) = materialize(receiver, env, ctx, &ExprRefinements::default())?;
    let object = RustSlotShape::for_storage(crate::types::nullable_java_type(JavaType::Named {
        name: "java.lang.Object".into(), args: vec![],
    }));
    let right = lower_expr_for_slot(&args[0], env, Slot::Argument(object), ctx);
    let right = apply_result_propagation_policy_from_ctx(right, &args[0], env, ctx);
    let left_name = env.fresh_local_name("__java_stream_equals_receiver");
    let right_name = env.fresh_local_name("__java_stream_equals_argument");
    let mut statements = vec![ordered_assignment_let_stmt(&left_name, left), ordered_assignment_let_stmt(&right_name, right)];
    let left = if source.optional_element_type().is_some() {
        unwrap_required_java_value(RustExpr::Var(left_name), ctx)
    } else { RustExpr::Var(left_name) };
    let right = receiver_method_call_projection_exact(
        receiver_method_call_projection_exact(RustExpr::Var(right_name), "as_ref", vec![]), "map",
        vec![single_untyped_closure_expr("__java_stream_equals_object", RustExpr::Cast {
            expr: Box::new(receiver_method_call_projection_exact(RustExpr::Var("__java_stream_equals_object".into()), "as_ref", vec![])),
            ty: "&dyn std::any::Any".into(),
        })],
    );
    let result = apply_result_value_policy_from_ctx(function_call_projection(
        RustExpr::Var("java_erased_any_equals_result".into()), vec![RustExpr::Cast {
            expr: Box::new(force_shared_borrow_projection(left)), ty: "&dyn std::any::Any".into(),
        }, right]), ctx);
    let actual = value_shape(JavaType::Primitive(PrimitiveType::Boolean));
    Some((RustExpr::shaped_as(RustExprShape::ResultPropagated, Some(actual.clone()), RustExpr::Block {
        stmts: std::mem::take(&mut statements), tail: Some(Box::new(result)),
    }), actual))
}

pub(super) fn lower_null_comparison(op: BinaryOp, left: &Expr, right: &Expr, env: &ShapeEnv,
    ctx: LowerCtx, refinements: &ExprRefinements) -> Option<RustExpr>
{
    if !matches!(op, BinaryOp::Eq | BinaryOp::Ne) { return None; }
    let value = if matches!(left, Expr::Literal(Literal::Null)) { right }
        else if matches!(right, Expr::Literal(Literal::Null)) { left } else { return None; };
    let actual = physical_call_value_shape(value, env, ctx);
    if !physical_base_header(&actual, env, ctx) { return None; }
    let (value, owned) = native_file::materialize_receiver(value, &actual, env, ctx, refinements)?;
    if owned.optional_element_type().is_some() {
        Some(receiver_method_call_projection_exact(value, if op == BinaryOp::Eq { "is_none" } else { "is_some" }, vec![]))
    } else {
        Some(RustExpr::Block { stmts: vec![ordered_assignment_let_stmt("__java_stream_null_read", value)],
            tail: Some(Box::new(RustExpr::Literal((op == BinaryOp::Ne).to_string()))) })
    }
}

/// Both reference casts preserve null; the later dereference owns its NPE.
pub(super) fn cast_shape(expr: &Expr, env: &ShapeEnv, ctx: LowerCtx) -> Option<RustSlotShape> {
    let Expr::Cast { ty, expr: source, .. } = expr else { return None; };
    selected_kind(ty, env, ctx)?;
    let actual = physical_call_value_shape(source, env, ctx);
    if !matches!(source.as_ref(), Expr::Literal(Literal::Null))
        && direct_kind(&actual, env, ctx).is_none()
        && !native_object_erasure_uses_default_backend(&actual.java_ty, ctx)
    { return None; }
    let mut target = crate::shape_projection::storage_shape_for_java_type(ctx.representations, ty.clone());
    target.ownership = OwnershipShape::Owned; target.borrow_target = crate::slot_shape::BorrowTarget::Carrier;
    if actual.optional_element_type().is_some() || matches!(source.as_ref(), Expr::Literal(Literal::Null)) {
        target.java_ty = crate::types::nullable_java_type(target.java_ty);
    }
    Some(target)
}

pub(super) fn lower_cast(expr: &Expr, env: &ShapeEnv, ctx: LowerCtx, refinements: &ExprRefinements)
    -> Option<(RustExpr, RustSlotShape)>
{
    let target = cast_shape(expr, env, ctx)?;
    let Expr::Cast { ty, expr: source, .. } = expr else { return None; };
    if matches!(source.as_ref(), Expr::Literal(Literal::Null)) {
        return Some((typed_none_for_java_type(ty, ctx.facts), target));
    }
    let actual = physical_call_value_shape(source, env, ctx);
    let (value, actual) = if direct_kind(&actual, env, ctx).is_some() {
        native_file::materialize_receiver(source, &actual, env, ctx, refinements)?
    } else {
        let value = lower_expr_with_refinements(source, env, ctx, refinements);
        (apply_result_propagation_policy_from_ctx(value, source, env, ctx), actual)
    };
    let cast = if selected_kind(ty, env, ctx)? == Kind::Base {
        crate::external_original_reference_runtime::native_input_stream_cast_path(ctx.facts)?.to_owned()
    } else {
        let recipe = external_original_reference::cast_recipe(ty, env.type_env(), ctx)?;
        crate::external_original_reference_runtime::checked_cast_path(recipe, ctx.facts)?
    };
    let project = |value: RustExpr, borrowed: bool| {
        let borrowed_value = if borrowed { value } else { force_shared_borrow_projection(value) };
        let argument = if direct_kind(&actual, env, ctx).is_some() {
            RustExpr::Cast { expr: Box::new(borrowed_value), ty: "&dyn std::any::Any".into() }
        } else { borrowed_value };
        function_call_projection(RustExpr::Var(cast.clone()), vec![argument])
    };
    let result = if actual.optional_element_type().is_some() {
        let projected = receiver_method_call_projection_exact(
            receiver_method_call_projection_exact(value, "as_ref", vec![]), "map",
            vec![single_untyped_closure_expr("__java_stream_cast", project(RustExpr::Var("__java_stream_cast".into()), true))],
        );
        apply_result_value_policy_from_ctx(receiver_method_call_projection_exact(projected, "transpose", vec![]), ctx)
    } else { apply_result_value_policy_from_ctx(project(value, false), ctx) };
    Some((RustExpr::shaped_as(RustExprShape::ResultPropagated, Some(target.clone()), result), target))
}

/// Negated equals reaches this boundary before the generic Rust-operator shortcut.
pub(super) fn lower_equals_for_op(op: BinaryOp, receiver: Option<&Expr>, name: &str,
    args: &[Expr], resolved: Option<&ResolvedCall>, env: &ShapeEnv, ctx: LowerCtx) -> Option<RustExpr>
{
    if !matches!(op, BinaryOp::Eq | BinaryOp::Ne) || name != "equals" || args.len()!=1 { return None; }
    let call=Expr::Call { origin: Default::default(), receiver: Some(Box::new(receiver?.clone())), name:name.into(),
        args:args.to_vec(), resolved:resolved.cloned(), type_args:vec![] };
    let (value, _)=lower_equals(&call,env,ctx)?;
    Some(if op==BinaryOp::Ne { logical_not_projection(value) } else { value })
}
