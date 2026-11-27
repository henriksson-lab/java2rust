//! Null domains of selected returned values, independently of reference aliases.
use super::*;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ReferenceReturnNullabilitySource {
    Binding(BindingId),
    Field { owner: String, name: String },
    MethodReturn(ResolvedCall),
}

pub(crate) fn is_reference_type(ty: &JavaType) -> bool {
    match ty {
        JavaType::Named { .. } | JavaType::String | JavaType::Array(_) => true,
        JavaType::Nullable(inner) => is_reference_type(inner),
        JavaType::Intersection(bounds) => {
            !bounds.is_empty() && bounds.iter().all(is_reference_type)
        }
        _ => false,
    }
}

fn push(facts: &mut MethodUsageFacts, source: ReferenceReturnNullabilitySource) {
    if !facts.reference_return_nullability_sources.contains(&source) {
        facts.reference_return_nullability_sources.push(source);
    }
}

pub(super) fn record_sources(
    expr: &Expr,
    facts: &mut MethodUsageFacts,
    owner: &str,
    types: &TypeEnv,
    context: &UsageAnalysisContext<'_>,
) {
    match expr {
        Expr::Cast { ty, expr, .. } if is_reference_type(ty) => {
            // Reference casts preserve null; primitive unboxing/conversion does not.
            record_sources(expr, facts, owner, types, context);
        }
        Expr::Ternary {
            origin: _,
            condition,
            then_expr,
            else_expr,
        } => {
            let then_patterns = save_true_pattern_bindings(facts, condition);
            let then_guard = activate_branch_non_null_binding(facts, condition, true);
            record_sources(then_expr, facts, owner, types, context);
            restore_branch_non_null_binding(facts, then_guard);
            restore_scoped_binding_uses(facts, then_patterns);
            let else_patterns = save_false_pattern_bindings(facts, condition);
            let else_guard = activate_branch_non_null_binding(facts, condition, false);
            record_sources(else_expr, facts, owner, types, context);
            restore_branch_non_null_binding(facts, else_guard);
            restore_scoped_binding_uses(facts, else_patterns);
        }
        Expr::Switch { cases, .. } => {
            // The selector is evaluated, but it is not the returned value.
            for case in cases {
                let patterns = save_switch_expr_case_pattern_bindings(facts, case);
                record_sources(&case.value, facts, owner, types, context);
                restore_scoped_binding_uses(facts, patterns);
            }
        }
        Expr::Var(name, _) => {
            if facts
                .current_visible_binding_facts_for_name(name)
                .is_some_and(|binding| binding.binding().is_none())
            {
                // A local without declaration identity cannot borrow a same-name field.
                return;
            }
            if let Some(binding) = facts.current_visible_binding_facts_for_name(name)
                && let Some(id) = binding.binding()
                && !matches!(
                    id.kind(),
                    crate::binding_id::BindingKind::Field
                        | crate::binding_id::BindingKind::StaticField
                )
            {
                let nullable_source = if is_reference_type(binding.java_ty())
                    && !facts.active_non_null_bindings.contains(id)
                {
                    Some(id.clone())
                } else {
                    None
                };
                if let Some(id) = nullable_source {
                    push(facts, ReferenceReturnNullabilitySource::Binding(id));
                }
                return;
            }
            // Field identities come from the selected SOURCE symbol table,
            // including the actual declaring owner of inherited fields.
            if let Some((declaring, name, ty)) = context
                .source_symbols
                .as_ref()
                .and_then(|symbols| symbols.source_lexical_field_identity(owner, name))
                && is_reference_type(&ty)
            {
                push(
                    facts,
                    ReferenceReturnNullabilitySource::Field {
                        owner: declaring,
                        name,
                    },
                );
            }
        }
        Expr::FieldAccess(receiver, field, _) => {
            let receiver_ty = native_storage_expr_type(receiver, facts, owner, types, context);
            if let Some((declaring, name, ty)) = context
                .source_symbols
                .as_ref()
                .and_then(|symbols| symbols.source_field_identity_for_receiver(&receiver_ty, field))
                && is_reference_type(&ty)
            {
                // A nullable receiver is dereferenced, not itself returned.
                // Field reads retain their domain even after a separate guard.
                push(
                    facts,
                    ReferenceReturnNullabilitySource::Field {
                        owner: declaring,
                        name,
                    },
                );
            }
        }
        Expr::Call {
            resolved: Some(call),
            ..
        } if call.invocation_is_consistent() && is_reference_type(&call.return_type) => {
            // Atomic producer: neither receiver nor arguments flow to return.
            // Signature planning additionally requires the exact SOURCE callee.
            push(
                facts,
                ReferenceReturnNullabilitySource::MethodReturn(call.clone()),
            );
        }
        // No descent into primitive casts, calls' children, constructors,
        // array/index operations, lambdas or unrelated expression operands.
        _ => {}
    }
}

#[cfg(test)]
#[path = "usage_reference_return_nullability_tests.rs"]
mod tests;
