//! Lexical Object.super.toString lookup on the current SOURCE hierarchy.
//! This grants no owning-header, hashing, storage or emitted-body authority.
use super::*;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct NativeObjectSuperTextSelection {
    pub(crate) lexical_owner: String,
    pub(crate) dynamic_owner: String,
}

fn provider(owner: &str, facts: &FactSet) -> bool {
    let effective = crate::effective_facts::EffectiveFacts::new(facts);
    let replaced = |provenance| {
        matches!(
            provenance,
            FactProvenance::UserOverride | FactProvenance::ExternalLibraryPack
        )
    };
    !crate::native_jdk_string::replacement_backend_selected(owner, &effective)
        && !facts
            .type_capability_overrides
            .iter()
            .any(|row| row.type_name == owner && replaced(row.provenance))
        && !facts
            .external_original_reference_provider_facts
            .iter()
            .any(|row| row.type_name == owner && replaced(row.provenance))
        && !facts
            .hierarchy_overrides
            .iter()
            .any(|row| row.type_name == owner && replaced(row.provenance))
        && ["toString", "to_string"].iter().all(|method| {
            !facts
                .external_api_effect_for_call(Some(owner), method, &[])
                .is_some_and(|row| replaced(row.provenance))
                && !facts.external_api_argument_effect_facts.iter().any(|row| {
                    row.method_name == *method
                        && row.arg_count == Some(0)
                        && row.receiver_type.as_deref().is_none_or(|selected| {
                            crate::facts::external_type_name_matches(selected, owner)
                        })
                        && replaced(row.provenance)
                })
                && !facts
                    .facade_abi_for_external_call(owner, method, 0, &[])
                    .is_some_and(|row| replaced(row.provenance))
                && !facts
                    .external_rust_result_for_receiver(Some(owner), method, Some(0))
                    .is_some_and(|row| replaced(row.provenance))
                && !facts
                    .external_rust_return_type_for_receiver(Some(owner), method, Some(0))
                    .is_some_and(|row| replaced(row.provenance))
                && !facts
                    .external_crate_api_mapping_for_receiver(owner, method, Some(0))
                    .is_some_and(|row| replaced(row.provenance))
        })
}

fn current_source_owner(owner: &str, symbols: &ProgramSymbols, facts: &FactSet) -> bool {
    symbols.source_type_kind(owner) == Some(TypeKind::Class)
        && symbols.current_unique_original_owner(owner).is_some()
        && provider(owner, facts)
}

/// The current declaration's own override does not participate in super lookup.
/// Any zero-argument declaration in an actual SOURCE parent wins over Object.
fn reaches_native_text(
    lexical: &str,
    symbols: &ProgramSymbols,
    env: &TypeEnv,
    facts: &FactSet,
) -> bool {
    if env.is_type_parameter_name("java")
        || env.local_type_prefix_blocks("java")
        || symbols.source_type_kind("java.lang.Object").is_some()
        || symbols.source_type_kind("java.lang.String").is_some()
        || !provider("java.lang.Object", facts)
        || crate::native_jdk_string::owner(
            &JavaType::Named {
                name: "java.lang.String".into(),
                args: vec![],
            },
            &crate::effective_facts::EffectiveFacts::new(facts),
        )
        .is_none()
    {
        return false;
    }
    let mut owner = symbols.source_type_name(lexical).to_owned();
    let mut seen = HashSet::new();
    loop {
        if !seen.insert(owner.clone()) || !current_source_owner(&owner, symbols, facts) {
            return false;
        }
        let Some(parent) = symbols.extends_type_by_type.get(&owner) else {
            // Even a SOURCE class named Object has this implicit JLS parent.
            return true;
        };
        let JavaType::Named { name, args } = parent else {
            return false;
        };
        if name == "java.lang.Object" && args.is_empty() {
            return true;
        }
        let parent_owner = symbols.source_type_name(name);
        if !current_source_owner(parent_owner, symbols, facts) {
            return false;
        }
        if symbols
            .methods_by_type
            .get(parent_owner)
            .into_iter()
            .flatten()
            .any(|method| {
                method.java_name == "toString"
                    && method.params.is_empty()
                    && !method.inherited_contract
            })
        {
            return false;
        }
        owner = parent_owner.to_owned();
    }
}

/// Require the current original SOURCE path, not a names-only or external
/// subtype fact. This is unrelated to whether a storage conversion exists.
fn dynamic_reaches_lexical(
    dynamic: &str,
    lexical: &str,
    symbols: &ProgramSymbols,
    facts: &FactSet,
) -> bool {
    let mut owner = symbols.source_type_name(dynamic).to_owned();
    let mut seen = HashSet::new();
    loop {
        if !seen.insert(owner.clone()) || !current_source_owner(&owner, symbols, facts) {
            return false;
        }
        if owner == lexical {
            return true;
        }
        let Some(JavaType::Named { name, .. }) = symbols.extends_type_by_type.get(&owner) else {
            return false;
        };
        owner = symbols.source_type_name(name).to_owned();
    }
}

pub(super) fn resolve(
    receiver: Option<&Expr>,
    name: &str,
    args: &[Expr],
    types: &[JavaType],
    explicit: &[JavaType],
    lexical: &str,
    symbols: &ProgramSymbols,
    env: &TypeEnv,
    facts: &FactSet,
) -> Option<ResolvedCall> {
    // Java to_string() is a different method even though the Rust spelling
    // coincides. Only an attributed receipt may replay a normalized name below.
    if !matches!(receiver, Some(Expr::Super))
        || name != "toString"
        || !args.is_empty()
        || !types.is_empty()
        || !explicit.is_empty()
        || !reaches_native_text(lexical, symbols, env, facts)
    {
        return None;
    }
    let native = MethodSymbol {
        inherited_contract: false,
        original_declaration: None,
        declaring_type: "java.lang.Object".into(),
        owner_type_params: vec![],
        owner_type_param_bounds: vec![],
        method_type_params: vec![],
        method_type_param_bounds: vec![],
        java_name: "toString".into(),
        rust_name: "to_string".into(),
        params: vec![],
        return_type: JavaType::Named {
            name: "java.lang.String".into(),
            args: vec![],
        },
        is_static: false,
        declared_throws: vec![],
    };
    let (_, receipt) = invocation::methods_with_target(
        &[&native],
        types,
        symbols,
        facts,
        None,
        env,
        explicit,
        Some((args, lexical)),
        None,
    )
    .ok()??;
    Some(ResolvedCall {
        invocation: Some(Box::new(receipt)),
        type_args: vec![],
        declaring_type: native.declaring_type,
        rust_name: native.rust_name,
        kind: CallKind::Instance,
        return_type: native.return_type,
        arg_target_types: vec![],
        arg_coercions: vec![],
    })
}

/// A selected native receipt can conservatively demand the canonical SOURCE
/// owner during storage/effect planning. This is NOT executable permission:
/// emission must replay native_object_super_text_selection in its actual frame.
pub(crate) fn resolved_native_object_super_text_call(expr: &Expr, facts: &FactSet) -> bool {
    let Expr::Call {
        receiver: Some(receiver),
        name,
        args,
        type_args,
        resolved: Some(call),
        ..
    } = expr
    else {
        return false;
    };
    if !matches!(receiver.as_ref(), Expr::Super)
        || !matches!(name.as_str(), "toString" | "to_string")
        || !args.is_empty()
        || !type_args.is_empty()
        || !call.type_args.is_empty()
        || !call.invocation_is_consistent()
        || call.kind != CallKind::Instance
        || call.declaring_type != "java.lang.Object"
        || call.rust_name != "to_string"
        || !call.arg_target_types.is_empty()
        || !call.arg_coercions.is_empty()
        || call.return_type
            != (JavaType::Named {
                name: "java.lang.String".into(),
                args: vec![],
            })
        || !provider("java.lang.Object", facts)
        || crate::native_jdk_string::owner(
            &call.return_type,
            &crate::effective_facts::EffectiveFacts::new(facts),
        )
        .is_none()
    {
        return false;
    }
    let Some(receipt) = call.invocation.as_ref() else {
        return false;
    };
    receipt.structurally_valid()
        && receipt.declaration.declaring_type == "java.lang.Object"
        && receipt.declaration.java_name == "toString"
        && receipt.declaration.rust_name == "to_string"
        && receipt.declaration.declared_params.is_empty()
        && receipt.declaration.owner_type_params.is_empty()
        && receipt.declaration.type_params.is_empty()
        && receipt.declaration.owner_type_param_bounds.is_empty()
        && receipt.declaration.type_param_bounds.is_empty()
        && receipt.owner_substitutions.is_empty()
        && receipt.substitutions.is_empty()
        && receipt.generic_argument_indices.is_empty()
        && receipt.inference_witnesses.is_empty()
        && receipt.capture.is_none()
        && matches!(receipt.layout, crate::java_ir::InvocationLayout::Fixed)
        && receipt.phase == crate::java_ir::InvocationPhase::StrictFixed
        && receipt.instantiated_params.is_empty()
        && receipt.argument_targets.is_empty()
}

impl SourceSymbols {
    pub(crate) fn native_object_super_text_selection(
        &self,
        expr: &Expr,
        lexical_owner: &str,
        dynamic_owner: &str,
        env: &TypeEnv,
        facts: &FactSet,
    ) -> Option<NativeObjectSuperTextSelection> {
        if !resolved_native_object_super_text_call(expr, facts)
            || !reaches_native_text(lexical_owner, &self.symbols, env, facts)
        {
            return None;
        }
        let lexical_owner = self.symbols.source_type_name(lexical_owner).to_owned();
        let dynamic_owner = self.symbols.source_type_name(dynamic_owner).to_owned();
        if !dynamic_reaches_lexical(&dynamic_owner, &lexical_owner, &self.symbols, facts) {
            return None;
        }
        Some(NativeObjectSuperTextSelection {
            lexical_owner,
            dynamic_owner,
        })
    }
}

#[cfg(test)]
#[path = "resolve_native_object_text_tests.rs"]
mod tests;
