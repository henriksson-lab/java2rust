//! Compiler-owned metadata definitions, ordered before member binding.
//! Defining these bytes grants no SOURCE member/constructor execution authority.
use crate::{jvm_class_metadata, jvm_source_scaffold::ExpectedDefinitionClosure};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::PathBuf,
    sync::Arc,
};

pub(crate) struct DefinitionPlan {
    expected: Arc<ExpectedDefinitionClosure>,
    order: Vec<String>,
    assets: BTreeMap<PathBuf, Arc<[u8]>>,
    external_dependencies: BTreeSet<String>,
}

fn dependency_order(
    mut remaining: BTreeMap<String, BTreeSet<String>>,
) -> Result<Vec<String>, String> {
    let mut order = Vec::new();
    while !remaining.is_empty() {
        let ready = remaining
            .iter()
            .filter_map(|(name, dependencies)| dependencies.is_empty().then_some(name.clone()))
            .collect::<Vec<_>>();
        if ready.is_empty() {
            return Err(format!(
                "cyclic definition dependencies: {:?}",
                remaining.keys().collect::<Vec<_>>()
            ));
        }
        for name in ready {
            remaining.remove(&name);
            for dependencies in remaining.values_mut() {
                dependencies.remove(&name);
            }
            order.push(name);
        }
    }
    Ok(order)
}

impl DefinitionPlan {
    pub(crate) fn from_expected(expected: Arc<ExpectedDefinitionClosure>) -> Result<Self, String> {
        expected.plan().validate_unchanged()?;
        let mut dependencies = BTreeMap::new();
        let mut external_dependencies = BTreeSet::new();
        let mut assets = BTreeMap::new();
        for (binary, bytes) in expected.classes() {
            let header = jvm_class_metadata::parse(bytes)?;
            if header.binary_name() != binary {
                return Err("class bytes/name differ in expected closure".into());
            }
            if binary
                .split('.')
                .any(|part| part.is_empty() || part.contains(['/', '\\']))
            {
                return Err("invalid class name for definition asset path".into());
            }
            let mut own = BTreeSet::new();
            for dependency in header
                .super_binary()
                .into_iter()
                .chain(header.interface_binaries().iter().map(String::as_str))
                .chain(header.nest_host())
            {
                if dependency == binary {
                    return Err("self-dependent superclass/interface/nest host".into());
                }
                if expected.classes().contains_key(dependency) {
                    own.insert(dependency.to_owned());
                } else {
                    external_dependencies.insert(dependency.to_owned());
                }
            }
            // Mechanical helpers resolve SOURCE components in this exact
            // definition loader. Never depend on parent lookup or lazy linking.
            for dependency in expected.cast_helpers().definition_dependencies(binary) {
                if dependency == *binary || !expected.classes().contains_key(&dependency) {
                    return Err("cast helper dependency is not an exact Source definition".into());
                }
                own.insert(dependency);
            }
            for dependency in expected.functional_helpers().definition_dependencies(binary) {
                if dependency == *binary || !expected.classes().contains_key(&dependency) {
                    return Err("functional helper dependency is not an exact Source definition".into());
                }
                own.insert(dependency);
            }
            dependencies.insert(binary.clone(), own);
            let path =
                PathBuf::from("jvm-classes").join(format!("{}.class", binary.replace('.', "/")));
            if assets.insert(path, bytes.clone()).is_some() {
                return Err("duplicate definition asset".into());
            }
        }
        if dependencies.is_empty() {
            return Err("empty expected definition closure".into());
        }
        let order = dependency_order(dependencies)?;
        Ok(Self {
            expected,
            order,
            assets,
            external_dependencies,
        })
    }
    pub(crate) fn order(&self) -> &[String] {
        &self.order
    }
    pub(crate) fn assets(&self) -> &BTreeMap<PathBuf, Arc<[u8]>> {
        &self.assets
    }
    pub(crate) fn external_dependencies(&self) -> &BTreeSet<String> {
        &self.external_dependencies
    }
    pub(crate) fn expected(&self) -> &ExpectedDefinitionClosure {
        &self.expected
    }

    /// `assets` are written beside this generated Rust module. All actual
    /// definitions complete before field/method metadata can cause linking.
    pub(crate) fn emit_metadata_loader(&self) -> String {
        let mut out = String::from(
            "// Metadata definitions only. No SOURCE execution/access authority.\n\
pub struct MetadataDefinitions<'world> {\n\
    pub loader: java2rust_jvm::DefinitionLoader<'world>,\n\
    pub classes: std::collections::BTreeMap<&'static str, java2rust_jvm::DefinedClass<'world>>,\n\
}\n\
pub fn define_metadata<'world>(vm: &'world java2rust_jvm::Jvm) -> java2rust_jvm::Result<'world, MetadataDefinitions<'world>> {\n\
    let loader = vm.new_definition_loader()?;\n\
    let mut classes = std::collections::BTreeMap::new();\n",
        );
        for name in &self.order {
            let asset = format!("jvm-classes/{}.class", name.replace('.', "/"));
            let expected_name = name.encode_utf16().collect::<Vec<_>>();
            out.push_str(&format!("    let definition = vm.define_class(&loader, include_bytes!({asset:?}))?;\n\
    if vm.class_name(definition.class())? != {expected_name:?} {{\n\
        return Err(java2rust_jvm::Error::Host(java2rust_jvm::HostError {{ operation: \"defined class binary name mismatch\", code: -110 }}));\n\
    }}\n\
    classes.insert({name:?}, definition);\n"));
        }
        out.push_str("    Ok(MetadataDefinitions { loader, classes })\n}\n");
        out
    }
}
