//! TYPE proof for the finite native InputStream operation-view ABI.
//! This grants neither an original provider nor qualified opaque-base storage.
use crate::{effective_facts::EffectiveFacts, facts::FactSet, java_ir::JavaType, types::TypeEnv};

pub(crate) fn selected_base(ty: &JavaType, env: &TypeEnv, facts: &FactSet) -> bool {
    let JavaType::Named { name, args } = crate::types::without_nullable(ty) else { return false; };
    if name != "InputStream" || !args.is_empty()
        || env.is_type_parameter_name(name) || env.local_type_prefix_blocks(name)
        || crate::call_plan::java_type_owner_is_parsed_source(name, env, facts)
    { return false; }
    let scoped = env.scoped_type_prefix_bindings().and_then(|scope| scope.get(name));
    if scoped.is_some_and(|owner| owner.is_none()) { return false; }
    let owner = env.static_type_alias(name).or_else(|| scoped.flatten()).unwrap_or(name);
    if !matches!(owner, "InputStream" | "java.io.InputStream")
        || scoped.is_some_and(|selected| selected.as_deref() != Some(owner))
        || crate::call_plan::java_type_owner_is_parsed_source(owner, env, facts)
    { return false; }
    EffectiveFacts::new(facts).native_input_stream_reference_environment(ty)
}

#[cfg(test)]
#[path = "native_stream_reference_plan_tests.rs"]
mod tests;
