use super::*;
use crate::original_java_authority::{
    InvocationMode, OriginalJavaTypeSelection, OriginalSelectedTypeOrigin, ReceiverRole,
};

const NUMBER: &str = "java.lang.Number";

pub(super) fn lower(
    expression: &Expr,
    env: &ShapeEnv,
    ctx: LowerCtx<'_>,
    refinements: &ExprRefinements,
) -> Option<(RustExpr, RustSlotShape)> {
    if ctx.representations.world_plan().is_jvm()
        || !crate::native_operation_backend::default_owner(NUMBER, ctx.facts)
    {
        return None;
    }
    let (type_test, operator, operand) = match expression {
        Expr::InstanceOf {
            expr,
            ty,
            binding: None,
            ..
        } if number_spelling(ty) => (true, expression, expr.as_ref()),
        Expr::Call {
            receiver: Some(receiver),
            name,
            args,
            type_args,
            ..
        } if matches!(name.as_str(), "doubleValue" | "double_value")
            && args.is_empty()
            && type_args.is_empty() =>
        {
            let Expr::Cast { ty, expr, .. } = receiver.as_ref() else {
                return None;
            };
            if !number_spelling(ty)
                || !crate::native_operation_backend::default_member(
                    NUMBER,
                    "doubleValue",
                    0,
                    &[],
                    ctx.facts,
                )
            {
                return None;
            }
            (false, receiver.as_ref(), expr.as_ref())
        }
        _ => return None,
    };
    let actual = physical_call_value_shape(operand, env, ctx);
    if !java_type_is_in_scope_type_parameter(crate::types::without_nullable(&actual.java_ty), ctx) {
        return None;
    }
    let prepared = ctx.prepared_original_types?;
    let owner = find_context_type_decl_by_erased_name(ctx, ctx.current_type?)?;
    let observed = [ctx.support_local_type_program, ctx.program]
        .into_iter()
        .any(|program| {
            let Some(scope) = prepared.constructor_body_scope(program).ok().flatten() else {
                return false;
            };
            if !matches!(
                scope.written_type_operation_target(owner, operator),
                Some(OriginalJavaTypeSelection::Declared {
                    binary_name, module, origin: OriginalSelectedTypeOrigin::Class,
                    enclosing: None, arguments,
                }) if binary_name == NUMBER && module == "java.base" && arguments.is_empty()
            ) {
                return false;
            }
            if type_test {
                return true;
            }
            let Some(selected) = scope.method_selection(owner, expression).ok().flatten() else {
                return false;
            };
            let selection = selected.original_selection();
            selection.target_binary_owner() == NUMBER
                && selection.target_module() == "java.base"
                && selection.target_origin() == "CLASS"
                && selection.invocation_mode() == InvocationMode::Virtual
                && selection.receiver_role() == ReceiverRole::Expression
                && selection.java_name() == "doubleValue"
                && selection.declared_erasure_descriptor() == "()D"
                && selection.instantiated_descriptor() == "()D"
                && selection.invocation_result_descriptor() == "D"
                && selection.argument_descriptors().is_empty()
                && !selection.declared_varargs()
        });
    if !observed {
        return None;
    }

    let value = lower_expr_with_refinements(operand, env, ctx, refinements);
    let value = apply_result_propagation_policy_from_ctx(value, operand, env, ctx);
    let value = ctx.render_runtime_expr(&value);
    let physical =
        rust_type_for_slot_with_facts_and_representations(&actual, ctx.facts, ctx.representations);
    let borrow = match physical {
        RustType::Option(inner) if matches!(inner.as_ref(), RustType::Ref { .. }) => {
            "__java_number_operand.as_deref().map(|value| value as &dyn std::any::Any)"
        }
        _ if actual.optional_element_type().is_some() => {
            "__java_number_operand.as_ref().map(|value| value as &dyn std::any::Any)"
        }
        RustType::Ref { .. } => "Some(&**__java_number_operand as &dyn std::any::Any)",
        _ => "Some(__java_number_operand as &dyn std::any::Any)",
    };
    let helper = if type_test {
        "java_native_generic_number_instanceof"
    } else {
        "java_native_generic_number_cast"
    };
    let fragment = crate::runtime_support::RenderedFragment::combine(
        format!(
            "{{ let __java_number_operand = &({}); {helper}({borrow}) }}",
            value.text()
        ),
        &[&value],
    );
    let primitive = if type_test {
        PrimitiveType::Boolean
    } else {
        PrimitiveType::Double
    };
    let fragment = if type_test {
        fragment
    } else {
        fragment.map_text(|projection| format!(
            "(|| -> Result<f64, JavaException> {{ let number = {projection}?; \
             number.ok_or_else(|| JavaException::new(\"NullPointerException\", \"Java null receiver\".to_string()))?.double_value_result() }})()"
        ))
    };
    let result = fragment
        .requiring(crate::runtime_support::RuntimeNeed::ErasedObjectCore)
        .into_expr();
    Some((
        if type_test {
            result
        } else {
            apply_result_value_policy_from_ctx(result, ctx)
        },
        RustSlotShape::for_storage(JavaType::Primitive(primitive)),
    ))
}

fn number_spelling(ty: &JavaType) -> bool {
    matches!(ty, JavaType::Named { name, args }
        if args.is_empty() && matches!(name.as_str(), "Number" | NUMBER))
}
