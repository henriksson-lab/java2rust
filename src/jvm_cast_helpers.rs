//! Compiler-owned, standalone CHECKCAST/INSTANCEOF definitions. No original declaration,
//! SOURCE algorithm, unchecked cast or platform-name execution grant is minted.
use crate::{
    jvm_class_metadata,
    jvm_source_scaffold::{ExpectedDefinitionClosure, SourceUnit},
    original_java_authority::{
        ReferenceTypeTarget, ResultUseTarget, TypeOperationCompletion, VerifiedOriginalEnvironment,
    },
};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::PathBuf,
    sync::Arc,
};

pub(crate) const METHOD_DESCRIPTOR: &str = "(Ljava/lang/Object;)Ljava/lang/Object;";
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum HelperOperation {
    CheckCast,
    InstanceOf,
}
impl HelperOperation {
    pub(crate) fn descriptor(self) -> &'static str {
        match self {
            Self::CheckCast => METHOD_DESCRIPTOR,
            Self::InstanceOf => "(Ljava/lang/Object;)Z",
        }
    }
    pub(crate) fn opcode(self) -> u8 {
        match self {
            Self::CheckCast => 0xc0,
            Self::InstanceOf => 0xc1,
        }
    }
    pub(crate) fn return_opcode(self) -> u8 {
        match self {
            Self::CheckCast => 0xb0,
            Self::InstanceOf => 0xac,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
struct CastSpec {
    name: String,
    operation: HelperOperation,
    target: ReferenceTypeTarget,
}
#[derive(Clone)]
pub(crate) struct CastHelperPlan {
    environment: Arc<VerifiedOriginalEnvironment>,
    binary: Option<String>,
    methods: Vec<CastSpec>,
}
fn java_target(target: &ReferenceTypeTarget) -> Result<String, String> {
    if !target.is_public()
        || !target.is_top_level()
        || !target.enclosing().is_empty()
        || target.component_binary() != target.component_canonical()
        || target.component_binary().is_empty()
        || target.component_binary().split('.').any(str::is_empty)
        || target
            .component_binary()
            .chars()
            .any(|c| c.is_control() || c.is_whitespace() || ";/[](){}<>\\\"'".contains(c))
    {
        return Err("cast target is not a genuine nameable public top-level type".into());
    }
    match target.origin() {
        "SOURCE"
            if target.source_declaration().is_some() && target.component_module().is_empty() => {}
        "CLASS"
            if target.source_declaration().is_none() && !target.component_module().is_empty() => {}
        _ => return Err("cast target origin/module/declaration is outside helper profile".into()),
    }
    let depth = usize::try_from(target.array_depth()).map_err(|_| "cast array depth overflow")?;
    if depth > 255 {
        return Err("cast array depth exceeds JVM limit".into());
    }
    let descriptor = format!(
        "{}L{};",
        "[".repeat(depth),
        target.component_binary().replace('.', "/")
    );
    if target.descriptor() != descriptor {
        return Err("cast descriptor/component identity differs".into());
    }
    if !matches!(
        jvm_class_metadata::field_descriptor(&descriptor)?,
        jvm_class_metadata::ValueType::Reference(_)
    ) {
        return Err("cast target is not a reference".into());
    }
    Ok(format!(
        "{}{}",
        target.component_canonical(),
        "[]".repeat(depth)
    ))
}
impl CastHelperPlan {
    pub(crate) fn build(
        environment: Arc<VerifiedOriginalEnvironment>,
        units: &[SourceUnit],
    ) -> Result<Self, String> {
        environment.validate_unchanged()?;
        let mut originals = vec![];
        let mut binaries = BTreeSet::new();
        fn names(types: &[crate::java_ir::TypeDecl], out: &mut BTreeSet<String>) {
            for owner in types {
                if let Some(n) = &owner.source_names {
                    out.insert(n.binary.clone());
                }
                for member in &owner.members {
                    if let crate::java_ir::Member::Type(child) = member {
                        names(std::slice::from_ref(child), out);
                    }
                }
            }
        }
        for unit in units {
            let parsed = crate::parser::parse_java_source(unit.source());
            if parsed.diagnostics.has_errors() {
                return Err("cast helper source census does not parse".into());
            }
            environment.bind_index(unit.path(), &parsed.original_syntax)?;
            names(&parsed.program.types, &mut binaries);
            originals.extend(parsed.program.types);
        }
        let mut candidates = Vec::new();
        for row in environment.result_use_inventory()? {
            for target in row.targets() {
                candidates.push((HelperOperation::CheckCast, target.clone()));
            }
        }
        for row in environment.type_operation_inventory()? {
            let operation = match row.completion() {
                TypeOperationCompletion::ReferenceCast => HelperOperation::CheckCast,
                TypeOperationCompletion::InstanceOf => HelperOperation::InstanceOf,
                TypeOperationCompletion::ObjectIdentity => continue,
            };
            let target = row
                .reference_target()
                .ok_or("checked type operator has no reference target")?;
            candidates.push((operation, target.clone()));
        }
        for row in environment.iteration_inventory()? {
            for target in row.element_targets() {
                candidates.push((HelperOperation::CheckCast, target.clone()));
            }
        }
        let mut identities: BTreeMap<String, ReferenceTypeTarget> = BTreeMap::new();
        let mut targets: BTreeMap<(HelperOperation, String), ReferenceTypeTarget> = BTreeMap::new();
        for (operation, target) in candidates {
            // Unsupported access shapes stay absent. A consumer requesting such
            // an operation gets a frontier, never an identity/no-check grant.
            if java_target(&target).is_err() {
                continue;
            }
            if let Some(id) = target.source_declaration() {
                let matching = originals
                    .iter()
                    .filter(|owner| {
                        owner.source_names.as_ref().is_some_and(|n| {
                            n.original_declaration.as_ref() == Some(id)
                                && n.binary == target.component_binary()
                                && n.canonical == target.component_canonical()
                        }) && id.matches_type_declaration(owner)
                    })
                    .count();
                if matching != 1 {
                    return Err(
                        "type helper Source target is not in exact original top-level census"
                            .into(),
                    );
                }
            }
            if let Some(old) = identities.get(target.descriptor()) {
                if old != &target {
                    return Err("one type descriptor has conflicting target authority".into());
                }
            } else {
                identities.insert(target.descriptor().into(), target.clone());
            }
            targets.insert((operation, target.descriptor().into()), target);
        }
        let methods = targets
            .into_iter()
            .enumerate()
            .map(|(i, ((operation, _), target))| CastSpec {
                name: format!(
                    "{}_{i:04}",
                    match operation {
                        HelperOperation::CheckCast => "cast",
                        HelperOperation::InstanceOf => "instanceof",
                    }
                ),
                operation,
                target,
            })
            .collect::<Vec<_>>();
        let binary = if methods.is_empty() {
            None
        } else {
            let mut digest = Sha256::new();
            for unit in units {
                digest.update(unit.path().to_string_lossy().as_bytes());
                digest.update([0]);
                digest.update(unit.source().as_bytes());
                digest.update([0]);
            }
            for spec in &methods {
                digest.update([spec.operation.opcode()]);
                digest.update(spec.target.descriptor().as_bytes());
                digest.update([0]);
            }
            let seed = format!("{:x}", digest.finalize());
            // A named compilation unit cannot refer to a type in the unnamed
            // package. Select this only from genuine public top-level targets;
            // named-only worlds keep their existing isolated package scope.
            let unnamed = methods.iter().any(|spec| {
                spec.target.origin() == "SOURCE" && !spec.target.component_canonical().contains('.')
            });
            let namespace = if unnamed { "" } else { "java2rust.generated." };
            let base = format!("{namespace}ResultCastSupport_{}", &seed[..20]);
            let mut candidate = base.clone();
            let mut suffix = 0u64;
            while binaries.contains(&candidate) {
                suffix = suffix
                    .checked_add(1)
                    .ok_or("cast helper collision overflow")?;
                candidate = format!("{base}_{suffix}");
            }
            Some(candidate)
        };
        environment.validate_unchanged()?;
        Ok(Self {
            environment,
            binary,
            methods,
        })
    }
    pub(crate) fn generated_source(&self) -> Result<Option<(PathBuf, String)>, String> {
        let Some(binary) = &self.binary else {
            return Ok(None);
        };
        let (package, simple) = binary
            .rsplit_once('.')
            .map_or((None, binary.as_str()), |(package, simple)| {
                (Some(package), simple)
            });
        let mut source = package
            .map(|package| format!("package {package};\n"))
            .unwrap_or_default();
        source.push_str(&format!(
            "public final class {simple} {{\n private {simple}() {{}}\n"
        ));
        for spec in &self.methods {
            let target = java_target(&spec.target)?;
            source.push_str(&match spec.operation {
                HelperOperation::CheckCast => format!(" public static java.lang.Object {}(java.lang.Object value) {{ return ({target})value; }}\n", spec.name),
                HelperOperation::InstanceOf => format!(" public static boolean {}(java.lang.Object value) {{ return value instanceof {target}; }}\n", spec.name),
            });
        }
        source.push_str("}\n");
        Ok(Some((
            PathBuf::from(format!("{}.java", binary.replace('.', "/"))),
            source,
        )))
    }
    pub(crate) fn authenticate(
        &self,
        classes: &BTreeMap<String, Arc<[u8]>>,
    ) -> Result<CastHelperCatalog, String> {
        let Some(binary) = &self.binary else {
            return Ok(CastHelperCatalog {
                environment: Some(self.environment.clone()),
                class: None,
            });
        };
        let bytes = classes
            .get(binary)
            .ok_or("compiled cast helper definition missing")?
            .clone();
        let header = jvm_class_metadata::parse(&bytes)?;
        let expected = self
            .methods
            .iter()
            .map(|m| (m.name.clone(), (m.operation, m.target.descriptor().into())))
            .collect();
        header.validate_type_helper(binary, &expected)?;
        let mut source_dependencies = BTreeMap::new();
        for spec in &self.methods {
            if spec.target.source_declaration().is_some() {
                let name = spec.target.component_binary();
                let target_bytes = classes
                    .get(name)
                    .ok_or("compiled Source cast component missing")?;
                let target_header = jvm_class_metadata::parse(target_bytes)?;
                if target_header.binary_name() != name
                    || target_header.flags() & 1 == 0
                    || target_header.nest_host().is_some()
                {
                    return Err("compiled Source cast component is not the selected public top-level definition".into());
                }
                source_dependencies.insert(name.into(), target_bytes.clone());
            }
        }
        let class = CastHelperClassKey {
            definition: Arc::new(CastDefinition {
                binary: binary.clone(),
                bytes,
                methods: self.methods.clone(),
                source_dependencies,
            }),
        };
        Ok(CastHelperCatalog {
            environment: Some(self.environment.clone()),
            class: Some(class),
        })
    }
}
struct CastDefinition {
    binary: String,
    bytes: Arc<[u8]>,
    methods: Vec<CastSpec>,
    source_dependencies: BTreeMap<String, Arc<[u8]>>,
}
/// Arc identity is the private catalog/definition nonce. Identical class bytes
/// from a second independently compiled closure cannot impersonate this key.
#[derive(Clone)]
pub(crate) struct CastHelperClassKey {
    definition: Arc<CastDefinition>,
}
impl PartialEq for CastHelperClassKey {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.definition, &other.definition)
    }
}
impl Eq for CastHelperClassKey {}
impl std::fmt::Debug for CastHelperClassKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("CompilerCastHelper")
            .field(&self.binary_name())
            .finish()
    }
}
impl CastHelperClassKey {
    pub(crate) fn binary_name(&self) -> &str {
        &self.definition.binary
    }
    pub(crate) fn validate_method(&self, name: &str, descriptor: &str) -> Result<(), String> {
        self.method_operation(name, descriptor).map(|_| ())
    }
    pub(crate) fn method_operation(
        &self,
        name: &str,
        descriptor: &str,
    ) -> Result<HelperOperation, String> {
        let mut matching = self
            .definition
            .methods
            .iter()
            .filter(|m| m.name == name && m.operation.descriptor() == descriptor);
        let found = matching
            .next()
            .ok_or("method is not an authenticated mechanical type helper")?;
        if matching.next().is_some() {
            return Err("ambiguous authenticated mechanical type helper".into());
        }
        Ok(found.operation)
    }
    pub(crate) fn validate_in(&self, expected: &ExpectedDefinitionClosure) -> Result<(), String> {
        expected.cast_helpers().validate_class_key(self)?;
        if expected.class_bytes(self.binary_name()) != Some(self.definition.bytes.as_ref()) {
            return Err("cast helper bytes differ from same expected definition closure".into());
        }
        for (name, bytes) in &self.definition.source_dependencies {
            if expected.class_bytes(name) != Some(bytes.as_ref()) {
                return Err("cast target Source definition differs from helper world".into());
            }
        }
        Ok(())
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct CastHelperMethodKey {
    owner: CastHelperClassKey,
    name: String,
    target_descriptor: String,
    operation: HelperOperation,
}
impl CastHelperMethodKey {
    pub(crate) fn owner(&self) -> &CastHelperClassKey {
        &self.owner
    }
    pub(crate) fn name(&self) -> &str {
        &self.name
    }
    pub(crate) fn descriptor(&self) -> &'static str {
        self.operation.descriptor()
    }
    pub(crate) fn operation(&self) -> HelperOperation {
        self.operation
    }
    pub(crate) fn target_descriptor(&self) -> &str {
        &self.target_descriptor
    }
}
#[derive(Clone, Default)]
pub(crate) struct CastHelperCatalog {
    environment: Option<Arc<VerifiedOriginalEnvironment>>,
    class: Option<CastHelperClassKey>,
}
impl std::fmt::Debug for CastHelperCatalog {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CastHelperCatalog")
            .field("class", &self.class)
            .finish()
    }
}
impl CastHelperCatalog {
    pub(crate) fn empty() -> Self {
        Self::default()
    }
    pub(crate) fn matches_environment(&self, environment: &VerifiedOriginalEnvironment) -> bool {
        self.environment
            .as_ref()
            .is_some_and(|own| own.same_owned_execution(environment))
    }
    pub(crate) fn validate_environment(
        &self,
        environment: &VerifiedOriginalEnvironment,
    ) -> Result<(), String> {
        if !self.matches_environment(environment) {
            return Err("cast helper catalog belongs to another owned original execution".into());
        }
        Ok(())
    }
    pub(crate) fn class_key(&self) -> Option<&CastHelperClassKey> {
        self.class.as_ref()
    }
    pub(crate) fn validate_class_key(&self, key: &CastHelperClassKey) -> Result<(), String> {
        if self.class.as_ref() != Some(key) {
            return Err("cast helper key belongs to another definition catalog".into());
        }
        Ok(())
    }
    pub(crate) fn validate_member(
        &self,
        key: &CastHelperClassKey,
        name: &str,
        descriptor: &str,
    ) -> Result<(), String> {
        self.validate_class_key(key)?;
        key.validate_method(name, descriptor)
    }
    pub(crate) fn method_for_target(
        &self,
        target: &ResultUseTarget,
    ) -> Option<CastHelperMethodKey> {
        self.method_for_reference_target(target, HelperOperation::CheckCast)
    }
    /// Target metadata selects a mechanical method, not permission to execute
    /// any operator. Callers must separately validate the exact original site.
    pub(crate) fn method_for_reference_target(
        &self,
        target: &ReferenceTypeTarget,
        operation: HelperOperation,
    ) -> Option<CastHelperMethodKey> {
        let class = self.class.as_ref()?;
        let mut specs = class
            .definition
            .methods
            .iter()
            .filter(|m| m.target == *target && m.operation == operation);
        let spec = specs.next()?;
        if specs.next().is_some() {
            return None;
        }
        Some(CastHelperMethodKey {
            owner: class.clone(),
            name: spec.name.clone(),
            target_descriptor: target.descriptor().into(),
            operation: spec.operation,
        })
    }
    pub(crate) fn definition_dependencies(&self, binary: &str) -> BTreeSet<String> {
        self.class
            .as_ref()
            .filter(|c| c.binary_name() == binary)
            .map(|c| c.definition.source_dependencies.keys().cloned().collect())
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn key() -> CastHelperClassKey {
        CastHelperClassKey {
            definition: Arc::new(CastDefinition {
                binary: "fixture.Cast".into(),
                bytes: Arc::from(&b"not an executable test definition"[..]),
                methods: vec![],
                source_dependencies: BTreeMap::new(),
            }),
        }
    }
    #[test]
    fn identical_names_and_bytes_do_not_cross_definition_catalogs() {
        let a = key();
        let b = key();
        assert_ne!(a, b);
        assert_eq!(a, a.clone());
        let catalog = CastHelperCatalog {
            environment: None,
            class: Some(a.clone()),
        };
        assert!(catalog.validate_class_key(&a).is_ok());
        assert!(catalog.validate_class_key(&b).is_err());
        assert!(catalog
            .validate_member(&b, "cast_0000", METHOD_DESCRIPTOR)
            .is_err());
        assert!(a.validate_method("cast_0000", METHOD_DESCRIPTOR).is_err());
        assert!(CastHelperCatalog::empty().validate_class_key(&a).is_err());
    }
}
