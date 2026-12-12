//! A declaration initializer which owns one retained checked HashMap.
use crate::facts::FactSet;
use crate::java_ir::{Expr, FieldDecl, JavaType, Member, Modifier, TypeDecl, TypeKind};
use crate::original_java_authority::{
    ConstructorEdgeKind, ConstructorTargetOrigin, FieldReceiverRole, InvocationMode,
    OriginalDeclarationId, OriginalExecutableContext, OriginalFieldSiteId,
    OriginalJavaTypeSelection, OriginalSelectedTypeOrigin, ReceiverRole,
};
use crate::original_string_type_binding::{
    MemberTypePosition, PreparedConstructorBodyScope, PreparedOriginalTypeReplay, TypeTransportStep,
    named_executable_context,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum CheckedHashMapFieldKind {
    Typed,
    Erased,
}

pub(crate) fn declaration_candidate(owner: &TypeDecl, field: &FieldDecl) -> bool {
    owner.kind == TypeKind::Class
        && !field.modifiers.contains(&Modifier::Static)
        && (private_final(field)
            || owner.modifiers.contains(&Modifier::Final)
                && field.modifiers.contains(&Modifier::Protected)
            || private_raw_map(field))
}

pub(crate) fn private_raw_map(field: &FieldDecl) -> bool {
    field.modifiers.contains(&Modifier::Private)
        && !field.modifiers.contains(&Modifier::Volatile)
        && matches!(&field.ty, JavaType::Named { name, args }
            if matches!(name.as_str(), "Map" | "java.util.Map") && args.is_empty())
}

fn private_final(field: &FieldDecl) -> bool {
    field.modifiers.contains(&Modifier::Private) && field.modifiers.contains(&Modifier::Final)
}

pub(crate) fn selected(
    owner: &TypeDecl,
    field: &FieldDecl,
    prepared: &PreparedOriginalTypeReplay,
    scope: &PreparedConstructorBodyScope<'_>,
    facts: &FactSet,
) -> Option<CheckedHashMapFieldKind> {
    if !declaration_candidate(owner, field)
        || !scope.contains_current_type(owner)
        || !owner.members.iter().any(|member| {
            matches!(member, Member::Field(candidate) if std::ptr::eq(candidate, field))
        })
    {
        return None;
    }

    let names = owner.source_names.as_ref()?;
    let declaration = field.original_type_use.as_ref()?.declaration();
    if !declaration.is_direct_field_of(names.original_declaration.as_ref()?) {
        return None;
    }
    let namespace = prepared.namespace();
    let declarations = crate::original_java_authority::source_declaration_sites(namespace);
    let mut peers = declarations.iter().map(|site| site.owner())
        .filter(|candidate| candidate.source_names.as_ref() == Some(names));
    let original_owner = peers.next()?;
    if peers.next().is_some() {
        return None;
    }
    let mut members = original_owner.members.iter().filter_map(|member| {
        let Member::Field(original) = member else { return None; };
        (original.original_type_use.as_ref()?.declaration() == declaration)
            .then_some((member, original))
    });
    let (member, original) = members.next()?;
    if members.next().is_some() || field.ty != original.ty {
        return None;
    }
    let declared = &original.ty;
    let transport = prepared.member_type_transport_scope(namespace)?
        .member_type_transport(original_owner, member, MemberTypePosition::Field, declared)?;
    if transport.bootstrap_class_name(declared) != Some("java.util.Map") {
        return None;
    }
    let JavaType::Named { args, .. } = declared else { return None; };
    let kind = match args.as_slice() {
        [] if private_raw_map(field) && private_raw_map(original)
            && crate::native_operation_backend::default_owner("java.lang.Object", facts) =>
        {
            CheckedHashMapFieldKind::Erased
        }
        [JavaType::Named { name: key, args: key_args }, value]
            if key_args.is_empty()
                && original_owner.type_params.contains(key)
                && transport.child(TypeTransportStep::Argument(1))?.bootstrap_class_name(value)
                    == Some("java.lang.Integer") =>
        {
            CheckedHashMapFieldKind::Typed
        }
        _ => return None,
    };

    let expr = field.initializer.as_ref()?;
    let Expr::New { qualifier: None, body: None, args, .. } = expr else { return None; };
    if !args.is_empty()
        || !crate::call_plan::new_expression_is_plain(expr)
        || !["java.util.Map", "java.util.HashMap"].into_iter()
            .all(|class| crate::native_operation_backend::default_owner(class, facts))
        || (kind == CheckedHashMapFieldKind::Typed
            && !crate::native_operation_backend::default_owner("java.lang.Integer", facts))
        || !crate::native_operation_backend::default_member("java.util.HashMap", "new", 0, &[], facts)
    {
        return None;
    }
    let selection = scope.new_selection_for_type(owner, expr).ok().flatten()?;
    let original = selection.original_selection();
    let OriginalExecutableContext::FieldInitializer { field: selected_field, .. } = original.context()
    else { return None; };
    (original.kind() == ConstructorEdgeKind::New
        && selected_field == declaration
        && original.target_origin() == ConstructorTargetOrigin::Class
        && original.target_binary_owner() == "java.util.HashMap"
        && original.target_module() == "java.base"
        && original.target_source_owner().is_none()
        && original.target_source_declaration().is_none()
        && original.declared_erasure_descriptor() == "()V"
        && match kind {
            CheckedHashMapFieldKind::Typed => private_final(field)
                || field_stays_bound(prepared, declaration.original_name(), facts),
            CheckedHashMapFieldKind::Erased => field_stays_bound(prepared, declaration.original_name(), facts)
                && raw_operations_cover_field(owner, declaration, prepared, scope, facts),
        })
        .then_some(kind)
}

fn field_stays_bound(
    prepared: &PreparedOriginalTypeReplay,
    name: &str,
    facts: &FactSet,
) -> bool {
    let raw = prepared.raw_value_origin_policies();
    !facts.captures.has_lifetime_observers
        && !raw.is_empty()
        && raw.len() == prepared.units().len()
        // A private field has no inherited writers. The protected path
        // requires a final owner. Still audit peers and nested bodies.
        && raw.iter().all(|(source, _)| {
            crate::parser::original_source_may_rebind_field(source, name) == Some(false)
        })
}

fn raw_operations_cover_field(
    owner: &TypeDecl,
    declaration: &OriginalDeclarationId,
    prepared: &PreparedOriginalTypeReplay,
    scope: &PreparedConstructorBodyScope<'_>,
    facts: &FactSet,
) -> bool {
    let declaration_source = declaration.original_source_arc();
    let mut admitted_sites = Vec::new();
    for member in &owner.members {
        let body = match member {
            Member::Method(method) => method.body.as_ref(),
            Member::Constructor(ctor) => ctor.body.as_ref(),
            _ => None,
        };
        let (Some(body), Some(context)) = (body, named_executable_context(member)) else {
            continue;
        };
        crate::semantic_analysis::walk_block_exprs(body, &mut |expr| {
            if let Some(site) = raw_operation_field_site(owner, declaration, &context, expr, scope, facts)
                && site.original_source() == declaration_source.as_ref()
                && !admitted_sites.contains(&site)
            {
                admitted_sites.push(site);
            }
        });
    }

    // Each admitted site accounts for one distinct original spelling. All
    // remaining occurrences must be the one declaration name itself. A bare
    // read, escape, unproved call or use in an opaque body leaves an extra
    // occurrence and cannot inherit the physical checked-map carrier.
    let raw = prepared.raw_value_origin_policies();
    !admitted_sites.is_empty()
        && raw.iter().filter(|(source, _)| source.as_str() == declaration_source.as_ref()).count() == 1
        && raw.iter().all(|(source, _)| {
            let expected = if source.as_str() == declaration_source.as_ref() {
                admitted_sites.len() + 1
            } else {
                0
            };
            crate::parser::original_source_identifier_count(source, declaration.original_name())
                == Some(expected)
        })
}

/// Recover a key argument of an authenticated direct operation. Callers must
/// separately select the field's complete erased storage plan.
pub(crate) fn erased_call_key<'a>(
    owner: &TypeDecl,
    field: &FieldDecl,
    context: &OriginalExecutableContext,
    scope: &PreparedConstructorBodyScope<'_>,
    facts: &FactSet,
    call: &'a Expr,
) -> Option<&'a Expr> {
    let Expr::Call { args, .. } = call else { return None; };
    let declaration = field.original_type_use.as_ref()?.declaration();
    raw_operation_field_site(owner, declaration, context, call, scope, facts)?;
    args.first()
}

fn raw_operation_field_site(
    owner: &TypeDecl,
    declaration: &OriginalDeclarationId,
    context: &OriginalExecutableContext,
    expr: &Expr,
    scope: &PreparedConstructorBodyScope<'_>,
    facts: &FactSet,
) -> Option<OriginalFieldSiteId> {
    let Expr::Call { receiver: Some(receiver), args, type_args, .. } = expr else {
        return None;
    };
    if !type_args.is_empty() {
        return None;
    }
    let role = match receiver.as_ref() {
        Expr::Var(_, _) => FieldReceiverRole::Implicit,
        Expr::FieldAccess(receiver, _, _) if matches!(receiver.as_ref(), Expr::This) =>
            FieldReceiverRole::Value,
        _ => return None,
    };
    let names = owner.source_names.as_ref()?;
    let field = scope.field_selection_in_context(owner, context, receiver).ok().flatten()?;
    let field = field.original_selection();
    if field.target_binary_owner() != names.binary
        || field.target_source_owner() != names.original_declaration.as_ref()
        || field.target_source_declaration() != Some(declaration)
        || field.target_origin() != "SOURCE_DECLARED"
        || !field.modifiers().iter().any(|flag| flag == "PRIVATE")
        || field.is_static()
        || field.is_volatile()
        || field.receiver_role() != role
        || field.original_site().original_name() != declaration.original_name()
        || !field.can_view_as_declared_storage()
        || !matches!(field.declared_type(), OriginalJavaTypeSelection::Declared {
            binary_name, module, origin: OriginalSelectedTypeOrigin::Class,
            enclosing: None, arguments,
        } if binary_name == "java.util.Map" && module == "java.base" && arguments.is_empty())
        || field.use_type() != field.declared_type()
    {
        return None;
    }

    let call = scope.method_selection(owner, expr).ok().flatten()?;
    let call = call.original_selection();
    let name = match (call.java_name(), call.declared_erasure_descriptor(), args.len()) {
        ("get", "(Ljava/lang/Object;)Ljava/lang/Object;", 1) => "get",
        ("put", "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;", 2) => "put",
        _ => return None,
    };
    (call.context() == context
        && call.target_binary_owner() == "java.util.Map"
        && call.target_module() == "java.base"
        && call.target_origin() == "CLASS"
        && call.target_source_owner().is_none()
        && call.target_source_declaration().is_none()
        && call.receiver_role() == ReceiverRole::Expression
        && call.receiver_span() == Some(field.original_site().source_span())
        && call.invocation_mode() == InvocationMode::Interface
        && !call.declared_varargs()
        && ["java.util.Map", "java.util.HashMap"].into_iter().all(|class| {
            crate::native_operation_backend::default_member(class, name, args.len(), &[], facts)
        }))
        .then(|| field.original_site().clone())
}
