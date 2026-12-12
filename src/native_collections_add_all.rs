//! Original fixed-array calls to the stock Collections.addAll helper.
use crate::facts::FactSet;
use crate::java_ir::{Expr, JavaType, MethodDecl, Param, Stmt, TypeDecl};
use crate::original_java_authority::{
    ConstructorTargetOrigin, InvocationMode, PreparedOriginalMethodSelection, ReceiverRole,
};
use crate::original_string_type_binding::PreparedConstructorBodyScope;

pub(crate) const OWNER: &str = "java.util.Collections";

pub(crate) fn selected(call: &PreparedOriginalMethodSelection, facts: &FactSet) -> bool {
    call.target_binary_owner() == OWNER
        && call.target_module() == "java.base"
        && call.target_origin() == "CLASS"
        && call.java_name() == "addAll"
        && call.declared_erasure_descriptor() == "(Ljava/util/Collection;[Ljava/lang/Object;)Z"
        && call.invocation_mode() == InvocationMode::Static
        && matches!(
            call.receiver_role(),
            ReceiverRole::None | ReceiverRole::Type
        )
        && matches!(call.argument_descriptors(), [_, array] if array.starts_with('['))
        && call.declared_varargs()
        && crate::native_operation_backend::default_owner(OWNER, facts)
        && crate::native_operation_backend::default_member(OWNER, "addAll", 2, &[], facts)
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum FreshCollection {
    List,
    Set,
}

pub(crate) struct FactoryStorage<'a> {
    pub(crate) kind: FreshCollection,
    pub(crate) element: &'a str,
    pub(crate) array: &'a Param,
    pub(crate) destination: &'a crate::binding_id::BindingId,
    pub(crate) birth: &'a Expr,
    pub(crate) call: &'a Expr,
}

/// Prove that the array flows into the same allocation that the method
/// returns. A generic Collection.addAll signature alone cannot seed the
/// implementation-specific representation of a collection from the caller.
pub(crate) fn factory_storage<'a>(
    owner: &TypeDecl,
    method: &'a MethodDecl,
    scope: &PreparedConstructorBodyScope<'_>,
    facts: &FactSet,
) -> Option<FactoryStorage<'a>> {
    let [array] = method.params.as_slice() else {
        return None;
    };
    let JavaType::Array(component) = &array.ty else {
        return None;
    };
    let JavaType::Named {
        name: element,
        args,
    } = component.as_ref()
    else {
        return None;
    };
    if !array.is_varargs() || !args.is_empty() || !method.type_params.contains(element) {
        return None;
    }
    let [
        Stmt::VarDecl {
            name,
            binding: Some(destination),
            ty,
            initializer:
                Some(
                    construction @ Expr::New {
                        qualifier: None,
                        body: None,
                        args,
                        ..
                    },
                ),
            ..
        },
        Stmt::Expr(call @ Expr::Call { args: operands, .. }),
        Stmt::Return(Some(Expr::Var(returned, _))),
    ] = method.body.as_ref()?.statements.as_slice()
    else {
        return None;
    };
    let [Expr::Var(first, _), Expr::Var(second, _)] = operands.as_slice() else {
        return None;
    };
    if !args.is_empty()
        || first != name
        || returned != name
        || second != &array.name
        || name == &array.name
    {
        return None;
    }
    let call_selection = scope.method_selection(owner, call).ok().flatten()?;
    if !selected(call_selection.original_selection(), facts) {
        return None;
    }
    let constructor = scope
        .new_selection_for_type(owner, construction)
        .ok()
        .flatten()?;
    let constructor = constructor.original_selection();
    let (kind, stock, expected) = match constructor.target_binary_owner() {
        "java.util.ArrayList" => (
            FreshCollection::List,
            "java.util.ArrayList",
            "java.util.List",
        ),
        "java.util.HashSet" => (FreshCollection::Set, "java.util.HashSet", "java.util.Set"),
        _ => return None,
    };
    let shape_matches = |ty: &JavaType| {
        matches!(ty, JavaType::Named { name, args }
        if (name == expected || expected.rsplit('.').next() == Some(name.as_str()))
            && args.as_slice() == std::slice::from_ref(component.as_ref()))
    };
    if constructor.target_origin() != ConstructorTargetOrigin::Class
        || constructor.target_module() != "java.base"
        || constructor.declared_erasure_descriptor() != "()V"
        || !crate::native_operation_backend::default_owner(stock, facts)
        || !crate::native_operation_backend::default_member(stock, "new", 0, &[], facts)
        || !crate::native_operation_backend::default_owner(expected, facts)
        || !shape_matches(ty)
        || !shape_matches(&method.return_type)
    {
        return None;
    }
    Some(FactoryStorage {
        kind,
        element,
        array,
        destination,
        birth: construction,
        call,
    })
}
