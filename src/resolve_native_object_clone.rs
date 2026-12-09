//! Protected Object.clone selection. This proves lookup, never shallow-copy storage.
use super::*;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct NativeObjectSuperCloneSelection {
    pub(crate) lexical_owner: String,
    pub(crate) dynamic_owner: String,
    pub(crate) native_cloneable: bool,
    /// Java layout declarations, including empty ancestors. This is not a
    /// field-copy, owning-header or allocation capability.
    pub(crate) dynamic_source_owners: Vec<String>,
}

fn provider(owner: &str, facts: &FactSet) -> bool {
    let effective = crate::effective_facts::EffectiveFacts::new(facts);
    let replaced = |p| {
        matches!(
            p,
            FactProvenance::UserOverride | FactProvenance::ExternalLibraryPack
        )
    };
    !crate::native_jdk_string::replacement_backend_selected(owner, &effective)
        && !facts
            .hierarchy_overrides
            .iter()
            .any(|f| f.type_name == owner && replaced(f.provenance))
        && !facts
            .external_api_effect_for_call(Some(owner), "clone", &[])
            .is_some_and(|f| replaced(f.provenance))
        && !facts
            .facade_abi_for_external_call(owner, "clone", 0, &[])
            .is_some_and(|f| replaced(f.provenance))
        && !facts
            .external_rust_result_for_receiver(Some(owner), "clone", Some(0))
            .is_some_and(|f| replaced(f.provenance))
        && !facts
            .external_rust_return_type_for_receiver(Some(owner), "clone", Some(0))
            .is_some_and(|f| replaced(f.provenance))
        && !facts
            .external_crate_api_mapping_for_receiver(owner, "clone", Some(0))
            .is_some_and(|f| replaced(f.provenance))
}

/// Start at the lexical declaration, not an inherited body's emitted subtype.
fn reaches_native_clone(
    lexical: &str,
    symbols: &ProgramSymbols,
    env: &TypeEnv,
    facts: &FactSet,
) -> bool {
    if env.is_type_parameter_name("java")
        || env.local_type_prefix_blocks("java")
        || !provider("java.lang.Object", facts)
    {
        return false;
    }
    let mut owner = symbols.source_type_name(lexical).to_owned();
    let mut seen = HashSet::new();
    loop {
        if !seen.insert(owner.clone())
            || symbols.source_type_kind(&owner) != Some(TypeKind::Class)
            || symbols.current_unique_original_owner(&owner).is_none()
            || !provider(&owner, facts)
        {
            return false;
        }
        let Some(parent) = symbols.extends_type_by_type.get(&owner) else {
            // JLS implicit superclass: a SOURCE declaration named Object still
            // extends the genuine java.lang.Object when no extends is written.
            return symbols.source_type_kind("java.lang.Object").is_none();
        };
        let JavaType::Named { name, args } = parent else {
            return false;
        };
        if name == "java.lang.Object" && args.is_empty() && symbols.source_type_kind(name).is_none()
        {
            return true;
        }
        let parent_owner = symbols.source_type_name(name);
        if symbols.source_type_kind(parent_owner).is_none() {
            return false;
        }
        // Any real SOURCE zero-arg declaration owns this super slot. Keep its
        // ordinary lexical helper, even when its return is covariant.
        if symbols
            .methods_by_type
            .get(parent_owner)
            .into_iter()
            .flatten()
            .any(|m| m.java_name == "clone" && m.params.is_empty() && !m.inherited_contract)
        {
            return false;
        }
        owner = parent_owner.to_owned();
    }
}

fn dynamic_source_owners(
    dynamic: &str,
    symbols: &ProgramSymbols,
    facts: &FactSet,
) -> Option<Vec<String>> {
    let mut owner = symbols.source_type_name(dynamic).to_owned();
    let mut owners = Vec::new();
    let mut seen = HashSet::new();
    loop {
        if !seen.insert(owner.clone())
            || symbols.source_type_kind(&owner) != Some(TypeKind::Class)
            || symbols.current_unique_original_owner(&owner).is_none()
            || !provider(&owner, facts)
        {
            return None;
        }
        owners.push(owner.clone());
        let Some(parent) = symbols.extends_type_by_type.get(&owner) else {
            return (symbols.source_type_kind("java.lang.Object").is_none()
                && provider("java.lang.Object", facts))
            .then_some(owners);
        };
        let JavaType::Named { name, args } = parent else {
            return None;
        };
        if name == "java.lang.Object"
            && args.is_empty()
            && symbols.source_type_kind(name).is_none()
            && provider(name, facts)
        {
            return Some(owners);
        }
        let parent = symbols.source_type_name(name);
        if symbols.source_type_kind(parent).is_none() {
            return None;
        }
        owner = parent.to_owned();
    }
}

fn cloneable(dynamic: &str, symbols: &ProgramSymbols, facts: &FactSet) -> Option<bool> {
    let mut pending = vec![symbols.source_type_name(dynamic).to_owned()];
    let mut seen = HashSet::new();
    let mut unknown = false;
    while let Some(owner) = pending.pop() {
        if !seen.insert(owner.clone()) {
            continue;
        }
        if owner == "java.lang.Cloneable" && symbols.source_type_kind(&owner).is_none() {
            return provider(&owner, facts).then_some(true);
        }
        if owner == "java.lang.Object" && symbols.source_type_kind(&owner).is_none() {
            continue;
        }
        if symbols.source_type_kind(&owner).is_none() {
            unknown = true;
            continue;
        }
        if symbols.current_unique_original_owner(&owner).is_none() || !provider(&owner, facts) {
            return None;
        }
        if let Some(parent) = symbols.extends_type_by_type.get(&owner) {
            let JavaType::Named { name, .. } = parent else {
                return None;
            };
            pending.push(symbols.source_type_name(name).to_owned());
        }
        for parent in symbols
            .implements_type_by_type
            .get(&owner)
            .into_iter()
            .flatten()
        {
            let JavaType::Named { name, .. } = parent else {
                return None;
            };
            // Qualification normally happened in the original TYPE namespace.
            // An unshadowed implicit java.lang import is also unambiguous.
            let name = if name == "Cloneable" && symbols.source_type_kind(name).is_none() {
                "java.lang.Cloneable"
            } else {
                name
            };
            pending.push(symbols.source_type_name(name).to_owned());
        }
    }
    (!unknown).then_some(false)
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
    if !matches!(receiver, Some(Expr::Super))
        || name != "clone"
        || !args.is_empty()
        || !types.is_empty()
        || !explicit.is_empty()
        || !reaches_native_clone(lexical, symbols, env, facts)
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
        java_name: "clone".into(),
        rust_name: "clone".into(),
        params: vec![],
        return_type: JavaType::Named {
            name: "java.lang.Object".into(),
            args: vec![],
        },
        is_static: false,
        declared_throws: vec![JavaType::Named {
            name: "java.lang.CloneNotSupportedException".into(),
            args: vec![],
        }],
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

impl SourceSymbols {
    pub(crate) fn native_object_super_clone_selection(
        &self,
        expr: &Expr,
        lexical_owner: &str,
        dynamic_owner: &str,
        env: &TypeEnv,
        facts: &FactSet,
    ) -> Option<NativeObjectSuperCloneSelection> {
        let Expr::Call {
            receiver: Some(receiver),
            name,
            args,
            resolved: Some(call),
            ..
        } = expr
        else {
            return None;
        };
        if !matches!(receiver.as_ref(), Expr::Super)
            || name != "clone"
            || !args.is_empty()
            || !call.invocation_is_consistent()
            || call.declaring_type != "java.lang.Object"
            || call.kind != CallKind::Instance
            || call.rust_name != "clone"
            || !call.arg_target_types.is_empty()
            || !reaches_native_clone(lexical_owner, &self.symbols, env, facts)
        {
            return None;
        }
        let receipt = call.invocation.as_ref()?;
        if !receipt.structurally_valid()
            || receipt.declaration.declaring_type != "java.lang.Object"
            || receipt.declaration.java_name != "clone"
            || !receipt.declaration.declared_params.is_empty()
        {
            return None;
        }
        let lexical_owner = self.symbols.source_type_name(lexical_owner).to_owned();
        let dynamic_owner = self.symbols.source_type_name(dynamic_owner).to_owned();
        if dynamic_owner != lexical_owner
            && self
                .symbols
                .source_subtype_distance(&dynamic_owner, &lexical_owner, facts)
                .is_none()
        {
            return None;
        }
        Some(NativeObjectSuperCloneSelection {
            dynamic_source_owners: dynamic_source_owners(&dynamic_owner, &self.symbols, facts)?,
            native_cloneable: cloneable(&dynamic_owner, &self.symbols, facts)?,
            lexical_owner,
            dynamic_owner,
        })
    }
}

#[cfg(test)]
#[path = "resolve_native_object_clone_tests.rs"]
mod tests;
