//! Original Arrays.sort(Object[]) over a retained Native reference array.
use super::*;

pub(super) fn lower(expr: &Expr, env: &ShapeEnv, ctx: LowerCtx) -> Option<RustExpr> {
    let Expr::Call { name, args, .. } = expr else {
        return None;
    };
    let [argument] = args.as_slice() else {
        return None;
    };
    if name != "sort" || !ctx.facts.java_string_identity_representation {
        return None;
    }
    let actual = physical_call_value_shape(argument, env, ctx);
    if actual.view != ViewShape::ReferenceArray || actual.native_allocation.sync() {
        return None;
    }
    let prepared = ctx.prepared_original_types?;
    let lexical = ctx
        .inherited_method_declaring_type
        .map(|owner| owner.name.as_str())
        .or(ctx.current_type)?;
    let owner = find_context_type_decl_by_erased_name(ctx, lexical)?;
    let context = native_charset_coders::context(expr, owner, ctx)?;
    if ![ctx.support_local_type_program, ctx.program]
        .into_iter()
        .any(|program| {
            prepared
                .constructor_body_scope(program)
                .ok()
                .flatten()
                .and_then(|scope| scope.method_selection(owner, expr).ok().flatten())
                .is_some_and(|selected| {
                    let original = selected.original_selection();
                    original.context() == &context
                        && crate::native_reference_array_sort::selected(original, ctx.facts)
                })
        })
    {
        return None;
    }

    let nullable = actual.optional_element_type().is_some();
    let value =
        lower_argument_for_explicit_slot(argument, env, Slot::Argument(actual.clone()), ctx);
    let array = if nullable {
        // The array expression is evaluated before the original sort checks
        // its length. This preserves the null boundary at that first access.
        unwrap_required_java_value(value, ctx)
    } else {
        value
    };
    let call = function_call_projection(
        RustExpr::path(["java_sort_reference_array_result"]),
        vec![force_shared_borrow_projection(array)],
    );
    let need = crate::runtime_support::RuntimeNeeds::one(
        crate::runtime_support::RuntimeNeed::NativeCheckedReferenceSort,
    );
    Some(need.preserve(apply_result_value_policy_from_ctx(call, ctx)))
}
