use crate::{
    facts::FactSet,
    java_ir::{ConstructorDecl, JavaType, MethodDecl, Modifier, PrimitiveType, Program, TypeDecl},
    original_java_authority::{
        ConstructorEdgeKind, ConstructorTargetOrigin, OriginalHierarchySelectedOwner,
        source_declaration_sites,
    },
    original_string_type_binding::PreparedOriginalTypeReplay,
    representation::RepresentationPlan,
    source_emission::SourceEmissionPlan,
    storage_strategy::StoragePlacement,
};
use std::collections::{BTreeMap, HashMap, HashSet};

pub(crate) fn read_array_arity(method: &MethodDecl) -> Option<usize> {
    if method.name != "read" || method.return_type != JavaType::Primitive(PrimitiveType::Int)
        || method.modifiers.contains(&Modifier::Static) || !method.modifiers.contains(&Modifier::Public)
        || !method.type_params.is_empty()
    {
        return None;
    }
    let [array, rest @ ..] = method.params.as_slice() else { return None; };
    if crate::native_primitive_array_policy::descriptor(&array.ty) != Some("[B") {
        return None;
    }
    match rest {
        [] => Some(1),
        [start, count] if start.ty == JavaType::Primitive(PrimitiveType::Int)
            && count.ty == JavaType::Primitive(PrimitiveType::Int) => Some(3),
        _ => None,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum FilterStreamKind {
    Input,
    Output,
}

impl FilterStreamKind {
    pub(crate) fn owner(self) -> &'static str {
        match self {
            Self::Input => "java.io.FilterInputStream",
            Self::Output => "java.io.FilterOutputStream",
        }
    }

    fn constructor_descriptor(self) -> &'static str {
        match self {
            Self::Input => "(Ljava/io/InputStream;)V",
            Self::Output => "(Ljava/io/OutputStream;)V",
        }
    }
}

pub(crate) fn direct_parent(
    owner: &TypeDecl,
    prepared: &PreparedOriginalTypeReplay,
    facts: &FactSet,
) -> Option<FilterStreamKind> {
    let names = owner.source_names.as_ref()?;
    let OriginalHierarchySelectedOwner::Class { canonical, binary, module } =
        prepared.original_selected_superclass_owner(names, 1 + owner.implements.len())?
    else {
        return None;
    };
    if module != "java.base" || canonical != binary {
        return None;
    }
    let kind = match canonical.as_str() {
        "java.io.FilterInputStream" => FilterStreamKind::Input,
        "java.io.FilterOutputStream" => FilterStreamKind::Output,
        _ => return None,
    };
    crate::class_initialization::native_prerequisite_has_empty_initializer_with_facts(kind.owner(), facts)
        .then_some(kind)
}

pub(crate) fn selected_super_constructor(
    program: &Program,
    owner: &TypeDecl,
    constructor: &ConstructorDecl,
    kind: FilterStreamKind,
    prepared: &PreparedOriginalTypeReplay,
) -> bool {
    let selection = (|| {
        let scope = prepared.constructor_body_scope(program).ok()??;
        if !scope.contains_current_type(owner) {
            return None;
        }
        let original = constructor.original_type_context.as_ref()?
            .named_declaration_at(constructor.span, "constructor_declaration")?;
        let selected = scope.chain_selection(original, constructor, ConstructorEdgeKind::Super).ok()??;
        let row = selected.original_selection();
        Some(row.target_origin() == ConstructorTargetOrigin::Class
            && row.target_module() == "java.base"
            && row.target_binary_owner() == kind.owner()
            && row.declared_erasure_descriptor() == kind.constructor_descriptor()
            && row.target_source_declaration().is_none()
            && row.target_source_owner().is_none())
    })();
    selection.unwrap_or(false)
}

pub(crate) fn input_owners<'a>(
    program: &'a Program,
    prepared: Option<&PreparedOriginalTypeReplay>,
    facts: &FactSet,
) -> Vec<&'a TypeDecl> {
    let Some(prepared) = prepared.filter(|prepared| prepared.matches_current_declaration_census(program))
    else {
        return Vec::new();
    };
    if !crate::class_initialization::native_prerequisite_has_empty_initializer_with_facts(
        FilterStreamKind::Input.owner(), facts,
    ) {
        return Vec::new();
    }
    let mut declarations = HashMap::<&str, Option<&TypeDecl>>::new();
    for site in source_declaration_sites(program) {
        let owner = site.owner();
        if let Some(names) = owner.source_names.as_ref().filter(|names| names.original_declaration.is_some()) {
            declarations.entry(&names.canonical).and_modify(|previous| *previous = None).or_insert(Some(owner));
        }
    }
    declarations.values().filter_map(|entry| *entry).filter(|owner| {
        let mut current = *owner;
        let mut visited = HashSet::new();
        while let Some(names) = current.source_names.as_ref() {
            if !visited.insert(&current.name)
                || current.members.iter().any(|member| matches!(member,
                    crate::java_ir::Member::Field(field) if field.name == "in"))
            {
                return false;
            }
            match prepared.original_selected_superclass_owner(names, 1 + current.implements.len()) {
                Some(OriginalHierarchySelectedOwner::Source { canonical, declaration, .. }) => {
                    let Some(Some(parent)) = declarations.get(canonical.as_str()) else { return false; };
                    if parent.source_names.as_ref().and_then(|names| names.original_declaration.as_ref()) != Some(&declaration) {
                        return false;
                    }
                    current = parent;
                }
                Some(OriginalHierarchySelectedOwner::Class { canonical, binary, module }) => {
                    return canonical == FilterStreamKind::Input.owner()
                        && binary == canonical && module == "java.base";
                }
                None => return false,
            }
        }
        false
    }).collect()
}

pub(crate) fn extend_input_storage_requirements(
    program: &Program,
    prepared: Option<&PreparedOriginalTypeReplay>,
    facts: &FactSet,
    requirements: &mut BTreeMap<String, StoragePlacement>,
) {
    let placement = StoragePlacement::new(true, true, false);
    for owner in input_owners(program, prepared, facts) {
        requirements.entry(owner.name.clone())
            .and_modify(|current| *current = current.join(placement))
            .or_insert(placement);
    }
}

pub(crate) fn plan_input_representations(
    program: &Program,
    prepared: Option<&PreparedOriginalTypeReplay>,
    facts: &FactSet,
    representations: &mut RepresentationPlan,
    emission: &SourceEmissionPlan,
) {
    if representations.world_plan().is_jvm() {
        return;
    }
    for owner in input_owners(program, prepared, facts) {
        if emission.contains_exact_named_declaration(owner) {
            representations.select_native_source_filter_input_stream(owner.name.clone());
            representations.require_canonical_native_primitive_array(&crate::native_output_stream_call::byte_array());
        }
    }
}
