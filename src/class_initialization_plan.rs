//! Original SOURCE initialization order, independent of state/exception ABI.
use crate::java_ir::{Member, Modifier, Program, TypeDecl, TypeKind};
use crate::instantiated_native_ancestry::{OriginalTypeNameBinding as Binding, OriginalTypeNameRole as Role, OriginalTypeNameScopes};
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
    for member in &ty.members { if let Member::Type(child) = member { collect(child, out); } }
}
fn declarations(program: &Program) -> Vec<&TypeDecl> {
    let mut out = vec![];
    for ty in &program.types { collect(ty, &mut out); }
    out
}
fn original_matches(a: &TypeDecl, b: &TypeDecl) -> bool {
    a.kind == b.kind && a.span == b.span && a.source_names == b.source_names
        && a.source_names.as_ref().and_then(|n| n.original_declaration.as_ref()).is_some()
}
fn header_name(header: &str) -> &str { header.split('<').next().unwrap_or(header).trim() }
fn declares_default(ty: &TypeDecl) -> bool {
    ty.kind == TypeKind::Interface && ty.members.iter().any(|member| matches!(member,
        Member::Method(method) if method.body.is_some()
            && !method.modifiers.iter().any(|m| matches!(m, Modifier::Static | Modifier::Private | Modifier::Abstract | Modifier::InheritedContract))))
}
enum Selected<'a> { Source(&'a TypeDecl), External(String) }
struct Namespace<'a, 'o> {
    current: Vec<&'a TypeDecl>,
    original: Vec<&'o TypeDecl>,
    scopes: OriginalTypeNameScopes<'o>,
}
impl<'a> Namespace<'a, '_> {
    fn original(&self, owner: &TypeDecl) -> Result<&TypeDecl, PlanError> {
        let mut matches = self.original.iter().copied().filter(|raw| original_matches(raw, owner));
        let raw = matches.next().ok_or_else(|| PlanError::MissingOriginalOwner(owner.name.clone()))?;
        if matches.next().is_some() { return Err(PlanError::MissingOriginalOwner(owner.name.clone())); }
        Ok(raw)
    }
    fn source(&self, selected: &str) -> Result<&'a TypeDecl, PlanError> {
        let mut originals = self.original.iter().copied().filter(|raw| raw.source_names.as_ref().is_some_and(|n| n.canonical == selected || n.binary == selected));
        let raw = originals.next().ok_or_else(|| PlanError::UnresolvedDependency(selected.into()))?;
        if originals.next().is_some() { return Err(PlanError::UnresolvedDependency(selected.into())); }
        let mut current = self.current.iter().copied().filter(|ty| original_matches(raw, ty));
        let current_owner = current.next().ok_or_else(|| PlanError::UnresolvedDependency(selected.into()))?;
        if current.next().is_some() { return Err(PlanError::UnresolvedDependency(selected.into())); }
        Ok(current_owner)
    }
    fn select(&self, owner: &TypeDecl, raw_header: &str, current_header: &str) -> Result<Selected<'a>, PlanError> {
        let raw = self.original(owner)?;
        let canonical = &raw.source_names.as_ref().expect("original owner").canonical;
        let bind = |header: &str| self.scopes.bind_name(canonical, None, None, header_name(header), Role::Header);
        match (bind(raw_header), bind(current_header)) {
            (Ok(Binding::Source(a)), Ok(Binding::Source(b))) if a == b => Ok(Selected::Source(self.source(&a)?)),
            (Ok(Binding::External(a)), Ok(Binding::External(b))) if a == b => Ok(Selected::External(a)),
            _ => Err(PlanError::ChangedHierarchy(owner.name.clone())),
        }
    }
    fn interfaces(&self, owner: &TypeDecl) -> Result<Vec<Selected<'a>>, PlanError> {
        let raw = self.original(owner)?;
        let headers = |ty: &TypeDecl| {
            let mut values = Vec::new();
            if ty.kind == TypeKind::Interface { values.extend(ty.extends.iter().cloned()); }
            values.extend(ty.implements.iter().cloned()); values
        };
        let (original, current) = (headers(raw), headers(owner));
        if original.len() != current.len() { return Err(PlanError::ChangedHierarchy(owner.name.clone())); }
        original.iter().zip(&current).map(|(a,b)| self.select(owner,a,b)).collect()
    }
}

pub(crate) fn plan_for<'a>(owner: &'a TypeDecl, program: &'a Program) -> Result<ClassInitializationPlan<'a>, PlanError> {
    plan_for_with_external_interfaces(owner, program, |_| None)
}
pub(crate) fn plan_for_with_external_interfaces<'a>(
    owner: &'a TypeDecl, program: &'a Program,
    external: impl Fn(&str) -> Option<ExternalInterfaceDescriptor>,
) -> Result<ClassInitializationPlan<'a>, PlanError> {
    let current = declarations(program);
    let mut sources = HashSet::new(); let mut originals = Vec::new();
    for ty in &current {
        if let Some(id) = ty.source_names.as_ref().and_then(|n| n.original_declaration.as_ref()) {
            let source = id.original_source_arc();
            if sources.insert(source.clone()) {
                let parsed = crate::parser::parse_java_source(&source);
                if parsed.diagnostics.has_errors() { return Err(PlanError::MissingOriginalOwner(ty.name.clone())); }
                originals.push(parsed.program);
            }
        }
    }
    let units = originals.iter().collect::<Vec<_>>();
    let scopes = OriginalTypeNameScopes::from_original_units(&units).map_err(|_| PlanError::UnresolvedDependency(owner.name.clone()))?;
    let original = originals.iter().flat_map(declarations).collect();
    let namespace = Namespace { current, original, scopes };
    let raw = namespace.original(owner)?;
    let mut result = ClassInitializationPlan { owner, dependencies: vec![] };
    // Initializing an interface itself does not initialize its superinterfaces.
    if owner.kind == TypeKind::Interface {
        namespace.interfaces(owner)?;
        return Ok(result);
    }
    match (&raw.extends, &owner.extends) {
        (Some(a), Some(b)) => match namespace.select(owner,a,b)? {
            Selected::Source(parent) => result.dependencies.push(InitializationDependency::SourceSuperclass(parent)),
            Selected::External(parent) => result.dependencies.push(InitializationDependency::ExternalSuperclass(parent)),
        },
        (None, None) => result.dependencies.push(InitializationDependency::ExternalSuperclass(match owner.kind {
            TypeKind::Enum => "java.lang.Enum", TypeKind::Record => "java.lang.Record", _ => "java.lang.Object",
        }.into())),
        _ => return Err(PlanError::ChangedHierarchy(owner.name.clone())),
    }
    fn visit<'a>(selected: Selected<'a>, namespace: &Namespace<'a, '_>, external: &impl Fn(&str) -> Option<ExternalInterfaceDescriptor>,
        active: &mut HashSet<String>, done: &mut HashSet<String>, out: &mut Vec<InitializationDependency<'a>>) -> Result<(), PlanError> {
        let name = match &selected {
            Selected::Source(ty) => ty.source_names.as_ref().expect("selected source").binary.clone(),
            Selected::External(name) => name.clone(),
        };
        if done.contains(&name) { return Ok(()); }
        if !active.insert(name.clone()) { return Err(PlanError::CyclicInterfaces(name)); }
        match selected {
            Selected::Source(ty) => {
                if ty.kind != TypeKind::Interface { return Err(PlanError::ExpectedInterface(name)); }
                for parent in namespace.interfaces(ty)? { visit(parent,namespace,external,active,done,out)?; }
                if declares_default(namespace.original(ty)?) { out.push(InitializationDependency::DefaultMethodInterface(ty)); }
            }
            Selected::External(name) => {
                let descriptor = external(&name).ok_or_else(|| PlanError::UnresolvedDependency(name.clone()))?;
                for parent in descriptor.superinterfaces { visit(Selected::External(parent),namespace,external,active,done,out)?; }
                if descriptor.declares_default_methods { out.push(InitializationDependency::ExternalDefaultMethodInterface(name)); }
            }
        }
        active.remove(&name); done.insert(name); Ok(())
    }
    let (mut active, mut done) = (HashSet::new(), HashSet::new());
    for interface in namespace.interfaces(owner)? { visit(interface,&namespace,&external,&mut active,&mut done,&mut result.dependencies)?; }
    Ok(result)
}

#[cfg(test)]
#[path = "class_initialization_plan_tests.rs"]
mod tests;
