//! Exact source ownership for the files emitted by a surrounding batch.
//!
//! Analysis also contains context and declaration-only summaries. Neither is
//! evidence that a Rust definition will be present in the assembled crate.
use std::collections::{BTreeMap, BTreeSet};

use crate::java_ir::{Member, Program, TypeDecl};

#[derive(Debug, Clone, Default)]
pub(crate) struct SourceEmissionPlan {
    owners: BTreeMap<String, String>,
    aliases: BTreeMap<String, BTreeSet<String>>,
}

impl SourceEmissionPlan {
    #[cfg(test)]
    pub(crate) fn empty_shared() -> &'static std::sync::Arc<Self> {
        static EMPTY: std::sync::LazyLock<std::sync::Arc<SourceEmissionPlan>> =
            std::sync::LazyLock::new(|| std::sync::Arc::new(SourceEmissionPlan::default()));
        &EMPTY
    }

    pub(crate) fn empty() -> &'static Self {
        static EMPTY: SourceEmissionPlan = SourceEmissionPlan {
            owners: BTreeMap::new(),
            aliases: BTreeMap::new(),
        };
        &EMPTY
    }

    pub(crate) fn add_program(&mut self, program: &Program) {
        for ty in &program.types {
            self.add_type(ty, program.package.as_deref(), None);
        }
    }

    fn add_type(&mut self, ty: &TypeDecl, package: Option<&str>, enclosing: Option<&str>) {
        if let Some(origin)=&ty.compiler_anonymous_origin {
            self.owners.insert(origin.wire_owner().into(),origin.rust_owner().into());
            return; // no Java spelling, qualified alias or binary-name alias
        }
        let declared = crate::java_naming::source_type_name_in_owner(&ty.name, enclosing);
        let owner = match package.filter(|package| !package.is_empty()) {
            Some(package) if !declared.starts_with(&format!("{package}.")) => {
                format!("{package}.{declared}")
            }
            _ => declared.clone(),
        };
        let rust_name = crate::java_naming::rust_name_for_java_named_type(&declared);
        self.owners.insert(owner.clone(), rust_name.clone());
        let mut declaration_aliases = vec![
            declared.clone(), rust_name,
            crate::java_naming::rust_name_for_java_named_type(&owner),
        ];
        if let Some(names) = &ty.source_names
            && names.original_declaration.is_some() && names.canonical == owner
        {
            // Register actual declaration metadata, not a guessed '$' rewrite.
            declaration_aliases.push(names.binary.clone());
        }
        for alias in declaration_aliases {
            self.aliases.entry(alias).or_default().insert(owner.clone());
        }
        for member in &ty.members {
            if let Member::Type(nested) = member {
                self.add_type(nested, package, Some(&declared));
            }
        }
    }

    pub(crate) fn rust_owner(&self, owner: &str) -> Option<&str> {
        if self.aliases.get(owner).is_some_and(|owners| owners.len() != 1) {
            return None;
        }
        if let Some(rust_name) = self.owners.get(owner) {
            return Some(rust_name);
        }
        let candidates = self.aliases.get(owner)?;
        if candidates.len() != 1 {
            return None;
        }
        self.owners.get(candidates.first()?).map(String::as_str)
    }

    pub(crate) fn facade_names(&self) -> BTreeSet<String> {
        self.owners
            .iter()
            .flat_map(|(owner, rust_name)| {
                [
                    rust_name.clone(),
                    crate::java_naming::rust_name_for_java_named_type(owner),
                ]
            })
            .collect()
    }

    pub(crate) fn java_owners(&self) -> impl Iterator<Item = &str> {
        self.owners.keys().map(String::as_str)
    }

    pub(crate) fn contains_declaration(&self, ty: &TypeDecl) -> bool {
        if let Some(origin)=&ty.compiler_anonymous_origin{return self.owners.get(origin.wire_owner()).is_some_and(|name|name==origin.rust_owner());}
        match &ty.source_names {
            Some(names) => {
                self.rust_owner(&names.canonical).is_some()
                    || self.rust_owner(&names.binary).is_some()
            }
            None => self.rust_owner(&ty.name).is_some(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn declaration_ownership_does_not_capture_foreign_same_leaf_metadata() {
        let owned = crate::parser::parse_java_source("package owned; class Value {}").program;
        let foreign = crate::parser::parse_java_source("package foreign; class Value {}").program;
        let mut plan = SourceEmissionPlan::default();
        plan.add_program(&owned);
        assert!(plan.contains_declaration(&owned.types[0]));
        assert!(!plan.contains_declaration(&foreign.types[0]));
        let mut renamed = owned.types[0].clone();
        renamed.name = "SyntheticFlatName".into();
        assert!(plan.contains_declaration(&renamed));
    }

    #[test]
    fn source_provenance_uses_the_emission_inventory_without_leaf_name_guessing() {
        let mut plan = SourceEmissionPlan::default();
        plan.add_program(
            &crate::parser::parse_java_source("package neutral; interface Bucket<T> {}").program,
        );
        let mut env = crate::types::TypeEnv::new();
        env.set_source_emission(std::sync::Arc::new(plan.clone()));
        env.insert_static_type_alias("Bucket", "neutral.Bucket");
        let facts = crate::facts::FactSet::default();
        assert!(crate::call_plan::java_type_owner_is_parsed_source(
            "Bucket", &env, &facts
        ));
        env.insert_static_type_alias("Bucket", "foreign.Bucket");
        assert!(!crate::call_plan::java_type_owner_is_parsed_source(
            "Bucket", &env, &facts
        ));
        assert!(!crate::call_plan::java_type_owner_is_parsed_source(
            "foreign.Bucket",
            &env,
            &facts
        ));

        plan.add_program(
            &crate::parser::parse_java_source("package other; interface Bucket<T> {}").program,
        );
        let mut ambiguous = crate::types::TypeEnv::new();
        ambiguous.set_source_emission(std::sync::Arc::new(plan));
        assert!(!crate::call_plan::java_type_owner_is_parsed_source(
            "Bucket", &ambiguous, &facts
        ));
        assert!(crate::call_plan::java_type_owner_is_parsed_source(
            "neutral.Bucket",
            &ambiguous,
            &facts
        ));
    }

    #[test]
    fn emission_ownership_is_package_exact_and_uses_shared_rust_naming() {
        let mut plan = SourceEmissionPlan::default();
        plan.add_program(
            &crate::parser::parse_java_source(
                "package first; class Owner { static class Nested {} }",
            )
            .program,
        );
        assert_eq!(plan.rust_owner("first.Owner"), Some("Owner"));
        assert_eq!(plan.rust_owner("FirstOwner"), Some("Owner"));
        assert_eq!(plan.rust_owner("first.Owner.Nested"), Some("Owner_Nested"));
        assert_eq!(plan.rust_owner("other.Owner"), None);
    }
}

// Append to source_emission.rs. This is a local lowered-owner inventory, not
// mutable global SourceEmissionPlan state and not a nominal signature guess.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct CanonicalCompanionEmission {
    pub declaration: crate::java_signature::JavaCallableKey,
    pub emitted_owner: crate::java_signature::JavaOwnerKey,
    pub rust_owner: String,
    pub rust_name: String,
    pub argument_types: Vec<crate::rust_ir::RustType>,
    pub return_type: Option<crate::rust_ir::RustType>,
    pub where_bounds: Vec<String>,
}
#[derive(Clone, Debug)]
pub(crate) struct SourceCallableEmissionInventory {
    owner: crate::java_signature::JavaOwnerKey,
    rust_owner: String,
    canonical_header: crate::rust_ir::RustType,
    companions: Vec<CanonicalCompanionEmission>,
}
impl SourceEmissionPlan {
    pub(crate) fn callable_inventory_for_type(
        &self, owner: &TypeDecl, canonical_header: crate::rust_ir::RustType,
    ) -> Option<SourceCallableEmissionInventory> {
        self.contains_declaration(owner).then(||SourceCallableEmissionInventory {
            owner:crate::java_signature::JavaOwnerKey::source_type(owner),
            rust_owner:crate::item_assembly::rust_use_name_for_source_type(owner),
            canonical_header,companions:Vec::new(),
        })
    }
}
impl SourceCallableEmissionInventory {
    /// Call immediately after the actual source/inherited push helper, with
    /// ONLY functions appended by that one exact Java declaration lowering.
    pub(crate) fn record(
        &mut self, declaring_owner:&TypeDecl, method:&crate::java_ir::MethodDecl,
        emitted_rust_method:&str, emitted:&[crate::rust_ir::RustFunction],
    ) {
        if method.body.is_none() || !method.type_params.is_empty()
            || method.modifiers.contains(&crate::java_ir::Modifier::Static) {return;}
        let expected=crate::java_naming::outer_handle_companion_name(emitted_rust_method);
        for function in emitted {
            if function.name!=expected || function.receiver.is_some() || !function.type_params.is_empty()
                || function.params.len()!=method.params.len()+1 {continue;}
            let Some(header)=function.params.first() else {continue;};
            if header.name!="__java_self" || header.ty!=self.canonical_header {continue;}
            self.companions.push(CanonicalCompanionEmission {
                declaration:crate::java_signature::JavaCallableKey::source_method_for_type(declaring_owner,method),
                emitted_owner:self.owner.clone(),rust_owner:self.rust_owner.clone(),rust_name:function.name.clone(),
                argument_types:function.params[1..].iter().map(|p|p.ty.clone()).collect(),
                return_type:function.return_type.clone(),where_bounds:function.where_bounds.clone(),
            });
        }
    }
    pub(crate) fn exact_companion(
        &self, declaration:&crate::java_signature::JavaCallableKey,
        expected_arguments:&[crate::rust_ir::RustType],
    ) -> Option<&CanonicalCompanionEmission> {
        let mut matches=self.companions.iter().filter(|entry|
            &entry.declaration==declaration && entry.emitted_owner==self.owner
                && entry.argument_types.as_slice()==expected_arguments);
        let entry=matches.next()?;
        matches.next().is_none().then_some(entry)
    }
}

#[cfg(test)]
mod callable_emission_tests {
    use super::*;
    use crate::rust_ir::{RustFunction,RustParam,RustType};
    fn declarations()->(Program,TypeDecl,TypeDecl,crate::java_ir::MethodDecl) {
        let parsed=crate::parser::parse_java_source("package own; class Base { long estimateSize(){return 2;} } class Leaf extends Base {}");
        let p=crate::resolve::resolve_program(&parsed.program,parsed.diagnostics).program;
        let base=p.types[0].clone();let leaf=p.types[1].clone();
        let method=base.members.iter().find_map(|m|if let Member::Method(f)=m {Some(f.clone())} else {None}).unwrap();
        (p,base,leaf,method)
    }
    fn header()->RustType {RustType::Raw("std::rc::Rc<std::cell::RefCell<Leaf>>".into())}
    fn emitted(name:&str)->RustFunction {
        RustFunction{name:name.into(),type_params:vec![],params:vec![RustParam{name:"__java_self".into(),ty:header()}],
            return_type:Some(RustType::I64),where_bounds:vec![],body:vec![],is_pub:true,is_pub_crate:false,receiver:None}
    }
    #[test]
    fn source_protocol_emission_binds_inherited_declaration_to_actual_child_companion() {
        let (p,base,leaf,method)=declarations();let mut owner=SourceEmissionPlan::default();owner.add_program(&p);
        let mut inventory=owner.callable_inventory_for_type(&leaf,header()).unwrap();
        let actual=emitted("estimate_size_with_outer");
        inventory.record(&base,&method,"estimate_size",&[actual]);
        let key=crate::java_signature::JavaCallableKey::source_method_for_type(&base,&method);
        let proof=inventory.exact_companion(&key,&[]).unwrap();
        assert_eq!(proof.emitted_owner,crate::java_signature::JavaOwnerKey::source_type(&leaf));
        assert_eq!(proof.rust_owner,"Leaf");assert_eq!(proof.rust_name,"estimate_size_with_outer");
        assert_eq!(proof.return_type,Some(RustType::I64));
        let wrong_owner=crate::java_signature::JavaCallableKey::source_method_for_type(&leaf,&method);
        assert!(inventory.exact_companion(&wrong_owner,&[]).is_none());
    }
    #[test]
    fn source_protocol_emission_rejects_missing_foreign_or_wrong_canonical_receiver() {
        let (p,base,leaf,method)=declarations();let mut owner=SourceEmissionPlan::default();
        assert!(owner.callable_inventory_for_type(&leaf,header()).is_none());owner.add_program(&p);
        for bad in ["estimate_size","estimate_size_with_outer_other"] {
            let mut inv=owner.callable_inventory_for_type(&leaf,header()).unwrap();
            inv.record(&base,&method,"estimate_size",&[emitted(bad)]);
            assert!(inv.exact_companion(&crate::java_signature::JavaCallableKey::source_method_for_type(&base,&method),&[]).is_none());
        }
        let mut inv=owner.callable_inventory_for_type(&leaf,header()).unwrap();let mut wrong=emitted("estimate_size_with_outer");
        wrong.params[0].ty=RustType::Raw("std::rc::Rc<Base>".into());
        inv.record(&base,&method,"estimate_size",&[wrong]);
        assert!(inv.exact_companion(&crate::java_signature::JavaCallableKey::source_method_for_type(&base,&method),&[]).is_none());
    }
    #[test]
    fn source_protocol_emission_preserves_actual_full_parameter_and_result_abi() {
        let (p,base,leaf,mut method)=declarations();method.params.push(crate::java_ir::Param{name:"action".into(),source_name:"action".into(),ty:crate::parser::parse_hierarchy_type("java.util.function.Consumer<Object>"),is_varargs:false,binding:None});
        let mut owner=SourceEmissionPlan::default();owner.add_program(&p);let mut inv=owner.callable_inventory_for_type(&leaf,header()).unwrap();
        let mut actual=emitted("try_advance_with_outer");let action=RustType::Raw("Option<Consumer<Box<dyn std::any::Any>>>".into());
        actual.params.push(RustParam{name:"action".into(),ty:action.clone()});actual.return_type=Some(crate::exception_lowering::exception_result_type(RustType::Bool));
        inv.record(&base,&method,"try_advance",&[actual]);let key=crate::java_signature::JavaCallableKey::source_method_for_type(&base,&method);
        let proof=inv.exact_companion(&key,&[action]).unwrap();assert_eq!(proof.return_type,Some(crate::exception_lowering::exception_result_type(RustType::Bool)));
        assert!(inv.exact_companion(&key,&[RustType::Raw("Consumer<Box<dyn std::any::Any>>".into())]).is_none(),"do not silently unwrap nullable action before original source prefix");
    }
    #[test]
    fn source_protocol_emission_rejects_summary_or_duplicate_callable_claim() {
        let (p,base,leaf,mut method)=declarations();let mut owner=SourceEmissionPlan::default();owner.add_program(&p);
        let mut inv=owner.callable_inventory_for_type(&leaf,header()).unwrap();let key=crate::java_signature::JavaCallableKey::source_method_for_type(&base,&method);
        method.body=None;inv.record(&base,&method,"estimate_size",&[emitted("estimate_size_with_outer")]);assert!(inv.exact_companion(&key,&[]).is_none());
        let (_,_,_,method)=declarations();for _ in 0..2 {inv.record(&base,&method,"estimate_size",&[emitted("estimate_size_with_outer")]);}assert!(inv.exact_companion(&key,&[]).is_none());
    }
}
