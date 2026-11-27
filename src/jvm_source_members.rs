//! Compiler-owned members inside genuine Source definitions. These receipts
//! never impersonate original method declarations or authorize Source bodies.
use crate::{
    jvm_class_metadata,
    jvm_source_scaffold::ExpectedDefinitionClosure,
    original_java_authority::OriginalDeclarationId,
};
use std::{collections::BTreeMap, sync::Arc};
mod reference_factories;
pub(crate) use reference_factories::SourceReferenceKey;

pub(crate) const LOOKUP_DESCRIPTOR: &str = "()Ljava/lang/invoke/MethodHandles$Lookup;";

#[derive(Clone, Debug)]
struct LookupSpec {
    owner: OriginalDeclarationId,
    binary: String,
    name: String,
}

#[derive(Clone, Default)]
pub(crate) struct SourceMemberPlan {
    environment: Option<crate::original_java_authority::VerifiedOriginalEnvironment>,
    lookups: Vec<LookupSpec>,
    references: Vec<reference_factories::ReferenceSpec>,
}
impl SourceMemberPlan {
    pub(crate) fn bind_environment(&mut self,environment:&crate::original_java_authority::VerifiedOriginalEnvironment) {
        self.environment=Some(environment.clone());
    }
    /// Called only after the scaffold has matched the genuine type declaration
    /// and bound its original syntax to the owned analyzer execution.
    pub(crate) fn add_lookup(
        &mut self,
        owner: OriginalDeclarationId,
        binary: &str,
        original_source: &str,
    ) -> Result<String, String> {
        if self.lookups.iter().any(|s| s.binary == binary || s.owner == owner) {
            return Err("duplicate compiler Source lookup owner".into());
        }
        // Check the entire unit, including inherited lexical scopes/nested
        // declarations. No original name is reserved or silently overwritten.
        let name = (0u64..)
            .map(|i| format!("__java2rust_original_lookup_{i}"))
            .find(|name| !original_source.contains(name))
            .ok_or("compiler Source lookup namespace exhausted")?;
        self.lookups.push(LookupSpec { owner, binary: binary.into(), name: name.clone() });
        Ok(format!("\nprivate static java.lang.invoke.MethodHandles.Lookup {name}() {{ return java.lang.invoke.MethodHandles.lookup(); }}\n"))
    }

    pub(crate) fn authenticate(
        &self,
        classes: &BTreeMap<String, Arc<[u8]>>,
    ) -> Result<SourceMemberCatalog, String> {
        let mut lookups = BTreeMap::new();
        for spec in &self.lookups {
            let bytes = classes.get(&spec.binary).ok_or("Source lookup definition missing")?;
            let header = jvm_class_metadata::parse(bytes)?;
            if header.binary_name() != spec.binary {
                return Err("Source lookup definition owner differs".into());
            }
            header.validate_original_lookup(&spec.name)?;
            let key = SourceLookupKey { definition: Arc::new(LookupDefinition {
                spec: spec.clone(), bytes: bytes.clone(),
            }) };
            if lookups.insert(spec.binary.clone(), key).is_some() {
                return Err("ambiguous compiler Source member owner".into());
            }
        }
        let references=reference_factories::authenticate(&self.references,classes)?;
        if !references.is_empty() && self.environment.is_none(){return Err("Source factories lack owned execution".into());}
        Ok(SourceMemberCatalog { lookups,references,environment:self.environment.clone() })
    }
}

struct LookupDefinition {
    spec: LookupSpec,
    bytes: Arc<[u8]>,
}
/// Identity is per compiled catalog, even if another compilation emits the
/// identical class bytes. This is a member receipt, never a second ClassKey.
#[derive(Clone)]
pub(crate) struct SourceLookupKey {
    definition: Arc<LookupDefinition>,
}
impl SourceLookupKey {
    pub(crate) fn owner(&self) -> &OriginalDeclarationId { &self.definition.spec.owner }
    pub(crate) fn binary_name(&self) -> &str { &self.definition.spec.binary }
    pub(crate) fn name(&self) -> &str { &self.definition.spec.name }
    pub(crate) fn descriptor(&self) -> &'static str { LOOKUP_DESCRIPTOR }
    pub(crate) fn validate_in(&self, expected: &ExpectedDefinitionClosure) -> Result<(), String> {
        let own = expected.source_members().lookup(self.binary_name())
            .ok_or("Source lookup is absent from expected catalog")?;
        if !Arc::ptr_eq(&self.definition, &own.definition)
            || expected.class_bytes(self.binary_name()) != Some(self.definition.bytes.as_ref()) {
            return Err("Source lookup belongs to another definition catalog".into());
        }
        Ok(())
    }
}

#[derive(Clone, Default)]
pub(crate) struct SourceMemberCatalog {
    environment: Option<crate::original_java_authority::VerifiedOriginalEnvironment>,
    lookups: BTreeMap<String, SourceLookupKey>,
    references: Vec<SourceReferenceKey>,
}
impl std::fmt::Debug for SourceMemberCatalog {
    fn fmt(&self,f:&mut std::fmt::Formatter<'_>)->std::fmt::Result {
        f.debug_struct("SourceMemberCatalog").field("reference_count",&self.references.len()).finish()
    }
}
impl SourceMemberCatalog {
    pub(crate) fn validate_environment(&self,environment:&crate::original_java_authority::VerifiedOriginalEnvironment)->Result<(),String> {
        if !self.environment.as_ref().is_some_and(|own|own.same_owned_execution(environment)) {
            return Err("Source member catalog belongs to another owned execution".into());
        }
        Ok(())
    }
    pub(crate) fn references(&self) -> &[SourceReferenceKey] { &self.references }
    pub(crate) fn lookup(&self, binary: &str) -> Option<&SourceLookupKey> { self.lookups.get(binary) }
}
