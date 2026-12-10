//! Nullable ingress through original SOURCE constructors that directly
//! forward their formals to a selected Native Throwable state operation.
use super::*;
use crate::execution_world::WorldPlan;
use crate::native_throwable_constructor_operation::{
    self, ConstructorStateRole, NativeThrowableConstructorStateSelection,
};
use crate::original_java_authority::{
    ConstructorEdgeKind, OriginalDeclarationId, OriginalExecutableContext,
};
use crate::original_string_type_binding::named_executable_context;

struct ChainForwarding {
    caller: OriginalDeclarationId,
    target: OriginalDeclarationId,
    // Source parameter index and the corresponding target slot.
    formals: Vec<(usize, usize)>,
}

pub(super) fn seed(
    program: &Program,
    support_program: &Program,
    facts: &FactSet,
    world: &WorldPlan,
    prepared: Option<&PreparedOriginalTypeReplay>,
    constraints: &mut SignatureConstraintState,
) {
    let Some(prepared) = prepared else {
        return;
    };
    if world.is_jvm() || !facts.java_string_identity_representation {
        return;
    }
    let mut keys = Vec::<(OriginalDeclarationId, ConstructorKey)>::new();
    let mut nullable = Vec::<(OriginalDeclarationId, usize)>::new();
    let mut forwarding = Vec::new();
    let programs = [
        Some(program),
        (!std::ptr::eq(program, support_program)).then_some(support_program),
    ];
    for current in programs.into_iter().flatten() {
        let Some(scope) = prepared.constructor_body_scope(current).ok().flatten() else {
            continue;
        };
        let mut owners: Vec<&TypeDecl> = current.types.iter().collect();
        while let Some(owner) = owners.pop() {
            owners.extend(owner.members.iter().filter_map(|member| match member {
                Member::Type(nested) => Some(nested),
                _ => None,
            }));
            for member in &owner.members {
                let Member::Constructor(ctor) = member else {
                    continue;
                };
                let Some(Stmt::ConstructorInvocation { kind, args, .. }) =
                    ctor.body.as_ref().and_then(|body| body.statements.first())
                else {
                    continue;
                };
                if args.is_empty() {
                    continue;
                }
                let Some(OriginalExecutableContext::NamedCallable(caller)) =
                    named_executable_context(member)
                else {
                    continue;
                };
                let kind = match kind {
                    crate::java_ir::ConstructorInvocationKind::This => ConstructorEdgeKind::This,
                    crate::java_ir::ConstructorInvocationKind::Super => ConstructorEdgeKind::Super,
                };
                let Some(selection) = scope.chain_selection(&caller, ctor, kind).ok().flatten()
                else {
                    continue;
                };
                let mappings: Vec<_> = args
                    .iter()
                    .enumerate()
                    .filter_map(|(target, argument)| {
                        forwarded_reference_parameter(ctor, &caller, argument)
                            .map(|from| (from, target))
                    })
                    .collect();
                if mappings.is_empty() {
                    continue;
                }
                let key = ConstructorKey::source_constructor(owner, ctor);
                if constraints.constructors.contains_key(&key) {
                    keys.push((caller.clone(), key));
                }
                if let Some(target) = selection.original_selection().target_source_declaration() {
                    forwarding.push(ChainForwarding {
                        caller,
                        target: target.clone(),
                        formals: mappings,
                    });
                    continue;
                }
                let NativeThrowableConstructorStateSelection::Operation(operation) =
                    native_throwable_constructor_operation::select(&selection, facts, world)
                else {
                    continue;
                };
                if matches!(
                    (operation.role(), operation.declared_descriptor()),
                    (
                        ConstructorStateRole::MessageOpenCause,
                        "(Ljava/lang/String;)V"
                    ) | (
                        ConstructorStateRole::VirtualCauseTextInitializedCause,
                        "(Ljava/lang/Throwable;)V"
                    ) | (
                        ConstructorStateRole::ExplicitMessageInitializedCause,
                        "(Ljava/lang/String;Ljava/lang/Throwable;)V"
                    )
                ) {
                    for (from, _) in mappings {
                        if !nullable.contains(&(caller.clone(), from)) {
                            nullable.push((caller.clone(), from));
                        }
                    }
                }
            }
        }
    }

    loop {
        let mut changed = false;
        for chain in &forwarding {
            for &(from, target) in &chain.formals {
                if nullable.contains(&(chain.target.clone(), target))
                    && !nullable.contains(&(chain.caller.clone(), from))
                {
                    nullable.push((chain.caller.clone(), from));
                    changed = true;
                }
            }
        }
        if !changed {
            break;
        }
    }
    for (caller, index) in nullable {
        if let Some(slot) = keys
            .iter()
            .find(|(id, _)| id == &caller)
            .and_then(|(_, key)| constraints.constructors.get_mut(key))
            .and_then(|constructor| constructor.params.get_mut(index))
        {
            push_unique_signature_constraints(
                slot,
                &[SignatureConstraint::RequiredStorageNullability(
                    NullabilityState::MaybeNull,
                )],
            );
        }
    }
}

fn forwarded_reference_parameter(
    ctor: &ConstructorDecl,
    caller: &OriginalDeclarationId,
    argument: &Expr,
) -> Option<usize> {
    let Expr::Var(current_name, origin) = argument else {
        return None;
    };
    let site = origin.field_selection_site()?;
    if site.executable_context() != &OriginalExecutableContext::NamedCallable(caller.clone()) {
        return None;
    }
    let syntax = ctor.original_type_context.as_ref()?;
    // The explicit invocation is the first statement, before any local can
    // shadow the formal. Check the original use and the current binding.
    ctor.params.iter().enumerate().find_map(|(index, param)| {
        let formal = syntax.parameter_at(ctor.span, index)?;
        (formal.declaration().original_name() == site.original_name()
            && matches!(
                crate::types::without_nullable(&param.ty),
                JavaType::String | JavaType::Named { .. } | JavaType::Array(_)
            )
            && !param.is_varargs()
            && (param.source_name == *current_name || param.name == *current_name))
            .then_some(index)
    })
}
