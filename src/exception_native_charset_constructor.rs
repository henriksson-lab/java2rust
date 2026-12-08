//! Completion effects of the actual owned Charset superclass constructor.
//! This does not grant base construction, access, initialization or dispatch.
use super::*;
use crate::original_java_authority::ConstructorEdgeKind;
use crate::original_string_type_binding::PreparedOriginalTypeReplay;

pub(super) fn callables(
    program: &Program,
    facts: &FactSet,
    representations: Option<&crate::representation::RepresentationPlan>,
    prepared: Option<&PreparedOriginalTypeReplay>,
) -> Vec<CallableKey> {
    let (Some(representations), Some(prepared)) = (representations, prepared) else {
        return Vec::new();
    };
    let Ok(Some(scope)) = prepared.constructor_body_scope(program) else {
        return Vec::new();
    };
    let mut owners = Vec::new();
    for owner in &program.types {
        collect_type_decls(owner, &mut owners);
    }
    let coder_owners = owners.iter().filter_map(|owner|
        facts.native_charset_base_layouts.lookup_coder(owner, facts)
            .map(|witness| witness.original_owner().clone())
    ).collect::<Vec<_>>();
    let mut result = Vec::new();
    for owner in owners {
        let coder_birth = |expr: &Expr, _: &()| {
            if coder_owners.is_empty() {
                return false;
            }
            let mut found = false;
            crate::semantic_analysis::walk_expr_outside_lambdas(expr, &mut |node| {
                if found || !matches!(node, Expr::New { body: None, .. }) {
                    return;
                }
                found = scope.new_selection_for_type(owner, node).ok().flatten().is_some_and(|edge| {
                    edge.original_selection().target_source_owner()
                        .is_some_and(|target| coder_owners.contains(target))
                });
            });
            found
        };
        let effect = ExpressionEffect {
            expression: &coder_birth,
            handles: &|catches| catches_intrinsic_exception(catches, "Throwable"),
            learn: None,
        };
        for member in &owner.members {
            let constructor = match member {
                Member::Method(method) | Member::InstanceInitializer(
                    crate::java_ir::InstanceInitializerDecl { frame: method, .. }
                ) => {
                    if method.body.as_ref().is_some_and(|body| {
                        block_has_unhandled_expression_effect(body, &(), &effect)
                    }) {
                        result.push(CallableKey::source_method_for_type(owner, method));
                    }
                    continue;
                }
                Member::Field(field) => {
                    if field.initializer.as_ref().is_some_and(|expr| coder_birth(expr, &())) {
                        result.push(CallableKey::FieldInitializer {
                            type_name: crate::java_signature::JavaOwnerKey::source_type(owner),
                            field_name: field.name.clone(),
                        });
                    }
                    continue;
                }
                Member::Constructor(constructor) => constructor,
                _ => continue,
            };
            if constructor.body.as_ref().is_some_and(|body| {
                block_has_unhandled_expression_effect(body, &(), &effect)
            }) {
                result.push(CallableKey::source_constructor_for_type(owner, constructor));
                continue;
            }
            let Some(caller) = constructor.original_type_context.as_ref().and_then(|index| {
                index.named_declaration_at(constructor.span, "constructor_declaration")
            }) else { continue; };
            let Ok(Some(current)) = scope.chain_selection(
                caller, constructor, ConstructorEdgeKind::Super,
            ) else { continue; };
            let charset_effect = crate::native_charset_constructor_effect::select(
                &current, facts, representations.world_plan(),
            );
            let coder_effect = crate::native_charset_constructor_effect::select_coder(
                &current, facts, representations.world_plan(),
            );
            if charset_effect.is_some_and(|effect| !effect.thrown().is_empty())
                || coder_effect.is_some()
            {
                // super(...) executes before the subclass body. A try/catch
                // inside that body cannot handle its validation failures.
                // Existing callgraph propagation carries this Result ABI
                // through SOURCE super/this chains and new/callers. It may
                // conservatively retain Result on callers that catch all
                // validation exceptions; no exact typed discharge is claimed.
                result.push(CallableKey::source_constructor_for_type(owner, constructor));
            }
        }
    }
    result
}

#[cfg(test)]
#[path = "exception_native_charset_constructor_tests.rs"]
mod tests;
