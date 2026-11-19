//! Directional null-domain transfer through selected returned reference values.
use super::*;
use crate::usage::ReferenceReturnNullabilitySource;

pub(super) fn edges(
    constraints: &SignatureConstraintState,
    usage: &UsageFacts,
) -> Vec<(SignatureDependencyNode, SignatureDependencyNode)> {
    let mut edges = Vec::new();
    let mut seen = HashSet::new();
    for (usage_key, body) in usage.method_entries() {
        let Some(method) = method_key_for_usage(constraints, usage_key) else {
            continue;
        };
        if !constraints
            .methods
            .get(&method)
            .and_then(|m| m.return_java_type.as_ref())
            .is_some_and(crate::usage::returned_value_is_reference_type)
        {
            continue;
        }
        let target = SignatureDependencyNode::MethodReturn {
            method: method.clone(),
        };
        for origin in body.reference_return_nullability_sources() {
            let source = match origin {
                ReferenceReturnNullabilitySource::Binding(id) => body
                    .binding_facts_for_declaration_id(id)
                    .filter(|binding| {
                        crate::usage::returned_value_is_reference_type(binding.java_ty())
                    })
                    .and_then(|binding| {
                        method_binding_fact_dependency_node(constraints, &method, binding)
                    }),
                ReferenceReturnNullabilitySource::Field { owner, name } => {
                    field_key_for_resolved_source(constraints, owner, name)
                        .map(|field| SignatureDependencyNode::Field { field })
                }
                ReferenceReturnNullabilitySource::MethodReturn(call)
                    if call.invocation_is_consistent()
                        && crate::usage::returned_value_is_reference_type(&call.return_type) =>
                {
                    method_key_for_resolved_call(constraints, call)
                        .filter(|callee| {
                            constraints
                                .methods
                                .get(callee)
                                .and_then(|m| m.return_java_type.as_ref())
                                .is_some_and(crate::usage::returned_value_is_reference_type)
                        })
                        .map(|method| SignatureDependencyNode::MethodReturn { method })
                }
                _ => None,
            };
            if let Some(source) = source {
                let edge = (source, target.clone());
                if seen.insert(edge.clone()) {
                    edges.push(edge);
                }
            }
        }
    }
    edges
}

pub(super) fn propagate(
    constraints: &mut SignatureConstraintState,
    usage: &UsageFacts,
    scope: Option<SignatureMutationScope<'_>>,
) -> bool {
    let pending = edges(constraints, usage)
        .into_iter()
        .filter_map(|(source, target)| {
            constraints_require_nullable_storage(
                collection_storage_node_constraints(constraints, &source).unwrap_or_default(),
            )
            .then_some(target)
        })
        .collect::<Vec<_>>();
    let mut changed = false;
    for target in pending {
        changed |= add_collection_storage_constraint_scoped(
            constraints,
            &target,
            SignatureConstraint::RequiredStorageNullability(NullabilityState::MaybeNull),
            scope,
        );
    }
    changed
}

#[cfg(test)]
#[path = "signature_reference_return_nullability_tests.rs"]
mod tests;
