//! Original-selected item-independent Collection queries.
use super::*;
use crate::original_java_authority::{
    InvocationMode, OriginalDeclarationId, OriginalExecutableContext, OriginalJavaTypeSelection,
    OriginalSelectedTypeOrigin, PreparedOriginalMethodSelection, ReceiverRole,
};
use crate::original_string_type_binding::{
    MemberTypePosition, PreparedConstructorBodyScope, named_executable_context,
};

const COLLECTION: &str = "java.util.Collection";

pub(crate) fn is_selected(call: &PreparedOriginalMethodSelection, facts: &FactSet) -> bool {
    call.target_binary_owner() == COLLECTION
        && call.target_module() == "java.base"
        && call.target_origin() == "CLASS"
        && call.target_source_declaration().is_none()
        && call.target_source_owner().is_none()
        && call.java_name() == "isEmpty"
        && call.invocation_mode() == InvocationMode::Interface
        && call.receiver_role() == ReceiverRole::Expression
        && call.declared_erasure_descriptor() == "()Z"
        && call.instantiated_descriptor() == "()Z"
        && call.invocation_result_descriptor() == "Z"
        && !call.declared_varargs()
        && crate::native_operation_backend::default_owner(COLLECTION, facts)
        && crate::native_operation_backend::default_member(COLLECTION, "isEmpty", 0, &[], facts)
}

fn argument_of_collection_bound(bound: &JavaType) -> Option<&JavaType> {
    let JavaType::Named { name, args } = bound else {
        return None;
    };
    let [argument] = args.as_slice() else {
        return None;
    };
    matches!(name.as_str(), COLLECTION | "Collection").then_some(argument)
}

fn query_uses(
    owner: &TypeDecl,
    body: &Block,
    formal: &crate::java_ir::Param,
    context: &OriginalExecutableContext,
    scope: &PreparedConstructorBodyScope<'_>,
    facts: &FactSet,
) -> (usize, bool) {
    let is_formal = |expr: &Expr| matches!(expr, Expr::Var(name, _) if name == &formal.name || name == &formal.source_name);
    let mut total = 0;
    let mut admitted = 0;
    let mut queries = 0;
    crate::semantic_analysis::walk_block_exprs(body, &mut |expr| {
        if is_formal(expr) {
            total += 1;
        }
        if let Expr::Binary {
            op: BinaryOp::Eq | BinaryOp::Ne,
            left,
            right,
        } = expr
        {
            if is_formal(left) && crate::types::is_null_reference_expression(right)
                || is_formal(right) && crate::types::is_null_reference_expression(left)
            {
                admitted += 1;
            }
        }
        let Expr::Call {
            receiver: Some(receiver),
            args,
            ..
        } = expr
        else {
            return;
        };
        if !args.is_empty() || !is_formal(receiver) {
            return;
        }
        let Some(selection) = scope.method_selection(owner, expr).ok().flatten() else {
            return;
        };
        let original = selection.original_selection();
        if original.context() == context && is_selected(original, facts) {
            admitted += 1;
            queries += 1;
        }
    });
    (queries, total == admitted)
}

fn remember_bound(
    constraints: &mut SignatureConstraintState,
    owner: &TypeDecl,
    method: &MethodDecl,
    index: usize,
    bound: JavaType,
) {
    constraints
        .method_generic_bounds
        .entry((MethodKey::source_method(owner, method), index))
        .or_insert_with(|| method_generic_bounds::MethodGenericBound {
            name: method.type_params[index].clone(),
            java_bound: bound,
            return_occurrence: true,
            constraints: vec![SignatureConstraint::RequiredView(
                ViewShape::CheckedCollectionQuery,
            )],
        });
}

pub(super) fn seed(
    program: &Program,
    facts: &FactSet,
    prepared: Option<&PreparedOriginalTypeReplay>,
    constraints: &mut SignatureConstraintState,
) {
    let Some(prepared) = prepared else {
        return;
    };
    let Ok(Some(scope)) = prepared.constructor_body_scope(program) else {
        return;
    };
    let namespace = prepared.namespace();
    let Some(types) = prepared.member_type_transport_scope(namespace) else {
        return;
    };
    let originals = crate::original_java_authority::source_declaration_sites(namespace);
    let mut wildcard_targets = Vec::<OriginalDeclarationId>::new();
    for owner in program.types.iter().flat_map(signature_constant_owner_tree) {
        let Some(original_owner) = originals.iter().map(|site| site.owner()).find(|original| {
            original.source_names.is_some() && original.source_names == owner.source_names
        }) else {
            continue;
        };
        for member in &owner.members {
            let Member::Method(method) = member else {
                continue;
            };
            let (Some(body), Some(context)) = (&method.body, named_executable_context(member))
            else {
                continue;
            };
            let Some(original_member) = original_owner
                .members
                .iter()
                .find(|candidate| named_executable_context(candidate).as_ref() == Some(&context))
            else {
                continue;
            };
            let Member::Method(original) = original_member else {
                continue;
            };
            for (position, formal) in method.params.iter().enumerate() {
                let Some(original_formal) = original.params.get(position) else {
                    continue;
                };
                if formal.source_name != original_formal.source_name || formal.is_varargs() {
                    continue;
                }
                let graph = types.member_declaration_graph(
                    original_owner,
                    original_member,
                    MemberTypePosition::MethodParameter(position),
                    &original_formal.ty,
                );
                let (queries, only_queries) =
                    query_uses(owner, body, formal, &context, &scope, facts);
                if queries == 0 {
                    continue;
                }
                match graph {
                    Some(OriginalJavaTypeSelection::Declared {
                        binary_name,
                        module,
                        origin: OriginalSelectedTypeOrigin::Class,
                        enclosing: None,
                        arguments,
                    }) if binary_name == COLLECTION
                        && module == "java.base"
                        && only_queries
                        && matches!(
                            arguments.as_slice(),
                            [OriginalJavaTypeSelection::Wildcard {
                                upper: None,
                                lower: None,
                            }]
                        ) =>
                    {
                        let key = MethodKey::source_method(owner, method);
                        for requirement in [
                            SignatureConstraint::RequiredStorageNullability(
                                NullabilityState::MaybeNull,
                            ),
                            SignatureConstraint::RequiredView(ViewShape::CheckedCollectionQuery),
                            SignatureConstraint::RequiredOwnership(OwnershipShape::SharedBorrow),
                        ] {
                            add_method_param_index_constraint(
                                constraints,
                                &key,
                                position,
                                requirement,
                            );
                        }
                    }
                    Some(OriginalJavaTypeSelection::TypeVariable { identity }) => {
                        let JavaType::Named { name, args } = &formal.ty else {
                            continue;
                        };
                        let Some(index) =
                            method.type_params.iter().position(|binder| binder == name)
                        else {
                            continue;
                        };
                        let Some(bound) =
                            method.type_param_bounds.get(index).and_then(Option::as_ref)
                        else {
                            continue;
                        };
                        let OriginalExecutableContext::NamedCallable(ref declaration) = context
                        else {
                            continue;
                        };
                        if args.is_empty()
                            && method.return_type == formal.ty
                            && identity
                                .rsplit_once(':')
                                .is_some_and(|(_, binder)| binder == name)
                            && matches!(
                                argument_of_collection_bound(bound),
                                Some(JavaType::Wildcard(None))
                            )
                        {
                            wildcard_targets.push(declaration.clone());
                            remember_bound(constraints, owner, method, index, bound.clone());
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    for owner in program.types.iter().flat_map(signature_constant_owner_tree) {
        for member in &owner.members {
            let Member::Method(method) = member else {
                continue;
            };
            let (Some(body), Some(context)) = (&method.body, named_executable_context(member))
            else {
                continue;
            };
            let [Stmt::Return(Some(call @ Expr::Call { args, .. }))] = body.statements.as_slice()
            else {
                continue;
            };
            let Some(selected) = scope.method_selection(owner, call).ok().flatten() else {
                continue;
            };
            let selection = selected.original_selection();
            if selection.context() != &context
                || selection.invocation_mode() != InvocationMode::Static
                || !selection
                    .target_source_declaration()
                    .is_some_and(|id| wildcard_targets.contains(id))
            {
                continue;
            }
            for (formal, actual) in method.params.iter().zip(args) {
                let (JavaType::Named { name, args }, Expr::Var(argument, _)) = (&formal.ty, actual)
                else {
                    continue;
                };
                let Some(index) = method.type_params.iter().position(|binder| binder == name)
                else {
                    continue;
                };
                let Some(bound) = method.type_param_bounds.get(index).and_then(Option::as_ref)
                else {
                    continue;
                };
                if args.is_empty()
                    && method.return_type == formal.ty
                    && (argument == &formal.name || argument == &formal.source_name)
                    && matches!(argument_of_collection_bound(bound), Some(JavaType::Named { name, args })
                        if args.is_empty() && method.type_params.contains(name))
                {
                    remember_bound(constraints, owner, method, index, bound.clone());
                }
            }
        }
    }
}
