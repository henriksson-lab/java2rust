//! Checked operations on an authenticated source class's stock ArrayList base.
use super::*;
use crate::native_array_list_parent_layout::Operation;

pub(super) fn query_impl(owner: &TypeDecl, ctx: LowerCtx<'_>) -> Option<String> {
    ctx.facts
        .native_array_list_parent_layouts
        .lookup(owner, ctx.facts)?;
    let placement = source_shared_storage_placement(&owner.name, ctx);
    if !placement.shared() || !placement.interior_mutable() || placement.sync() {
        return None;
    }
    let owner_name = crate::java_naming::rust_name_for_java_named_type(&owner.name);
    let reference = format!("std::rc::Rc<std::cell::RefCell<{owner_name}>>");
    let source_override = owner.members.iter().find_map(|member| {
        let Member::Method(method) = member else {
            return None;
        };
        (matches!(method.name.as_str(), "isEmpty" | "is_empty")
            && method.params.is_empty()
            && method.return_type == JavaType::Primitive(PrimitiveType::Boolean)
            && !method.modifiers.contains(&Modifier::Static))
        .then_some(method)
    });
    let operation = source_override.map_or_else(
        || "Ok(self.borrow().__java_super.is_empty())".to_owned(),
        |method| {
            let name = crate::java_signature::source_method_rust_name(method);
            let call = format!("{owner_name}::{name}_with_outer(self.clone())");
            if source_method_identity_returns_result_with_exception_plan(&owner.name, &name, ctx) {
                call
            } else {
                format!("Ok({call})")
            }
        },
    );
    Some(format!(
        r#"
impl JavaCheckedCollectionQuery for {reference} {{
    fn java_is_empty_result(&self) -> Result<bool, JavaException> {{ {operation} }}
}}
impl JavaCheckedCollection for {reference} {{
    type Item = Option<JavaString>;
}}
"#
    ))
}

fn selected_operation(expr: &Expr, ctx: LowerCtx<'_>) -> Option<Operation> {
    let Expr::Call { name, .. } = expr else {
        return None;
    };
    if !matches!(name.as_str(), "isEmpty" | "is_empty" | "add" | "get" | "clear") {
        return None;
    }
    let prepared = ctx.prepared_original_types?;
    let caller = find_context_type_decl_by_erased_name(ctx, ctx.current_type?)?;
    let scope = prepared
        .constructor_body_scope(ctx.support_local_type_program)
        .ok()
        .flatten()?;
    ctx.facts
        .native_array_list_parent_layouts
        .stock_operation(caller, expr, &scope, prepared, ctx.facts)
        .map(|(_, operation)| operation)
}

pub(super) fn result_shape(expr: &Expr, ctx: LowerCtx<'_>) -> Option<RustSlotShape> {
    let ty = match selected_operation(expr, ctx)? {
        Operation::SuperIsEmpty | Operation::IsEmpty | Operation::Add => {
            JavaType::Primitive(PrimitiveType::Boolean)
        }
        Operation::Get => crate::types::nullable_java_type(JavaType::String),
        Operation::Clear => JavaType::Void,
    };
    Some(value_shape(ty))
}

pub(super) fn lower(
    expr: &Expr,
    env: &ShapeEnv,
    ctx: LowerCtx<'_>,
    refinements: &ExprRefinements,
) -> Option<(RustExpr, RustSlotShape)> {
    let Expr::Call { receiver, args, .. } = expr else { return None; };
    let operation = selected_operation(expr, ctx)?;
    let caller = find_context_type_decl_by_erased_name(ctx, ctx.current_type?)?;
    let nullable_string = crate::types::nullable_java_type(JavaType::String);
    let boolean = JavaType::Primitive(PrimitiveType::Boolean);
    let (endpoint, result_type, checked, expected_argument) = match operation {
        Operation::SuperIsEmpty | Operation::IsEmpty => ("is_empty", boolean, false, None),
        Operation::Add => ("add_result", boolean, true, Some(nullable_string.clone())),
        Operation::Get => (
            "get_result",
            nullable_string,
            true,
            Some(JavaType::Primitive(PrimitiveType::Int)),
        ),
        Operation::Clear => ("clear_result", JavaType::Void, true, None),
    };
    let mut statements = Vec::new();
    let mut receiver_is_nullable = false;
    let handle = match receiver.as_deref() {
        None | Some(Expr::This | Expr::Super) => {
            if let Some(name) = ctx.current_self_handle {
                let placement = source_shared_storage_placement(&caller.name, ctx);
                if placement.sync() {
                    return None;
                }
                let handle = RustExpr::Var(name.to_string());
                if placement.interior_mutable() {
                    receiver_method_call_projection_exact(handle, "borrow", vec![])
                } else {
                    handle
                }
            } else {
                this_expr()
            }
        }
        Some(source @ Expr::Var(_, _)) => {
            let actual = physical_call_value_shape(source, env, ctx);
            let java_type = crate::types::without_nullable(&actual.java_ty);
            let owner =
                find_context_type_decl_by_erased_name(ctx, concrete_java_type_name(java_type)?)?;
            let placement = source_shared_storage_placement(&owner.name, ctx);
            if !placement.shared() || placement.sync() || !placement.interior_mutable() {
                return None;
            }
            receiver_is_nullable = actual.optional_element_type().is_some();
            let value = lower_expr_with_refinements(source, env, ctx, refinements);
            let name = env.fresh_local_name("__java_array_list_source");
            statements.push(ordered_assignment_let_stmt(
                &name,
                apply_clone_projection(value),
            ));
            RustExpr::Var(name)
        }
        _ => return None,
    };
    // Java evaluates a call's argument before checking its receiver for null.
    let arguments = if let (Some(expected), [argument]) = (expected_argument, args.as_slice()) {
        let local = env.fresh_local_name("__java_array_list_arg");
        let value = lower_expr_for_slot_with_refinements(
            argument,
            env,
            Slot::Argument(value_shape(expected)),
            ctx,
            refinements,
        );
        statements.push(ordered_assignment_let_stmt(&local, value));
        vec![RustExpr::Var(local)]
    } else {
        Vec::new()
    };
    let payload = if matches!(receiver.as_deref(), Some(Expr::Var(..))) {
        let handle = if receiver_is_nullable {
            unwrap_required_java_value(handle, ctx)
        } else {
            handle
        };
        receiver_method_call_projection_exact(handle, "borrow", vec![])
    } else {
        handle
    };
    let base = env.fresh_local_name("__java_array_list_base");
    statements.push(ordered_assignment_let_stmt(
        &base,
        apply_clone_projection(field_projection(payload, "__java_super")),
    ));
    let call = receiver_method_call_projection_exact(RustExpr::Var(base), endpoint, arguments);
    let value = if checked {
        apply_result_value_policy_from_ctx(call, ctx)
    } else {
        call
    };
    Some((
        RustExpr::Block {
            stmts: statements,
            tail: Some(Box::new(value)),
        },
        value_shape(result_type),
    ))
}
