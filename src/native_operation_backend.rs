//! Shared vetoes for a selected default native JDK type and member.
//! These checks do not establish logical ownership, layout or call authority.
use crate::java_ir::JavaType;

fn authoritative(p: crate::facts::FactProvenance) -> bool {
    p != crate::facts::FactProvenance::BuiltinExternalModel
        && crate::effective_facts::fact_precedence_key(p)
            >= crate::effective_facts::fact_precedence_key(crate::facts::FactProvenance::BuiltinExternalModel)
}

pub(crate) fn default_owner(owner: &str, facts: &crate::facts::FactSet) -> bool {
    let effective = crate::effective_facts::EffectiveFacts::new(facts);
    effective.allows_platform_hierarchy_fallback(owner)
        && !crate::native_jdk_string::replacement_backend_selected(owner, &effective)
        && !facts.external_crate_constructor_mapping_facts.iter().any(|row|
            crate::facts::external_type_name_matches(&row.type_name, owner)
                && facts.external_crate_constructor_mapping_for(owner, row.arg_count)
                    .is_some_and(|selected| authoritative(selected.provenance)))
        && !facts.hierarchy_overrides.iter().any(|row|
            authoritative(row.provenance) && crate::facts::external_type_name_matches(&row.type_name, owner))
        && !facts.type_capability_overrides.iter().any(|row|
            authoritative(row.provenance) && crate::facts::external_type_name_matches(&row.type_name, owner))
}

/// A same-Rust spelling is still a selected method replacement. The scan is
/// deliberately conservative for typed replacement overloads: no default
/// operation is inferred merely because an untyped lookup missed that row.
pub(crate) fn default_member(owner: &str, name: &str, arity: usize, args: &[JavaType], facts: &crate::facts::FactSet) -> bool {
    let controls = |candidate: Option<&str>| candidate.is_none_or(|candidate|
        crate::facts::external_type_name_matches(candidate, owner));
    let method = |candidate: &str| crate::parser::to_snake_case(candidate) == crate::parser::to_snake_case(name);
    !facts.external_api_effect_facts.iter().any(|row|
        authoritative(row.provenance) && method(&row.method_name)
            && controls(row.receiver_type.as_deref()))
        && !facts.external_api_argument_effect_facts.iter().any(|row|
            authoritative(row.provenance) && method(&row.method_name)
                && controls(row.receiver_type.as_deref()))
        && !facts.external_rust_result_facts.iter().any(|row|
            authoritative(row.provenance) && method(&row.method_name)
                && controls(row.receiver_type.as_deref()))
        && !facts.external_rust_return_type_facts.iter().any(|row|
            authoritative(row.provenance) && method(&row.method_name)
                && controls(row.receiver_type.as_deref()))
        && !facts.facade_abi_facts.iter().any(|row|
            authoritative(row.provenance) && method(row.key.member_name())
                && crate::facts::external_type_name_matches(row.key.owner_type(), owner))
        && !facts.external_crate_api_mapping_facts.iter().any(|row|
            authoritative(row.provenance) && method(&row.method_name)
                && controls(Some(&row.receiver_type)))
        && !facts.external_rust_result_for_receiver(Some(owner), name, Some(arity))
            .is_some_and(|row| authoritative(row.provenance))
        && !facts.external_rust_return_type_for_receiver(Some(owner), name, Some(arity))
            .is_some_and(|row| authoritative(row.provenance))
        && !facts.facade_abi_for_external_call(owner, name, arity, args)
            .is_some_and(|row| authoritative(row.provenance))
        && !facts.external_crate_api_mapping_for_receiver(owner, name, Some(arity))
            .is_some_and(|row| authoritative(row.provenance))
}
