//! A complete explicitly exported original-owner ABI of the CURRENT provider.
//! This proves neither SOURCE subtype storage nor arbitrary native operations.
//! `parents` exports complete transitive Java ancestry of the actual header;
//! it never infers Java finality or invocation capabilities.
use crate::facts::{
    ExternalApiCoverage, ExternalCrateTypeMappingFact, ExternalLibraryMode,
    ExternalLibraryPackFact, ExternalOriginalNumberOperations,
    ExternalOriginalReferenceProviderFact, ExternalStringAbi, FactProvenance, FactSet,
};
use crate::java_ir::JavaType;
use crate::types::TypeEnv;

#[derive(Debug, Clone, Copy)]
pub(crate) struct Recipe<'a> {
    fact: &'a ExternalOriginalReferenceProviderFact,
    pack: &'a ExternalLibraryPackFact,
    mapping: &'a ExternalCrateTypeMappingFact,
}
impl<'a> Recipe<'a> {
    pub(crate) fn operations(self) -> &'a ExternalOriginalReferenceProviderFact {
        self.fact
    }
    pub(crate) fn pack(self) -> &'a ExternalLibraryPackFact {
        self.pack
    }
    pub(crate) fn mapping(self) -> &'a ExternalCrateTypeMappingFact {
        self.mapping
    }
    pub(crate) fn owner(self) -> &'a str {
        &self.fact.type_name
    }
    pub(crate) fn physical_owner(self) -> String {
        format!("{}::{}", self.fact.rust_target, self.fact.rust_type_name)
    }
    /// Replays the selected provider, never a clone or name-only permission.
    pub(crate) fn current(self, ty: &JavaType, env: &TypeEnv, facts: &FactSet) -> bool {
        selected(ty, env, facts).is_some_and(|now| {
            now.fact == self.fact && now.pack == self.pack && now.mapping == self.mapping
        })
    }
}

pub(crate) fn selected<'a>(ty: &JavaType, env: &TypeEnv, facts: &'a FactSet) -> Option<Recipe<'a>> {
    let JavaType::Named { name, args } = crate::types::without_nullable(ty) else {
        return None;
    };
    if !args.is_empty() {
        return None;
    }
    let prefix = name.split('.').next()?;
    if env.is_type_parameter_name(name)
        || env.is_type_parameter_name(prefix)
        || env.local_type_prefix_blocks(prefix)
        || crate::call_plan::java_type_owner_is_parsed_source(name, env, facts)
    {
        return None;
    }
    let scope = env.scoped_type_prefix_bindings();
    if name.contains('.') && scope.is_some_and(|scope| scope.get(prefix).is_some()) {
        return None;
    }
    let scoped_owner = scope.and_then(|scope| scope.get(name));
    if scoped_owner.is_some_and(|owner| owner.is_none()) {
        return None;
    }
    let owner = env
        .static_type_alias(name)
        .or_else(|| scoped_owner.flatten())
        .unwrap_or(name);
    if scoped_owner.is_some_and(|selected| selected.as_deref() != Some(owner)) {
        return None;
    }
    let effective = crate::effective_facts::EffectiveFacts::new(facts);
    if facts.hierarchy_overrides.iter().any(|row| {
        matches!(
            row.provenance,
            FactProvenance::UserOverride | FactProvenance::ParsedSource
        ) && (row.type_name == owner
            || (!owner.contains('.') && row.type_name.rsplit('.').next() == Some(owner)))
    }) {
        return None;
    }
    if effective.parsed_source_controls_native_carrier(&JavaType::Named {
        name: owner.into(),
        args: vec![],
    }) {
        return None;
    }
    let pack = facts.external_rust_crate_mapping_pack_for_type(owner)?;
    let mapping = facts.external_crate_type_mapping_for(owner)?;
    if pack.mode != ExternalLibraryMode::RustCrateMapping
        || pack.coverage != ExternalApiCoverage::Mapped
        || pack.provenance != FactProvenance::ExternalLibraryPack
        || mapping.provenance != FactProvenance::ExternalLibraryPack
    {
        return None;
    }
    let matches = |row: &&ExternalOriginalReferenceProviderFact| {
        row.provenance == FactProvenance::ExternalLibraryPack
            && row.pack_name == pack.pack_name
            && (owner == row.type_name
                || (!owner.contains('.') && row.type_name.rsplit('.').next() == Some(owner)))
    };
    let mut rows = facts
        .external_original_reference_provider_facts
        .iter()
        .filter(matches);
    let fact = rows.next()?;
    if !well_formed(fact) {
        return None;
    }
    // Merges repeat equal evidence. Conflicting positive contracts decline.
    if rows.any(|other| other != fact)
        || fact.rust_target != pack.rust_target.as_deref()?
        || fact.string_abi != pack.string_abi
        || fact.type_name != mapping.type_name
        || fact.rust_type_name != mapping.rust_type_name
        || !fact.type_name.contains('.')
    {
        return None;
    }
    // Recheck canonical owner as well: a simple alias cannot borrow one pack's
    // exports when the qualified selected provider has been replaced.
    if facts.external_rust_crate_mapping_pack_for_type(&fact.type_name)? != pack
        || facts.external_crate_type_mapping_for(&fact.type_name)? != mapping
    {
        return None;
    }
    Some(Recipe {
        fact,
        pack,
        mapping,
    })
}

fn well_formed(fact: &ExternalOriginalReferenceProviderFact) -> bool {
    rust_path(&fact.rust_target)
        && rust_path(&fact.rust_type_name)
        && fact.string_abi == ExternalStringAbi::Utf16
        && [
            &fact.original,
            &fact.identity,
            &fact.equals,
            &fact.hash,
            &fact.text,
            &fact.class,
            &fact.parents,
        ]
        .into_iter()
        .all(|method| identifier(method))
        && fact
            .sync_original
            .as_ref()
            .is_none_or(|method| identifier(method))
        && fact.number.as_ref().is_none_or(|number| {
            [&number.int, &number.long, &number.float, &number.double]
                .into_iter()
                .all(|method| identifier(method))
        })
}

fn identifier(value: &str) -> bool {
    let mut chars = value.chars();
    chars
        .next()
        .is_some_and(|c| c == '_' || c.is_ascii_alphabetic())
        && chars.all(|c| c == '_' || c.is_ascii_alphanumeric())
}
fn rust_path(value: &str) -> bool {
    value.split("::").all(identifier)
}

pub(crate) fn parse_fact(
    pack: &str,
    owner: &str,
    metadata: &[&str],
) -> Result<ExternalOriginalReferenceProviderFact, String> {
    let mut fields = std::collections::BTreeMap::new();
    let mandatory = [
        "target",
        "rust-type",
        "string-abi",
        "original",
        "identity",
        "equals",
        "hash",
        "text",
        "class",
        "parents",
        "sync-original",
    ];
    let number_keys = ["number-int", "number-long", "number-float", "number-double"];
    for token in metadata {
        let Some((key, value)) = token.split_once('=') else {
            return Err("original-reference fields require key=value".into());
        };
        if (!mandatory.contains(&key) && !number_keys.contains(&key))
            || value.is_empty()
            || fields.insert(key, value).is_some()
        {
            return Err("unknown, empty or duplicate original-reference field".into());
        }
    }
    if mandatory.iter().any(|key| !fields.contains_key(key)) {
        return Err("original-reference requires every ABI field including explicit sync-original=none or method".into());
    }
    let number_count = number_keys
        .iter()
        .filter(|key| fields.contains_key(**key))
        .count();
    if number_count != 0 && number_count != 4 {
        return Err("Number invocation requires all four explicit number operations".into());
    }
    let number = if number_count == 4 {
        if number_keys.iter().any(|key| !identifier(fields[key])) {
            return Err("Number operations must name finite inherent methods".into());
        }
        Some(ExternalOriginalNumberOperations {
            int: fields["number-int"].into(),
            long: fields["number-long"].into(),
            float: fields["number-float"].into(),
            double: fields["number-double"].into(),
        })
    } else {
        None
    };
    if !owner.contains('.')
        || !owner.split('.').all(identifier)
        || !pack.split('.').all(identifier)
        || !rust_path(fields["target"])
        || !rust_path(fields["rust-type"])
    {
        return Err(
            "original-reference requires qualified Java owner and finite provider Rust paths"
                .into(),
        );
    }
    for key in [
        "original", "identity", "equals", "hash", "text", "class", "parents",
    ] {
        if !identifier(fields[key]) {
            return Err("original-reference operations must name inherent methods".into());
        }
    }
    let string_abi = match fields["string-abi"] {
        "utf16" => ExternalStringAbi::Utf16,
        _ => return Err("original-reference text ABI must explicitly be utf16".into()),
    };
    let sync_original = match fields["sync-original"] {
        "none" => None,
        method if identifier(method) => Some(method.into()),
        _ => return Err("sync-original must be none or an explicit inherent operation".into()),
    };
    Ok(ExternalOriginalReferenceProviderFact {
        pack_name: pack.into(),
        type_name: owner.into(),
        rust_target: fields["target"].into(),
        rust_type_name: fields["rust-type"].into(),
        string_abi,
        original: fields["original"].into(),
        identity: fields["identity"].into(),
        equals: fields["equals"].into(),
        hash: fields["hash"].into(),
        text: fields["text"].into(),
        class: fields["class"].into(),
        parents: fields["parents"].into(),
        sync_original,
        number,
        provenance: FactProvenance::ExternalLibraryPack,
    })
}

#[cfg(test)]
#[path = "external_original_reference_provider_tests.rs"]
mod tests;
