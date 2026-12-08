//! A complete explicitly exported original-owner ABI of the CURRENT provider.
//! This proves neither SOURCE subtype storage nor arbitrary native operations.
//! `parents` exports complete transitive Java ancestry of the actual header;
//! it never infers Java finality or invocation capabilities.
use crate::facts::{
    ExternalApiCoverage, ExternalCrateTypeMappingFact, ExternalLibraryMode,
    ExternalLibraryPackFact, ExternalOriginalNumberOperations, ExternalOriginalOperationAbi,
    ExternalOriginalReferenceProviderFact, ExternalStringAbi, FactProvenance, FactSet,
};
use crate::java_ir::JavaType;
use crate::types::TypeEnv;

#[path = "native_date_original_provider.rs"]
mod native_date;
#[path = "native_file_original_provider.rs"]
mod native_file;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Recipe<'a> {
    External {
        fact: &'a ExternalOriginalReferenceProviderFact,
        pack: &'a ExternalLibraryPackFact,
        mapping: &'a ExternalCrateTypeMappingFact,
    },
    DefaultNativeFile(native_file::NativeFileRecipe),
    DefaultNativeDate(native_date::NativeDateRecipe),
    DefaultNativeUrl(crate::native_url_original_provider::NativeUrlRecipe),
    DefaultNativeCharacter(crate::native_character_original_provider::NativeCharacterRecipe),
    DefaultNativeFileInputStream(
        crate::native_file_input_stream_original_provider::NativeFileInputStreamRecipe,
    ),
    DefaultNativeUnixPath(crate::native_path_original_provider::NativePathRecipe),
    DefaultNativePrintWriter(crate::native_print_writer_original_provider::NativePrintWriterRecipe),
    DefaultNativeByteBuffer(crate::native_byte_buffer_original_provider::NativeByteBufferRecipe),
    DefaultNativeCharset(crate::native_charset_original_provider::NativeCharsetRecipe),
    DefaultNativeCoderValue(crate::native_coder_value_provider::Recipe),
    DefaultNativeCharsetCoder(crate::native_charset_coder_provider::Recipe),
}
/// A provider's logical operation owner need not be its concrete runtime class.
/// This is finite class metadata, never a grant to load or execute new classes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RuntimeClassPolicy<'a> {
    Singleton(&'a str),
    Finite(&'a [&'a str]),
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TextKind {
    Utf16Value,
    LogicalStringHeader,
}
/// ABI view, independent of metadata provenance. Native entries are compiled
/// finite operations, never fabricated ExternalLibraryPack facts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Operations<'a> {
    pub rust_target: &'a str,
    pub rust_type_name: &'a str,
    pub original: &'a str,
    pub identity: &'a str,
    pub equals: &'a str,
    pub hash: &'a str,
    pub equals_abi: ExternalOriginalOperationAbi,
    pub hash_abi: ExternalOriginalOperationAbi,
    pub text: &'a str,
    pub class: &'a str,
    pub parents: &'a str,
    pub sync_original: Option<&'a str>,
    pub number: Option<&'a ExternalOriginalNumberOperations>,
    pub text_kind: TextKind,
}
impl<'a> Recipe<'a> {
    pub(crate) fn operations(self) -> Operations<'a> {
        match self {
            Self::DefaultNativeCharsetCoder(recipe) => Operations {
                rust_target: "",
                rust_type_name: recipe.physical(false),
                original: "java_original_reference",
                identity: "java_reference_identity",
                equals: "java_object_equals",
                hash: "java_object_hash_code",
                equals_abi: ExternalOriginalOperationAbi::Value,
                hash_abi: ExternalOriginalOperationAbi::Value,
                text: "java_object_to_string",
                class: "java_original_class_name",
                parents: "java_original_class_parents",
                sync_original: Some("java_sync_original_reference"),
                number: None,
                text_kind: TextKind::LogicalStringHeader,
            },
            Self::DefaultNativeCoderValue(recipe) => Operations {
                rust_target: "", rust_type_name: recipe.physical(),
                original: "java_original_reference", identity: "java_reference_identity",
                equals: "java_object_equals", hash: "java_object_hash_code",
                equals_abi: ExternalOriginalOperationAbi::Value, hash_abi: ExternalOriginalOperationAbi::Value,
                text: "java_object_to_string", class: "java_original_class_name",
                parents: "java_original_class_parents", sync_original: Some("java_sync_original_reference"),
                number: None, text_kind: TextKind::LogicalStringHeader,
            },
            Self::DefaultNativeCharset(_) => Operations {
                rust_target: "",
                rust_type_name: "JavaNioCharsetCharset",
                original: "java_original_reference",
                identity: "java_reference_identity",
                equals: "java_object_equals",
                hash: "java_object_hash_code",
                equals_abi: ExternalOriginalOperationAbi::Value,
                hash_abi: ExternalOriginalOperationAbi::Value,
                text: "java_object_to_string",
                class: "java_original_class_name",
                parents: "java_original_class_parents",
                sync_original: Some("java_sync_original_reference"),
                number: None,
                text_kind: TextKind::LogicalStringHeader,
            },
            Self::DefaultNativeByteBuffer(_) => Operations {
                rust_target: "",
                rust_type_name: "JavaNioByteBuffer",
                original: "java_original_reference",
                identity: "java_reference_identity",
                equals: "java_object_equals",
                hash: "java_object_hash_code",
                equals_abi: ExternalOriginalOperationAbi::Value,
                hash_abi: ExternalOriginalOperationAbi::Value,
                text: "java_object_to_string_utf16",
                class: "java_original_class_name",
                parents: "java_original_class_parents",
                sync_original: Some("java_sync_original_reference"),
                number: None,
                text_kind: TextKind::Utf16Value,
            },
            Self::DefaultNativeUrl(_) => Operations {
                rust_target: "",
                rust_type_name: "JavaNetURL",
                original: "java_original_reference",
                identity: "java_reference_identity",
                equals: "java_object_equals",
                hash: "java_object_hash_code",
                equals_abi: ExternalOriginalOperationAbi::JavaResult,
                hash_abi: ExternalOriginalOperationAbi::JavaResult,
                text: "java_object_to_string",
                class: "java_original_class_name",
                parents: "java_original_class_parents",
                sync_original: Some("java_sync_original_reference"),
                number: None,
                text_kind: TextKind::LogicalStringHeader,
            },
            Self::DefaultNativeDate(_) => Operations {
                rust_target: "",
                rust_type_name: "JavaUtilDate",
                original: "java_original_reference",
                identity: "java_reference_identity",
                equals: "java_object_equals",
                hash: "java_object_hash_code",
                equals_abi: ExternalOriginalOperationAbi::Value,
                hash_abi: ExternalOriginalOperationAbi::Value,
                text: "java_object_to_string_utf16",
                class: "java_original_class_name",
                parents: "java_original_class_parents",
                sync_original: Some("java_sync_original_reference"),
                number: None,
                text_kind: TextKind::Utf16Value,
            },
            Self::DefaultNativePrintWriter(_) => Operations {
                rust_target: "",
                rust_type_name: "JavaIoPrintWriter",
                original: "java_original_reference",
                identity: "java_reference_identity",
                equals: "java_object_equals",
                hash: "java_object_hash_code",
                equals_abi: ExternalOriginalOperationAbi::Value,
                hash_abi: ExternalOriginalOperationAbi::Value,
                text: "java_object_to_string_utf16",
                class: "java_original_class_name",
                parents: "java_original_class_parents",
                sync_original: Some("java_sync_original_reference"),
                number: None,
                text_kind: TextKind::Utf16Value,
            },
            Self::DefaultNativeUnixPath(_) => Operations {
                rust_target: "",
                rust_type_name: "Path",
                original: "java_original_reference",
                identity: "java_reference_identity",
                equals: "java_object_equals",
                hash: "java_object_hash_code",
                equals_abi: ExternalOriginalOperationAbi::Value,
                hash_abi: ExternalOriginalOperationAbi::Value,
                text: "to_string",
                class: "java_original_class_name",
                parents: "java_original_class_parents",
                sync_original: Some("java_sync_original_reference"),
                number: None,
                text_kind: TextKind::LogicalStringHeader,
            },
            Self::External { fact, .. } => Operations {
                rust_target: &fact.rust_target,
                rust_type_name: &fact.rust_type_name,
                original: &fact.original,
                identity: &fact.identity,
                equals: &fact.equals,
                hash: &fact.hash,
                equals_abi: fact.equals_abi,
                hash_abi: fact.hash_abi,
                text: &fact.text,
                class: &fact.class,
                parents: &fact.parents,
                sync_original: fact.sync_original.as_deref(),
                number: fact.number.as_ref(),
                text_kind: TextKind::Utf16Value,
            },
            Self::DefaultNativeFileInputStream(_) => Operations {
                rust_target: "",
                rust_type_name: "FileInputStream",
                original: "java_original_reference",
                identity: "java_reference_identity",
                equals: "java_object_equals",
                hash: "java_object_hash_code",
                equals_abi: ExternalOriginalOperationAbi::Value,
                hash_abi: ExternalOriginalOperationAbi::Value,
                text: "java_object_to_string_utf16",
                class: "java_original_class_name",
                parents: "java_original_class_parents",
                sync_original: None,
                number: None,
                text_kind: TextKind::Utf16Value,
            },
            Self::DefaultNativeCharacter(_) => Operations {
                rust_target: "",
                rust_type_name: "JavaBoxedCharacter",
                original: "java_original_reference",
                identity: "java_reference_identity",
                equals: "java_object_equals",
                hash: "java_object_hash_code",
                equals_abi: ExternalOriginalOperationAbi::Value,
                hash_abi: ExternalOriginalOperationAbi::Value,
                text: "java_object_to_string_utf16",
                class: "java_original_class_name",
                parents: "java_original_class_parents",
                sync_original: Some("java_sync_original_reference"),
                number: None,
                text_kind: TextKind::Utf16Value,
            },
            Self::DefaultNativeFile(_) => Operations {
                rust_target: "",
                rust_type_name: "File",
                original: "java_original_reference",
                identity: "java_reference_identity",
                equals: "java_object_equals",
                hash: "java_object_hash_code",
                equals_abi: ExternalOriginalOperationAbi::Value,
                hash_abi: ExternalOriginalOperationAbi::Value,
                text: "java_object_to_string",
                class: "java_original_class_name",
                parents: "java_original_class_parents",
                sync_original: Some("java_sync_original_reference"),
                number: None,
                text_kind: TextKind::LogicalStringHeader,
            },
        }
    }
    pub(crate) fn pack(self) -> Option<&'a ExternalLibraryPackFact> {
        match self {
            Self::External { pack, .. } => Some(pack),
            _ => None,
        }
    }
    pub(crate) fn mapping(self) -> Option<&'a ExternalCrateTypeMappingFact> {
        match self {
            Self::External { mapping, .. } => Some(mapping),
            _ => None,
        }
    }
    pub(crate) fn is_default_native_date(self) -> bool {
        matches!(self, Self::DefaultNativeDate(_))
    }
    pub(crate) fn is_default_native_url(self) -> bool {
        matches!(self, Self::DefaultNativeUrl(_))
    }
    pub(crate) fn is_default_native_file(self) -> bool {
        matches!(self, Self::DefaultNativeFile(_))
    }
    pub(crate) fn is_default_native_character(self) -> bool {
        matches!(self, Self::DefaultNativeCharacter(_))
    }
    pub(crate) fn is_default_native_file_input_stream(self) -> bool {
        matches!(self, Self::DefaultNativeFileInputStream(_))
    }
    pub(crate) fn is_default_native_unix_path(self) -> bool {
        matches!(self, Self::DefaultNativeUnixPath(_))
    }
    pub(crate) fn is_default_native_print_writer(self) -> bool {
        matches!(self, Self::DefaultNativePrintWriter(_))
    }
    pub(crate) fn is_default_native_byte_buffer(self) -> bool {
        matches!(self, Self::DefaultNativeByteBuffer(_))
    }
    pub(crate) fn is_default_native_charset(self) -> bool {
        matches!(self, Self::DefaultNativeCharset(_))
    }
    pub(crate) fn charset_coder(self) -> Option<crate::native_charset_coder_provider::Recipe> {
        match self {
            Self::DefaultNativeCharsetCoder(recipe) => Some(recipe),
            _ => None,
        }
    }
    pub(crate) fn matches_emitted_owner_for_domain(self, rendered: &str, sync: bool) -> bool {
        if let Some(recipe) = self.charset_coder() {
            rendered == recipe.physical(sync)
        } else {
            self.matches_emitted_owner(rendered)
        }
    }
    pub(crate) fn runtime_class_policy(self) -> RuntimeClassPolicy<'a> {
        if let Some(recipe) = self.charset_coder() {
            RuntimeClassPolicy::Finite(charset_coder_runtime_classes(recipe.kind()))
        } else if self.is_default_native_charset() {
            RuntimeClassPolicy::Finite(
                crate::native_charset_class_metadata::charset_runtime_classes(),
            )
        } else if self.is_default_native_byte_buffer() {
            RuntimeClassPolicy::Finite(crate::native_byte_buffer_original_provider::RUNTIME_CLASSES)
        } else {
            RuntimeClassPolicy::Singleton(self.original_class_owner())
        }
    }
    /// Logical selection/cast target and original runtime Class are separate
    /// for interface operation views. Existing providers use one owner for both.
    pub(crate) fn original_class_owner(self) -> &'a str {
        if self.is_default_native_unix_path() {
            "sun.nio.fs.UnixPath"
        } else {
            self.owner()
        }
    }
    pub(crate) fn owner(self) -> &'a str {
        match self {
            Self::External { fact, .. } => &fact.type_name,
            Self::DefaultNativeFile(_) => "java.io.File",
            Self::DefaultNativeDate(_) => "java.util.Date",
            Self::DefaultNativeUrl(_) => "java.net.URL",
            Self::DefaultNativeCharacter(_) => "java.lang.Character",
            Self::DefaultNativeFileInputStream(_) => "java.io.FileInputStream",
            Self::DefaultNativeUnixPath(_) => "java.nio.file.Path",
            Self::DefaultNativePrintWriter(_) => "java.io.PrintWriter",
            Self::DefaultNativeByteBuffer(_) => "java.nio.ByteBuffer",
            Self::DefaultNativeCharset(_) => "java.nio.charset.Charset",
            Self::DefaultNativeCoderValue(recipe) => recipe.owner(),
            Self::DefaultNativeCharsetCoder(recipe) => recipe.owner(),
        }
    }
    pub(crate) fn physical_owner(self) -> String {
        match self {
            Self::External { fact, .. } => format!("{}::{}", fact.rust_target, fact.rust_type_name),
            Self::DefaultNativeFile(_) => "File".into(),
            Self::DefaultNativeDate(_) => "JavaUtilDate".into(),
            Self::DefaultNativeUrl(_) => "JavaNetURL".into(),
            Self::DefaultNativeCharacter(_) => "JavaBoxedCharacter".into(),
            Self::DefaultNativeFileInputStream(_) => "FileInputStream".into(),
            Self::DefaultNativeUnixPath(_) => "Path".into(),
            Self::DefaultNativePrintWriter(_) => "JavaIoPrintWriter".into(),
            Self::DefaultNativeByteBuffer(_) => "JavaNioByteBuffer".into(),
            Self::DefaultNativeCharset(_) => "JavaNioCharsetCharset".into(),
            Self::DefaultNativeCoderValue(recipe) => recipe.physical().into(),
            Self::DefaultNativeCharsetCoder(recipe) => recipe.physical(false).into(),
        }
    }
    /// Native facade emission declares these aliases for the same owning
    /// header. Callers must first select this CURRENT provider and prove the
    /// actual slot/namespace; a rendered alias alone grants no reference ABI.
    pub(crate) fn matches_emitted_owner(self, rendered: &str) -> bool {
        self.charset_coder().is_some_and(|recipe| {
            rendered == recipe.physical(false) || rendered == recipe.physical(true)
        }) || rendered == self.physical_owner()
            || match self {
                Self::DefaultNativeCharset(_) => rendered == "Charset",
                Self::DefaultNativeByteBuffer(_) => rendered == "ByteBuffer",
                _ => false,
            }
    }

    pub(crate) fn current(self, ty: &JavaType, env: &TypeEnv, facts: &FactSet) -> bool {
        selected(ty, env, facts) == Some(self)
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
    if let Some(native) = crate::native_charset_coder_provider::selected(owner, facts) {
        return Some(Recipe::DefaultNativeCharsetCoder(native));
    }
    if let Some(native) = crate::native_coder_value_provider::selected(owner, facts) {
        return Some(Recipe::DefaultNativeCoderValue(native));
    }
    if let Some(native) = native_date::selected(owner, facts) {
        return Some(Recipe::DefaultNativeDate(native));
    }
    if let Some(native) = crate::native_url_original_provider::selected(owner, facts) {
        return Some(Recipe::DefaultNativeUrl(native));
    }
    if let Some(native) = native_file::selected(owner, facts) {
        return Some(Recipe::DefaultNativeFile(native));
    }
    if let Some(native) = crate::native_character_original_provider::selected(owner, facts) {
        return Some(Recipe::DefaultNativeCharacter(native));
    }
    if let Some(native) = crate::native_file_input_stream_original_provider::selected(owner, facts)
    {
        return Some(Recipe::DefaultNativeFileInputStream(native));
    }
    if let Some(native) = crate::native_path_original_provider::selected(owner, facts) {
        return Some(Recipe::DefaultNativeUnixPath(native));
    }
    if let Some(native) = crate::native_print_writer_original_provider::selected(owner, facts) {
        return Some(Recipe::DefaultNativePrintWriter(native));
    }
    if let Some(native) = crate::native_byte_buffer_original_provider::selected(owner, facts) {
        return Some(Recipe::DefaultNativeByteBuffer(native));
    }
    if let Some(native) = crate::native_charset_original_provider::selected(owner, facts) {
        return Some(Recipe::DefaultNativeCharset(native));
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
    Some(Recipe::External {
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
    let operation_abi_keys = ["equals-abi", "hash-abi"];
    let number_keys = ["number-int", "number-long", "number-float", "number-double"];
    for token in metadata {
        let Some((key, value)) = token.split_once('=') else {
            return Err("original-reference fields require key=value".into());
        };
        if (!mandatory.contains(&key)
            && !number_keys.contains(&key)
            && !operation_abi_keys.contains(&key))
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
    let operation_abi = |key| match fields.get(key).copied() {
        None | Some("value") => Ok(ExternalOriginalOperationAbi::Value),
        Some("java-result") => Ok(ExternalOriginalOperationAbi::JavaResult),
        _ => Err("Object operation ABI must be value or java-result".to_string()),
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
        equals_abi: operation_abi("equals-abi")?,
        hash_abi: operation_abi("hash-abi")?,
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

/// Concrete runtime classes are taken from the authenticated finite metadata
/// packet. This filters observed classes; it grants no factories or loading.
fn charset_coder_runtime_classes(
    kind: crate::native_charset_coder_provider::Kind,
) -> &'static [&'static str] {
    static CLASSES: std::sync::OnceLock<[Vec<&'static str>; 2]> = std::sync::OnceLock::new();
    let rows = CLASSES.get_or_init(|| {
        std::array::from_fn(|index| {
            let kind = crate::native_charset_coder_provider::Kind::ALL[index];
            let suffix = if index == 0 { "$Encoder" } else { "$Decoder" };
            let classes: Vec<_> = crate::native_charset_class_metadata::builtin_coder_rows()
                .iter()
                .filter(|row| {
                    row.actual_class.ends_with(suffix) && row.parents.contains(&kind.owner())
                })
                .map(|row| row.actual_class)
                .collect();
            assert_eq!(
                classes.len(),
                6,
                "six observed mandatory builtin coder classes"
            );
            classes
        })
    });
    &rows[if kind == crate::native_charset_coder_provider::Kind::Encoder {
        0
    } else {
        1
    }]
}
