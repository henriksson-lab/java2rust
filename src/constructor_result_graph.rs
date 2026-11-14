//! Constructor Result ABI reachability. Selection never evaluates effects;
//! traversal visits existing immutable declarations, including real defaults.
use super::*;

#[derive(Clone, Copy)]
enum Node<'a> {
    Explicit(&'a TypeDecl, &'a ConstructorDecl),
    Implicit(&'a TypeDecl),
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum NodeKey {
    Explicit(*const TypeDecl, *const ConstructorDecl),
    Implicit(*const TypeDecl),
}

impl Node<'_> {
    fn key(self) -> NodeKey {
        match self {
            Self::Explicit(owner, ctor) => NodeKey::Explicit(owner, ctor),
            Self::Implicit(owner) => NodeKey::Implicit(owner),
        }
    }
}

fn constructors(owner: &TypeDecl) -> Vec<&ConstructorDecl> {
    owner
        .members
        .iter()
        .filter_map(|member| match member {
            Member::Constructor(ctor) => Some(ctor),
            _ => None,
        })
        .collect()
}

use crate::constructor_targets::Selection as SelectedAbi;

fn admits_implicit(owner: &TypeDecl) -> bool {
    crate::constructor_targets::admits_implicit(owner)
}
fn selected_actual_count(resolved: &ResolvedConstructor) -> usize {
    crate::constructor_targets::actual_count(resolved)
}

// Lowering and the global effect graph share this declaration-only selection.
// Local nodes retain exact AST identity for the finite reachability worklist.
fn targets_in_owner<'a>(
    owner: &'a TypeDecl,
    selected: Option<SelectedAbi<'_>>,
    actual_count: usize,
) -> Vec<Node<'a>> {
    crate::constructor_targets::targets_in_owner(owner, selected, actual_count)
        .into_iter()
        .map(|target| match target {
            crate::constructor_targets::Target::Declared(owner, ctor) => {
                Node::Explicit(owner, ctor)
            }
            crate::constructor_targets::Target::Implicit(owner) => Node::Implicit(owner),
        })
        .collect()
}

fn with_owners<'a, R>(
    ctx: LowerCtx<'a>,
    use_index: impl FnOnce(&crate::constructor_targets::OwnerIndex<'a>) -> R,
) -> R {
    if let Some(index) = ctx.constructor_owners {
        use_index(index)
    } else {
        let index = crate::constructor_targets::OwnerIndex::new(ctx.support_local_type_program);
        use_index(&index)
    }
}
fn resolved_targets<'a>(
    resolved: &ResolvedConstructor,
    actual_count: usize,
    owners: &crate::constructor_targets::OwnerIndex<'a>,
) -> Option<Vec<Node<'a>>> {
    let owner = owners.exact(&resolved.declaring_type)?;
    let targets = targets_in_owner(owner, Some(SelectedAbi::resolved(resolved)), actual_count);
    (!targets.is_empty()).then_some(targets)
}
fn superclass_targets<'a>(
    owner: &TypeDecl,
    actual_count: usize,
    owners: &crate::constructor_targets::OwnerIndex<'a>,
) -> Vec<Node<'a>> {
    owners
        .parent(owner)
        .map(|parent| targets_in_owner(parent, None, actual_count))
        .unwrap_or_default()
}
fn external_super_seed(
    owner: &TypeDecl,
    actual_count: usize,
    ctx: LowerCtx,
    owners: &crate::constructor_targets::OwnerIndex<'_>,
) -> bool {
    owners.external_parent_name(owner).is_some_and(|parent| {
        ctx.callable_analysis
            .constructor_expr_returns_result(None, parent, actual_count)
    })
}

/// This computes the OR of every reachable local true seed. Reaching an
/// already scheduled node only avoids duplicate work; it is not a false proof.
/// A cycle with a reachable throwing exit must still evaluate that exit.
fn reachable_result<'a>(
    mut pending: Vec<Node<'a>>,
    ctx: LowerCtx<'a>,
    owners: &crate::constructor_targets::OwnerIndex<'a>,
) -> bool {
    let mut visited = HashSet::new();
    while let Some(node) = pending.pop() {
        if !visited.insert(node.key()) {
            continue;
        }
        match node {
            Node::Implicit(owner) => {
                // Same admitted default constructor identity as the emitter;
                // no fabricated ConstructorDecl or source-method key.
                let key =
                    crate::usage::CallableKey::constructor_identity(owner.name.clone(), "new");
                if ctx.callable_analysis.callable_returns_result(&key)
                    || external_super_seed(owner, 0, ctx, owners)
                {
                    return true;
                }
                pending.extend(superclass_targets(owner, 0, owners));
            }
            Node::Explicit(owner, ctor) => {
                if ctx
                    .callable_analysis
                    .source_constructor_returns_result(owner, ctor)
                {
                    return true;
                }
                let first = ctor.body.as_ref().and_then(|body| body.statements.first());
                if let Some(Stmt::ConstructorInvocation {
                    kind,
                    args,
                    resolved,
                    ..
                }) = first
                {
                    if let Some(resolved) = resolved {
                        if let Some(targets) = resolved_targets(resolved, args.len(), owners) {
                            pending.extend(targets);
                            continue;
                        }
                        // Preserve already solved native/external invocation
                        // effects even when no emitted source body exists.
                        if ctx.callable_analysis.constructor_expr_returns_result(
                            Some(resolved),
                            &resolved.declaring_type,
                            args.len(),
                        ) {
                            return true;
                        }
                    }
                    match kind {
                        crate::java_ir::ConstructorInvocationKind::This => {
                            pending.extend(targets_in_owner(owner, None, args.len()))
                        }
                        crate::java_ir::ConstructorInvocationKind::Super => {
                            if external_super_seed(owner, args.len(), ctx, owners) {
                                return true;
                            }
                            pending.extend(superclass_targets(owner, args.len(), owners));
                        }
                    }
                } else {
                    // Java inserts super() for explicit bodies with no written
                    // delegation as well as for implicit constructors.
                    if external_super_seed(owner, 0, ctx, owners) {
                        return true;
                    }
                    pending.extend(superclass_targets(owner, 0, owners));
                }
            }
        }
    }
    false
}

pub(super) fn source_returns_result<'a>(
    owner: &'a TypeDecl,
    ctor: &'a ConstructorDecl,
    ctx: LowerCtx<'a>,
) -> bool {
    with_owners(ctx, |owners| {
        reachable_result(vec![Node::Explicit(owner, ctor)], ctx, owners)
    })
}

pub(super) fn resolved_returns_result(
    resolved: &ResolvedConstructor,
    ctx: LowerCtx<'_>,
) -> Option<bool> {
    with_owners(ctx, |owners| {
        let targets = resolved_targets(resolved, selected_actual_count(resolved), owners)?;
        Some(reachable_result(targets, ctx, owners))
    })
}

/// Named source constructor consumers use exactly the same selector and graph
/// as resolved consumers and declaration emission, including real defaults.
pub(super) fn named_returns_result<'a>(
    owner: &'a TypeDecl,
    name: &str,
    actual_count: usize,
    ctx: LowerCtx<'a>,
) -> Option<bool> {
    let targets = targets_in_owner(
        owner,
        Some(SelectedAbi {
            name,
            formal_count: None,
        }),
        actual_count,
    );
    (!targets.is_empty()).then(|| with_owners(ctx, |owners| reachable_result(targets, ctx, owners)))
}

#[cfg(test)]
#[path = "constructor_result_graph_tests.rs"]
mod tests;
