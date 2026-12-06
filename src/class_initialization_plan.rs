//! Original SOURCE initialization order, independent of state/exception ABI.
use crate::instantiated_native_ancestry::{
    OriginalTypeNameBinding as Binding, OriginalTypeNameRole as Role, OriginalTypeNameScopes,
};
use crate::java_ir::{JavaType, Member, Modifier, Program, TypeDecl, TypeKind};
use crate::original_java_authority::{OriginalDeclarationId, OriginalHierarchySelectedOwner};
use crate::original_string_type_binding::PreparedOriginalTypeReplay;
use std::collections::HashSet;

#[derive(Debug)]
pub(crate) enum InitializationDependency<'a> {
    SourceSuperclass(&'a TypeDecl),
    ExternalSuperclass(String),
    DefaultMethodInterface(&'a TypeDecl),
    ExternalDefaultMethodInterface(String),
}
#[derive(Debug)]
pub(crate) struct ClassInitializationPlan<'a> {
    pub(crate) owner: &'a TypeDecl,
    pub(crate) dependencies: Vec<InitializationDependency<'a>>,
}
/// An external authority must describe the whole immediate interface surface,
/// not merely assert that an unknown name has no default methods.
pub(crate) struct ExternalInterfaceDescriptor {
    pub(crate) superinterfaces: Vec<String>,
    pub(crate) declares_default_methods: bool,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum PlanError {
    MissingOriginalOwner(String),
    ChangedHierarchy(String),
    UnresolvedDependency(String),
    ExpectedInterface(String),
    CyclicInterfaces(String),
}
fn collect<'a>(ty: &'a TypeDecl, out: &mut Vec<&'a TypeDecl>) {
    out.push(ty);
    for member in &ty.members {
        if let Member::Type(child) = member {
            collect(child, out);
        }
    }
}
fn declarations(program: &Program) -> Vec<&TypeDecl> {
    let mut out = vec![];
    for ty in &program.types {
        collect(ty, &mut out);
    }
    out
}
fn original_matches(a: &TypeDecl, b: &TypeDecl) -> bool {
    a.kind == b.kind
        && a.span == b.span
        && a.source_names == b.source_names
        && a.source_names
            .as_ref()
            .and_then(|n| n.original_declaration.as_ref())
            .is_some()
}
fn header_name(header: &str) -> &str {
    header.split('<').next().unwrap_or(header).trim()
}
fn declares_default(ty: &TypeDecl) -> bool {
    ty.kind == TypeKind::Interface && ty.members.iter().any(|member| matches!(member,
        Member::Method(method) if method.body.is_some()
            && !method.modifiers.iter().any(|m| matches!(m, Modifier::Static | Modifier::Private | Modifier::Abstract | Modifier::InheritedContract))))
}
enum Selected<'a> {
    Source(&'a TypeDecl),
    External(String),
}
struct Namespace<'a, 'o> {
    program: &'a Program,
    current: Vec<&'a TypeDecl>,
    original: Vec<&'o TypeDecl>,
    scopes: OriginalTypeNameScopes<'o>,
    prepared: Option<&'o PreparedOriginalTypeReplay>,
}
impl<'a> Namespace<'a, '_> {
    fn original(&self, owner: &TypeDecl) -> Result<&TypeDecl, PlanError> {
        let mut matches = self
            .original
            .iter()
            .copied()
            .filter(|raw| original_matches(raw, owner));
        let raw = matches
            .next()
            .ok_or_else(|| PlanError::MissingOriginalOwner(owner.name.clone()))?;
        if matches.next().is_some() {
            return Err(PlanError::MissingOriginalOwner(owner.name.clone()));
        }
        if self.prepared.is_some() {
            if raw.modifiers != owner.modifiers
                || raw.type_params != owner.type_params
                || raw.permits != owner.permits
            {
                return Err(PlanError::ChangedHierarchy(owner.name.clone()));
            }
            let changed = raw.type_param_bounds != owner.type_param_bounds
                || raw.extends != owner.extends
                || raw.implements != owner.implements;
            if changed
                && (!self.published_owner(owner) || !self.header_transport_matches(raw, owner))
            {
                return Err(PlanError::ChangedHierarchy(owner.name.clone()));
            }
        }
        Ok(raw)
    }
    /// Stage provenance alone is insufficient: each changed SOURCE atom is
    /// independently joined to its original declaration below.
    fn published_owner(&self, owner: &TypeDecl) -> bool {
        let Some(prepared) = self.prepared else {
            return false;
        };
        let Ok(Some(scope)) = prepared.constructor_body_scope(self.program) else {
            return false;
        };
        scope.contains_current_type(owner)
    }
    fn selected_source_target(
        &self,
        canonical: &str,
        declaration: Option<&OriginalDeclarationId>,
    ) -> Option<&'a TypeDecl> {
        let mut originals = self.original.iter().copied().filter(|ty| {
            ty.source_names.as_ref().is_some_and(|names| {
                (names.canonical == canonical || names.binary == canonical)
                    && declaration.is_none_or(|id| names.original_declaration.as_ref() == Some(id))
            })
        });
        let raw = originals.next()?;
        if originals.next().is_some() {
            return None;
        }
        let names = raw.source_names.as_ref()?;
        let id = names.original_declaration.as_ref()?;
        let mut current = self.current.iter().copied().filter(|ty| {
            ty.source_names.as_ref().is_some_and(|current| {
                current.original_declaration.as_ref() == Some(id)
                    && current.canonical == names.canonical
                    && current.binary == names.binary
            })
        });
        let target = current.next()?;
        if current.next().is_some() {
            return None;
        }
        Some(target)
    }
    fn source_alias_matches(&self, target: &TypeDecl, name: &str) -> bool {
        let Some(target_names) = &target.source_names else {
            return false;
        };
        if name != target.name && name != target_names.canonical && name != target_names.binary {
            return false;
        }
        !self.current.iter().any(|other| {
            other.source_names.as_ref().is_some_and(|names| {
                names.original_declaration != target_names.original_declaration
                    && (other.name == name || names.canonical == name || names.binary == name)
            })
        })
    }
    /// Recursively transport SOURCE qualification only. Structure, arity,
    /// argument/bound order and wildcard variance remain unchanged. Current
    /// normalized names are never rebound in an ambient NAME scope.
    fn type_transport_matches(
        &self,
        raw_owner: &TypeDecl,
        raw: &JavaType,
        current: &JavaType,
        root: Option<&OriginalHierarchySelectedOwner>,
    ) -> bool {
        if raw == current {
            return true;
        }
        fn atom(ty: &JavaType) -> Option<(&str, &[JavaType])> {
            match ty {
                JavaType::String => Some(("String", &[])),
                JavaType::Named { name, args } => Some((name, args)),
                _ => None,
            }
        }
        if let (Some((written, raw_args)), Some((name, current_args))) = (atom(raw), atom(current))
        {
            if raw_args.len() != current_args.len() {
                return false;
            }
            if written != name {
                let selected = match root {
                    Some(OriginalHierarchySelectedOwner::Source {
                        canonical,
                        declaration,
                        ..
                    }) => self.selected_source_target(canonical, Some(declaration)),
                    Some(OriginalHierarchySelectedOwner::Class { .. }) => return false,
                    None => {
                        let Some(names) = &raw_owner.source_names else {
                            return false;
                        };
                        match self.scopes.bind_name(
                            &names.canonical,
                            None,
                            None,
                            written,
                            Role::Header,
                        ) {
                            Ok(Binding::Source(canonical)) => {
                                self.selected_source_target(&canonical, None)
                            }
                            _ => None,
                        }
                    }
                };
                if !selected.is_some_and(|target| self.source_alias_matches(target, name)) {
                    return false;
                }
            }
            return raw_args
                .iter()
                .zip(current_args)
                .all(|(a, b)| self.type_transport_matches(raw_owner, a, b, None));
        }
        use crate::java_ir::WildcardBound;
        match (raw, current) {
            (JavaType::Array(a), JavaType::Array(b)) => {
                self.type_transport_matches(raw_owner, a, b, None)
            }
            (JavaType::Intersection(a), JavaType::Intersection(b)) => {
                a.len() == b.len()
                    && a.iter()
                        .zip(b)
                        .all(|(a, b)| self.type_transport_matches(raw_owner, a, b, None))
            }
            (
                JavaType::Wildcard(Some(WildcardBound::Extends(a))),
                JavaType::Wildcard(Some(WildcardBound::Extends(b))),
            )
            | (
                JavaType::Wildcard(Some(WildcardBound::Super(a))),
                JavaType::Wildcard(Some(WildcardBound::Super(b))),
            ) => self.type_transport_matches(raw_owner, a, b, None),
            _ => false,
        }
    }
    fn header_transport_matches(&self, raw: &TypeDecl, owner: &TypeDecl) -> bool {
        if raw.type_param_bounds.len() != owner.type_param_bounds.len()
            || raw.implements.len() != owner.implements.len()
        {
            return false;
        }
        let bounds = raw
            .type_param_bounds
            .iter()
            .zip(&owner.type_param_bounds)
            .all(|(a, b)| match (a, b) {
                (None, None) => true,
                (Some(a), Some(b)) => self.type_transport_matches(raw, a, b, None),
                _ => false,
            });
        let superclass = match (&raw.extends, &owner.extends) {
            (None, None) => true,
            (Some(a), Some(b)) => {
                let root = if raw.kind == TypeKind::Class {
                    let Some(prepared) = self.prepared else {
                        return false;
                    };
                    let Some(names) = &raw.source_names else {
                        return false;
                    };
                    let Some(selected) = prepared
                        .original_selected_superclass_owner(names, 1 + raw.implements.len())
                    else {
                        return false;
                    };
                    Some(selected)
                } else {
                    None
                };
                self.type_transport_matches(
                    raw,
                    &crate::parser::parse_hierarchy_type(a),
                    &crate::parser::parse_hierarchy_type(b),
                    root,
                )
            }
            _ => false,
        };
        bounds
            && superclass
            && raw.implements.iter().zip(&owner.implements).all(|(a, b)| {
                self.type_transport_matches(
                    raw,
                    &crate::parser::parse_hierarchy_type(a),
                    &crate::parser::parse_hierarchy_type(b),
                    None,
                )
            })
    }
    /// Independent target check retained for negative tests that model a buggy
    /// published resolver; publication cannot authorize the wrong SOURCE ID.
    fn source_qualification_target_matches(&self, raw: &TypeDecl, owner: &TypeDecl) -> bool {
        let (Some(prepared), Some(names), Some(a), Some(b)) = (
            self.prepared,
            &raw.source_names,
            &raw.extends,
            &owner.extends,
        ) else {
            return false;
        };
        let Some(selected @ OriginalHierarchySelectedOwner::Source { .. }) =
            prepared.original_selected_superclass_owner(names, 1 + raw.implements.len())
        else {
            return false;
        };
        if a == b {
            // This helper specifically checks changed qualification. Equal
            // raw spelling has its own original-selection compatibility lane.
            return false;
        }
        self.type_transport_matches(
            raw,
            &crate::parser::parse_hierarchy_type(a),
            &crate::parser::parse_hierarchy_type(b),
            Some(selected),
        )
    }
    fn source(&self, selected: &str) -> Result<&'a TypeDecl, PlanError> {
        let mut originals = self.original.iter().copied().filter(|raw| {
            raw.source_names
                .as_ref()
                .is_some_and(|n| n.canonical == selected || n.binary == selected)
        });
        let raw = originals
            .next()
            .ok_or_else(|| PlanError::UnresolvedDependency(selected.into()))?;
        if originals.next().is_some() {
            return Err(PlanError::UnresolvedDependency(selected.into()));
        }
        let mut current = self
            .current
            .iter()
            .copied()
            .filter(|ty| original_matches(raw, ty));
        let current_owner = current
            .next()
            .ok_or_else(|| PlanError::UnresolvedDependency(selected.into()))?;
        if current.next().is_some() {
            return Err(PlanError::UnresolvedDependency(selected.into()));
        }
        Ok(current_owner)
    }
    fn select(
        &self,
        owner: &TypeDecl,
        raw_header: &str,
        current_header: &str,
    ) -> Result<Selected<'a>, PlanError> {
        let raw = self.original(owner)?;
        let canonical = &raw.source_names.as_ref().expect("original owner").canonical;
        if self.prepared.is_some() {
            if raw_header != current_header
                && (!self.published_owner(owner)
                    || !self.type_transport_matches(
                        raw,
                        &crate::parser::parse_hierarchy_type(raw_header),
                        &crate::parser::parse_hierarchy_type(current_header),
                        None,
                    ))
            {
                return Err(PlanError::ChangedHierarchy(owner.name.clone()));
            }
            return match self.scopes.bind_name(
                canonical,
                None,
                None,
                header_name(raw_header),
                Role::Header,
            ) {
                Ok(Binding::Source(name)) => self
                    .selected_source_target(&name, None)
                    .map(Selected::Source)
                    .ok_or_else(|| PlanError::UnresolvedDependency(name)),
                Ok(Binding::External(name)) => Ok(Selected::External(name)),
                _ => Err(PlanError::ChangedHierarchy(owner.name.clone())),
            };
        }
        let bind = |header: &str| {
            self.scopes
                .bind_name(canonical, None, None, header_name(header), Role::Header)
        };
        match (bind(raw_header), bind(current_header)) {
            (Ok(Binding::Source(a)), Ok(Binding::Source(b))) if a == b => {
                Ok(Selected::Source(self.source(&a)?))
            }
            (Ok(Binding::External(a)), Ok(Binding::External(b))) if a == b => {
                Ok(Selected::External(a))
            }
            _ => Err(PlanError::ChangedHierarchy(owner.name.clone())),
        }
    }

    fn superclass(
        &self,
        owner: &TypeDecl,
        raw_header: &str,
        current_header: &str,
    ) -> Result<Selected<'a>, PlanError> {
        let Some(prepared) = self.prepared else {
            return self.select(owner, raw_header, current_header);
        };
        let raw = self.original(owner)?;
        let names = raw
            .source_names
            .as_ref()
            .ok_or_else(|| PlanError::MissingOriginalOwner(owner.name.clone()))?;
        let count = usize::from(raw.extends.is_some()) + raw.implements.len();
        match prepared.original_selected_superclass_owner(names, count) {
            Some(OriginalHierarchySelectedOwner::Source {
                canonical,
                binary,
                declaration,
            }) => {
                let mut candidates = self.current.iter().copied().filter(|ty| {
                    ty.source_names.as_ref().is_some_and(|names| {
                        names.original_declaration.as_ref() == Some(declaration)
                            && names.canonical == *canonical
                            && names.binary == *binary
                    })
                });
                let selected = candidates
                    .next()
                    .ok_or_else(|| PlanError::UnresolvedDependency(canonical.clone()))?;
                if candidates.next().is_some() {
                    return Err(PlanError::UnresolvedDependency(canonical.clone()));
                }
                self.original(selected)?;
                Ok(Selected::Source(selected))
            }
            Some(OriginalHierarchySelectedOwner::Class { canonical, .. }) => {
                // TYPE-only dependency. Native readiness remains a distinct
                // initialization/backend decision made by the consumer.
                Ok(Selected::External(canonical.clone()))
            }
            None => Err(PlanError::UnresolvedDependency(format!(
                "owned superclass selection missing for {}",
                owner.name
            ))),
        }
    }
    fn interfaces(&self, owner: &TypeDecl) -> Result<Vec<Selected<'a>>, PlanError> {
        let raw = self.original(owner)?;
        let headers = |ty: &TypeDecl| {
            let mut values = Vec::new();
            if ty.kind == TypeKind::Interface {
                values.extend(ty.extends.iter().cloned());
            }
            values.extend(ty.implements.iter().cloned());
            values
        };
        let (original, current) = (headers(raw), headers(owner));
        if original.len() != current.len() {
            return Err(PlanError::ChangedHierarchy(owner.name.clone()));
        }
        original
            .iter()
            .zip(&current)
            .map(|(a, b)| self.select(owner, a, b))
            .collect()
    }
}

pub(crate) fn plan_for<'a>(
    owner: &'a TypeDecl,
    program: &'a Program,
) -> Result<ClassInitializationPlan<'a>, PlanError> {
    plan_for_with_external_interfaces(owner, program, |_| None)
}
pub(crate) fn plan_for_with_external_interfaces<'a>(
    owner: &'a TypeDecl,
    program: &'a Program,
    external: impl Fn(&str) -> Option<ExternalInterfaceDescriptor>,
) -> Result<ClassInitializationPlan<'a>, PlanError> {
    plan_for_with_prepared_original_types_and_external_interfaces(owner, program, None, external)
}

/// Supplied owned authority is fail-closed. Raw compatibility remains only in
/// the explicit None lane; a failed owned lookup never retries legacy names.
pub(crate) fn plan_for_with_prepared_original_types_and_external_interfaces<'a>(
    owner: &'a TypeDecl,
    program: &'a Program,
    prepared: Option<&PreparedOriginalTypeReplay>,
    external: impl Fn(&str) -> Option<ExternalInterfaceDescriptor>,
) -> Result<ClassInitializationPlan<'a>, PlanError> {
    let current = declarations(program);
    let mut sources = HashSet::new();
    let mut originals = Vec::new();
    for ty in &current {
        if let Some(id) = ty
            .source_names
            .as_ref()
            .and_then(|n| n.original_declaration.as_ref())
        {
            let source = id.original_source_arc();
            if sources.insert(source.clone()) {
                let parsed = crate::parser::parse_java_source(&source);
                if parsed.diagnostics.has_errors() {
                    return Err(PlanError::MissingOriginalOwner(ty.name.clone()));
                }
                originals.push(parsed.program);
            }
        }
    }
    if let Some(prepared) = prepared {
        if !prepared.has_owned_hierarchy_authority()
            || prepared.validate_owned_hierarchy_environment().is_err()
            || !prepared.matches_current_declaration_census(program)
            || current
                .iter()
                .filter(|ty| std::ptr::eq(**ty, owner))
                .count()
                != 1
        {
            return Err(PlanError::MissingOriginalOwner(owner.name.clone()));
        }
        // A census is a multiset; preserve actual enclosing named-owner
        // topology as well, so moving an unchanged nested declaration cannot
        // transplant its original lexical superclass selection.
        fn topology(program: &Program) -> Vec<(OriginalDeclarationId, Vec<OriginalDeclarationId>)> {
            fn visit(
                ty: &TypeDecl,
                parents: &mut Vec<OriginalDeclarationId>,
                out: &mut Vec<(OriginalDeclarationId, Vec<OriginalDeclarationId>)>,
            ) {
                let id = ty
                    .source_names
                    .as_ref()
                    .and_then(|names| names.original_declaration.clone());
                if let Some(id) = &id {
                    out.push((id.clone(), parents.clone()));
                    parents.push(id.clone());
                }
                for member in &ty.members {
                    if let Member::Type(child) = member {
                        visit(child, parents, out);
                    }
                }
                if id.is_some() {
                    parents.pop();
                }
            }
            let mut out = vec![];
            for ty in &program.types {
                visit(ty, &mut vec![], &mut out);
            }
            out
        }
        let expected = originals.iter().flat_map(topology).collect::<Vec<_>>();
        let actual = topology(program);
        if expected.len() != actual.len()
            || expected.iter().any(|entry| {
                actual
                    .iter()
                    .filter(|candidate| *candidate == entry)
                    .count()
                    != 1
            })
        {
            return Err(PlanError::ChangedHierarchy(owner.name.clone()));
        }
    }
    let units = originals.iter().collect::<Vec<_>>();
    let scopes = OriginalTypeNameScopes::from_original_units(&units)
        .map_err(|_| PlanError::UnresolvedDependency(owner.name.clone()))?;
    let original = originals.iter().flat_map(declarations).collect();
    let namespace = Namespace {
        program,
        current,
        original,
        scopes,
        prepared,
    };
    if prepared.is_some() {
        for current in &namespace.current {
            if current
                .source_names
                .as_ref()
                .and_then(|names| names.original_declaration.as_ref())
                .is_some()
            {
                namespace.original(current)?;
            }
        }
    }
    let raw = namespace.original(owner)?;
    let mut result = ClassInitializationPlan {
        owner,
        dependencies: vec![],
    };
    // Initializing an interface itself does not initialize its superinterfaces.
    if owner.kind == TypeKind::Interface {
        namespace.interfaces(owner)?;
        return Ok(result);
    }
    match (&raw.extends, &owner.extends) {
        (Some(a), Some(b)) => match namespace.superclass(owner, a, b)? {
            Selected::Source(parent) => result
                .dependencies
                .push(InitializationDependency::SourceSuperclass(parent)),
            Selected::External(parent) => result
                .dependencies
                .push(InitializationDependency::ExternalSuperclass(parent)),
        },
        (None, None) => result
            .dependencies
            .push(InitializationDependency::ExternalSuperclass(
                match owner.kind {
                    TypeKind::Enum => "java.lang.Enum",
                    TypeKind::Record => "java.lang.Record",
                    _ => "java.lang.Object",
                }
                .into(),
            )),
        _ => return Err(PlanError::ChangedHierarchy(owner.name.clone())),
    }
    fn visit<'a>(
        selected: Selected<'a>,
        namespace: &Namespace<'a, '_>,
        external: &impl Fn(&str) -> Option<ExternalInterfaceDescriptor>,
        active: &mut HashSet<String>,
        done: &mut HashSet<String>,
        out: &mut Vec<InitializationDependency<'a>>,
    ) -> Result<(), PlanError> {
        let name = match &selected {
            Selected::Source(ty) => ty
                .source_names
                .as_ref()
                .expect("selected source")
                .binary
                .clone(),
            Selected::External(name) => name.clone(),
        };
        if done.contains(&name) {
            return Ok(());
        }
        if !active.insert(name.clone()) {
            return Err(PlanError::CyclicInterfaces(name));
        }
        match selected {
            Selected::Source(ty) => {
                if ty.kind != TypeKind::Interface {
                    return Err(PlanError::ExpectedInterface(name));
                }
                for parent in namespace.interfaces(ty)? {
                    visit(parent, namespace, external, active, done, out)?;
                }
                if declares_default(namespace.original(ty)?) {
                    out.push(InitializationDependency::DefaultMethodInterface(ty));
                }
            }
            Selected::External(name) => {
                let descriptor =
                    external(&name).ok_or_else(|| PlanError::UnresolvedDependency(name.clone()))?;
                for parent in descriptor.superinterfaces {
                    visit(
                        Selected::External(parent),
                        namespace,
                        external,
                        active,
                        done,
                        out,
                    )?;
                }
                if descriptor.declares_default_methods {
                    out.push(InitializationDependency::ExternalDefaultMethodInterface(
                        name,
                    ));
                }
            }
        }
        active.remove(&name);
        done.insert(name);
        Ok(())
    }
    let (mut active, mut done) = (HashSet::new(), HashSet::new());
    for interface in namespace.interfaces(owner)? {
        visit(
            interface,
            &namespace,
            &external,
            &mut active,
            &mut done,
            &mut result.dependencies,
        )?;
    }
    Ok(result)
}

#[cfg(test)]
#[path = "class_initialization_plan_tests.rs"]
mod tests;
