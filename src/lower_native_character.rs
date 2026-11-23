//! Owning native Character consumers share the finite selected provider ABI.
use super::*;

pub(super) fn lower_constructor(expr: &Expr, env: &ShapeEnv, ctx: LowerCtx) -> Option<RustExpr> {
    if !crate::call_plan::new_expression_is_plain(expr) { return None; }
    let Expr::New { ty, args, resolved, .. } = expr else { return None; };
    crate::call_plan::plan_native_character_constructor(ty, resolved.as_ref(), args, env.type_env(), ctx.facts)?;
    let actual = external_original_reference::constructor_shape(expr, env, ctx)?;
    let input = RustSlotShape::for_storage(JavaType::Primitive(PrimitiveType::Char));
    let value = lower_expr_for_slot(&args[0], env, Slot::Assignment(input), ctx);
    let value = apply_result_propagation_policy_from_ctx(value, &args[0], env, ctx);
    Some(RustExpr::shaped_as(RustExprShape::ResultPropagated, Some(actual),
        function_call_projection(RustExpr::path(["JavaBoxedCharacter", "new"]), vec![value])))
}

/// Only a selected SOURCE call may defer its Java Character checkcast behind
/// a canonical Object result. A nominal label on an arbitrary JEV is no proof.
fn receiver_shape(receiver: &Expr, env: &ShapeEnv, ctx: LowerCtx) -> Option<RustSlotShape> {
    let physical = physical_call_value_shape(receiver, env, ctx);
    if external_original_reference::native_character_header(&physical, env.type_env(), ctx) {
        return Some(physical);
    }
    let actual = physical_source_erased_result_shape(receiver, ctx)?;
    if !crate::erased_reference_storage::canonical_header_slot(&actual, ctx.facts)
        || !native_object_erasure_uses_default_backend(&actual.java_ty, ctx)
        || !crate::java_character_reference_plan::selected(actual.nominal_java_type(), env.type_env(), ctx.facts)
    { return None; }
    let recipe = external_original_reference::cast_recipe(actual.nominal_java_type(), env.type_env(), ctx)?;
    if !recipe.is_default_native_character() { return None; }
    let mut checked = crate::shape_projection::storage_shape_for_java_type(
        ctx.representations, crate::types::without_nullable(actual.nominal_java_type()).clone());
    checked.ownership = OwnershipShape::Owned;
    checked.borrow_target = crate::slot_shape::BorrowTarget::Carrier;
    if actual.optional_element_type().is_some() {
        checked.java_ty = crate::types::nullable_java_type(checked.java_ty);
    }
    external_original_reference::native_character_header(&checked, env.type_env(), ctx).then_some(checked)
}

fn materialize_receiver(receiver: &Expr, env: &ShapeEnv, ctx: LowerCtx, refinements: &ExprRefinements) -> Option<(RustExpr, RustSlotShape)> {
    let physical = physical_call_value_shape(receiver, env, ctx);
    if external_original_reference::native_character_header(&physical, env.type_env(), ctx) {
        return native_file::materialize_receiver(receiver, &physical, env, ctx, refinements);
    }
    let checked = receiver_shape(receiver, env, ctx)?;
    let value = lower_selected_erased_source_result_for_slot(receiver, env, &Slot::Assignment(checked), ctx, refinements)?;
    let produced = value.recorded_slot_shape()?.clone();
    Some((value, produced))
}

/// compareTo evaluates its reference arguments before entering the method.
/// Retain both original owners before either nullable receiver is unboxed.
fn compare_to_shape(expr: &Expr, env: &ShapeEnv, ctx: LowerCtx) -> Option<RustSlotShape> {
    let Expr::Call { receiver: Some(receiver), name, args, resolved, type_args, .. } = expr else { return None; };
    if !matches!(name.as_str(), "compareTo" | "compare_to") || args.len() != 1 || !type_args.is_empty() {
        return None;
    }
    receiver_shape(receiver, env, ctx)?;
    if !crate::java_character_reference_plan::member_backend(
            name, &[crate::java_character_reference_plan::java_type()], ctx.facts)
    { return None; }
    let right = physical_call_value_shape(&args[0], env, ctx);
    let primitive = right.java_ty == JavaType::Primitive(PrimitiveType::Char)
        && right.nominal_java_type() == &JavaType::Primitive(PrimitiveType::Char);
    if !primitive && !matches!(&args[0], Expr::Literal(Literal::Null))
        && receiver_shape(&args[0], env, ctx).is_none()
    { return None; }
    if let Some(call) = resolved {
        if !call.invocation_is_consistent() || call.kind != crate::java_ir::CallKind::Instance
            || !call.type_args.is_empty() || call.return_type != JavaType::Primitive(PrimitiveType::Int)
            || !matches!(call.declaring_type.as_str(), "Character" | "java.lang.Character")
            || call.arg_target_types.len() != 1
            || !crate::java_character_reference_plan::selected(&call.arg_target_types[0], env.type_env(), ctx.facts)
            || crate::call_plan::java_type_owner_is_parsed_source(&call.declaring_type, env.type_env(), ctx.facts)
        { return None; }
        if let Some(invocation) = call.invocation.as_deref() {
            if !matches!(invocation.declaration.java_name.as_str(), "compareTo" | "compare_to")
                || !invocation.declaration.type_params.is_empty()
                || !invocation.declaration.owner_type_params.is_empty()
                || invocation.declaration.declared_params.len() != 1
                || invocation.declaration.declared_params[0].is_varargs
                || !crate::java_character_reference_plan::selected(
                    &invocation.declaration.declared_params[0].ty, env.type_env(), ctx.facts)
            { return None; }
        }
    }
    Some(value_shape(JavaType::Primitive(PrimitiveType::Int)))
}

fn lower_compare_to(expr: &Expr, env: &ShapeEnv, ctx: LowerCtx) -> Option<(RustExpr, RustSlotShape)> {
    let actual = compare_to_shape(expr, env, ctx)?;
    let Expr::Call { receiver: Some(receiver), args, .. } = expr else { return None; };
    let (left, source) = materialize_receiver(receiver, env, ctx, &ExprRefinements::default())?;
    let argument = value_shape(crate::types::nullable_java_type(crate::java_character_reference_plan::java_type()));
    let right = if receiver_shape(&args[0], env, ctx).is_some() {
        let (value, owned) = materialize_receiver(&args[0], env, ctx, &ExprRefinements::default())?;
        if owned.optional_element_type().is_some() { value }
        else { function_call_projection(RustExpr::Var("Some".into()), vec![value]) }
    } else {
        let value = lower_expr_for_slot(&args[0], env, Slot::Argument(argument.clone()), ctx);
        apply_result_propagation_policy_from_ctx(value, &args[0], env, ctx)
    };
    let left_name = env.fresh_local_name("__java_character_compare_receiver");
    let right_name = env.fresh_local_name("__java_character_compare_argument");
    let mut statements = vec![
        ordered_assignment_let_stmt(&left_name, left),
        RustStmt::Let { mutable: false, name: right_name.clone(),
            ty: Some(rust_type_for_slot_with_facts_and_representations(&argument, ctx.facts, ctx.representations)),
            value: Some(right) },
    ];
    if source.optional_element_type().is_some() {
        statements.push(ordered_assignment_let_stmt(&left_name,
            unwrap_required_java_value(RustExpr::Var(left_name.clone()), ctx)));
    }
    // The target parameter is a nullable reference. Its dereference belongs
    // inside Character.compareTo, after the receiver's own null check.
    statements.push(ordered_assignment_let_stmt(&right_name,
        unwrap_required_java_value(RustExpr::Var(right_name.clone()), ctx)));
    let unit = |name:String| RustExpr::Cast {
        expr: Box::new(receiver_method_call_projection_exact(
            receiver_method_call_projection_exact(RustExpr::Var(name), "char_value", vec![]),
            "as_u16", vec![])),
        ty: "i32".into(),
    };
    let value = RustExpr::Block { stmts: statements, tail: Some(Box::new(RustExpr::Binary {
        op: "-".into(), left: Box::new(unit(left_name)), right: Box::new(unit(right_name)),
    })) };
    Some((RustExpr::shaped_as(RustExprShape::ResultPropagated, Some(actual.clone()), value), actual))
}

fn getter(expr: &Expr, env: &ShapeEnv, ctx: LowerCtx) -> Option<(&'static str, RustSlotShape)> {
    if let Some(shape) = compare_to_shape(expr, env, ctx) { return Some(("compare_to", shape)); }
    let Expr::Call { receiver: Some(receiver), name, args, resolved, .. } = expr else { return None; };
    if !args.is_empty() { return None; }
    let method = match name.as_str() {
        "charValue" | "char_value" => "char_value",
        "toString" | "to_string" => "to_string",
        "getClass" | "get_class" => "get_class",
        _ => return None,
    };
    receiver_shape(receiver, env, ctx)?;
    if !crate::java_character_reference_plan::member_backend(name, &[], ctx.facts) { return None; }
    if let Some(call) = resolved {
        if !call.invocation_is_consistent() || call.kind != crate::java_ir::CallKind::Instance
            || !call.arg_target_types.is_empty()
            || !(matches!(call.declaring_type.as_str(), "Character" | "java.lang.Character")
                || (method != "char_value" && matches!(call.declaring_type.as_str(), "Object" | "java.lang.Object")))
            || crate::call_plan::java_type_owner_is_parsed_source(&call.declaring_type, env.type_env(), ctx.facts)
        { return None; }
    }
    let ty = match method {
        "char_value" => JavaType::Primitive(PrimitiveType::Char),
        "to_string" => JavaType::String,
        _ => {
            let ty = JavaType::Named { name: "java.lang.Class".into(), args: vec![JavaType::Wildcard(None)] };
            crate::native_class_header::selected_in_env(&ty, env.type_env(), ctx.facts)?;
            if !source_producer_object_calls::native_provider("java.lang.Object", "getClass", &[], ctx) { return None; }
            ty
        }
    };
    Some((method, value_shape(ty)))
}

pub(super) fn getter_shape(expr: &Expr, env: &ShapeEnv, ctx: LowerCtx) -> Option<RustSlotShape> {
    getter(expr, env, ctx).map(|(_, shape)| shape)
}

pub(super) fn lower_getter(expr: &Expr, env: &ShapeEnv, ctx: LowerCtx) -> Option<(RustExpr, RustSlotShape)> {
    if let Some(produced) = lower_compare_to(expr, env, ctx) { return Some(produced); }
    let (method, actual) = getter(expr, env, ctx)?;
    let Expr::Call { receiver: Some(receiver), .. } = expr else { return None; };
    let (value, source) = materialize_receiver(receiver, env, ctx, &ExprRefinements::default())?;
    let value = if source.optional_element_type().is_some() { unwrap_required_java_value(value, ctx) } else { value };
    let result = if method == "char_value" {
        receiver_method_call_projection_exact(value, "char_value", vec![])
    } else {
        let recipe = crate::external_original_reference_provider::selected(&source.java_ty, env.type_env(), ctx.facts)?;
        let path = if method == "get_class" {
            crate::external_original_reference_runtime::class_path(recipe, ctx.facts)?
        } else {
            // All provider facets use the same owner inventory and UTF16 ABI.
            crate::external_original_reference_runtime::text_path(recipe, ctx.facts)?
        };
        function_call_projection(RustExpr::path([path]), vec![force_shared_borrow_projection(value)])
    };
    Some((RustExpr::shaped_as(RustExprShape::ResultPropagated, Some(actual.clone()), result), actual))
}

/// A primitive char result in a SOURCE SAM must box before canonical erasure.
/// The same checked shape plan owns the complete birth and destination ABI.
pub(super) fn primitive_factory(actual: &RustSlotShape, target: &RustSlotShape, ctx: LowerCtx) -> Option<String> {
    if actual.java_ty != JavaType::Primitive(PrimitiveType::Char)
        || !matches!(actual.ownership, OwnershipShape::Owned | OwnershipShape::CopyValue)
        || actual.dispatch != DispatchShape::Concrete || actual.view != ViewShape::Native
        || actual.erased_reference_storage.paths().next().is_some()
        || !actual.nested_native_allocations.is_empty() || !actual.nested_collection_views.is_empty()
        || !crate::erased_reference_storage::canonical_header_slot(target, ctx.facts)
        || !native_object_erasure_uses_default_backend(&target.java_ty, ctx)
        || java_type_is_in_scope_type_parameter(&target.java_ty, ctx)
    { return None; }
    // The SOURCE bridge owns null transport and calls this factory on the
    // non-null primitive. Its factory must return one JEV, never Some(JEV).
    let payload = if let Some(element) = target.optional_element_type() {
        optional_element_slot_shape_with_facts(target, element, ctx.facts)
    } else { target.clone() };
    let plan = crate::conversion_plan::shape_coercion_plan_with_facts(actual, &payload, ctx.facts);
    if !matches!(plan.character_reference(), Some(crate::conversion_plan::CharacterReferenceCoercion::Box { .. }))
        || !plan.unsupported_diagnostics().is_empty() { return None; }
    let converted = crate::coercion::apply_shape_coercion_plan(RustExpr::Var("__java_char_birth".into()), &plan);
    Some(format!("(|__java_char_birth: JavaCodeUnit| {})", emit::emit_expr(&converted)))
}

pub(super) fn lower_primitive_boundary(expr: &Expr, env: &ShapeEnv, slot: &Slot, ctx: LowerCtx, refinements: &ExprRefinements) -> Option<RustExpr> {
    let target = slot_target_shape(slot)?;
    let actual = physical_call_value_shape(expr, env, ctx);
    primitive_factory(&actual, target, ctx)?;
    let value = lower_expr_for_slot_with_refinements(expr, env, Slot::Assignment(actual.clone()), ctx, refinements);
    let value = apply_result_propagation_policy_from_ctx(value, expr, env, ctx);
    Some(apply_expr_to_slot_via_plan(value, actual, slot, ctx.facts))
}

#[cfg(test)]
mod contracts {
    use super::*;
    #[test]
    fn sam_char_birth_returns_one_header_before_nullable_transport() {
        let mut facts = crate::stdlib::rust_stdlib_signature_facts();
        facts.java_string_identity_representation = true;
        let ctx = tests::lower_test_ctx_with_facts(facts);
        let actual = RustSlotShape::for_storage(JavaType::Primitive(PrimitiveType::Char));
        let mut target = RustSlotShape::for_storage(crate::types::nullable_java_type(JavaType::Named { name: "java.lang.Object".into(), args: vec![] }));
        target.erased_reference_storage.require_canonical_at(&[]);
        let factory = primitive_factory(&actual, &target, ctx).unwrap();
        assert_eq!(factory.matches("JavaBoxedCharacter::value_of").count(), 1, "{factory}");
        assert!(!factory.contains("Some("), "SOURCE bridge owns the one nullable shell: {factory}");
        let mut wrong = actual.clone(); wrong.java_ty = JavaType::Primitive(PrimitiveType::Int);
        assert!(primitive_factory(&wrong, &target, ctx).is_none());
    }
}

#[cfg(test)]
#[path = "lower_native_character_compare_tests.rs"]
mod compare_contracts;
#[cfg(test)]
#[path = "lower_native_character_equals_tests.rs"]
mod equals_contracts;

#[cfg(test)]
#[path = "lower_native_character_borrow_tests.rs"]
mod borrow_contracts;

#[cfg(test)]
mod implicit_unbox_contracts {
    use super::*;
    #[test]
    fn nullable_character_assignment_borrows_owner_then_unboxes_after_null_check() {
        let output = crate::translate_source("class CharacterUnboxProbe { static char read(Character value){return value;} static char absent(){return read(null);} }");
        assert!(!output.diagnostics.has_errors(), "{:?}", output.diagnostics);
        let owner = output.rust.split_once("impl CharacterUnboxProbe {").unwrap().1;
        let body = owner.split_once("pub fn read").unwrap().1.split("\n    pub fn ").next().unwrap();
        assert!(body.contains(".char_value()"), "{body}");
        assert!(!body.contains(".copied()"), "owning Character is not a Copy primitive: {body}");
        assert!(body.contains("NullPointerException"), "{body}");
    }
}

#[cfg(test)]
#[path = "lower_native_character_identity_tests.rs"]
mod identity_contracts;

#[cfg(test)]
#[path = "lower_native_character_implicit_return_tests.rs"]
mod implicit_return_contracts;

#[cfg(test)]
#[path = "lower_native_character_optional_sam_tests.rs"]
mod optional_sam_contracts;

#[cfg(test)]
#[path = "lower_native_character_generic_result_tests.rs"]
mod generic_result_contracts;
