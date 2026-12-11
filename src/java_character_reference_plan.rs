//! Exact default Character TYPE and member selection; never a Number capability.
use crate::{effective_facts::EffectiveFacts, facts::{FactSet, FactProvenance}, java_ir::{Expr, JavaType, PrimitiveType, ResolvedConstructor}, types::{TypeEnv, infer_expr_type}};

pub(crate) fn java_type() -> JavaType {
    JavaType::Named { name: "java.lang.Character".into(), args: vec![] }
}

pub(crate) fn selected(ty: &JavaType, env: &TypeEnv, facts: &FactSet) -> bool {
    let JavaType::Named { name, args } = crate::types::without_nullable(ty) else { return false; };
    if !args.is_empty() { return false; }
    let prefix = name.split('.').next().unwrap_or(name);
    if env.is_type_parameter_name(name) || env.is_type_parameter_name(prefix)
        || env.local_type_prefix_blocks(prefix)
        || crate::call_plan::java_type_owner_is_parsed_source(name, env, facts)
    { return false; }
    let scoped = env.scoped_type_prefix_bindings();
    if name.contains('.') && scoped.is_some_and(|scope| scope.get(prefix).is_some()) { return false; }
    let binding = scoped.and_then(|scope| scope.get(name));
    if binding.is_some_and(|binding| binding.is_none()) { return false; }
    let owner = env.static_type_alias(name).or_else(|| binding.flatten()).unwrap_or(name);
    if binding.is_some_and(|binding| binding.as_deref() != Some(owner)) { return false; }
    EffectiveFacts::new(facts).native_boxed_character(&JavaType::Named { name: owner.into(), args: vec![] })
}

/// A current default TYPE never grants a replaced member's body or error ABI.
pub(crate) fn member_backend(method: &str, arguments: &[JavaType], facts: &FactSet) -> bool {
    EffectiveFacts::new(facts).native_boxed_character(&java_type())
        && member_contract_is_default(method, arguments, facts)
}
fn member_contract_is_default(method: &str, arguments: &[JavaType], facts: &FactSet) -> bool {
    let authority = |p| matches!(p, FactProvenance::UserOverride | FactProvenance::ParsedSource | FactProvenance::ExternalLibraryPack);
    let names = match method {
        "valueOf" | "value_of" => vec!["valueOf", "value_of"],
        "charValue" | "char_value" => vec!["charValue", "char_value"],
        "toUpperCase" | "to_upper_case" => vec!["toUpperCase", "to_upper_case"],
        "toLowerCase" | "to_lower_case" => vec!["toLowerCase", "to_lower_case"],
        other => vec![other],
    };
    for name in names {
        let arity = arguments.len();
        if facts.facade_abi_for_external_call("java.lang.Character", name, arity, arguments).is_some_and(|row| authority(row.provenance))
            || facts.external_rust_result_for_receiver(Some("java.lang.Character"), name, Some(arity)).is_some_and(|row| authority(row.provenance))
            || facts.external_rust_return_type_for_receiver(Some("java.lang.Character"), name, Some(arity)).is_some_and(|row| authority(row.provenance))
            || facts.external_crate_api_mapping_for_receiver("java.lang.Character", name, Some(arity)).is_some_and(|row| authority(row.provenance))
            || facts.external_api_effect_for_call(Some("java.lang.Character"), name, arguments).is_some_and(|row| authority(row.provenance))
        { return false; }
    }
    true
}

pub(crate) fn char_argument(ty: &JavaType, env: &TypeEnv, facts: &FactSet) -> bool {
    *ty == JavaType::Primitive(PrimitiveType::Char) || selected(ty, env, facts)
}

/// Compatibility for an explicitly selected scalar receiver ABI. This is
/// neither an owning Character birth nor permission for any Object operation.
pub(crate) fn legacy_scalar_value_of(ty: &JavaType, args: &[Expr], env: &TypeEnv, facts: &FactSet) -> bool {
    use crate::facts::{FacadeSlot, ReceiverAbi, ResultAbi};
    let [argument] = args else { return false; };
    if infer_expr_type(argument, env) != JavaType::Primitive(PrimitiveType::Char) { return false; }
    let JavaType::Named { name, args } = ty else { return false; };
    if !args.is_empty() { return false; }
    let prefix = name.split('.').next().unwrap_or(name);
    if env.is_type_parameter_name(name) || env.is_type_parameter_name(prefix)
        || env.local_type_prefix_blocks(prefix)
        || crate::call_plan::java_type_owner_is_parsed_source(name, env, facts)
    { return false; }
    let scope = env.scoped_type_prefix_bindings();
    if name.contains('.') && scope.is_some_and(|scope| scope.get(prefix).is_some()) { return false; }
    let binding = scope.and_then(|scope| scope.get(name));
    if binding.is_some_and(|value| value.is_none()) { return false; }
    let owner = env.static_type_alias(name).or_else(|| binding.flatten()).unwrap_or(name);
    if !matches!(owner, "Character" | "java.lang.Character")
        || binding.is_some_and(|value| value.as_deref() != Some(owner))
    { return false; }
    let effective = EffectiveFacts::new(facts);
    if effective.native_boxed_character(ty) { return false; }
    let native = JavaType::Named { name: owner.into(), args: vec![] };
    let capabilities = effective.type_capability_overrides_for(&native).collect::<Vec<_>>();
    let replaced = |p| !matches!(p, FactProvenance::BuiltinExternalModel | FactProvenance::ConservativeFallback);
    if !capabilities.iter().any(|row| row.provenance == FactProvenance::BuiltinExternalModel
            && row.clone == Some(true) && row.final_type == Some(true))
        || capabilities.iter().any(|row| replaced(row.provenance))
        || !effective.allows_platform_hierarchy_fallback(owner)
        || crate::native_jdk_string::replacement_backend_selected(owner, &effective)
        || facts.hierarchy_overrides.iter().any(|row| crate::facts::external_type_name_matches(&row.type_name, owner) && replaced(row.provenance))
        || !member_contract_is_default("valueOf", &[JavaType::Primitive(PrimitiveType::Char)], facts)
    { return false; }
    // Only this exact selected instance ABI justifies retaining the historic
    // scalar transport; a crate replacement or an unrelated leaf cannot.
    let Some(provider) = facts.facade_abi_for_external_call("java.lang.Character", "charValue", 0, &[]) else { return false; };
    if provider.provenance != FactProvenance::UserOverride
        || provider.receiver != ReceiverAbi::FreeFunction || !provider.args.is_empty()
        || provider.return_slot != FacadeSlot::Owned || provider.result != ResultAbi::ResultWrapped
        || provider.borrow_source.is_some() || provider.borrowed_return_recovery.is_some()
        || crate::stdlib::known_external_method_return_type(Some("java.lang.Character"), "charValue", 0)
            != Some(JavaType::Primitive(PrimitiveType::Char))
        || facts.external_crate_api_mapping_for_receiver("java.lang.Character", "charValue", Some(0)).is_some()
    { return false; }
    // Inspect the current storage ABI, never infer scalar layout from Copy.
    let shape = crate::slot_shape::RustSlotShape::for_storage(native);
    crate::slot_render::rust_type_for_slot_with_facts(&shape, facts)
        == crate::rust_ir::RustType::Named("JavaCodeUnit".into())
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct NativeCharacterConstructor { _selected: () }

pub(crate) fn constructor(ty: &JavaType, resolved: Option<&ResolvedConstructor>, args: &[Expr], env: &TypeEnv, facts: &FactSet) -> Option<NativeCharacterConstructor> {
    let [argument] = args else { return None; };
    if !selected(ty, env, facts) || !char_argument(&infer_expr_type(argument, env), env, facts)
        || !member_backend("<init>", &[JavaType::Primitive(PrimitiveType::Char)], facts) { return None; }
    let char_type = [JavaType::Primitive(PrimitiveType::Char)];
    let replaced = |p| matches!(p, FactProvenance::UserOverride | FactProvenance::ParsedSource | FactProvenance::ExternalLibraryPack);
    for owner in ["Character", "java.lang.Character"] {
        if facts.external_constructor_for(owner, &char_type).is_some_and(|row| replaced(row.provenance))
            || facts.external_constructor_rust_result_for(owner, 1).is_some_and(|row| replaced(row.provenance))
            || facts.external_constructor_argument_effect_for(owner, 1, 0).is_some_and(|row| replaced(row.provenance))
            || facts.external_crate_constructor_mapping_for(owner, 1).is_some_and(|row| replaced(row.provenance))
            || !member_backend("new", &char_type, facts)
        { return None; }
    }
    if let Some(call) = resolved {
        if !call.invocation_is_consistent() || !selected(&call.constructed_type, env, facts)
            || !matches!(call.declaring_type.as_str(), "Character" | "java.lang.Character")
            || call.params.len()!=1 || call.params[0].is_varargs
            || call.params[0].ty != JavaType::Primitive(PrimitiveType::Char)
            || crate::call_plan::java_type_owner_is_parsed_source(&call.declaring_type, env, facts)
        { return None; }
    }
    Some(NativeCharacterConstructor { _selected: () })
}

#[cfg(test)]
#[path = "java_character_reference_plan_tests.rs"]
mod tests;
