//! Native erased driving operations for the selected Closeable interface.
use super::*;

pub(super) fn lower_auto_closeable(
    expression: &Expr,
    env: &ShapeEnv,
    ctx: LowerCtx<'_>,
) -> Option<RustExpr> {
    const AUTO_CLOSEABLE: &str = "java.lang.AutoCloseable";
    let Expr::Call { receiver: Some(receiver), name, args, type_args, .. } = expression else {
        return None;
    };
    if name != "close" || !args.is_empty() || !type_args.is_empty()
        || ctx.representations.world_plan().is_jvm()
    {
        return None;
    }
    let physical = physical_call_value_shape(receiver, env, ctx);
    let JavaType::Named { name, args } = crate::types::without_nullable(&physical.java_ty) else { return None; };
    if !args.is_empty() || !matches!(name.as_str(), "AutoCloseable" | AUTO_CLOSEABLE)
        || crate::effective_facts::EffectiveFacts::new(ctx.facts)
            .native_functional_carrier(crate::types::without_nullable(&physical.java_ty)).is_none()
    {
        return None;
    }
    let prepared = ctx.prepared_original_types?;
    let owner = ctx.current_type.and_then(|name| find_context_type_decl_by_erased_name(ctx, name))?;
    if ![ctx.support_local_type_program, ctx.program].into_iter().any(|program| {
        prepared.constructor_body_scope(program).ok().flatten()
            .and_then(|scope| scope.method_selection(owner, expression).ok().flatten())
            .is_some_and(|selected| {
                let original = selected.original_selection();
                original.target_binary_owner() == AUTO_CLOSEABLE
                    && original.target_module() == "java.base" && original.target_origin() == "CLASS"
                    && selects_virtual_close(original)
            })
    }) {
        return None;
    }
    let value = lower_expr(receiver, env, ctx);
    let value = ctx.render_runtime_expr(&value);
    let lexical = source_parameter_null_diagnostic(expression, env, ctx);
    let failure = source_invocation_null_failure(expression, env, ctx, lexical.as_ref())
        .unwrap_or_else(|| RustExpr::raw_leaf("JavaException::from_constructor(\"NullPointerException\", None, None)"));
    let failure = ctx.render_runtime_expr(&failure);
    let retained = if physical.optional_element_type().is_some() {
        format!("({}).as_ref().cloned()", value.text())
    } else {
        format!("Some(({}).clone())", value.text())
    };
    let checked = crate::runtime_support::RenderedFragment::combine(format!(
        "{{ let __java_closeable = {retained}; \
          __java_closeable.ok_or_else(|| {}).and_then(|closeable| closeable.close_result()) }}",
        failure.text(),
    ), &[&value, &failure]).into_expr();
    Some(apply_result_value_policy_from_ctx(checked, ctx))
}
use crate::original_java_authority::{
    InvocationMode, OriginalJavaTypeSelection, OriginalSelectedTypeOrigin, ReceiverRole,
};

const CLOSEABLE: &str = "java.io.Closeable";

fn default_closeable(facts: &crate::facts::FactSet) -> bool {
    crate::native_operation_backend::default_owner(CLOSEABLE, facts)
        && crate::native_operation_backend::default_member(CLOSEABLE, "close", 0, &[], facts)
}

fn selects_virtual_close(
    selection: &crate::original_java_authority::PreparedOriginalMethodSelection,
) -> bool {
    selection.java_name() == "close"
        && selection.declared_erasure_descriptor() == "()V"
        && selection.argument_descriptors().is_empty()
        && selection.invocation_mode() == InvocationMode::Interface
        && selection.receiver_role() == ReceiverRole::Expression
}

fn is_bootstrap_closeable_method(
    selection: &crate::original_java_authority::PreparedOriginalMethodSelection,
) -> bool {
    selection.target_binary_owner() == CLOSEABLE
        && selection.target_origin() == "CLASS"
        && selection.target_module() == "java.base"
        && selects_virtual_close(selection)
}

pub(super) fn packet_needs_projection(ctx: LowerCtx<'_>) -> bool {
    default_closeable(ctx.facts)
        && ctx
            .prepared_original_types
            .and_then(|prepared| prepared.method_selections())
            .is_some_and(|selections| selections.contains(is_bootstrap_closeable_method))
}

fn directly_implements_closeable(ty: &TypeDecl, ctx: LowerCtx<'_>) -> bool {
    let Some(names) = ty.source_names.as_ref() else {
        return false;
    };
    let Some(prepared) = ctx.prepared_original_types else {
        return false;
    };
    let parents = ty.extends.iter().chain(&ty.implements);
    let count = parents.clone().count();
    parents.enumerate().any(|(ordinal, parent)| {
        matches!(parent.as_str(), "Closeable" | CLOSEABLE)
            && matches!(prepared.original_parent_declaration_owner(names, ordinal, count),
                Some(crate::instantiated_native_ancestry::BoundOwner::External(name))
                    if name == CLOSEABLE)
    })
}

fn target(
    ty: &JavaType,
    selection: OriginalJavaTypeSelection,
    ctx: LowerCtx<'_>,
) -> Option<String> {
    let JavaType::Named { name, args } = ty else {
        return None;
    };
    if !args.is_empty() {
        return None;
    }
    let OriginalJavaTypeSelection::Declared {
        binary_name,
        module,
        origin,
        arguments,
        ..
    } = selection
    else {
        return None;
    };
    if !arguments.is_empty() {
        return None;
    }
    if binary_name == CLOSEABLE
        && module == "java.base"
        && origin == OriginalSelectedTypeOrigin::Class
    {
        return matches!(name.as_str(), "Closeable" | CLOSEABLE).then_some(binary_name);
    }
    if origin != OriginalSelectedTypeOrigin::Source {
        return None;
    }
    let declared = find_context_type_decl_by_erased_name(ctx, name)?;
    let names = declared.source_names.as_ref()?;
    (declared.kind == TypeKind::Interface
        && names.binary == binary_name
        && directly_implements_closeable(declared, ctx))
    .then_some(binary_name)
}

pub(super) fn lower(
    expression: &Expr,
    env: &ShapeEnv,
    ctx: LowerCtx<'_>,
    refinements: &ExprRefinements,
) -> Option<(RustExpr, RustSlotShape)> {
    if ctx.representations.world_plan().is_jvm() {
        return None;
    }
    let (type_test, operator, operand, ty) = match expression {
        Expr::InstanceOf {
            expr,
            ty,
            binding: None,
            ..
        } => (true, expression, expr.as_ref(), ty),
        Expr::Call {
            receiver: Some(receiver),
            name,
            args,
            ..
        } if name == "close" && args.is_empty() => {
            let Expr::Cast { ty, expr, .. } = receiver.as_ref() else {
                return None;
            };
            (false, receiver.as_ref(), expr.as_ref(), ty)
        }
        _ => return None,
    };
    if !default_closeable(ctx.facts) {
        return None;
    }
    let actual = physical_call_value_shape(operand, env, ctx);
    if !matches!(actual.dispatch, DispatchShape::ErasedObject)
        && !matches!(operand, Expr::Literal(Literal::Null))
    {
        return None;
    }
    let prepared = ctx.prepared_original_types?;
    let owner = ctx
        .current_type
        .and_then(|name| find_context_type_decl_by_erased_name(ctx, name))?;
    let (target, call_verified) = [ctx.support_local_type_program, ctx.program]
        .into_iter()
        .find_map(|program| {
            let scope = prepared.constructor_body_scope(program).ok()??;
            let selected = target(
                ty,
                scope.written_type_operation_target(owner, operator)?,
                ctx,
            )?;
            let call_verified = if type_test {
                true
            } else {
                let original = scope.method_selection(owner, expression).ok()??;
                let selection = original.original_selection();
                if selected == CLOSEABLE {
                    is_bootstrap_closeable_method(selection)
                } else {
                    selection.target_origin() == "SOURCE_DECLARED"
                        && selection.target_binary_owner() == selected
                        && selects_virtual_close(selection)
                }
            };
            Some((selected, call_verified))
        })?;
    if !call_verified {
        return None;
    }

    let helper = if type_test {
        "java_native_closeable_instanceof"
    } else {
        "java_native_retain_closeable_result"
    };
    let value = if matches!(operand, Expr::Literal(Literal::Null)) {
        crate::runtime_support::RenderedFragment::combine(
            format!("{helper}(None, {target:?})"),
            &[],
        )
    } else {
        let value = if matches!(operand, Expr::Cast { .. }) {
            let mut slot = actual.clone();
            slot.ownership = OwnershipShape::Owned;
            lower_expr_for_slot_with_refinements(operand, env, Slot::Argument(slot), ctx, refinements)
        } else {
            lower_expr_with_refinements(operand, env, ctx, refinements)
        };
        let value = ctx.render_runtime_expr(&value);
        let borrow = if actual.optional_element_type().is_some() {
            "__java_close_operand.as_ref().map(JavaErasedObjectBorrow::java_erased_object_borrow)"
        } else {
            "Some(JavaErasedObjectBorrow::java_erased_object_borrow(__java_close_operand))"
        };
        crate::runtime_support::RenderedFragment::combine(
            format!(
                "{{ let __java_close_operand = &({}); {helper}({borrow}, {target:?}) }}",
                value.text(),
            ),
            &[&value],
        )
    };
    let value = if type_test {
        value
    } else {
        value.map_text(|projection| {
            format!(
                "(|| -> Result<(), JavaException> {{ let __java_closeable = {projection}?; __java_closeable.close_result() }})()"
            )
        })
    };
    let value = value
        .requiring(crate::runtime_support::RuntimeNeed::NativeCloseable)
        .into_expr();
    let (value, ty) = if type_test {
        (value, JavaType::Primitive(PrimitiveType::Boolean))
    } else {
        (
            apply_result_value_policy_from_ctx(value, ctx),
            JavaType::Void,
        )
    };
    Some((value, RustSlotShape::for_storage(ty)))
}

pub(super) fn runtime_support_item(items: &[RustItem], ctx: LowerCtx<'_>) -> RustItem {
    let mut arms = Vec::new();
    if let Some(prepared) = ctx.prepared_original_types
        && prepared.matches_current_declaration_census(ctx.support_local_type_program)
        && prepared.validate_owned_hierarchy_environment().is_ok()
    {
        for site in crate::original_java_authority::source_declaration_sites(ctx.program) {
            let owner = site.owner();
            if owner.kind != TypeKind::Class
                || !owner.type_params.is_empty()
                || !ctx.source_emission.contains_declaration(owner)
                || !directly_implements_closeable(owner, ctx)
            {
                continue;
            }
            let mut candidates = owner.members.iter().filter_map(|member| match member {
                Member::Method(method)
                    if method.name == "close"
                        && method.params.is_empty()
                        && method.type_params.is_empty()
                        && method.return_type == JavaType::Void
                        && method.modifiers.contains(&Modifier::Public)
                        && !method.modifiers.contains(&Modifier::Static)
                        && method.body.is_some() =>
                {
                    Some(method)
                }
                _ => None,
            });
            let Some(method) = candidates.next() else {
                continue;
            };
            if candidates.next().is_some() {
                continue;
            }
            let Some((header, endpoint, checked)) =
                native_public_method::emitted_owning_endpoint(owner, method, items, ctx)
            else {
                continue;
            };
            let call = format!("{endpoint}(std::clone::Clone::clone(&retained))");
            let call = if checked { call } else { format!("Ok({call})") };
            arms.push(format!(
                "    if let Some(value) = value.downcast_ref::<{header}>() {{ let retained = std::clone::Clone::clone(value); return Some(JavaNativeCloseable::from_checked(move || {call})); }}",
            ));
        }
    }
    let runtime = include_str!("java_native_closeable.rs");
    RustItem::Raw(format!(
        r#"
{runtime}
fn java_native_generated_closeable(value: &dyn std::any::Any) -> Option<JavaNativeCloseable> {{
    if let Some(header) = value.downcast_ref::<JavaErasedValue>() {{
        return java_native_generated_closeable(header.as_any());
    }}
    if let Some(header) = value.downcast_ref::<JavaSyncErasedReference>() {{
        return java_native_generated_closeable(header.as_any());
    }}
    if let Some(inner) = java_erased_reference_transport_inner(value) {{
        return java_native_generated_closeable(inner);
    }}
    // java2rust: additive-registry-begin native_closeable
{}
    // java2rust: additive-registry-end native_closeable
    None
}}
"#,
        arms.join("\n")
    ))
}
