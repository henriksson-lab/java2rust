//! Source ancestry and virtual conversion contracts for java.lang.Number.
use crate::{
    facts::FactSet,
    java_ir::{JavaType, MethodDecl, Modifier, PrimitiveType, Program, TypeDecl},
};

pub(crate) fn numeric_wrapper_rust_name(primitive: PrimitiveType) -> Option<&'static str> {
    Some(match primitive {
        PrimitiveType::Byte => "JavaBoxedByte", PrimitiveType::Short => "JavaBoxedShort",
        PrimitiveType::Int => "JavaBoxedInteger", PrimitiveType::Long => "JavaBoxedLong",
        PrimitiveType::Float => "JavaBoxedFloat", PrimitiveType::Double => "JavaBoxedDouble",
        _ => return None,
    })
}

pub(crate) fn numeric_wrapper_java_type(primitive: PrimitiveType) -> Option<JavaType> {
    let name = match primitive {
        PrimitiveType::Byte => "Byte", PrimitiveType::Short => "Short", PrimitiveType::Int => "Integer",
        PrimitiveType::Long => "Long", PrimitiveType::Float => "Float", PrimitiveType::Double => "Double",
        _ => return None,
    };
    Some(JavaType::Named { name: format!("java.lang.{name}"), args: Vec::new() })
}

pub(crate) fn source_type_extends_native_number(
    ty: &TypeDecl,
    program: &Program,
    facts: &FactSet,
) -> bool {
    let mut current = ty;
    let mut visited = std::collections::HashSet::new();
    while visited.insert(current.name.clone()) {
        let Some(parent) = current.extends.as_deref() else {
            return false;
        };
        let JavaType::Named { name, .. } = crate::parser::parse_hierarchy_type(parent) else {
            return false;
        };
        // The general source-owner compatibility lookup accepts simple aliases.
        // A qualified platform parent must not resolve to an unrelated source
        // class whose leaf name is Number.
        if name == "java.lang.Number"
            && !crate::effective_facts::EffectiveFacts::new(facts)
                .has_parsed_source_type_capability_for_name(&name)
        {
            return true;
        }
        if let Some(source) = crate::inherited_members::find_type_decl_for_owner_context(
            program,
            &current.name,
            &name,
        ) {
            current = source;
            continue;
        }
        return matches!(name.as_str(), "Number" | "java.lang.Number")
            && !crate::effective_facts::EffectiveFacts::new(facts)
                .has_parsed_source_type_capability_for_name(&name);
    }
    false
}

/// The fixed Java signature and Rust helper ABI of the platform bit conversions.
/// This is a member recipe, never a receiver-name fallback for source classes.
#[derive(Debug, Clone, Copy)]
pub(crate) struct FloatingBitsMemberAbi {
    pub platform_owner: &'static str,
    pub rust_owner: &'static str,
    pub java_name: &'static str,
    pub rust_name: &'static str,
    pub input: PrimitiveType,
    pub output: PrimitiveType,
    definition: &'static str,
}
impl FloatingBitsMemberAbi {
    pub(crate) fn arity(self) -> usize { 1 }
    pub(crate) fn definition(self) -> &'static str { self.definition }
}
pub(crate) const FLOATING_BITS_MEMBERS: [FloatingBitsMemberAbi; 6] = [
    FloatingBitsMemberAbi { platform_owner: "java.lang.Float", rust_owner: "Float", java_name: "floatToIntBits", rust_name: "float_to_int_bits", input: PrimitiveType::Float, output: PrimitiveType::Int,
        definition: "    pub fn float_to_int_bits<T0: Into<f32>>(value: T0) -> i32 { let value = value.into(); if value.is_nan() { f32::NAN.to_bits() as i32 } else { value.to_bits() as i32 } }" },
    FloatingBitsMemberAbi { platform_owner: "java.lang.Float", rust_owner: "Float", java_name: "floatToRawIntBits", rust_name: "float_to_raw_int_bits", input: PrimitiveType::Float, output: PrimitiveType::Int,
        definition: "    pub fn float_to_raw_int_bits<T0: Into<f32>>(value: T0) -> i32 { value.into().to_bits() as i32 }" },
    FloatingBitsMemberAbi { platform_owner: "java.lang.Float", rust_owner: "Float", java_name: "intBitsToFloat", rust_name: "int_bits_to_float", input: PrimitiveType::Int, output: PrimitiveType::Float,
        definition: "    pub fn int_bits_to_float(value: i32) -> f32 { f32::from_bits(value as u32) }" },
    FloatingBitsMemberAbi { platform_owner: "java.lang.Double", rust_owner: "Double", java_name: "doubleToLongBits", rust_name: "double_to_long_bits", input: PrimitiveType::Double, output: PrimitiveType::Long,
        definition: "    pub fn double_to_long_bits<T0: Into<f64>>(value: T0) -> i64 { let value = value.into(); if value.is_nan() { f64::NAN.to_bits() as i64 } else { value.to_bits() as i64 } }" },
    FloatingBitsMemberAbi { platform_owner: "java.lang.Double", rust_owner: "Double", java_name: "doubleToRawLongBits", rust_name: "double_to_raw_long_bits", input: PrimitiveType::Double, output: PrimitiveType::Long,
        definition: "    pub fn double_to_raw_long_bits<T0: Into<f64>>(value: T0) -> i64 { value.into().to_bits() as i64 }" },
    FloatingBitsMemberAbi { platform_owner: "java.lang.Double", rust_owner: "Double", java_name: "longBitsToDouble", rust_name: "long_bits_to_double", input: PrimitiveType::Long, output: PrimitiveType::Double,
        definition: "    pub fn long_bits_to_double(value: i64) -> f64 { f64::from_bits(value as u64) }" },
];

/// Only the actual default platform backend can publish this fixed helper.
/// Caller lexical source/binder checks are additional requirements below.
pub(crate) fn native_floating_bits_member(
    owner: &str, method: &str, facts: &FactSet,
) -> Option<FloatingBitsMemberAbi> {
    let abi = FLOATING_BITS_MEMBERS.iter().find(|abi|
        matches!(owner, "Float" | "Double" | "java.lang.Float" | "java.lang.Double")
            && (owner == abi.platform_owner || owner == abi.rust_owner)
            && (method == abi.java_name || method == abi.rust_name))?;
    let names = [owner, abi.platform_owner, abi.rust_owner];
    let effective = crate::effective_facts::EffectiveFacts::new(facts);
    if names.iter().any(|name| !effective.allows_platform_hierarchy_fallback(name)
        || effective.external_crate_rust_type_name_for(name).is_some()
        || effective.external_rust_crate_mapping_pack_for_type(name).is_some()) { return None; }
    let member = |owner: Option<&str>, method: &str| owner.is_some_and(|owner| names.contains(&owner))
        && (method == abi.java_name || method == abi.rust_name);
    if facts.external_api_effect_facts.iter().any(|f| f.provenance == crate::facts::FactProvenance::UserOverride && member(f.receiver_type.as_deref(), &f.method_name))
        || facts.external_crate_api_mapping_facts.iter().any(|f| member(Some(&f.receiver_type), &f.method_name))
        || facts.facade_abi_facts.iter().any(|f| member(Some(f.key.owner_type()), f.key.member_name()))
        || facts.external_rust_result_facts.iter().any(|f| f.provenance == crate::facts::FactProvenance::UserOverride && member(f.receiver_type.as_deref(), &f.method_name))
        || facts.external_rust_return_type_facts.iter().any(|f| f.provenance == crate::facts::FactProvenance::UserOverride && member(f.receiver_type.as_deref(), &f.method_name))
    { return None; }
    Some(*abi)
}

pub(crate) fn native_floating_bits_member_with_env(
    owner: &str, method: &str, env: &crate::types::TypeEnv, facts: &FactSet,
) -> Option<FloatingBitsMemberAbi> {
    if env.local_type(owner).is_some() || env.field_type(owner).is_some()
        || env.type_parameter_names().iter().any(|name| name == owner) { return None; }
    let selected = env.static_type_alias(owner).unwrap_or(owner);
    if env.is_emitted_source_owner(selected) { return None; }
    let abi = native_floating_bits_member(selected, method, facts)?;
    // A qualified Java owner still emits the helper's current Rust owner.
    // Its actual type namespace must not be captured by a method binder.
    if env.type_parameter_names().iter().any(|name| name == abi.rust_owner) { return None; }
    Some(abi)
}

#[derive(Clone, Copy)]
pub(crate) struct NumberConversion {
    pub java_name: &'static str,
    pub rust_name: &'static str,
    pub primitive: PrimitiveType,
    pub rust_type: &'static str,
    pub has_native_default: bool,
}
pub(crate) const NUMBER_CONVERSIONS: [NumberConversion; 6] = [
    NumberConversion {
        java_name: "intValue",
        rust_name: "int_value",
        primitive: PrimitiveType::Int,
        rust_type: "i32",
        has_native_default: false,
    },
    NumberConversion {
        java_name: "longValue",
        rust_name: "long_value",
        primitive: PrimitiveType::Long,
        rust_type: "i64",
        has_native_default: false,
    },
    NumberConversion {
        java_name: "floatValue",
        rust_name: "float_value",
        primitive: PrimitiveType::Float,
        rust_type: "f32",
        has_native_default: false,
    },
    NumberConversion {
        java_name: "doubleValue",
        rust_name: "double_value",
        primitive: PrimitiveType::Double,
        rust_type: "f64",
        has_native_default: false,
    },
    NumberConversion {
        java_name: "byteValue",
        rust_name: "byte_value",
        primitive: PrimitiveType::Byte,
        rust_type: "i8",
        has_native_default: true,
    },
    NumberConversion {
        java_name: "shortValue",
        rust_name: "short_value",
        primitive: PrimitiveType::Short,
        rust_type: "i16",
        has_native_default: true,
    },
];
impl NumberConversion {
    pub(crate) fn matches(self, method: &MethodDecl) -> bool {
        method.name == self.java_name
            && method.params.is_empty()
            && !method.modifiers.contains(&Modifier::Static)
            && !method.modifiers.contains(&Modifier::Private)
            && method.return_type == JavaType::Primitive(self.primitive)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn native_number_ancestry_follows_generic_source_edges_and_honors_source_shadows() {
        let parsed = crate::parser::parse_java_source(
            "abstract class Base<T> extends java.lang.Number {} abstract class Child extends Base<String> {}",
        );
        for ty in &parsed.program.types {
            assert!(source_type_extends_native_number(
                ty,
                &parsed.program,
                &FactSet::default()
            ));
        }
        let shadow =
            crate::parser::parse_java_source("class Number {} class Child extends Number {}");
        assert!(!source_type_extends_native_number(
            &shadow.program.types[1],
            &shadow.program,
            &FactSet::default()
        ));
        let cycle = crate::parser::parse_java_source("class A extends B {} class B extends A {}");
        assert!(!source_type_extends_native_number(
            &cycle.program.types[0],
            &cycle.program,
            &FactSet::default()
        ));
        let qualified = crate::parser::parse_java_source(
            "class Number {} abstract class Native extends java.lang.Number {}",
        );
        assert!(source_type_extends_native_number(
            &qualified.program.types[1],
            &qualified.program,
            &FactSet::default(),
        ));
    }
}

#[cfg(test)]
mod floating_bits_member_contracts {
    use super::*;
    use crate::facts::{ExternalApiEffectFact, ExternalApiRole, ExternalCrateTypeMappingFact, FactProvenance, NullabilityState, ReceiverMutabilityFact};
    #[test]
    fn fixed_members_keep_current_native_owner_backend_and_primitive_contracts() {
        let facts=FactSet::default();
        let mut names=std::collections::BTreeSet::new();
        for abi in FLOATING_BITS_MEMBERS {
            assert!(names.insert((abi.platform_owner,abi.java_name)));
            let selected=native_floating_bits_member_with_env(abi.platform_owner,abi.java_name,&crate::types::TypeEnv::new(),&facts).unwrap();
            assert_eq!(selected.arity(),1);
            assert_eq!(crate::parser::to_snake_case(abi.java_name),abi.rust_name);
            assert!(selected.definition().contains(&format!("fn {}",selected.rust_name)));
            assert!(matches!((selected.input,selected.output),(PrimitiveType::Float,PrimitiveType::Int)|(PrimitiveType::Int,PrimitiveType::Float)|(PrimitiveType::Double,PrimitiveType::Long)|(PrimitiveType::Long,PrimitiveType::Double)));
            assert!(native_floating_bits_member(&format!("foreign.{}",abi.rust_owner),abi.java_name,&facts).is_none());
            let mut alias=crate::types::TypeEnv::new();alias.insert_static_type_alias(abi.rust_owner,format!("foreign.{}",abi.rust_owner));
            assert!(native_floating_bits_member_with_env(abi.rust_owner,abi.java_name,&alias,&facts).is_none());
            let mut binder=crate::types::TypeEnv::new();binder.insert_type_param_declaration(abi.rust_owner,None);
            assert!(native_floating_bits_member_with_env(abi.rust_owner,abi.java_name,&binder,&facts).is_none());
            assert!(native_floating_bits_member_with_env(abi.platform_owner,abi.java_name,&binder,&facts).is_none(),"qualified owner must not emit a captured Rust helper namespace");
            let mut other_binder=crate::types::TypeEnv::new();other_binder.insert_type_param_declaration("Other",None);
            assert!(native_floating_bits_member_with_env(abi.platform_owner,abi.java_name,&other_binder,&facts).is_some());
            let mut value=crate::types::TypeEnv::new();value.insert_local(abi.rust_owner,JavaType::Primitive(PrimitiveType::Double));
            assert!(native_floating_bits_member_with_env(abi.rust_owner,abi.java_name,&value,&facts).is_none());
            let mut disabled=facts.clone();disabled.disable_builtin_external_packs=true;
            assert!(native_floating_bits_member(abi.platform_owner,abi.java_name,&disabled).is_some(),"native language helpers remain available without optional external packs");
            let mut hierarchy=facts.clone();hierarchy.hierarchy_overrides.push(crate::facts::HierarchyOverride{type_name:abi.platform_owner.into(),strategy:crate::facts::HierarchyStrategy::ErasedObject,provenance:FactProvenance::UserOverride});
            assert!(native_floating_bits_member(abi.platform_owner,abi.java_name,&hierarchy).is_none());
            let mut mapped=facts.clone();mapped.external_crate_type_mapping_facts.push(ExternalCrateTypeMappingFact{type_name:abi.platform_owner.into(),rust_type_name:abi.rust_owner.into(),reference_identity_method:None,provenance:FactProvenance::UserOverride});
            assert!(native_floating_bits_member(abi.platform_owner,abi.java_name,&mapped).is_none(),"even a same-display-name mapping owns its physical ABI");
            let mut overridden=facts.clone();overridden.external_api_effect_facts.push(ExternalApiEffectFact{method_name:abi.java_name.into(),receiver_type:Some(abi.platform_owner.into()),arg_count:Some(1),parameter_patterns:None,role:ExternalApiRole::Getter,receiver_mutability:ReceiverMutabilityFact::ReadOnly,return_type:Some(JavaType::Primitive(abi.output)),return_nullability:NullabilityState::DefinitelyNonNull,thrown:vec![],provenance:FactProvenance::UserOverride});
            assert!(native_floating_bits_member(abi.platform_owner,abi.java_name,&overridden).is_none());
        }
        let parsed=crate::parser::parse_java_source("class Double {static long doubleToRawLongBits(double x){return 77L;}} class Float {}");
        let resolved=crate::resolve::resolve_program(&parsed.program,parsed.diagnostics);
        assert!(native_floating_bits_member("Double","doubleToRawLongBits",&resolved.facts).is_none());
        // This physical namespace currently declines an overlapping source
        // simple name even for a qualified platform spelling. No stronger
        // FQN/source-shadow coexistence support is claimed by this contract.
        assert!(native_floating_bits_member("java.lang.Float","floatToRawIntBits",&resolved.facts).is_none());
    }
}

/// Opaque compiler recipe provenance. This is not original Java declaration
/// or backend authority: consumers must join owned ancestry/override evidence
/// and actual emitted ABI. Java syntax cannot construct this marker.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MaterializedNumberDefaultOrigin {
    owner: Option<crate::java_ir::SourceTypeNames>,
    owner_wire: String,
    owner_span: crate::diagnostics::Span,
    owner_kind: crate::java_ir::TypeKind,
    primitive: PrimitiveType,
    recipe_version: u8,
}
impl MaterializedNumberDefaultOrigin {
    pub(crate) fn matches_owner(&self, owner: &TypeDecl, primitive: PrimitiveType) -> bool {
        self.recipe_version == 1 && self.owner == owner.source_names
            && (self.owner.is_some() || self.owner_wire == owner.name)
            && self.owner_span == owner.span && self.owner_kind == owner.kind
            && owner.kind == crate::java_ir::TypeKind::Class && self.primitive == primitive
    }
}
/// The sole recipe constructor, shared with the actual resolver producer.
/// Native-parent selection remains the producer's separate eligibility gate.
pub(crate) fn materialized_number_default_method(owner: &TypeDecl, primitive: PrimitiveType) -> Option<MethodDecl> {
    use crate::java_ir::{Block, Expr, Stmt, TypeKind};
    if owner.kind != TypeKind::Class { return None; }
    let name = match primitive { PrimitiveType::Byte => "byteValue", PrimitiveType::Short => "shortValue", _ => return None };
    let origin = MaterializedNumberDefaultOrigin { owner: owner.source_names.clone(), owner_wire: owner.name.clone(), owner_span: owner.span,
        owner_kind: owner.kind, primitive, recipe_version: 1 };
    Some(MethodDecl {
        original_type_context: None, name: name.into(), rust_name: None,
        type_params: vec![], type_param_bounds: vec![], return_type: JavaType::Primitive(primitive),
        throws: vec![], params: vec![], modifiers: vec![Modifier::Public, Modifier::MaterializedNumberDefault(origin)],
        body: Some(Block { statements: vec![Stmt::Return(Some(Expr::Cast { origin: Default::default(), ty: JavaType::Primitive(primitive),
            expr: Box::new(Expr::Call { origin: Default::default(), receiver: Some(Box::new(Expr::This)), name: "intValue".into(), type_args: vec![],args: vec![],resolved: None }) }))] }),
        span: owner.span,
    })
}
/// Validate the current resolved body against the producer recipe. Only Rust
/// name and call-resolution decorations may differ; no extra source effects.
pub(crate) fn materialized_number_default_call<'a>(owner: &TypeDecl, method: &'a MethodDecl,
    operation: NumberConversion) -> Option<(&'a MaterializedNumberDefaultOrigin, &'a crate::java_ir::ResolvedCall)> {
    use crate::java_ir::{CallKind, Expr, Stmt};
    if !operation.has_native_default || !operation.matches(method) || method.original_type_context.is_some()
        || method.span != owner.span || !method.type_params.is_empty() || !method.type_param_bounds.is_empty()
        || !method.throws.is_empty() || method.modifiers.len() != 2 || method.modifiers[0] != Modifier::Public { return None; }
    let Modifier::MaterializedNumberDefault(origin) = &method.modifiers[1] else { return None; };
    if !origin.matches_owner(owner, operation.primitive) { return None; }
    let [Stmt::Return(Some(Expr::Cast { ty: JavaType::Primitive(primitive), expr, .. }))] = method.body.as_ref()?.statements.as_slice() else { return None; };
    if *primitive != operation.primitive { return None; }
    let Expr::Call { receiver: Some(receiver), name, type_args, args, resolved: Some(call)  , .. } = expr.as_ref() else { return None; };
    if receiver.as_ref() != &Expr::This || name != "intValue" || !type_args.is_empty() || !args.is_empty()
        || call.kind != CallKind::Instance || call.return_type != JavaType::Primitive(PrimitiveType::Int)
        || !call.type_args.is_empty() || !call.arg_target_types.is_empty() || !call.arg_coercions.is_empty()
        || !call.invocation_is_consistent() { return None; }
    let invocation = call.invocation.as_ref()?;
    if invocation.declaration.java_name != "intValue" || !invocation.declaration.declared_params.is_empty()
        || !matches!(invocation.layout, crate::java_ir::InvocationLayout::Fixed) { return None; }
    Some((origin, call))
}

#[cfg(test)]
mod materialized_default_origin_contracts {
    use super::*;
    use crate::java_ir::{Member, Stmt, Expr};
    fn resolved() -> Program {
        let parsed=crate::parser::parse_java_source("class N extends java.lang.Number {public int intValue(){return 3;} public long longValue(){return 3;} public float floatValue(){return 3;} public double doubleValue(){return 3;}} class Other {}");
        crate::resolve::resolve_program(&parsed.program,parsed.diagnostics).program
    }
    #[test]
    fn actual_resolver_defaults_bind_owner_and_selected_virtual_int_recipe() {
        let program=resolved();let owner=&program.types[0];
        for operation in NUMBER_CONVERSIONS.into_iter().filter(|op|op.has_native_default) {
            let method=owner.members.iter().find_map(|member|match member{Member::Method(method)if operation.matches(method)=>Some(method),_=>None}).unwrap();
            let (origin,call)=materialized_number_default_call(owner,method,operation).expect("actual resolver-owned narrowing recipe");
            assert!(origin.matches_owner(owner,operation.primitive));
            assert!(!origin.matches_owner(&program.types[1],operation.primitive));
            assert_eq!(call.return_type,JavaType::Primitive(PrimitiveType::Int));
        }
    }
    #[test]
    fn missing_foreign_and_mutated_default_recipe_markers_are_not_proof() {
        let program=resolved();let owner=&program.types[0];let operation=NUMBER_CONVERSIONS[4];
        let method=owner.members.iter().find_map(|member|match member{Member::Method(method)if operation.matches(method)=>Some(method),_=>None}).unwrap();
        for mode in 0..3 {
            let mut changed=method.clone();
            match mode {
                0=>changed.modifiers.retain(|modifier|!matches!(modifier,Modifier::MaterializedNumberDefault(_))),
                1=>changed.modifiers=materialized_number_default_method(&program.types[1],PrimitiveType::Byte).unwrap().modifiers,
                _=>changed.body.as_mut().unwrap().statements.push(Stmt::Return(None)),
            }
            assert!(materialized_number_default_call(owner,&changed,operation).is_none());
        }
        let mut changed=method.clone();
        let Stmt::Return(Some(Expr::Cast{ty,..}))=&mut changed.body.as_mut().unwrap().statements[0]else{panic!()};
        *ty=JavaType::Primitive(PrimitiveType::Short);
        assert!(materialized_number_default_call(owner,&changed,operation).is_none());
    }
    #[test]
    fn inherited_default_copy_keeps_the_declaring_owner_origin() {
        let parsed=crate::parser::parse_java_source("abstract class Base<T> extends java.lang.Number {} abstract class Child extends Base<String> {}");
        let program=crate::resolve::resolve_program(&parsed.program,parsed.diagnostics).program;
        let base=&program.types[0];let child=&program.types[1];let operation=NUMBER_CONVERSIONS[4];
        let inherited=crate::inherited_members::inherited_instance_method_refs_for_type(child,&program).into_iter().find(|entry|operation.matches(entry.method())).unwrap();
        let Modifier::MaterializedNumberDefault(origin)=&inherited.method().modifiers[1]else{panic!("copied provenance lost");};
        assert!(origin.matches_owner(base,PrimitiveType::Byte));
        assert!(!origin.matches_owner(child,PrimitiveType::Byte));
    }
}
