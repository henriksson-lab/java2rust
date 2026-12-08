//! Shared vetoes for a selected default native JDK type and member.
//! These checks do not establish logical ownership, layout or call authority.
use crate::java_ir::JavaType;

fn authoritative(p: crate::facts::FactProvenance) -> bool {
    p != crate::facts::FactProvenance::BuiltinExternalModel
        && crate::effective_facts::fact_precedence_key(p)
            >= crate::effective_facts::fact_precedence_key(crate::facts::FactProvenance::BuiltinExternalModel)
}

// SOURCE identities have already been resolved to their actual namespace.
// External configuration deliberately retains its legacy leaf aliases.
fn controls_owner(candidate: &str, owner: &str, provenance: crate::facts::FactProvenance) -> bool {
    if provenance == crate::facts::FactProvenance::ParsedSource {
        candidate == owner || crate::java_naming::rust_name_for_java_named_type(candidate) == owner
    } else { crate::facts::external_type_name_matches(candidate, owner) }
}

#[cfg(test)]
std::thread_local! {
    static DEFAULT_OWNER_EVALUATIONS: std::cell::Cell<usize> = const {
        std::cell::Cell::new(0)
    };
}

pub(crate) fn default_owner(owner: &str, facts: &crate::facts::FactSet) -> bool {
    crate::effective_facts::native_backend_owner_in_lookup_session(facts, owner, || {
        #[cfg(test)]
        DEFAULT_OWNER_EVALUATIONS.with(|count| count.set(count.get() + 1));
        default_owner_uncached(owner, facts)
    })
}

fn default_owner_uncached(owner: &str, facts: &crate::facts::FactSet) -> bool {
    use crate::facts::FactProvenance::BuiltinExternalModel;
    let effective = crate::effective_facts::EffectiveFacts::new(facts);
    // Do not feed SOURCE rows through the external backend alias lookup: a
    // shadow.Throwable constructor/type map is not java.lang.Throwable's ABI.
    let direct = facts.external_crate_type_mapping_for(owner)
        .filter(|row| controls_owner(&row.type_name, owner, row.provenance));
    let mapped_constructor = |nonbuiltin: bool| facts.external_crate_constructor_mapping_facts.iter().any(|row|
        row.rust_type_name.is_some() && controls_owner(&row.type_name, owner, row.provenance)
            && facts.external_crate_constructor_mapping_for(owner, row.arg_count).is_some_and(|selected|
                selected.rust_type_name.is_some()
                    && (!nonbuiltin || selected.provenance != BuiltinExternalModel)
                    && controls_owner(&selected.type_name, owner, selected.provenance)));
    !effective.has_parsed_source_type_capability_for_name(owner)
        && effective.allows_platform_hierarchy_fallback(owner)
        && effective.external_rust_crate_mapping_pack_for_type(owner).is_none()
        && !direct.is_some_and(|row| row.provenance != BuiltinExternalModel)
        && !(direct.is_none() && mapped_constructor(false))
        && !mapped_constructor(true)
        && !facts.external_crate_constructor_mapping_facts.iter().any(|row|
            authoritative(row.provenance) && controls_owner(&row.type_name, owner, row.provenance))
        && !facts.hierarchy_overrides.iter().any(|row|
            authoritative(row.provenance) && controls_owner(&row.type_name, owner, row.provenance))
        && !facts.type_capability_overrides.iter().any(|row|
            authoritative(row.provenance) && controls_owner(&row.type_name, owner, row.provenance))
}

/// A same-Rust spelling is still a selected method replacement. The scan is
/// deliberately conservative for typed replacement overloads: no default
/// operation is inferred merely because an untyped lookup missed that row.
pub(crate) fn default_member(owner: &str, name: &str, arity: usize, args: &[JavaType], facts: &crate::facts::FactSet) -> bool {
    let controls = |candidate: Option<&str>, provenance| candidate.map_or(
        provenance != crate::facts::FactProvenance::ParsedSource,
        |candidate| controls_owner(candidate, owner, provenance));
    let method = |candidate: &str| crate::parser::to_snake_case(candidate) == crate::parser::to_snake_case(name);
    !facts.external_api_effect_facts.iter().any(|row|
        authoritative(row.provenance) && method(&row.method_name)
            && controls(row.receiver_type.as_deref(), row.provenance))
        && !facts.external_api_argument_effect_facts.iter().any(|row|
            authoritative(row.provenance) && method(&row.method_name)
                && controls(row.receiver_type.as_deref(), row.provenance))
        && !facts.external_rust_result_facts.iter().any(|row|
            authoritative(row.provenance) && method(&row.method_name)
                && controls(row.receiver_type.as_deref(), row.provenance))
        && !facts.external_rust_return_type_facts.iter().any(|row|
            authoritative(row.provenance) && method(&row.method_name)
                && controls(row.receiver_type.as_deref(), row.provenance))
        && !facts.facade_abi_facts.iter().any(|row|
            authoritative(row.provenance) && method(row.key.member_name())
                && controls_owner(row.key.owner_type(), owner, row.provenance))
        && !facts.external_crate_api_mapping_facts.iter().any(|row|
            authoritative(row.provenance) && method(&row.method_name)
                && controls(Some(&row.receiver_type), row.provenance))
        && !facts.external_rust_result_for_receiver(Some(owner), name, Some(arity))
            .is_some_and(|row| authoritative(row.provenance) && controls(row.receiver_type.as_deref(), row.provenance))
        && !facts.external_rust_return_type_for_receiver(Some(owner), name, Some(arity))
            .is_some_and(|row| authoritative(row.provenance) && controls(row.receiver_type.as_deref(), row.provenance))
        && !facts.facade_abi_for_external_call(owner, name, arity, args)
            .is_some_and(|row| authoritative(row.provenance) && controls_owner(row.key.owner_type(), owner, row.provenance))
        && !facts.external_crate_api_mapping_for_receiver(owner, name, Some(arity))
            .is_some_and(|row| authoritative(row.provenance) && controls(Some(&row.receiver_type), row.provenance))
}

#[cfg(test)]
#[path = "native_operation_backend_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "native_operation_backend_session_tests.rs"]
mod session_tests;
