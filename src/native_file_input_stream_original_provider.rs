//! Finite local original-owner ABI of the compiler's descriptor-backed FIS.
//! A shared callback may return this local owner; the owner is not Send/Sync.
use crate::{effective_facts::EffectiveFacts, facts::{FactProvenance, FactSet},
    java_ir::{Expr, JavaType, ResolvedConstructor}, types::TypeEnv};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct NativeFileInputStreamRecipe { _private: () }

fn replaces(provenance: FactProvenance) -> bool {
    !matches!(provenance, FactProvenance::BuiltinExternalModel | FactProvenance::ConservativeFallback)
}

pub(crate) fn selected(owner: &str, facts: &FactSet) -> Option<NativeFileInputStreamRecipe> {
    if !matches!(owner, "FileInputStream" | "java.io.FileInputStream") { return None; }
    let effective = EffectiveFacts::new(facts);
    let authority = facts.external_constructor_rust_result_for("java.io.FileInputStream", 1)?;
    if authority.provenance != FactProvenance::BuiltinExternalModel || !authority.returns_result {
        return None;
    }
    for owner in [owner, "java.io.FileInputStream", "InputStream", "java.io.InputStream", "Object", "java.lang.Object"] {
        if !effective.allows_platform_hierarchy_fallback(owner)
            || crate::native_jdk_string::replacement_backend_selected(owner, &effective)
            || facts.hierarchy_overrides.iter().any(|row|
                crate::facts::external_type_name_matches(&row.type_name, owner)
                    && row.provenance != FactProvenance::BuiltinExternalModel)
        { return None; }
        for method in ["getClass", "get_class", "toString", "to_string", "hashCode", "hash_code", "equals", "read", "read_0", "read_3", "close"] {
            let byte_array = JavaType::Array(Box::new(JavaType::Primitive(crate::java_ir::PrimitiveType::Byte)));
            let int = JavaType::Primitive(crate::java_ir::PrimitiveType::Int);
            for arguments in [vec![], vec![JavaType::Named { name: "java.lang.Object".into(), args: vec![] }],
                vec![byte_array.clone()], vec![byte_array, int.clone(), int]] {
                let arity = arguments.len();
                if facts.external_api_effect_for_call(Some(owner), method, &arguments).is_some_and(|row| replaces(row.provenance))
                    || facts.facade_abi_for_external_call(owner, method, arity, &arguments).is_some_and(|row| row.provenance != FactProvenance::BuiltinExternalModel)
                    || facts.external_rust_return_type_for_receiver(Some(owner), method, Some(arity)).is_some_and(|row| row.provenance != FactProvenance::BuiltinExternalModel)
                    || facts.external_rust_result_for_receiver(Some(owner), method, Some(arity)).is_some_and(|row| row.provenance != FactProvenance::BuiltinExternalModel)
                    || facts.external_crate_api_mapping_for_receiver(owner, method, Some(arity)).is_some_and(|row| row.provenance != FactProvenance::BuiltinExternalModel)
                { return None; }
            }
        }
    }
    for owner in [owner, "java.io.FileInputStream"] {
        for argument in [JavaType::String, JavaType::Named { name: "java.io.File".into(), args: vec![] }] {
            if facts.external_constructor_for(owner, &[argument.clone()]).is_some_and(|row| replaces(row.provenance))
                || facts.facade_abi_for_external_call(owner, "new", 1, &[argument]).is_some_and(|row| row.provenance != FactProvenance::BuiltinExternalModel)
            { return None; }
        }
        if facts.external_constructor_rust_result_for(owner, 1).is_some_and(|row| row.provenance != FactProvenance::BuiltinExternalModel || !row.returns_result)
            || facts.external_constructor_argument_effect_for(owner, 1, 0).is_some_and(|row| row.provenance != FactProvenance::BuiltinExternalModel)
            || facts.external_crate_constructor_mapping_for(owner, 1).is_some_and(|row| row.provenance != FactProvenance::BuiltinExternalModel)
        { return None; }
    }
    Some(NativeFileInputStreamRecipe { _private: () })
}

/// Prove the selected Java overload, not the runtime helper's JavaPathArg bound.
pub(crate) fn selected_constructor(
    ty: &JavaType, resolved: Option<&ResolvedConstructor>, arguments: &[Expr],
    env: &TypeEnv, facts: &FactSet,
) -> bool {
    let selected = |ty| crate::external_original_reference_provider::selected(ty, env, facts)
        .is_some_and(|recipe| recipe.is_default_native_file_input_stream());
    if !selected(ty) { return false; }
    let [argument] = arguments else { return false; };
    let supported = |ty: &JavaType| {
        let ty = crate::types::without_nullable(ty);
        if EffectiveFacts::new(facts).native_jdk_string_owner(ty).is_some() { Some(0) }
        else if crate::external_original_reference_provider::selected(ty, env, facts)
            .is_some_and(|recipe| recipe.is_default_native_file()) { Some(1) }
        else { None }
    };
    let actual = supported(&crate::types::infer_expr_type(argument, env));
    if actual.is_none() { return false; }
    if let Some(call) = resolved {
        if !call.invocation_is_consistent() || !selected(&call.constructed_type)
            || !matches!(call.declaring_type.as_str(), "FileInputStream" | "java.io.FileInputStream")
            || crate::call_plan::java_type_owner_is_parsed_source(&call.declaring_type, env, facts)
            || call.params.len() != 1 || call.params[0].is_varargs || supported(&call.params[0].ty) != actual
        { return false; }
    }
    true
}

#[cfg(test)]
#[path = "native_file_input_stream_provider_tests.rs"]
mod tests;
