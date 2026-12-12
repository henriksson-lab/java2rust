//! Declaration and allocation contracts for compiled OutputStream subclasses.
use crate::{
    facts::FactSet,
    java_ir::{JavaType, MethodDecl, Modifier, PrimitiveType, Program, TypeDecl, TypeKind},
    original_java_authority::OriginalHierarchySelectedOwner,
    original_string_type_binding::PreparedOriginalTypeReplay,
    representation::RepresentationPlan,
    storage_strategy::StoragePlacement,
};
use std::collections::BTreeMap;

pub(crate) const OWNER: &str = "java.io.OutputStream";
pub(crate) const FILTER_OWNER: &str = "java.io.FilterOutputStream";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum OutputStreamParent {
    OutputStream,
    FilterOutputStream,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum OutputOperation {
    Scalar,
    Whole,
    Range,
    Flush,
    Close,
}

pub(crate) fn byte_array() -> JavaType {
    JavaType::Array(Box::new(JavaType::Primitive(PrimitiveType::Byte)))
}

impl OutputOperation {
    pub(crate) fn from_signature(name: &str, descriptor: &str) -> Option<Self> {
        Some(match (name, descriptor) {
            ("write", "(I)V") => Self::Scalar,
            ("write", "([B)V") => Self::Whole,
            ("write", "([BII)V") => Self::Range,
            ("flush", "()V") => Self::Flush,
            ("close", "()V") => Self::Close,
            _ => return None,
        })
    }

    pub(crate) fn for_method(method: &MethodDecl) -> Option<Self> {
        if method.return_type != JavaType::Void || method.modifiers.contains(&Modifier::Static)
            || !method.modifiers.contains(&Modifier::Public) || !method.type_params.is_empty()
        {
            return None;
        }
        let parameters = method.params.iter().map(|param| &param.ty).collect::<Vec<_>>();
        let int = JavaType::Primitive(PrimitiveType::Int);
        let descriptor = match parameters.as_slice() {
            [] => "()V",
            [ty] if **ty == int => "(I)V",
            [ty] if crate::native_primitive_array_policy::descriptor(ty) == Some("[B") => "([B)V",
            [ty, offset, length] if crate::native_primitive_array_policy::descriptor(ty) == Some("[B")
                && **offset == int && **length == int => "([BII)V",
            _ => return None,
        };
        Self::from_signature(&method.name, descriptor)
    }

    pub(crate) fn takes_array(self) -> bool {
        matches!(self, Self::Whole | Self::Range)
    }
}

pub(crate) fn source_owner(
    owner: &TypeDecl,
    prepared: Option<&PreparedOriginalTypeReplay>,
    facts: &FactSet,
) -> bool {
    source_parent(owner, prepared, facts).is_some()
}

fn source_parent(
    owner: &TypeDecl,
    prepared: Option<&PreparedOriginalTypeReplay>,
    facts: &FactSet,
) -> Option<OutputStreamParent> {
    if owner.kind != TypeKind::Class || !owner.type_params.is_empty()
        || !owner.modifiers.contains(&Modifier::Final)
        || !crate::class_initialization::native_stock_output_stream_base(facts)
    {
        return None;
    }
    let names = owner.source_names.as_ref()?;
    let OriginalHierarchySelectedOwner::Class { canonical, binary, module } =
        prepared?.original_selected_superclass_owner(names, 1 + owner.implements.len())?
    else { return None; };
    if canonical != binary || module != "java.base" { return None; }
    match binary.as_str() {
        OWNER => Some(OutputStreamParent::OutputStream),
        FILTER_OWNER if crate::class_initialization::native_prerequisite_has_empty_initializer_with_facts(FILTER_OWNER, facts)
            && !owner.members.iter().any(|member| matches!(member,
                crate::java_ir::Member::Field(field) if field.name == "out")) =>
            Some(OutputStreamParent::FilterOutputStream),
        _ => None,
    }
}

pub(crate) fn extend_storage_requirements(
    program: &Program,
    prepared: Option<&PreparedOriginalTypeReplay>,
    facts: &FactSet,
    requirements: &mut BTreeMap<String, StoragePlacement>,
) {
    if !prepared.is_some_and(|prepared| prepared.matches_current_declaration_census(program)) {
        return;
    }
    for crate_owner in crate::original_java_authority::source_declaration_sites(program) {
        let owner = crate_owner.owner();
        if source_owner(owner, prepared, facts) {
            let placement = StoragePlacement::new(true, true, true);
            requirements.entry(owner.name.clone())
                .and_modify(|previous| *previous = previous.join(placement))
                .or_insert(placement);
        }
    }
}

pub(crate) fn plan_source_representations(
    program: &Program,
    prepared: Option<&PreparedOriginalTypeReplay>,
    facts: &FactSet,
    representations: &mut RepresentationPlan,
    emission: &crate::source_emission::SourceEmissionPlan,
) {
    if representations.world_plan().is_jvm()
        || !prepared.is_some_and(|prepared| prepared.matches_current_declaration_census(program))
    {
        return;
    }
    for site in crate::original_java_authority::source_declaration_sites(program) {
        let owner = site.owner();
        if !emission.contains_exact_named_declaration(owner) {
            continue;
        }
        let Some(parent) = source_parent(owner, prepared, facts) else { continue; };
        representations.select_native_source_output_stream(owner.name.clone(), parent);
        representations.require_canonical_native_primitive_array(&byte_array());
    }
}
