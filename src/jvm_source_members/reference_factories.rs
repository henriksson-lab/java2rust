//! Source-owned language adapters. Original Java method-reference syntax is
//! reemitted; no Source algorithm is copied or granted execution authority.
use super::*;
use crate::original_java_authority::{
    OriginalFunctionalSiteId, OriginalJavaTypeSelection as Ty,
    OriginalSelectedTypeOrigin as Origin, VerifiedMethodReferenceSelection,
};

#[derive(Clone)]
pub(super) struct ReferenceSpec {
    selection: VerifiedMethodReferenceSelection,
    owner: OriginalDeclarationId,
    name: String,
    descriptor: String,
}

// This renders a private member in the ORIGINAL lexical owner. It neither
// licenses external/public carrier access nor widens the runtime type profile.
fn lexical_type(ty: &Ty, wildcard: bool) -> Option<String> {
    match ty {
        Ty::Declared {
            binary_name,
            module,
            origin,
            enclosing: None,
            arguments,
        } if !binary_name.contains('$')
            && binary_name.split('.').all(|p| {
                !p.is_empty()
                    && p.chars().enumerate().all(|(i, c)| {
                        c == '_' || c.is_ascii_alphabetic() || i > 0 && c.is_ascii_digit()
                    })
            })
            && match origin {
                Origin::Source => module.is_empty(),
                Origin::Class => !module.is_empty(),
            } =>
        {
            let args = arguments
                .iter()
                .map(|a| lexical_type(a, true))
                .collect::<Option<Vec<_>>>()?;
            Some(if args.is_empty() {
                binary_name.clone()
            } else {
                format!("{binary_name}<{}>", args.join(","))
            })
        }
        Ty::Array(component) => Some(format!("{}[]", lexical_type(component, false)?)),
        Ty::Primitive(name)
            if matches!(
                name.as_str(),
                "boolean" | "byte" | "short" | "char" | "int" | "long" | "float" | "double"
            ) =>
        {
            Some(name.clone())
        }
        Ty::Wildcard {
            upper: None,
            lower: None,
        } if wildcard => Some("?".into()),
        Ty::Wildcard {
            upper: Some(bound),
            lower: None,
        } if wildcard => Some(format!("? extends {}", lexical_type(bound, false)?)),
        Ty::Wildcard {
            upper: None,
            lower: Some(bound),
        } if wildcard => Some(format!("? super {}", lexical_type(bound, false)?)),
        _ => None,
    }
}

impl SourceMemberPlan {
    pub(crate) fn add_reference(
        &mut self,
        selection: &VerifiedMethodReferenceSelection,
        owner: &OriginalDeclarationId,
        original_source: &str,
    ) -> Result<Option<String>, String> {
        let Some(factory) = selection.factory() else {
            return Ok(None);
        };
        if selection.lexical_owner().source_declaration() != Some(owner)
            || selection.original_site().original_source() != original_source
        {
            return Err("Source factory differs from genuine original lexical owner/unit".into());
        }
        let Some(target) = selection.target_type().and_then(|t| lexical_type(t, false)) else {
            return Ok(None);
        };
        let descriptor = factory.dynamic().descriptor().to_owned();
        let abi = jvm_class_metadata::method_descriptor(&descriptor)?;
        let suffix = &original_source
            [selection.qualifier_span().end()..selection.original_site().source_span().end()];
        let expected = if selection.mode() == "NEW" {
            "new"
        } else {
            selection.name()
        };
        if suffix.trim() != format!("::{expected}") {
            return Ok(None);
        };
        let (parameters, expression) = match abi.parameters() {
            [] => (
                String::new(),
                selection.original_site().original_expression().to_owned(),
            ),
            [receiver] if receiver.is_reference() => {
                let Some(ty) = lexical_type(selection.qualifier_type(), false) else {
                    return Ok(None);
                };
                (
                    format!("{ty} __java2rust_receiver"),
                    format!("__java2rust_receiver{suffix}"),
                )
            }
            _ => return Ok(None),
        };
        if self.references.iter().any(|s| {
            s.selection.original_site() == selection.original_site()
                && s.selection.source() == selection.source()
        }) {
            return Err("duplicate Source reference factory site".into());
        }
        let name = (0u64..)
            .map(|i| format!("__java2rust_reference_factory_{i}"))
            .find(|n| {
                !original_source.contains(n)
                    && !self.references.iter().any(|s| {
                        s.selection.lexical_owner().component_binary()
                            == selection.lexical_owner().component_binary()
                            && s.name == *n
                    })
            })
            .ok_or("Source reference factory namespace exhausted")?;
        let text =
            format!("\nprivate static {target} {name}({parameters}) {{ return {expression}; }}\n");
        self.references.push(ReferenceSpec {
            selection: selection.clone(),
            owner: owner.clone(),
            name,
            descriptor,
        });
        Ok(Some(text))
    }
}

struct ReferenceDefinition {
    spec: ReferenceSpec,
    source_world: BTreeMap<String, Arc<[u8]>>,
}
#[derive(Clone)]
pub(crate) struct SourceReferenceKey {
    definition: Arc<ReferenceDefinition>,
}
impl PartialEq for SourceReferenceKey {
    fn eq(&self,other:&Self)->bool {Arc::ptr_eq(&self.definition,&other.definition)}
}
impl Eq for SourceReferenceKey {}
impl std::fmt::Debug for SourceReferenceKey {
    fn fmt(&self,f:&mut std::fmt::Formatter<'_>)->std::fmt::Result {
        f.debug_tuple("SourceReferenceFactory").field(&self.binary_name()).field(&self.name()).finish()
    }
}
impl SourceReferenceKey {
    pub(crate) fn owner(&self) -> &OriginalDeclarationId {
        &self.definition.spec.owner
    }
    pub(crate) fn binary_name(&self) -> &str {
        self.definition
            .spec
            .selection
            .lexical_owner()
            .component_binary()
    }
    pub(crate) fn site(&self) -> &OriginalFunctionalSiteId {
        self.definition.spec.selection.original_site()
    }
    pub(crate) fn name(&self) -> &str {
        &self.definition.spec.name
    }
    pub(crate) fn descriptor(&self) -> &str {
        &self.definition.spec.descriptor
    }
    pub(crate) fn selection(&self) -> &VerifiedMethodReferenceSelection {
        &self.definition.spec.selection
    }
    pub(crate) fn validate_in(&self, expected: &ExpectedDefinitionClosure) -> Result<(), String> {
        if !expected
            .source_members()
            .references
            .iter()
            .any(|k| Arc::ptr_eq(&k.definition, &self.definition))
            || expected.classes() != &self.definition.source_world
        {
            return Err(
                "Source reference factory belongs to another catalog/definition world".into(),
            );
        }
        Ok(())
    }
}

pub(super) fn authenticate(
    specs: &[ReferenceSpec],
    classes: &BTreeMap<String, Arc<[u8]>>,
) -> Result<Vec<SourceReferenceKey>, String> {
    let mut out = vec![];
    for spec in specs {
        let binary = spec.selection.lexical_owner().component_binary();
        let bytes = classes
            .get(binary)
            .ok_or("Source reference factory owner definition missing")?;
        let header = jvm_class_metadata::parse(bytes)?;
        spec.selection
            .validate_compiled_factory(&header, &spec.name, &spec.descriptor)?;
        out.push(SourceReferenceKey {
            definition: Arc::new(ReferenceDefinition {
                spec: spec.clone(),
                source_world: classes.clone(),
            }),
        });
    }
    Ok(out)
}
