//! Pure declaration selection for constructor effect/ABI dependencies.
//! This module evaluates no effects and invents no constructor AST. Callers
//! supply an owner already selected in their actual source namespace.
use crate::java_ir::{ConstructorDecl, Member, ResolvedConstructor, TypeDecl, TypeKind};

#[derive(Clone, Copy)]
pub(crate) enum Target<'a> {
    Declared(&'a TypeDecl, &'a ConstructorDecl),
    Implicit(&'a TypeDecl),
}

#[derive(Clone, Copy)]
pub(crate) struct Selection<'a> {
    pub(crate) name: &'a str,
    pub(crate) formal_count: Option<usize>,
}
impl<'a> Selection<'a> {
    pub(crate) fn resolved(resolved: &'a ResolvedConstructor) -> Self {
        Self {
            name: &resolved.rust_name,
            formal_count: Some(formal_count(resolved)),
        }
    }
    pub(crate) fn normalized_name(self) -> &'a str {
        self.name.rsplit("::").next().unwrap_or(self.name)
    }
}

pub(crate) fn formal_count(resolved: &ResolvedConstructor) -> usize {
    resolved
        .invocation
        .as_ref()
        .map_or(resolved.params.len(), |invocation| {
            invocation.declaration.declared_params.len()
        })
}
pub(crate) fn actual_count(resolved: &ResolvedConstructor) -> usize {
    resolved
        .invocation
        .as_ref()
        .map_or(resolved.params.len(), |invocation| {
            invocation.argument_targets.len()
        })
}
pub(crate) fn arity_matches(ctor: &ConstructorDecl, count: usize) -> bool {
    ctor.params.len() == count
        || ctor
            .params
            .last()
            .is_some_and(|param| param.is_varargs && count >= ctor.params.len().saturating_sub(1))
}
pub(crate) fn admits_implicit(owner: &TypeDecl) -> bool {
    matches!(owner.kind, TypeKind::Class | TypeKind::Record)
        && !owner
            .members
            .iter()
            .any(|member| matches!(member, Member::Constructor(_)))
}
pub(crate) fn targets_in_owner<'a>(
    owner: &'a TypeDecl,
    selected: Option<Selection<'_>>,
    actual_count: usize,
) -> Vec<Target<'a>> {
    let constructors = owner
        .members
        .iter()
        .filter_map(|member| match member {
            Member::Constructor(ctor) => Some(ctor),
            _ => None,
        })
        .collect::<Vec<_>>();
    if constructors.is_empty() {
        let new = selected.is_none_or(|selection| {
            selection.normalized_name() == "new"
                && selection.formal_count.is_none_or(|count| count == 0)
        });
        return if admits_implicit(owner) && actual_count == 0 && new {
            vec![Target::Implicit(owner)]
        } else {
            Vec::new()
        };
    }
    if let Some(selection) = selected {
        let exact = constructors
            .iter()
            .copied()
            .filter(|ctor| {
                selection
                    .formal_count
                    .is_none_or(|count| count == ctor.params.len())
                    && arity_matches(ctor, actual_count)
                    && crate::java_signature::source_constructor_rust_name_with_count(
                        ctor,
                        constructors.len(),
                    ) == selection.normalized_name()
            })
            .collect::<Vec<_>>();
        if exact.len() == 1 {
            return vec![Target::Declared(owner, exact[0])];
        }
    }
    constructors
        .into_iter()
        .filter(|ctor| arity_matches(ctor, actual_count))
        .map(|ctor| Target::Declared(owner, ctor))
        .collect()
}

/// Original TYPE selections for constructor dependency planning only. This
/// grants no body, exception, native-backend or owning-header capability.
#[derive(Debug)]
pub(crate) struct OwnerIndex<'a> {
    owners: std::collections::HashMap<String, &'a TypeDecl>,
    namespace: std::sync::Arc<NamespaceIndex>,
}
#[derive(Clone, Debug, PartialEq)]
struct OwnerFrame {
    name: String,
    names: Option<crate::java_ir::SourceTypeNames>,
    kind: TypeKind,
    span: crate::diagnostics::Span,
    binders: Vec<String>,
    bounds: Vec<Option<crate::java_ir::JavaType>>,
    enclosing: Option<String>,
    extends: Option<String>,
    implements: Vec<String>,
}
fn owner_frames(program: &crate::java_ir::Program) -> Vec<OwnerFrame> {
    fn add(ty: &TypeDecl, enclosing: Option<&str>, out: &mut Vec<OwnerFrame>) {
        out.push(OwnerFrame {
            name: ty.name.clone(),
            names: ty.source_names.clone(),
            kind: ty.kind,
            span: ty.span,
            binders: ty.type_params.clone(),
            bounds: ty.type_param_bounds.clone(),
            enclosing: enclosing.map(str::to_owned),
            extends: ty.extends.clone(),
            implements: ty.implements.clone(),
        });
        for member in &ty.members {
            if let Member::Type(child) = member {
                add(child, Some(&ty.name), out);
            }
        }
    }
    let mut frames = Vec::new();
    for ty in &program.types {
        add(ty, None, &mut frames);
    }
    frames.sort_by(|a, b| a.name.cmp(&b.name));
    frames
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct NamespaceIndex {
    frame: Vec<OwnerFrame>,
    aliases: std::collections::BTreeMap<String, Option<String>>,
    // Original source owner + exact original New site, not a union of strings
    // from rewritten bodies. The value retains both spelling and selected ID.
    bodies: std::collections::HashMap<(String, usize, usize), (String, String)>,
    parents: std::collections::HashMap<String, String>,
    external_parents: std::collections::HashMap<String, String>,
}
impl NamespaceIndex {
    pub(crate) fn new(program: &crate::java_ir::Program) -> Self {
        (*OwnerIndex::new(program).namespace).clone()
    }
    pub(crate) fn matches_current(&self, program: &crate::java_ir::Program) -> bool {
        self.frame == owner_frames(program)
    }
}
impl<'a> OwnerIndex<'a> {
    pub(crate) fn with_namespace(
        program: &'a crate::java_ir::Program,
        namespace: std::sync::Arc<NamespaceIndex>,
    ) -> Self {
        if !namespace.matches_current(program) {
            return Self::new(program);
        }
        Self {
            owners: Self::inventory(program),
            namespace,
        }
    }
    fn inventory(
        program: &'a crate::java_ir::Program,
    ) -> std::collections::HashMap<String, &'a TypeDecl> {
        fn add<'a>(
            ty: &'a TypeDecl,
            owners: &mut std::collections::HashMap<String, &'a TypeDecl>,
            duplicates: &mut std::collections::HashSet<String>,
        ) {
            if owners.insert(ty.name.clone(), ty).is_some() {
                duplicates.insert(ty.name.clone());
            }
            for member in &ty.members {
                if let Member::Type(child) = member {
                    add(child, owners, duplicates);
                }
            }
        }
        let mut owners = std::collections::HashMap::new();
        let mut duplicates = std::collections::HashSet::new();
        for ty in &program.types {
            add(ty, &mut owners, &mut duplicates);
        }
        for name in duplicates {
            owners.remove(&name);
        }
        owners
    }
    pub(crate) fn new(program: &'a crate::java_ir::Program) -> Self {
        use crate::instantiated_native_ancestry::{
            OriginalTypeNameBinding as Binding, OriginalTypeNameRole as Role,
            OriginalTypeNameScopes,
        };
        use std::collections::{HashMap, HashSet};
        let owners = Self::inventory(program);
        let mut namespace = NamespaceIndex {
            frame: owner_frames(program),
            aliases: crate::resolve::source_type_identity_aliases(program).aliases,
            bodies: HashMap::new(),
            parents: HashMap::new(),
            external_parents: HashMap::new(),
        };
        let mut sources = HashSet::new();
        let mut originals = Vec::new();
        for ty in owners.values() {
            if let Some(id) = ty
                .source_names
                .as_ref()
                .and_then(|names| names.original_declaration.as_ref())
            {
                let source = id.original_source_arc();
                if sources.insert(source.clone()) {
                    let parsed = crate::parser::parse_java_source(&source);
                    if !parsed.diagnostics.has_errors() {
                        originals.push(parsed.program);
                    }
                }
            }
        }
        let units = originals.iter().collect::<Vec<_>>();
        let Ok(scopes) = OriginalTypeNameScopes::from_original_units(&units) else {
            return Self {
                owners,
                namespace: std::sync::Arc::new(namespace),
            };
        };
        fn find<'p>(
            ty: &'p TypeDecl,
            current: &TypeDecl,
            parent: Option<&'p TypeDecl>,
        ) -> Option<(&'p TypeDecl, Option<&'p TypeDecl>)> {
            if ty.source_names == current.source_names
                && ty.kind == current.kind
                && ty.span == current.span
                && current
                    .source_names
                    .as_ref()
                    .and_then(|names| names.original_declaration.as_ref())
                    .is_some()
            {
                return Some((ty, parent));
            }
            ty.members.iter().find_map(|member| match member {
                Member::Type(child) => find(child, current, Some(ty)),
                _ => None,
            })
        }
        for current in owners.values() {
            let Some((raw, raw_parent)) = originals
                .iter()
                .flat_map(|unit| unit.types.iter())
                .find_map(|ty| find(ty, current, None))
            else {
                continue;
            };
            let current_parent = namespace
                .frame
                .iter()
                .find(|frame| frame.name == current.name)
                .and_then(|frame| frame.enclosing.as_ref())
                .and_then(|parent| owners.get(parent).copied());
            let original_id = |ty: &TypeDecl| {
                ty.source_names
                    .as_ref()
                    .and_then(|names| names.original_declaration.clone())
            };
            if current_parent.and_then(original_id) != raw_parent.and_then(original_id) {
                continue;
            }
            let canonical = &raw
                .source_names
                .as_ref()
                .expect("original named owner")
                .canonical;
            // A parent edge may be canonicalized, but may not be replaced with
            // a different original superclass while retaining its old scope.
            if let (Some(written), Some(current_parent)) = (&raw.extends, &current.extends) {
                let written = written.split('<').next().unwrap_or(written).trim();
                let now = current_parent
                    .split('<')
                    .next()
                    .unwrap_or(current_parent)
                    .trim();
                match (
                    scopes.bind_name(canonical, None, None, written, Role::Header),
                    scopes.bind_name(canonical, None, None, now, Role::Header),
                ) {
                    (Ok(Binding::Source(original)), Ok(Binding::Source(selected)))
                        if original == selected =>
                    {
                        namespace.parents.insert(current.name.clone(), selected);
                    }
                    (Ok(Binding::External(original)), Ok(Binding::External(selected)))
                        if original == selected =>
                    {
                        namespace
                            .external_parents
                            .insert(current.name.clone(), selected);
                    }
                    _ => {}
                }
            }
            for member in &raw.members {
                let (method, constructor) = match member {
                    Member::Method(method) => (Some(method), None),
                    Member::Constructor(ctor) => (None, Some(ctor)),
                    _ => (None, None),
                };
                let mut visit = |expr: &crate::java_ir::Expr| {
                    if let crate::java_ir::Expr::New {
                        origin,
                        ty: crate::java_ir::JavaType::Named { name, .. },
                        ..
                    } = expr
                    {
                        let Some(span) = origin.source_span() else {
                            return;
                        };
                        if let Ok(Binding::Source(selected)) =
                            scopes.bind_name(canonical, method, constructor, name, Role::Body)
                        {
                            namespace.bodies.insert(
                                (current.name.clone(), span.start(), span.end()),
                                (name.clone(), selected),
                            );
                        }
                    }
                };
                match member {
                    Member::Field(field) => {
                        if let Some(expr) = &field.initializer {
                            crate::semantic_analysis::walk_expr(expr, &mut visit)
                        }
                    }
                    Member::Method(method) => {
                        if let Some(body) = &method.body {
                            crate::semantic_analysis::walk_block_exprs(body, &mut visit)
                        }
                    }
                    Member::Constructor(ctor) => {
                        if let Some(body) = &ctor.body {
                            crate::semantic_analysis::walk_block_exprs(body, &mut visit)
                        }
                    }
                    Member::InstanceInitializer(init) => {
                        if let Some(body) = &init.analysis_frame().body {
                            crate::semantic_analysis::walk_block_exprs(body, &mut visit)
                        }
                    }
                    _ => {}
                }
            }
        }
        Self {
            owners,
            namespace: std::sync::Arc::new(namespace),
        }
    }
    /// Selected/resolved Java owner identity; never use this for an unresolved
    /// TYPE spelling in a source New expression.
    pub(crate) fn namespace(&self) -> std::sync::Arc<NamespaceIndex> {
        self.namespace.clone()
    }
    pub(crate) fn exact(&self, owner: &str) -> Option<&'a TypeDecl> {
        self.owners
            .get(self.namespace.aliases.get(owner)?.as_ref()?)
            .copied()
    }
    pub(crate) fn written_new(
        &self,
        current: &str,
        origin: &crate::original_java_authority::NewExprOrigin,
        written: &str,
    ) -> Option<&'a TypeDecl> {
        let current = self.exact(current)?;
        let span = origin.source_span()?;
        let (raw, selected) =
            self.namespace
                .bodies
                .get(&(current.name.clone(), span.start(), span.end()))?;
        let selected = self.exact(selected)?;
        if raw == written
            || self
                .exact(written)
                .is_some_and(|owner| std::ptr::eq(owner, selected))
        {
            Some(selected)
        } else {
            None
        }
    }
    pub(crate) fn parent(&self, current: &TypeDecl) -> Option<&'a TypeDecl> {
        self.exact(self.namespace.parents.get(&current.name)?)
    }
    /// A selected external TYPE dependency is not a body/backend permission.
    pub(crate) fn external_parent_name(&self, current: &TypeDecl) -> Option<&str> {
        self.namespace
            .external_parents
            .get(&current.name)
            .map(String::as_str)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::java_ir::Program;
    fn unit(source: &str) -> Program {
        let parsed = crate::parser::parse_java_source(source);
        assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
        parsed.program
    }
    fn written<'a>(owners: &OwnerIndex<'a>, current: &str, name: &str) -> Option<&'a TypeDecl> {
        let owner = owners.exact(current)?;
        let mut origin = None;
        for member in &owner.members {
            if let Member::Method(method) = member {
                if let Some(body) = &method.body {
                    crate::semantic_analysis::walk_block_exprs(body, &mut |expr| {
                        if let crate::java_ir::Expr::New {
                            origin: site,
                            ty: crate::java_ir::JavaType::Named { name: actual, .. },
                            ..
                        } = expr
                        {
                            if actual == name {
                                origin = Some(site.clone());
                            }
                        }
                    });
                }
            }
        }
        owners.written_new(current, &origin?, name)
    }
    fn merged(sources: &[&str]) -> Program {
        let mut program = Program::default();
        for source in sources {
            program.types.extend(unit(source).types);
        }
        program
    }
    #[test]
    fn original_constructor_type_namespace_preserves_external_import_and_same_package() {
        let program = merged(&[
            "package q; public class Date {}",
            "package p; import java.util.Date; class Host { Object make(){return new Date();} }",
            "package p; class Parent {} class Child extends Parent { Object make(){return new Parent();} }",
        ]);
        let owners = OwnerIndex::new(&program);
        assert!(
            written(&owners, "p.Host", "Date").is_none(),
            "external import cannot become the unique source Date"
        );
        assert_eq!(
            written(&owners, "p.Child", "Parent").unwrap().name,
            "Parent"
        );
        assert_eq!(
            owners
                .parent(owners.exact("p.Child").unwrap())
                .unwrap()
                .name,
            "Parent"
        );
    }
    #[test]
    fn original_constructor_type_namespace_preserves_lexical_and_binder_prefixes() {
        let mut program = merged(&[
            "package q; public class Other {}",
            "package p; class Outer { static class Parent {} static class Child extends Parent { Object make(){return new Parent();} } }",
        ]);
        if let Some(outer) = program.types.iter_mut().find(|ty| ty.name == "Outer") {
            for member in &mut outer.members {
                if let Member::Type(child) = member {
                    child.name = format!("Outer.{}", child.name);
                }
            }
        }
        let owners = OwnerIndex::new(&program);
        let child = owners.exact("p.Outer.Child").unwrap();
        let parent = owners.parent(child).unwrap();
        assert_eq!(
            parent.source_names.as_ref().unwrap().canonical,
            "p.Outer.Parent"
        );
        assert_eq!(
            written(&owners, &child.name, "Parent")
                .unwrap()
                .source_names
                .as_ref()
                .unwrap()
                .canonical,
            "p.Outer.Parent"
        );
    }
    #[test]
    fn original_constructor_namespace_rejects_orphans_reparenting_and_method_binders() {
        let original = merged(&[
            "package p; class Parent {} class Outer { static class Child extends Parent { Object make(){return new Parent();} } } class Other {}",
        ]);
        let mut normalized = original.clone();
        let outer = normalized
            .types
            .iter_mut()
            .find(|ty| ty.name == "Outer")
            .unwrap();
        for member in &mut outer.members {
            if let Member::Type(child) = member {
                child.name = "Outer.Child".into();
            }
        }
        let index = NamespaceIndex::new(&normalized);
        assert!(index.matches_current(&normalized));
        let mut reparented = normalized.clone();
        let outer = reparented
            .types
            .iter_mut()
            .find(|ty| ty.name == "Outer")
            .unwrap();
        let at = outer
            .members
            .iter()
            .position(|member| matches!(member, Member::Type(_)))
            .unwrap();
        let child = outer.members.remove(at);
        reparented
            .types
            .iter_mut()
            .find(|ty| ty.name == "Other")
            .unwrap()
            .members
            .push(child);
        assert!(!index.matches_current(&reparented));
        let moved = OwnerIndex::new(&reparented);
        assert!(written(&moved, "p.Outer.Child", "Parent").is_none());
        let mut orphaned = normalized.clone();
        let outer = orphaned
            .types
            .iter_mut()
            .find(|ty| ty.name == "Outer")
            .unwrap();
        for member in &mut outer.members {
            if let Member::Type(child) = member {
                child.source_names.as_mut().unwrap().original_declaration = None;
            }
        }
        assert!(written(&OwnerIndex::new(&orphaned), "p.Outer.Child", "Parent").is_none());
        let binder =
            unit("class Parent {} class Bound { <Parent> Object make(){return new Parent();} }");
        assert!(
            written(&OwnerIndex::new(&binder), "Bound", "Parent").is_none(),
            "method binder cannot become source constructor TYPE authority"
        );
    }
    #[test]
    fn constructor_target_selection_ors_uncertain_arity_and_expanded_varargs() {
        let program = unit("class C { C(int n){} C(String s){} C(long x, int... tail){} }");
        let owner = &program.types[0];
        assert_eq!(targets_in_owner(owner, None, 1).len(), 3);
        assert_eq!(targets_in_owner(owner, None, 4).len(), 1);
        let ctor = owner
            .members
            .iter()
            .find_map(|member| match member {
                Member::Constructor(ctor) if ctor.params.last().is_some_and(|p| p.is_varargs) => {
                    Some(ctor)
                }
                _ => None,
            })
            .unwrap();
        let name = crate::java_signature::source_constructor_rust_name_with_count(ctor, 3);
        assert_eq!(
            targets_in_owner(
                owner,
                Some(Selection {
                    name: &name,
                    formal_count: Some(2)
                }),
                4
            )
            .len(),
            1
        );
    }
}
