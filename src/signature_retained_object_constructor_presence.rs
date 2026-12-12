//! Nullable bootstrap Object formals that a public constructor only retains.

use super::*;
use crate::original_java_authority::{
    FieldReceiverRole, OriginalJavaTypeSelection, OriginalSelectedTypeOrigin, source_declaration_sites,
};
use crate::original_string_type_binding::{MemberTypePosition, named_executable_context};

fn bootstrap_object(selection: &OriginalJavaTypeSelection) -> bool {
    matches!(selection, OriginalJavaTypeSelection::Declared {
        binary_name, module, origin: OriginalSelectedTypeOrigin::Class,
        enclosing: None, arguments,
    } if binary_name == "java.lang.Object" && module == "java.base" && arguments.is_empty())
}

fn direct_store(statement: &Stmt) -> Option<(&Expr, &Expr)> {
    let (left, right) = match statement {
        Stmt::Assign { target, value } => (target, value),
        Stmt::Expr(Expr::Binary { op: BinaryOp::Assign, left, right }) => (left.as_ref(), right.as_ref()),
        _ => return None,
    };
    (matches!(left, Expr::FieldAccess(receiver, _, _) if is_this_receiver_expr(receiver))
        && matches!(right, Expr::Var(_, _)))
        .then_some((left, right))
}

pub(super) fn seed(
    program: &Program,
    facts: &FactSet,
    prepared: Option<&PreparedOriginalTypeReplay>,
    constraints: &mut SignatureConstraintState,
) {
    if !crate::native_operation_backend::default_owner("java.lang.Object", facts) {
        return;
    }
    let Some(prepared) = prepared else { return; };
    let Ok(Some(scope)) = prepared.constructor_body_scope(program) else { return; };
    let namespace = prepared.namespace();
    let Some(types) = prepared.member_type_transport_scope(namespace) else { return; };
    let originals = source_declaration_sites(namespace);

    for site in source_declaration_sites(program) {
        let owner = site.owner();
        let Some(names) = &owner.source_names else { continue; };
        let mut original_owners = originals.iter().map(|site| site.owner())
            .filter(|candidate| candidate.source_names.as_ref() == Some(names));
        let Some(original_owner) = original_owners.next() else { continue; };
        if original_owners.next().is_some() { continue; }

        for member in &owner.members {
            let Member::Constructor(ctor) = member else { continue; };
            if !signature_member_api_boundary_policy(&ctor.modifiers).public_api() { continue; }
            let Some(context) = named_executable_context(member) else { continue; };
            let Some(body) = &ctor.body else { continue; };
            let Some(stores) = body.statements.iter().map(direct_store).collect::<Option<Vec<_>>>()
            else { continue; };
            if stores.is_empty() { continue; }
            let mut matching = original_owner.members.iter().filter(|original| {
                named_executable_context(original).as_ref() == Some(&context)
            });
            let Some(original_member @ Member::Constructor(original_ctor)) = matching.next()
            else { continue; };
            if matching.next().is_some() { continue; }

            for (ordinal, parameter) in ctor.params.iter().enumerate() {
                if parameter.is_varargs() { continue; }
                let Some(original) = original_ctor.params.get(ordinal) else { continue; };
                if original.source_name != parameter.source_name
                    || !types.member_declaration_graph(
                        original_owner, original_member, MemberTypePosition::ConstructorParameter(ordinal),
                        &original.ty,
                    ).is_some_and(bootstrap_object)
                {
                    continue;
                }

                let retained = stores.iter().any(|(target, value)| {
                    let Expr::Var(name, occurrence) = value else { return false; };
                    if (name != &parameter.name && name != &parameter.source_name)
                        || !occurrence.field_selection_site().is_some_and(|site| {
                            site.executable_context() == &context && site.original_name() == original.source_name
                        })
                    {
                        return false;
                    }
                    let Ok(Some(field)) = scope.field_selection_in_context(owner, &context, target)
                    else { return false; };
                    let selected = field.original_selection();
                    selected.target_binary_owner() == names.binary
                        && selected.target_source_owner() == names.original_declaration.as_ref()
                        && selected.target_origin() == "SOURCE_DECLARED"
                        && selected.receiver_role() == FieldReceiverRole::Value
                        && !selected.is_static()
                        && selected.can_view_as_declared_storage()
                        && bootstrap_object(selected.declared_type())
                        && selected.declared_type() == selected.use_type()
                });
                if retained {
                    add_constructor_param_constraint(
                        constraints, &ConstructorKey::source_constructor(owner, ctor), &parameter.name,
                        SignatureConstraint::RequiredStorageNullability(NullabilityState::MaybeNull),
                    );
                }
            }
        }
    }
}
