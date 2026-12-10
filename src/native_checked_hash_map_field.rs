//! A declaration initializer which owns one retained checked HashMap.
use crate::facts::FactSet;
use crate::java_ir::{Expr, FieldDecl, JavaType, Member, Modifier, TypeDecl, TypeKind};
use crate::original_java_authority::{ConstructorEdgeKind, ConstructorTargetOrigin, OriginalExecutableContext};
use crate::original_string_type_binding::{MemberTypePosition, PreparedConstructorBodyScope, PreparedOriginalTypeReplay, TypeTransportStep};

pub(crate) fn declaration_candidate(owner: &TypeDecl, field: &FieldDecl) -> bool {
    owner.kind == TypeKind::Class
        && !field.modifiers.contains(&Modifier::Static)
        && (private_final(field)
            || owner.modifiers.contains(&Modifier::Final)
                && field.modifiers.contains(&Modifier::Protected))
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
) -> Option<()> {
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
    let JavaType::Named { args, .. } = declared else { return None; };
    let [JavaType::Named { name: key, args: key_args }, value] = args.as_slice()
    else { return None; };
    if !key_args.is_empty() || !original_owner.type_params.contains(key) {
        return None;
    }
    let transport = prepared.member_type_transport_scope(namespace)?
        .member_type_transport(original_owner, member, MemberTypePosition::Field, declared)?;
    if transport.bootstrap_class_name(declared) != Some("java.util.Map")
        || transport.child(TypeTransportStep::Argument(1))?.bootstrap_class_name(value)
            != Some("java.lang.Integer")
    {
        return None;
    }

    let expr = field.initializer.as_ref()?;
    let Expr::New { qualifier: None, body: None, args, .. } = expr else { return None; };
    if !args.is_empty()
        || !crate::call_plan::new_expression_is_plain(expr)
        || !["java.util.Map", "java.util.HashMap", "java.lang.Integer"].into_iter()
            .all(|class| crate::native_operation_backend::default_owner(class, facts))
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
        && (private_final(field) || protected_field_stays_bound(prepared, declaration.original_name(), facts)))
        .then_some(())
}

fn protected_field_stays_bound(
    prepared: &PreparedOriginalTypeReplay,
    name: &str,
    facts: &FactSet,
) -> bool {
    let raw = prepared.raw_value_origin_policies();
    !facts.captures.has_lifetime_observers
        && !raw.is_empty()
        && raw.len() == prepared.units().len()
        // A final owner admits no inherited writers. Audit the entire owned
        // source set, including ordinary same-package peers and nested bodies.
        && raw.iter().all(|(source, _)| {
            crate::parser::original_source_may_rebind_field(source, name) == Some(false)
        })
}
