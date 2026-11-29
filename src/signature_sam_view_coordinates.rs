//! Invocation coordinates of selected SAM views are not fields of their owner.
//! Relations below are analysis transfers, never executable adapter authority.
use super::*;
use crate::source_generic_allocations::{GenericAllocationEdge, GenericAllocationSlot};

#[derive(Clone, Debug)]
struct Role {
    node: SignatureDependencyNode,
    path: Vec<usize>,
    value: JavaType,
}
#[derive(Clone, Debug)]
struct View {
    native: JavaType,
    roles: Vec<Role>, // inputs in declaration order, then result
}
#[derive(Clone, Debug, Default)]
pub(super) struct Catalog {
    pub(super) edges: Vec<GenericAllocationEdge>,
    source_result_endpoints: HashSet<SignatureDependencyNode>,
    redirected:
        HashMap<(SignatureDependencyNode, SignatureDependencyNode), Vec<GenericAllocationEdge>>,
}

fn native_type(ty: &JavaType, scope: &[String], facts: &FactSet) -> Option<JavaType> {
    let ty = crate::types::without_nullable(ty);
    let JavaType::Named { name, args } = ty else {
        return None;
    };
    if scope
        .iter()
        .any(|binder| binder == name || binder == name.split('.').next().unwrap_or(name))
    {
        return None;
    }
    let effective = EffectiveFacts::new(facts);
    let canonical = crate::stdlib::canonical_external_receiver_type_key(name);
    let key = crate::stdlib::native_functional_owner(&canonical);
    if key.contains('.') {
        return None;
    }
    let sam = effective.native_functional_carrier(ty)?;
    let qualified = if key == "Comparator" {
        "java.util.Comparator".into()
    } else if matches!(key, "Iterable" | "Runnable" | "Comparable") {
        format!("java.lang.{key}")
    } else {
        format!("java.util.function.{key}")
    };
    for owner in [name.as_str(), key, qualified.as_str()] {
        if !effective.allows_platform_hierarchy_fallback(owner)
            || crate::native_jdk_string::replacement_backend_selected(owner, &effective)
            || !crate::native_operation_backend::default_member(
                owner,
                sam.method(),
                sam.inputs().len(),
                &sam.input_types(args)?,
                facts,
            )
        {
            return None;
        }
    }
    // This first projection handles direct argument roles. Applied result
    // shells need a different value-prefix proof and remain checker-visible.
    if sam
        .inputs()
        .iter()
        .copied()
        .chain(sam.returns())
        .any(|role| !matches!(role, crate::stdlib::FunctionalTypeSource::TypeArgument(_)))
    {
        return None;
    }
    let arity = sam
        .inputs()
        .iter()
        .copied()
        .chain(sam.returns())
        .filter_map(|role| role.type_argument_index())
        .max()
        .map_or(0, |i| i + 1);
    if args.len() != arity {
        return None;
    }
    Some(JavaType::Named {
        name: key.into(),
        args: args.clone(),
    })
}
fn native_roles(slot: &GenericAllocationSlot, facts: &FactSet) -> Option<View> {
    let native = native_type(&slot.ty, &slot.scope, facts)?;
    let JavaType::Named { args, .. } = &native else {
        return None;
    };
    let sam = EffectiveFacts::new(facts).native_functional_carrier(&native)?;
    let roles = sam
        .inputs()
        .iter()
        .copied()
        .chain(sam.returns())
        .map(|role| {
            let index = role.type_argument_index()?;
            Some(Role {
                node: slot.node.clone(),
                path: vec![index],
                value: args.get(index)?.clone(),
            })
        })
        .collect::<Option<Vec<_>>>()?;
    Some(View { native, roles })
}
fn source_roles(
    slot: &GenericAllocationSlot,
    program: &Program,
    facts: &FactSet,
    reps: &RepresentationPlan,
    usage: &UsageFacts,
) -> Option<View> {
    let selected = usage.source_sam_view(&slot.ty, &slot.scope, program, facts)?;
    let JavaType::Named { name, .. } = crate::types::without_nullable(&slot.ty) else {
        return None;
    };
    if reps.current_source_owner_in_program(name, facts, program) != Some(selected.wire_owner()) {
        return None;
    }
    let call = selected.contract_call();
    let mut roles = call
        .arg_target_types
        .iter()
        .enumerate()
        .map(|(index, value)| {
            Some(Role {
                node: selected.input_node(index)?,
                path: Vec::new(),
                value: value.clone(),
            })
        })
        .collect::<Option<Vec<_>>>()?;
    if call.return_type != JavaType::Void {
        roles.push(Role {
            node: selected.result_node(),
            path: Vec::new(),
            value: call.return_type.clone(),
        });
    }
    Some(View {
        native: selected.native_type().clone(),
        roles,
    })
}
fn related(left: &JavaType, right: &JavaType) -> bool {
    let mut current = Some(left.clone());
    while let Some(ty) = current {
        if &ty == right {
            return true;
        }
        current = crate::stdlib::native_functional_parent_type(&ty);
    }
    false
}
impl Catalog {
    pub(super) fn collect(
        program: &Program,
        usage: &UsageFacts,
        facts: &FactSet,
        reps: &RepresentationPlan,
        slots: &[GenericAllocationSlot],
        state: &SignatureConstraintState,
    ) -> Self {
        // Dependency pairs come from actual binding/call/field/return flow.
        // CallArg intermediates have no structural slot, while the existing
        // reverse callee->actual edge supplies the selected endpoint pair.
        let views = slots
            .iter()
            .filter_map(|slot| {
                native_roles(slot, facts)
                    .or_else(|| source_roles(slot, program, facts, reps, usage))
                    .map(|view| (slot.node.clone(), view))
            })
            .collect::<HashMap<_, _>>();
        if !views.iter().any(|(node, view)| {
            view.roles.iter().any(|role| &role.node != node)
                || crate::stdlib::native_functional_parent_type(&view.native).is_some()
        }) {
            return Self::default();
        }
        let graph = build_signature_dependency_graph_with_facts(state, usage, facts);
        let mut out = Self::default();
        for (node, view) in &views {
            for role in &view.roles {
                if &role.node != node
                    && matches!(role.node, SignatureDependencyNode::MethodReturn { .. })
                {
                    out.source_result_endpoints.insert(role.node.clone());
                }
            }
        }
        for edge in graph.edges() {
            let (Some(left), Some(right)) = (views.get(&edge.from), views.get(&edge.to)) else {
                continue;
            };
            if !(related(&left.native, &right.native) || related(&right.native, &left.native))
                || left.roles.len() != right.roles.len()
            {
                continue;
            }
            for (a, b) in left.roles.iter().zip(&right.roles) {
                if a.value != b.value {
                    continue;
                }
                for (from_node, to_node, source, target) in
                    [(&edge.from, &edge.to, a, b), (&edge.to, &edge.from, b, a)]
                {
                    let mapping = GenericAllocationEdge {
                        source: source.node.clone(),
                        source_path: source.path.clone(),
                        source_argument: Some(source.value.clone()),
                        target: target.node.clone(),
                        target_path: target.path.clone(),
                        target_argument: Some(target.value.clone()),
                    };
                    if !out.edges.contains(&mapping) {
                        out.edges.push(mapping.clone());
                    }
                    if &source.node == from_node
                        && (&target.node != to_node || source.path != target.path)
                    {
                        let prefixes = out
                            .redirected
                            .entry((from_node.clone(), to_node.clone()))
                            .or_default();
                        if !prefixes.contains(&mapping) {
                            prefixes.push(mapping.clone());
                        }
                    }
                }
            }
        }
        out
    }
    pub(super) fn redirects(
        &self,
        source: &SignatureDependencyNode,
        target: &SignatureDependencyNode,
        requirement: &SignatureConstraint,
    ) -> bool {
        let path = match requirement {
            SignatureConstraint::RequiredNestedNativeAllocation { path, .. }
            | SignatureConstraint::NullableValueAtPath(path)
            | SignatureConstraint::RequiredCanonicalErasedHeaderAt(path) => path.clone(),
            SignatureConstraint::NullableSequenceElement => vec![0],
            SignatureConstraint::NullableSequenceElementAtDepth(depth) => vec![0; depth + 1],
            _ => return false,
        };
        self.redirected
            .get(&(source.clone(), target.clone()))
            .is_some_and(|mappings| {
                mappings.iter().any(|edge| {
                    let Some(suffix) = path.strip_prefix(edge.source_path.as_slice()) else {
                        return false;
                    };
                    if matches!(
                        requirement,
                        SignatureConstraint::RequiredNestedNativeAllocation { .. }
                    ) {
                        return crate::generic_allocation_schedule::project_allocation_requirement(
                            edge,
                            requirement,
                        )
                        .is_some();
                    }
                    edge.source_argument.as_ref().is_some_and(|ty| {
                        RustSlotShape::native_child_type_at_path(ty, suffix).is_some()
                    }) && edge.target_argument.as_ref().is_some_and(|ty| {
                        RustSlotShape::native_child_type_at_path(ty, suffix).is_some()
                    })
                })
            })
    }
    pub(super) fn pending_paths(
        &self,
        state: &SignatureConstraintState,
    ) -> Vec<(SignatureDependencyNode, SignatureConstraint)> {
        let mut out = Vec::new();
        for edge in &self.edges {
            // Native result optionality is caller ABI permission, not evidence
            // that a concrete SOURCE method produces null on a normal exit.
            for requirement in
                collection_storage_node_constraints(state, &edge.source).unwrap_or_default()
            {
                if self.source_result_endpoints.contains(&edge.target)
                    && matches!(
                        requirement,
                        SignatureConstraint::NullableValueAtPath(_)
                            | SignatureConstraint::NullableSequenceElement
                            | SignatureConstraint::NullableSequenceElementAtDepth(_)
                            | SignatureConstraint::RequiredStorageNullability(_)
                    )
                {
                    continue;
                }
                let sequence_path;
                let (path, canonical) = match requirement {
                    SignatureConstraint::NullableValueAtPath(path) => (path.as_slice(), false),
                    SignatureConstraint::RequiredCanonicalErasedHeaderAt(path) => {
                        (path.as_slice(), true)
                    }
                    SignatureConstraint::RequiredStorageNullability(
                        NullabilityState::MaybeNull | NullabilityState::DefinitelyNull,
                    ) => (&[][..], false),
                    SignatureConstraint::NullableSequenceElement => (&[0][..], false),
                    SignatureConstraint::NullableSequenceElementAtDepth(depth) => {
                        sequence_path = vec![0; depth + 1];
                        (sequence_path.as_slice(), false)
                    }
                    _ => continue,
                };
                let Some(suffix) = path.strip_prefix(edge.source_path.as_slice()) else {
                    continue;
                };
                // A projected path must address an actual value child. Native
                // allocation's more restrictive predicate is not a null test.
                if edge
                    .source_argument
                    .as_ref()
                    .is_none_or(|ty| RustSlotShape::native_child_type_at_path(ty, suffix).is_none())
                    || edge.target_argument.as_ref().is_none_or(|ty| {
                        RustSlotShape::native_child_type_at_path(ty, suffix).is_none()
                    })
                {
                    continue;
                }
                let mut path = edge.target_path.clone();
                path.extend_from_slice(suffix);
                let projected = if canonical {
                    SignatureConstraint::RequiredCanonicalErasedHeaderAt(path)
                } else if path.is_empty() {
                    SignatureConstraint::RequiredStorageNullability(NullabilityState::MaybeNull)
                } else {
                    SignatureConstraint::NullableValueAtPath(path)
                };
                out.push((edge.target.clone(), projected));
            }
        }
        out
    }
}

#[cfg(test)]
pub(super) fn has_source_view_for_test(
    slot: &GenericAllocationSlot,
    program: &Program,
    facts: &FactSet,
    reps: &RepresentationPlan,
    usage: &UsageFacts,
) -> bool {
    source_roles(slot, program, facts, reps, usage).is_some()
}
