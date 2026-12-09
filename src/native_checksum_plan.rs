//! Original owner and declaration selection for the JDK Checksum protocol.
use crate::{
    class_initialization::CHECKSUM_OWNER,
    facts::FactSet,
    java_ir::{JavaType, MethodDecl, Modifier, Param, PrimitiveType, Program, TypeDecl, TypeKind},
    original_java_authority::{OriginalDeclarationId, OriginalHierarchyRelation, OriginalHierarchySelectedOwner, PreparedOriginalHierarchyOwners},
    original_string_type_binding::PreparedOriginalTypeReplay,
    source_emission::SourceEmissionPlan,
};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Operation {
    UpdateInt,
    UpdateRange,
    GetValue,
    Reset,
    UpdateArray,
    UpdateBuffer,
}

impl Operation {
    pub(crate) const ALL: [Self; 6] = [
        Self::UpdateInt,
        Self::UpdateRange,
        Self::GetValue,
        Self::Reset,
        Self::UpdateArray,
        Self::UpdateBuffer,
    ];

    pub(crate) fn java_name(self) -> &'static str {
        match self {
            Self::GetValue => "getValue",
            Self::Reset => "reset",
            _ => "update",
        }
    }

    pub(crate) fn descriptor(self) -> &'static str {
        match self {
            Self::UpdateInt => "(I)V",
            Self::UpdateRange => "([BII)V",
            Self::GetValue => "()J",
            Self::Reset => "()V",
            Self::UpdateArray => "([B)V",
            Self::UpdateBuffer => "(Ljava/nio/ByteBuffer;)V",
        }
    }

    pub(crate) fn for_original_method(name: &str, descriptor: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|op| op.java_name() == name && op.descriptor() == descriptor)
    }

    pub(crate) fn rust_name(self) -> &'static str {
        match self {
            Self::UpdateInt => "update_int_result",
            Self::UpdateRange => "update_range_result",
            Self::GetValue => "get_value_result",
            Self::Reset => "reset_result",
            Self::UpdateArray => "update_array_result",
            Self::UpdateBuffer => "update_buffer_result",
        }
    }

    fn source_arity(self) -> usize {
        match self {
            Self::UpdateRange => 3,
            Self::UpdateInt | Self::UpdateArray | Self::UpdateBuffer => 1,
            Self::GetValue | Self::Reset => 0,
        }
    }

    pub(crate) fn params(self) -> Vec<JavaType> {
        let int = || JavaType::Primitive(PrimitiveType::Int);
        let array = || JavaType::Array(Box::new(JavaType::Primitive(PrimitiveType::Byte)));
        match self {
            Self::UpdateInt => vec![int()],
            Self::UpdateRange => vec![array(), int(), int()],
            Self::UpdateArray => vec![array()],
            Self::UpdateBuffer => vec![JavaType::Named { name: "java.nio.ByteBuffer".into(), args: vec![] }],
            Self::GetValue | Self::Reset => vec![],
        }
    }

    pub(crate) fn return_type(self) -> JavaType {
        match self {
            Self::GetValue => JavaType::Primitive(PrimitiveType::Long),
            _ => JavaType::Void,
        }
    }

    pub(crate) fn has_platform_default(self) -> bool {
        matches!(self, Self::UpdateArray | Self::UpdateBuffer)
    }

    pub(crate) fn retained_array(self) -> bool {
        matches!(self, Self::UpdateArray | Self::UpdateRange)
    }

    fn source_contract(self) -> MethodDecl {
        MethodDecl {
            original_type_context: None,
            name: self.java_name().into(),
            rust_name: None,
            return_type: self.return_type(),
            params: self.params().into_iter().enumerate().map(|(index, ty)| {
                let name = format!("arg{index}");
                Param { source_name: name.clone(), name, ty, is_varargs: false, binding: None }
            }).collect(),
            modifiers: vec![Modifier::Public, Modifier::Abstract],
            body: None,
            type_params: vec![],
            type_param_bounds: vec![],
            throws: vec![],
            span: Default::default(),
        }
    }

    fn matches_parameters(self, method: &MethodDecl) -> bool {
        method.params.iter().map(|param| &param.ty).eq(self.params().iter())
    }

    fn matches_declaration(self, method: &MethodDecl) -> bool {
        method.name == self.java_name()
            && method.modifiers.contains(&Modifier::Public)
            && !method.modifiers.contains(&Modifier::Static)
            && method.type_params.is_empty()
            && method.return_type == self.return_type()
            && self.matches_parameters(method)
            && (self == Self::UpdateArray || !method.params.iter().any(|param| param.is_varargs))
    }

    fn could_match_unproved_parameters(
        self,
        method: &MethodDecl,
        unresolved_owner_binders: &[String],
    ) -> bool {
        let expected = self.params();
        method.params.len() == expected.len()
            && method.params.iter().zip(&expected).all(|(param, expected)| {
                if &param.ty == expected {
                    return true;
                }
                match &param.ty {
                    JavaType::Unknown(_) => true,
                    JavaType::Named { name, args } if args.is_empty() => {
                        unresolved_owner_binders.contains(name)
                            || (self == Self::UpdateBuffer && name == "ByteBuffer")
                    }
                    _ => false,
                }
            })
    }
}

pub(crate) fn backend_selected(facts: &FactSet) -> bool {
    crate::native_operation_backend::default_owner(CHECKSUM_OWNER, facts)
        && Operation::ALL.into_iter().all(|op| {
            let params = op.params();
            crate::native_operation_backend::default_member(
                CHECKSUM_OWNER, op.java_name(), params.len(), &params, facts,
            )
        })
}

fn type_id(ty: &TypeDecl) -> Option<&OriginalDeclarationId> {
    ty.source_names.as_ref()?.original_declaration.as_ref()
}

fn named_types(program: &Program) -> impl Iterator<Item = &TypeDecl> {
    crate::original_java_authority::source_declaration_sites(program)
        .into_iter().map(|site| site.owner()).filter(|owner| type_id(owner).is_some())
}

fn headers(ty: &TypeDecl) -> impl Iterator<Item = (OriginalHierarchyRelation, usize, &str)> {
    let interface_relation = if ty.kind == TypeKind::Interface {
        OriginalHierarchyRelation::Extends
    } else {
        OriginalHierarchyRelation::Implements
    };
    ty.extends.as_deref().map(|edge| (OriginalHierarchyRelation::Extends, 0, edge))
        .into_iter().chain(ty.implements.iter().enumerate()
            .map(move |(ordinal, edge)| (interface_relation, ordinal + usize::from(
                ty.kind == TypeKind::Interface && ty.extends.is_some()
            ), edge.as_str())))
}

fn original_method_id(method: &MethodDecl) -> Option<&OriginalDeclarationId> {
    method.original_type_context.as_ref()?.named_declaration_at(method.span, "method_declaration")
}

fn source_checksum_methods(ty: &TypeDecl) -> impl Iterator<Item = &MethodDecl> {
    ty.members.iter().filter_map(|member| match member {
        crate::java_ir::Member::Method(method)
            if Operation::ALL.iter().any(|operation| {
                operation.java_name() == method.name
                    && operation.source_arity() == method.params.len()
            })
                && !method.modifiers.iter().any(|modifier| matches!(
                    modifier, Modifier::Static | Modifier::Private | Modifier::InheritedContract
                )) => Some(method),
        _ => None,
    })
}

fn source_member_surface_matches(saved: &TypeDecl, current: &TypeDecl) -> bool {
    let saved = source_checksum_methods(saved).collect::<Vec<_>>();
    let current = source_checksum_methods(current).collect::<Vec<_>>();
    saved.len() == current.len() && saved.iter().all(|saved| {
        let Some(id) = original_method_id(saved) else { return false; };
        let mut matches = current.iter().filter(|current| original_method_id(current) == Some(id));
        matches.next().is_some_and(|current| {
            current.body.is_some() == saved.body.is_some()
                && current.modifiers == saved.modifiers
                && current.params.iter().map(|param| param.is_varargs)
                    .eq(saved.params.iter().map(|param| param.is_varargs))
        }) && matches.next().is_none()
    })
}

#[derive(Clone, Copy, Debug, Default)]
struct SourceHierarchy {
    implements_checksum: bool,
    external_member_surface_unproved: bool,
    source_member_surface_unproved: bool,
}

impl SourceHierarchy {
    fn include(&mut self, parent: Self) {
        self.implements_checksum |= parent.implements_checksum;
        self.external_member_surface_unproved |= parent.external_member_surface_unproved;
        self.source_member_surface_unproved |= parent.source_member_surface_unproved;
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum SourceOperationSelection<'a> {
    Source { declaring: &'a TypeDecl, method: &'a MethodDecl },
    PlatformDefault,
    Unsupported(&'static str),
}

/// Exact direct SOURCE edge for one original java.base Checksum declaration.
pub(crate) struct SourceChecksumInterfaceEdge {
    owner: crate::java_ir::SourceTypeNames,
    ordinal: usize,
    current: String,
    original: String,
}

impl SourceChecksumInterfaceEdge {
    pub(crate) fn matches(&self, owner: &TypeDecl) -> bool {
        owner.source_names.as_ref() == Some(&self.owner)
            && owner.implements.get(self.ordinal) == Some(&self.current)
    }

    pub(crate) fn names(&self) -> impl Iterator<Item = &str> {
        [self.current.as_str(), self.original.as_str()].into_iter()
    }
}

pub(crate) struct SourcePlan<'a> {
    program: &'a Program,
    prepared: &'a PreparedOriginalTypeReplay,
    hierarchy: PreparedOriginalHierarchyOwners,
    current: HashMap<String, &'a TypeDecl>,
    original: HashMap<String, (&'a Program, &'a TypeDecl)>,
}

impl<'a> SourcePlan<'a> {
    pub(crate) fn new(
        program: &'a Program,
        facts: &FactSet,
        prepared: Option<&'a PreparedOriginalTypeReplay>,
    ) -> Option<Self> {
        let prepared = prepared?;
        // A spelling may justify looking for a receipt, never publishing one.
        if !named_types(program).any(|ty| headers(ty).any(|(_, _, header)| {
            matches!(crate::parser::parse_hierarchy_type(header),
                JavaType::Named { name, args } if args.is_empty() && (name == CHECKSUM_OWNER || name == "Checksum"))
        }))
            || !backend_selected(facts)
            || !prepared.matches_current_declaration_census(program)
            || prepared.validate_owned_hierarchy_environment().is_err()
        {
            return None;
        }
        let hierarchy = prepared.hierarchy_owner_scope()?;
        let mut current = HashMap::new();
        let mut original = HashMap::new();
        for ty in named_types(program) {
            let name = &ty.source_names.as_ref()?.binary;
            if current.insert(name.clone(), ty).is_some() {
                return None;
            }
        }
        for unit in prepared.units() {
            for ty in named_types(unit) {
                let name = &ty.source_names.as_ref()?.binary;
                if original.insert(name.clone(), (unit, ty)).is_some() {
                    return None;
                }
            }
        }
        Some(Self { program, prepared, hierarchy, current, original })
    }

    fn current_owner(&self, owner: &TypeDecl) -> Option<&'a TypeDecl> {
        let names = owner.source_names.as_ref()?;
        let current = *self.current.get(&names.binary)?;
        (current.source_names.as_ref() == Some(names)
            && current.name == owner.name
            && current.span == owner.span
            && current.kind == owner.kind
            && current.modifiers == owner.modifiers
            && current.type_params == owner.type_params
            && current.type_param_bounds == owner.type_param_bounds
            && current.extends == owner.extends
            && current.implements == owner.implements
            && current.permits == owner.permits)
            .then_some(current)
    }

    pub(crate) fn is_member(&self, owner: &TypeDecl) -> bool {
        self.current_owner(owner)
            .and_then(|current| self.source_hierarchy(current, &mut HashSet::new()))
            .is_some_and(|hierarchy| hierarchy.implements_checksum)
    }

    pub(crate) fn direct_checksum_interface_edge(
        &self,
        owner: &TypeDecl,
    ) -> Option<SourceChecksumInterfaceEdge> {
        let owner = self.current_owner(owner)?;
        if owner.kind != TypeKind::Class {
            return None;
        }
        let names = owner.source_names.as_ref()?;
        let (unit, saved) = *self.original.get(&names.binary)?;
        if saved.source_names.as_ref() != Some(names)
            || saved.implements.len() != owner.implements.len()
        {
            return None;
        }
        let mut edges = saved.implements.iter().zip(&owner.implements)
            .enumerate().filter_map(|(ordinal, (original, current))| {
                let written = crate::parser::parse_hierarchy_type(original);
                let selected = self.hierarchy.selected_owner(
                    unit, saved, OriginalHierarchyRelation::Implements, ordinal, &written,
                )?;
                let OriginalHierarchySelectedOwner::Class { canonical, binary, module } = selected else {
                    return None;
                };
                if canonical != CHECKSUM_OWNER || binary != CHECKSUM_OWNER || module != "java.base" {
                    return None;
                }
                let JavaType::Named { name, args } = crate::parser::parse_hierarchy_type(current) else {
                    return None;
                };
                if !args.is_empty() || (name != CHECKSUM_OWNER
                    && written != (JavaType::Named { name, args }))
                {
                    return None;
                }
                Some(SourceChecksumInterfaceEdge {
                    owner: names.clone(), ordinal,
                    current: current.clone(), original: original.clone(),
                })
            });
        let edge = edges.next()?;
        edges.next().is_none().then_some(edge)
    }

    fn source_hierarchy(
        &self,
        owner: &TypeDecl,
        visiting: &mut HashSet<String>,
    ) -> Option<SourceHierarchy> {
        let identity = owner.source_names.as_ref()?;
        let (unit, saved) = *self.original.get(&identity.binary)?;
        if saved.source_names.as_ref() != Some(identity)
            || saved.kind != owner.kind
            || saved.modifiers != owner.modifiers
            || !visiting.insert(identity.binary.clone())
        {
            return None;
        }
        let written = headers(saved).collect::<Vec<_>>();
        let current = headers(owner).collect::<Vec<_>>();
        if written.len() != current.len() {
            return None;
        }
        let mut hierarchy = SourceHierarchy {
            source_member_surface_unproved: !source_member_surface_matches(saved, owner),
            ..SourceHierarchy::default()
        };
        for ((relation, ordinal, written), (current_relation, current_ordinal, current))
            in written.into_iter().zip(current)
        {
            if relation != current_relation || ordinal != current_ordinal {
                return None;
            }
            let written = crate::parser::parse_hierarchy_type(written);
            let JavaType::Named { name: current_name, args: current_args } =
                crate::parser::parse_hierarchy_type(current) else { return None; };
            match self.hierarchy.selected_owner(unit, saved, relation, ordinal, &written)? {
                OriginalHierarchySelectedOwner::Class { canonical, binary, module }
                    if canonical == CHECKSUM_OWNER && binary == CHECKSUM_OWNER && module == "java.base" =>
                {
                    if !current_args.is_empty()
                        || (current_name != CHECKSUM_OWNER
                            && written != (JavaType::Named { name: current_name, args: current_args }))
                    {
                        return None;
                    }
                    hierarchy.implements_checksum = true;
                }
                OriginalHierarchySelectedOwner::Class { canonical, binary, module } => {
                    let JavaType::Named { name: original_name, args: original_args } = written else {
                        return None;
                    };
                    if current_args != original_args
                        || (current_name != *canonical && current_name != original_name)
                    {
                        return None;
                    }
                    // Known Object has no Checksum operation. Other external
                    // types can contribute a method unless their original
                    // member surface has been separately proved.
                    hierarchy.external_member_surface_unproved |= canonical != "java.lang.Object"
                        || binary != "java.lang.Object" || module != "java.base";
                }
                OriginalHierarchySelectedOwner::Source { canonical, binary, declaration } => {
                    let parent = crate::inherited_members::find_type_decl_for_owner_context(
                        self.program, &owner.name, &current_name,
                    )?;
                    let exact = self.current.get(binary)?;
                    let names = parent.source_names.as_ref()?;
                    if !std::ptr::eq(parent, *exact) || names.canonical != *canonical
                        || type_id(parent) != Some(declaration)
                    {
                        return None;
                    }
                    hierarchy.include(self.source_hierarchy(parent, visiting)?);
                }
            }
        }
        visiting.remove(&identity.binary);
        Some(hierarchy)
    }

    pub(crate) fn select_source_operation(
        &self,
        owner: &TypeDecl,
        operation: Operation,
    ) -> SourceOperationSelection<'a> {
        use SourceOperationSelection::{PlatformDefault, Source, Unsupported};

        let Some(current) = self.current_owner(owner) else {
            return Unsupported("receiver is outside the current source declaration census");
        };
        let Some(hierarchy) = self.source_hierarchy(current, &mut HashSet::new()) else {
            return Unsupported("receiver has an unproved original hierarchy");
        };
        if !hierarchy.implements_checksum {
            return Unsupported("receiver is not a proved source Checksum implementor");
        }

        let contract = operation.source_contract();
        for (declaring, method) in crate::representation_lowering::implementing_method_candidates_in_hierarchy(
            current, &contract, self.program,
        ) {
            if method.modifiers.iter().any(|modifier| matches!(
                modifier, Modifier::Static | Modifier::Private | Modifier::InheritedContract
            )) || method.params.len() != contract.params.len() {
                continue;
            }

            // Compare the Java input slot without varargs syntax differences.
            // A Java byte... declaration implements the same ([B)V slot as
            // byte[]. The emitted source method still owns its call syntax.
            let substitutions = crate::inherited_members::source_ancestor_type_arguments(
                self.program, current, declaring,
            );
            let specialized = substitutions.as_ref().filter(|types| !types.is_empty())
                .map(|types| crate::java_type_substitution::specialized_method(method, types));
            let effective = specialized.as_ref().unwrap_or(method);
            if !operation.matches_parameters(effective) {
                let unresolved_binders = if substitutions.is_none() {
                    declaring.type_params.as_slice()
                } else {
                    &[]
                };
                if operation.could_match_unproved_parameters(effective, unresolved_binders) {
                    return Unsupported("source Checksum override needs exact original parameter types");
                }
                continue;
            }
            if !operation.matches_parameters(method) {
                // Inherited Base<T>.update(T), for example, can implement
                // ([B)V when the subclass binds T=byte[]. That call needs the
                // original bridge's erased argument check and specialized
                // source parameter ABI; the platform default is not selected.
                return Unsupported("inherited Checksum override needs a checked generic bridge to its original declaration");
            }
            if declaring.kind == TypeKind::Interface && hierarchy.external_member_surface_unproved {
                return Unsupported("an external ancestor can take precedence over the source interface default");
            }

            if !std::ptr::eq(declaring, current) && hierarchy.source_member_surface_unproved {
                return Unsupported("a source ancestor's original override surface is incomplete");
            }
            let saved = original_method_id(method)
                .and_then(|id| self.prepared.selected_original_method(id));
            let Some(saved) = saved else {
                return Unsupported("selected Checksum override has no exact original source declaration");
            };
            if saved.owner.source_names != declaring.source_names
                || !operation.matches_declaration(method)
                || !operation.matches_declaration(saved.method)
                || method.body.is_none()
                || saved.method.body.is_none()
            {
                return Unsupported("selected Checksum override has no compatible original source body");
            }
            return Source { declaring, method };
        }

        if hierarchy.external_member_surface_unproved {
            return Unsupported("external ancestor member surface prevents proving the Checksum target");
        }
        if hierarchy.source_member_surface_unproved {
            return Unsupported("source ancestor member surface prevents proving the Checksum target");
        }
        if operation.has_platform_default() {
            PlatformDefault
        } else {
            Unsupported("required Checksum operation has no source implementation")
        }
    }
}

pub(crate) fn retained_source_array_methods<'a>(
    program: &'a Program,
    facts: &FactSet,
    prepared: Option<&'a PreparedOriginalTypeReplay>,
    emission: Option<&SourceEmissionPlan>,
) -> Vec<(&'a TypeDecl, &'a MethodDecl)> {
    let (Some(plan), Some(emission)) = (SourcePlan::new(program, facts, prepared), emission)
    else { return vec![]; };
    let mut selected = Vec::new();
    let mut seen = HashSet::new();
    for owner in named_types(program).filter(|owner| {
        owner.kind == TypeKind::Class && emission.contains_declaration(owner) && plan.is_member(owner)
    }) {
        for operation in [Operation::UpdateRange, Operation::UpdateArray] {
            if let SourceOperationSelection::Source { declaring, method } =
                plan.select_source_operation(owner, operation)
                && emission.contains_declaration(declaring)
                && seen.insert(crate::java_signature::JavaCallableKey::source_method_for_type(declaring, method))
            {
                selected.push((declaring, method));
            }
        }
    }
    selected
}
