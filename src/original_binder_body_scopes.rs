//! Original lexical NAME decisions for alpha renaming only. No body, TYPE
//! backend, storage or runtime permission is supplied by this product.
use crate::instantiated_native_ancestry::{
    OriginalTypeNameBinding, OriginalTypeNameRole, OriginalTypeNameScopes,
};
use crate::java_ir::*;
use crate::original_java_authority::{
    NewExprOrigin, OriginalAnonymousClassId, OriginalDeclarationId,
};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RenameVisibility {
    Preserve,
    Shadowed,
    Unproved,
}
#[derive(Clone, Debug, PartialEq, Eq)]
struct Binder {
    original: OriginalDeclarationId,
    index: usize,
    name: String,
    kind: u8,
}
#[derive(Clone, Debug, PartialEq, Eq)]
enum Site {
    Declaration(OriginalDeclarationId),
    Anonymous(OriginalAnonymousClassId),
    Callable(OriginalDeclarationId),
    ScopeStart,
    ScopeEnd,
}
#[derive(Clone, Debug, PartialEq, Eq)]
enum TypeRef {
    Named(String),
    Local(OriginalDeclarationId),
}
#[derive(Clone, Debug, PartialEq, Eq)]
enum Name {
    Binder(Binder),
    Type(Option<TypeRef>),
    Invalid(Option<Binder>),
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Frame {
    names: BTreeMap<String, Name>,
    unknown: bool,
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Environment {
    frames: Vec<Frame>,
}
impl Environment {
    fn lookup(&self, name: &str) -> Option<Name> {
        for frame in self.frames.iter().rev() {
            if let Some(selected) = frame.names.get(name) {
                return Some(selected.clone());
            }
            if frame.unknown {
                return Some(Name::Invalid(None));
            }
        }
        None
    }
    fn without_enclosing_binders(&self) -> Self {
        let mut next = self.clone();
        for frame in &mut next.frames {
            for name in frame.names.values_mut() {
                if let Name::Binder(b) = name {
                    *name = Name::Invalid(Some(b.clone()));
                }
            }
        }
        next
    }
    fn contains(&self, binder: &Binder) -> bool {
        self.frames.iter().any(|f| {
            f.names
                .values()
                .any(|n| matches!(n,Name::Binder(b)if b==binder))
        })
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
struct Meta {
    kind: Option<TypeKind>,
    modifiers: Vec<Modifier>,
    parameters: usize,
    parameter_names: Vec<String>,
    parents: Vec<Vec<String>>,
    direct: Vec<(OriginalDeclarationId, TypeKind, Vec<Modifier>)>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
struct SiteRow {
    site: Site,
    meta: Meta,
    header: Environment,
    body: Environment,
    ancestors: Vec<Binder>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
struct RootRow {
    binder: Binder,
    parameters: usize,
    modifiers: Vec<Modifier>,
    topology: Vec<Site>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
struct LocalInfo {
    id: OriginalDeclarationId,
    members: BTreeMap<String, Option<TypeRef>>,
    unknown: bool,
    package: String,
}
#[derive(Clone, Debug, Default)]
pub(crate) struct OriginalBinderBodyScopes {
    reserved: BTreeSet<String>,
    nominal: BTreeSet<String>,
    sites: Vec<SiteRow>,
    roots: Vec<RootRow>,
}
#[derive(Clone, Debug)]
pub(crate) struct ActiveBinderRename {
    scopes: Arc<OriginalBinderBodyScopes>,
    binder: Binder,
    current_name: Option<String>,
}
impl OriginalBinderBodyScopes {
    pub(crate) fn nominal_identifiers(&self) -> &BTreeSet<String> {
        &self.nominal
    }
    pub(crate) fn reserved_identifiers(&self) -> &BTreeSet<String> {
        &self.reserved
    }
    pub(crate) fn reserve_identifiers(&self, out: &mut BTreeSet<String>) {
        out.extend(self.reserved.iter().cloned());
    }
    /// Collision-only metadata. No reparsing and no root/site NAME rows.
    pub(crate) fn metadata_without_rename_if_proven(programs: &[&Program]) -> Option<Self> {
        let (metadata, needed) = Self::inspect_metadata(programs);
        (!needed).then_some(metadata)
    }
    fn inspect_metadata(programs: &[&Program]) -> (Self, bool) {
        struct Inventory {
            out: OriginalBinderBodyScopes,
            binders: Vec<String>,
            trigger: bool,
        }
        impl Inventory {
            fn expression(&mut self, e: &Expr, outer: &[String]) {
                crate::semantic_analysis::walk_expr(e, &mut |e| match e {
                    Expr::New {
                        body: Some(members),
                        ..
                    } => self.members(members, outer),
                    Expr::Lambda {
                        body: LambdaBody::Block(b),
                        ..
                    } => self.block(b, outer),
                    _ => {}
                });
            }
            fn block(&mut self, b: &Block, outer: &[String]) {
                crate::semantic_analysis::walk_block_stmts(b, &mut |s| {
                    if let Stmt::LocalType(t) = s {
                        self.declaration(t, outer);
                    }
                });
                crate::semantic_analysis::walk_block_exprs(b, &mut |e| match e {
                    Expr::New {
                        body: Some(members),
                        ..
                    } => self.members(members, outer),
                    Expr::Lambda {
                        body: LambdaBody::Block(b),
                        ..
                    } => self.block(b, outer),
                    _ => {}
                });
            }
            fn members(&mut self, members: &[Member], outer: &[String]) {
                for m in members {
                    match m {
                        Member::Type(t) => self.declaration(t, outer),
                        Member::Method(m) => {
                            self.binders.extend(m.type_params.clone());
                            self.out.reserved.extend(m.type_params.clone());
                            self.out.reserved.insert(m.name.clone());
                            self.trigger |= m.type_params.iter().any(|p| outer.contains(p));
                            let mut next = outer.to_vec();
                            next.extend(m.type_params.clone());
                            if let Some(b) = &m.body {
                                self.block(b, &next);
                            }
                        }
                        Member::Constructor(c) => {
                            self.binders.extend(c.type_params.clone());
                            self.out.reserved.extend(c.type_params.clone());
                            self.trigger |= c.type_params.iter().any(|p| outer.contains(p));
                            let mut next = outer.to_vec();
                            next.extend(c.type_params.clone());
                            if let Some(b) = &c.body {
                                self.block(b, &next);
                            }
                        }
                        Member::InstanceInitializer(i) => self.block(i.body(), outer),
                        Member::Field(f) => {
                            self.out.reserved.insert(f.name.clone());
                            if let Some(e) = &f.initializer {
                                self.expression(e, outer);
                            }
                        }
                        _ => {}
                    }
                }
            }
            fn declaration(&mut self, t: &TypeDecl, outer: &[String]) {
                self.out.nominal.insert(t.name.clone());
                self.out
                    .nominal
                    .insert(t.name.rsplit('.').next().unwrap_or(&t.name).into());
                if let Some(names) = &t.source_names {
                    for n in [&names.canonical, &names.binary] {
                        self.out.nominal.insert(n.clone());
                        self.out
                            .nominal
                            .insert(n.rsplit('.').next().unwrap_or(n).into());
                    }
                }
                self.binders.extend(t.type_params.clone());
                self.out.reserved.extend(t.type_params.clone());
                self.trigger |= t.type_params.iter().any(|p| outer.contains(p));
                let mut next = outer.to_vec();
                next.extend(t.type_params.clone());
                self.members(&t.members, &next);
                for b in &t.static_init_blocks {
                    self.block(&b.block, &next);
                }
            }
        }
        let mut inventory = Inventory {
            out: Self::default(),
            binders: Vec::new(),
            trigger: false,
        };
        for p in programs {
            for t in &p.types {
                inventory.declaration(t, &[]);
            }
        }
        inventory
            .out
            .reserved
            .extend(inventory.out.nominal.iter().cloned());
        inventory.trigger |= inventory.binders.iter().any(|n| {
            inventory.out.nominal.contains(n)
                || crate::platform_type_parameter_requires_distinct_identity(n)
        });
        // Token names are reservation only. Carrying ancestor binder spellings
        // above conservatively detects a trigger, never supplies NAME proof.
        for p in programs {
            for t in &p.types {
                if let Some(id) = decl_id(t) {
                    for token in id
                        .original_source_arc()
                        .split(|c: char| !c.is_alphanumeric() && c != '_' && c != '$')
                    {
                        if !token.is_empty() {
                            inventory.out.reserved.insert(token.into());
                        }
                    }
                }
            }
        }
        (inventory.out, inventory.trigger)
    }
    pub(crate) fn capture(programs: &[&Program]) -> Result<Self, String> {
        let (out, trigger) = Self::inspect_metadata(programs);
        if !trigger {
            return Ok(out);
        }
        let scopes = OriginalTypeNameScopes::from_original_units(programs)
            .map_err(|e| format!("original binder scope census: {e:?}"))?;
        let mut builder = Capture {
            scopes: &scopes,
            out,
            locals: Vec::new(),
        };
        let mut remaining = usize::MAX;
        loop {
            let previous = builder.locals.clone();
            builder.out.sites.clear();
            builder.out.roots.clear();
            for program in programs {
                for t in &program.types {
                    let owner = t
                        .source_names
                        .as_ref()
                        .ok_or("original SOURCE owner missing")?
                        .canonical
                        .clone();
                    builder.declaration(t, program, &owner, &Environment::default(), false)?;
                }
            }
            if builder.locals == previous {
                break;
            }
            if remaining == usize::MAX {
                remaining = builder.locals.len() + 1;
            }
            if remaining == 0 {
                return Err("original local member NAME fixpoint did not converge".into());
            }
            remaining -= 1;
        }
        Ok(builder.out)
    }
    fn class_root(&self, current: &TypeDecl, index: usize) -> Option<&RootRow> {
        let id = decl_id(current)?;
        if !self.sites.iter().any(|r| {
            r.site == Site::Declaration(id.clone()) && meta_matches(&r.meta, &type_meta(current))
        }) {
            return None;
        }
        self.root(
            id,
            index,
            0,
            &current.type_params,
            &current.modifiers,
            &topology_type(current),
        )
    }
    fn method_root(&self, current: &MethodDecl, index: usize) -> Option<&RootRow> {
        let id = current
            .original_type_context
            .as_ref()?
            .named_declaration_at(current.span, "method_declaration")?;
        self.root(
            id,
            index,
            1,
            &current.type_params,
            &current.modifiers,
            &topology_members_body(current.body.as_ref()),
        )
    }
    fn constructor_root(&self, current: &ConstructorDecl, index: usize) -> Option<&RootRow> {
        let id = current
            .original_type_context
            .as_ref()?
            .named_declaration_at(current.span, "constructor_declaration")?;
        self.root(
            id,
            index,
            2,
            &current.type_params,
            &current.modifiers,
            &topology_members_body(current.body.as_ref()),
        )
    }
    fn root(
        &self,
        id: &OriginalDeclarationId,
        index: usize,
        kind: u8,
        names: &[String],
        modifiers: &[Modifier],
        topology: &[Site],
    ) -> Option<&RootRow> {
        let rows = self
            .roots
            .iter()
            .filter(|r| {
                r.binder.original == *id && r.binder.index == index && r.binder.kind == kind
            })
            .collect::<Vec<_>>();
        let first = *rows.first()?;
        (names.len() == first.parameters
            && names.get(index) == Some(&first.binder.name)
            && modifiers == first.modifiers
            && topology == first.topology
            && rows.iter().all(|r| *r == first))
        .then_some(first)
    }
    pub(crate) fn class_rename(
        self: &Arc<Self>,
        current: &TypeDecl,
        index: usize,
    ) -> Result<ActiveBinderRename, String> {
        let binder = self
            .class_root(current, index)
            .ok_or("unproved original class binder root")?
            .binder
            .clone();
        Ok(ActiveBinderRename {
            scopes: self.clone(),
            binder,
            current_name: None,
        })
    }
    pub(crate) fn method_rename(
        self: &Arc<Self>,
        current: &MethodDecl,
        index: usize,
    ) -> Result<ActiveBinderRename, String> {
        let binder = self
            .method_root(current, index)
            .ok_or("unproved original method binder root")?
            .binder
            .clone();
        Ok(ActiveBinderRename {
            scopes: self.clone(),
            binder,
            current_name: None,
        })
    }
    pub(crate) fn constructor_rename(
        self: &Arc<Self>,
        current: &ConstructorDecl,
        index: usize,
    ) -> Result<ActiveBinderRename, String> {
        let binder = self
            .constructor_root(current, index)
            .ok_or("unproved original constructor binder root")?
            .binder
            .clone();
        Ok(ActiveBinderRename {
            scopes: self.clone(),
            binder,
            current_name: None,
        })
    }
}
impl ActiveBinderRename {
    pub(crate) fn original_name(&self) -> &str {
        &self.binder.name
    }
    /// Operation-local attestation, used only after matches_* validated the
    /// actual declaration-index root immediately before its one rename.
    pub(crate) fn with_current_name(mut self, name: String) -> Self {
        self.current_name = Some(name);
        self
    }
    pub(crate) fn method_scope(&self, current: &MethodDecl) -> RenameVisibility {
        let Some(id) = current
            .original_type_context
            .as_ref()
            .and_then(|c| c.named_declaration_at(current.span, "method_declaration"))
        else {
            return RenameVisibility::Unproved;
        };
        self.decision(
            &Site::Callable(id.clone()),
            &callable_meta(&current.type_params, &current.modifiers),
            true,
        )
    }
    pub(crate) fn constructor_scope(&self, current: &ConstructorDecl) -> RenameVisibility {
        let Some(id) = current
            .original_type_context
            .as_ref()
            .and_then(|c| c.named_declaration_at(current.span, "constructor_declaration"))
        else {
            return RenameVisibility::Unproved;
        };
        self.decision(
            &Site::Callable(id.clone()),
            &callable_meta(&current.type_params, &current.modifiers),
            true,
        )
    }
    pub(crate) fn matches_class(&self, current: &TypeDecl, index: usize) -> bool {
        self.scopes
            .class_root(current, index)
            .is_some_and(|r| r.binder == self.binder)
    }
    pub(crate) fn matches_method(&self, current: &MethodDecl, index: usize) -> bool {
        self.scopes
            .method_root(current, index)
            .is_some_and(|r| r.binder == self.binder)
    }
    pub(crate) fn matches_constructor(&self, current: &ConstructorDecl, index: usize) -> bool {
        self.scopes
            .constructor_root(current, index)
            .is_some_and(|r| r.binder == self.binder)
    }
    fn decision(&self, site: &Site, meta: &Meta, body: bool) -> RenameVisibility {
        let rows = self
            .scopes
            .sites
            .iter()
            .filter(|r| r.site == *site)
            .collect::<Vec<_>>();
        let Some(first) = rows.first() else {
            return RenameVisibility::Unproved;
        };
        let mut compared = meta.clone();
        if matches!(site,Site::Declaration(id)|Site::Callable(id)if id==&self.binder.original) {
            if let Some(name) = &self.current_name {
                if compared.parameter_names.get(self.binder.index) != Some(name) {
                    return RenameVisibility::Unproved;
                }
                compared.parameter_names[self.binder.index] = self.binder.name.clone();
            }
        }
        // Other already-renamed sibling binders cannot affect this raw name.
        // A descendant introducing/removing THIS raw name changes its scope.
        if first.meta.parameter_names.contains(&self.binder.name)
            != compared.parameter_names.contains(&self.binder.name)
        {
            return RenameVisibility::Unproved;
        }
        if !rows.iter().all(|r| *r == *first)
            || !meta_matches(&first.meta, &compared)
            || !first.ancestors.contains(&self.binder)
        {
            return RenameVisibility::Unproved;
        }
        let env = if body { &first.body } else { &first.header };
        match env.lookup(&self.binder.name) {
            Some(Name::Binder(b)) if b == self.binder => RenameVisibility::Preserve,
            Some(Name::Binder(_) | Name::Type(_)) => RenameVisibility::Shadowed,
            _ => RenameVisibility::Unproved,
        }
    }
    pub(crate) fn declaration_header(&self, current: &TypeDecl) -> RenameVisibility {
        decl_id(current).map_or(RenameVisibility::Unproved, |id| {
            self.decision(&Site::Declaration(id.clone()), &type_meta(current), false)
        })
    }
    pub(crate) fn declaration_body(&self, current: &TypeDecl) -> RenameVisibility {
        decl_id(current).map_or(RenameVisibility::Unproved, |id| {
            self.decision(&Site::Declaration(id.clone()), &type_meta(current), true)
        })
    }
    pub(crate) fn anonymous_body(
        &self,
        origin: &NewExprOrigin,
        ty: &JavaType,
        members: &[Member],
    ) -> RenameVisibility {
        origin
            .anonymous_class()
            .map_or(RenameVisibility::Unproved, |id| {
                self.decision(
                    &Site::Anonymous(id.clone()),
                    &anonymous_meta(ty, members),
                    true,
                )
            })
    }
}
fn decl_id(t: &TypeDecl) -> Option<&OriginalDeclarationId> {
    t.original_declaration.as_ref().filter(|id|id.matches_type_declaration(t))
}
fn root_name(t: &JavaType) -> String {
    match t {
        JavaType::Named { name, .. } => name.clone(),
        _ => String::new(),
    }
}
fn direct_types(members: &[Member]) -> Vec<(OriginalDeclarationId, TypeKind, Vec<Modifier>)> {
    members
        .iter()
        .filter_map(|m| {
            if let Member::Type(t) = m {
                decl_id(t).map(|id| (id.clone(), t.kind, t.modifiers.clone()))
            } else {
                None
            }
        })
        .collect()
}
fn type_meta(t: &TypeDecl) -> Meta {
    Meta {
        kind: Some(t.kind),
        modifiers: t.modifiers.clone(),
        parameters: t.type_params.len(),
        parameter_names: t.type_params.clone(),
        parents: t
            .extends
            .iter()
            .chain(&t.implements)
            .map(|p| vec![root_name(&crate::parser::parse_hierarchy_type(p))])
            .collect(),
        direct: direct_types(&t.members),
    }
}
fn anonymous_meta(ty: &JavaType, members: &[Member]) -> Meta {
    Meta {
        kind: None,
        modifiers: vec![],
        parameters: 0,
        parameter_names: vec![],
        parents: vec![vec![root_name(ty)]],
        direct: direct_types(members),
    }
}
fn callable_meta(params: &[String], mods: &[Modifier]) -> Meta {
    Meta {
        kind: None,
        modifiers: mods.to_vec(),
        parameters: params.len(),
        parameter_names: params.to_vec(),
        parents: vec![],
        direct: vec![],
    }
}
fn meta_matches(expected: &Meta, current: &Meta) -> bool {
    expected.kind == current.kind
        && expected.modifiers == current.modifiers
        && expected.parameters == current.parameters
        && expected.direct == current.direct
        && expected.parents.len() == current.parents.len()
        && expected
            .parents
            .iter()
            .zip(&current.parents)
            .all(|(a, b)| b.len() == 1 && a.contains(&b[0]))
}
fn ancestors(env: &Environment) -> Vec<Binder> {
    env.frames
        .iter()
        .flat_map(|f| {
            f.names.values().filter_map(|n| {
                if let Name::Binder(b) | Name::Invalid(Some(b)) = n {
                    Some(b.clone())
                } else {
                    None
                }
            })
        })
        .collect()
}
fn merge_name(map: &mut BTreeMap<String, Option<TypeRef>>, name: String, target: Option<TypeRef>) {
    map.entry(name)
        .and_modify(|old| {
            if *old != target {
                *old = None
            }
        })
        .or_insert(target);
}
struct Capture<'a, 'b> {
    scopes: &'b OriginalTypeNameScopes<'a>,
    out: OriginalBinderBodyScopes,
    locals: Vec<LocalInfo>,
}
impl Capture<'_, '_> {
    fn own_types(&self, members: &[Member], owner: &str) -> BTreeMap<String, Option<TypeRef>> {
        members
            .iter()
            .filter_map(|m| {
                if let Member::Type(t) = m {
                    decl_id(t).map(|id| {
                        let named = t
                            .source_names
                            .as_ref()
                            .map(|n| n.canonical.clone())
                            .filter(|n| self.scopes.inheritable_member_types(n, owner).is_ok());
                        (
                            id.original_name().into(),
                            Some(named.map_or_else(|| TypeRef::Local(id.clone()), TypeRef::Named)),
                        )
                    })
                } else {
                    None
                }
            })
            .collect()
    }
    fn store_local(&mut self, info: LocalInfo) {
        if let Some(old) = self.locals.iter_mut().find(|l| l.id == info.id) {
            *old = info;
        } else {
            self.locals.push(info);
        }
    }
    fn seed_members(&mut self, members: &[Member], unit: &Program, owner: &str) {
        for m in members {
            if let Member::Type(t) = m {
                if let Some(id) = decl_id(t) {
                    if !self.locals.iter().any(|l| l.id == *id) {
                        let mut own = self.own_types(&t.members, owner);
                        for child in &t.members {
                            if let Member::Type(c) = child {
                                if c.modifiers.contains(&Modifier::Private) {
                                    if let Some(id) = decl_id(c) {
                                        own.remove(id.original_name());
                                    }
                                }
                            }
                        }
                        self.locals.push(LocalInfo {
                            id: id.clone(),
                            members: own,
                            unknown: t.extends.is_some() || !t.implements.is_empty(),
                            package: unit.package.clone().unwrap_or_default(),
                        });
                    }
                    self.seed_members(&t.members, unit, owner);
                }
            }
        }
    }
    fn parent(&self, written: &str, owner: &str, env: &Environment) -> Option<TypeRef> {
        let (head, tail) = written.split_once('.').unwrap_or((written, ""));
        if let Some(selected) = env.lookup(head) {
            let Name::Type(Some(mut selected)) = selected else {
                return None;
            };
            for part in tail.split('.').filter(|s| !s.is_empty()) {
                let (members, unknown) = self.members(&selected, owner);
                let next = members.get(part)?;
                let Some(next) = next else { return None };
                let _ = unknown;
                selected = next.clone();
            }
            return Some(selected);
        }
        match self
            .scopes
            .bind_name(owner, None, None, written, OriginalTypeNameRole::Header)
            .ok()?
        {
            OriginalTypeNameBinding::Source(n) | OriginalTypeNameBinding::External(n) => {
                Some(TypeRef::Named(n))
            }
            OriginalTypeNameBinding::Binder(_) => None,
        }
    }
    fn members(&self, parent: &TypeRef, owner: &str) -> (BTreeMap<String, Option<TypeRef>>, bool) {
        match parent {
            TypeRef::Named(name) => match self.scopes.inheritable_member_types(name, owner) {
                Ok((m, u)) => (
                    m.into_iter()
                        .map(|(n, t)| (n, t.map(TypeRef::Named)))
                        .collect(),
                    u,
                ),
                Err(_) => (BTreeMap::new(), true),
            },
            TypeRef::Local(id) => self
                .locals
                .iter()
                .find(|l| l.id == *id)
                .map_or((BTreeMap::new(), true), |l| (l.members.clone(), l.unknown)),
        }
    }
    fn inherited(
        &self,
        parents: &[String],
        owner: &str,
        env: &Environment,
    ) -> (BTreeMap<String, Option<TypeRef>>, bool, Vec<Vec<String>>) {
        let mut members = BTreeMap::new();
        let mut unknown = false;
        let mut aliases = Vec::new();
        for written in parents {
            let mut names = vec![root_name(&crate::parser::parse_hierarchy_type(written))];
            if let Some(parent) = self.parent(&names[0], owner, env) {
                if let TypeRef::Named(n) = &parent {
                    if !names.contains(n) {
                        names.push(n.clone());
                    }
                }
                let (next, u) = self.members(&parent, owner);
                unknown |= u;
                for (n, t) in next {
                    merge_name(&mut members, n, t);
                }
            } else {
                unknown = true;
            }
            aliases.push(names);
        }
        (members, unknown, aliases)
    }
    fn binders(
        &mut self,
        id: &OriginalDeclarationId,
        names: &[String],
        kind: u8,
        mods: &[Modifier],
        topology: Vec<Site>,
    ) -> Frame {
        let mut frame = Frame::default();
        for (index, name) in names.iter().enumerate() {
            let binder = Binder {
                original: id.clone(),
                index,
                name: name.clone(),
                kind,
            };
            frame
                .names
                .insert(name.clone(), Name::Binder(binder.clone()));
            self.out.roots.push(RootRow {
                binder,
                parameters: names.len(),
                modifiers: mods.to_vec(),
                topology: topology.clone(),
            });
            self.out.reserved.insert(name.clone());
        }
        frame
    }
    fn declaration(
        &mut self,
        t: &TypeDecl,
        unit: &Program,
        owner: &str,
        outside: &Environment,
        static_boundary: bool,
    ) -> Result<(), String> {
        let id = decl_id(t)
            .ok_or("missing original declaration site")?
            .clone();
        // Use the closest actual named SOURCE frame for original header
        // lookup. Local declarations keep their enclosing named frame and
        // obtain point-in-body types from the explicit environment instead.
        let named_owner = t
            .source_names
            .as_ref()
            .map(|n| n.canonical.as_str())
            .filter(|n| self.scopes.inheritable_member_types(n, n).is_ok());
        let owner = named_owner.unwrap_or(owner);
        self.seed_members(&t.members, unit, owner);
        let mut header = if static_boundary {
            outside.without_enclosing_binders()
        } else {
            outside.clone()
        };
        let mut own = self.binders(&id, &t.type_params, 0, &t.modifiers, topology_type(t));
        own.names
            .entry(id.original_name().into())
            .or_insert(Name::Type(Some(TypeRef::Local(id.clone()))));
        header.frames.push(own.clone());
        let parents = t
            .extends
            .iter()
            .chain(&t.implements)
            .cloned()
            .collect::<Vec<_>>();
        let (mut inherited, unknown, aliases) = self.inherited(&parents, owner, &header);
        let direct = self.own_types(&t.members, owner);
        for (n, target) in &direct {
            inherited.insert(n.clone(), target.clone());
        }
        let mut body = header.clone();
        let mut frame = Frame {
            names: inherited
                .iter()
                .map(|(n, t)| (n.clone(), Name::Type(t.clone())))
                .collect(),
            unknown,
        };
        // Current class binders are closer than its member namespace. The
        // declaration SELF name is header authority, but is only a body
        // fallback: an inherited/direct member TYPE of that name wins there.
        // Unknown inherited names also preclude proving the self fallback.
        for (name, selected) in own.names {
            if matches!(selected, Name::Binder(_)) {
                frame.names.insert(name, selected);
            } else if !frame.unknown {
                frame.names.entry(name).or_insert(selected);
            }
        }
        body.frames.pop();
        body.frames.push(frame);
        let mut meta = type_meta(t);
        meta.parents = aliases;
        let mut visible = ancestors(outside);
        visible.extend(ancestors(&header).into_iter().filter(|b| b.original == id));
        self.out.sites.push(SiteRow {
            site: Site::Declaration(id.clone()),
            meta,
            header: header.clone(),
            body: body.clone(),
            ancestors: visible,
        });
        // Private member types are not inherited even within one nest.
        let mut inheritable = inherited;
        for m in &t.members {
            if let Member::Type(c) = m {
                if let Some(cid) = decl_id(c) {
                    if c.modifiers.contains(&Modifier::Private) {
                        inheritable.remove(cid.original_name());
                    }
                }
            }
        }
        self.store_local(LocalInfo {
            id,
            members: inheritable,
            unknown,
            package: unit.package.clone().unwrap_or_default(),
        });
        self.members_walk(&t.members, unit, owner, &body, Some(t.kind))?;
        for init in &t.static_init_blocks {
            self.block(&init.block, unit, owner, &body.without_enclosing_binders())?;
        }
        Ok(())
    }
    fn members_walk(
        &mut self,
        members: &[Member],
        unit: &Program,
        owner: &str,
        env: &Environment,
        parent_kind: Option<TypeKind>,
    ) -> Result<(), String> {
        for m in members {
            match m {
                Member::Type(t) => self.declaration(
                    t,
                    unit,
                    owner,
                    env,
                    parent_kind.is_some_and(|k| !t.has_enclosing_instance_in(k)),
                )?,
                Member::Method(m) => {
                    let mut next = if m.modifiers.contains(&Modifier::Static) {
                        env.without_enclosing_binders()
                    } else {
                        env.clone()
                    };
                    if let Some(id) = m
                        .original_type_context
                        .as_ref()
                        .and_then(|c| c.named_declaration_at(m.span, "method_declaration"))
                    {
                        next.frames.push(self.binders(
                            id,
                            &m.type_params,
                            1,
                            &m.modifiers,
                            topology_members_body(m.body.as_ref()),
                        ));
                        let mut visible = ancestors(env);
                        visible.extend(ancestors(&next).into_iter().filter(|b| b.original == *id));
                        self.out.sites.push(SiteRow {
                            site: Site::Callable(id.clone()),
                            meta: callable_meta(&m.type_params, &m.modifiers),
                            header: next.clone(),
                            body: next.clone(),
                            ancestors: visible,
                        });
                    } else if !m.type_params.is_empty() {
                        return Err("missing original method binder".into());
                    }
                    if let Some(b) = &m.body {
                        self.block(b, unit, owner, &next)?;
                    }
                }
                Member::Constructor(c) => {
                    let mut next = env.clone();
                    if let Some(id) = c
                        .original_type_context
                        .as_ref()
                        .and_then(|i| i.named_declaration_at(c.span, "constructor_declaration"))
                    {
                        next.frames.push(self.binders(
                            id,
                            &c.type_params,
                            2,
                            &c.modifiers,
                            topology_members_body(c.body.as_ref()),
                        ));
                        let mut visible = ancestors(env);
                        visible.extend(ancestors(&next).into_iter().filter(|b| b.original == *id));
                        self.out.sites.push(SiteRow {
                            site: Site::Callable(id.clone()),
                            meta: callable_meta(&c.type_params, &c.modifiers),
                            header: next.clone(),
                            body: next.clone(),
                            ancestors: visible,
                        });
                    } else if !c.type_params.is_empty() {
                        return Err("missing original constructor binder".into());
                    }
                    if let Some(b) = &c.body {
                        self.block(b, unit, owner, &next)?;
                    }
                }
                Member::Field(f) => {
                    if let Some(e) = &f.initializer {
                        self.expression(
                            e,
                            unit,
                            owner,
                            &if f.modifiers.contains(&Modifier::Static) {
                                env.without_enclosing_binders()
                            } else {
                                env.clone()
                            },
                        )?;
                    }
                }
                Member::InstanceInitializer(i) => self.block(i.body(), unit, owner, env)?,
                Member::Unsupported { .. } => {}
            }
        }
        Ok(())
    }
    fn block(&mut self, b: &Block, u: &Program, o: &str, env: &Environment) -> Result<(), String> {
        let mut env = env.clone();
        env.frames.push(Frame::default());
        for s in &b.statements {
            self.statement(s, u, o, &mut env)?;
        }
        Ok(())
    }
    fn statement(
        &mut self,
        s: &Stmt,
        u: &Program,
        o: &str,
        env: &mut Environment,
    ) -> Result<(), String> {
        match s {
            Stmt::LocalType(t) => {
                let id = decl_id(t).ok_or("missing local original identity")?.clone();
                env.frames.last_mut().unwrap().names.insert(
                    id.original_name().into(),
                    Name::Type(Some(TypeRef::Local(id))),
                );
                self.declaration(
                    t,
                    u,
                    o,
                    env,
                    t.kind != TypeKind::Class || t.modifiers.contains(&Modifier::Static),
                )?;
            }
            Stmt::VarDecl { initializer, .. } => {
                if let Some(e) = initializer {
                    self.expression(e, u, o, env)?;
                }
            }
            Stmt::Assign { target, value } => {
                self.expression(target, u, o, env)?;
                self.expression(value, u, o, env)?;
            }
            Stmt::Expr(e) | Stmt::Throw(e) | Stmt::Return(Some(e)) => {
                self.expression(e, u, o, env)?
            }
            Stmt::If {
                condition,
                then_block,
                else_block,
            } => {
                self.expression(condition, u, o, env)?;
                self.block(then_block, u, o, env)?;
                if let Some(b) = else_block {
                    self.block(b, u, o, env)?;
                }
            }
            Stmt::While {
                condition, body, ..
            }
            | Stmt::DoWhile {
                condition, body, ..
            } => {
                self.expression(condition, u, o, env)?;
                self.block(body, u, o, env)?;
            }
            Stmt::For {
                init,
                condition,
                update,
                body,
                ..
            } => {
                let mut next = env.clone();
                next.frames.push(Frame::default());
                for s in init {
                    self.statement(s, u, o, &mut next)?;
                }
                if let Some(e) = condition {
                    self.expression(e, u, o, &next)?;
                }
                for e in update {
                    self.expression(e, u, o, &next)?;
                }
                self.block(body, u, o, &next)?;
            }
            Stmt::EnhancedFor { iterable, body, .. } => {
                self.expression(iterable, u, o, env)?;
                self.block(body, u, o, env)?;
            }
            Stmt::Switch { selector, cases } => {
                self.expression(selector, u, o, env)?;
                let mut next = env.clone();
                next.frames.push(Frame::default());
                for c in cases {
                    for l in &c.labels {
                        if let SwitchLabel::Expr(e) = l {
                            self.expression(e, u, o, &next)?;
                        }
                    }
                    for s in &c.statements {
                        self.statement(s, u, o, &mut next)?;
                    }
                }
            }
            Stmt::Try {
                resources,
                body,
                catches,
                finally_block,
            } => {
                let mut next = env.clone();
                next.frames.push(Frame::default());
                for s in resources {
                    self.statement(s, u, o, &mut next)?;
                }
                self.block(body, u, o, &next)?;
                for c in catches {
                    self.block(&c.body, u, o, env)?;
                }
                if let Some(b) = finally_block {
                    self.block(b, u, o, env)?;
                }
            }
            Stmt::ConstructorInvocation { args, .. } => {
                for e in args {
                    self.expression(e, u, o, env)?;
                }
            }
            Stmt::Block(b) | Stmt::LabeledBlock { body: b, .. } => self.block(b, u, o, env)?,
            _ => {}
        }
        Ok(())
    }
    fn expression(
        &mut self,
        e: &Expr,
        u: &Program,
        o: &str,
        env: &Environment,
    ) -> Result<(), String> {
        match e {
            Expr::New {
                origin,
                ty,
                qualifier,
                args,
                body,
                ..
            } => {
                if let Some(q) = qualifier {
                    self.expression(q, u, o, env)?;
                }
                for a in args {
                    self.expression(a, u, o, env)?;
                }
                if let Some(members) = body {
                    let id = origin
                        .anonymous_class()
                        .ok_or("missing original anonymous identity")?;
                    let (mut types, unknown, aliases) = self.inherited(&[root_name(ty)], o, env);
                    for (n, t) in self.own_types(members, o) {
                        types.insert(n, t);
                    }
                    let mut next = env.clone();
                    next.frames.push(Frame {
                        names: types.into_iter().map(|(n, t)| (n, Name::Type(t))).collect(),
                        unknown,
                    });
                    let mut meta = anonymous_meta(ty, members);
                    meta.parents = aliases;
                    self.out.sites.push(SiteRow {
                        site: Site::Anonymous(id.clone()),
                        meta,
                        header: env.clone(),
                        body: next.clone(),
                        ancestors: ancestors(env),
                    });
                    self.members_walk(members, u, o, &next, Some(TypeKind::Class))?;
                }
            }
            Expr::Lambda { body, .. } => match body {
                LambdaBody::Expr(e) => self.expression(e, u, o, env)?,
                LambdaBody::Block(b) => self.block(b, u, o, env)?,
            },
            Expr::FieldAccess(e, _, _)
            | Expr::Unary { expr: e, .. }
            | Expr::Cast { expr: e, .. }
            | Expr::InstanceOf { expr: e, .. } => self.expression(e, u, o, env)?,
            Expr::ArrayAccess(a, b)
            | Expr::Binary {
                left: a, right: b, ..
            } => {
                self.expression(a, u, o, env)?;
                self.expression(b, u, o, env)?;
            }
            Expr::Ternary {
                origin: _,
                condition,
                then_expr,
                else_expr,
            } => {
                self.expression(condition, u, o, env)?;
                self.expression(then_expr, u, o, env)?;
                self.expression(else_expr, u, o, env)?;
            }
            Expr::Switch { selector, cases } => {
                self.expression(selector, u, o, env)?;
                for c in cases {
                    for l in &c.labels {
                        if let SwitchLabel::Expr(e) = l {
                            self.expression(e, u, o, env)?;
                        }
                    }
                    self.expression(&c.value, u, o, env)?;
                }
            }
            Expr::Call { receiver, args, .. } => {
                if let Some(r) = receiver {
                    self.expression(r, u, o, env)?;
                }
                for a in args {
                    self.expression(a, u, o, env)?;
                }
            }
            Expr::ArrayCreation {
                dimensions,
                initializer,
                ..
            } => {
                for e in dimensions {
                    self.expression(e, u, o, env)?;
                }
                if let Some(items) = initializer {
                    for e in items {
                        self.expression(e, u, o, env)?;
                    }
                }
            }
            Expr::ArrayInitializer(items) => {
                for e in items {
                    self.expression(e, u, o, env)?;
                }
            }
            Expr::MethodReference {
                receiver: Some(e), ..
            } => self.expression(e, u, o, env)?,
            _ => {}
        }
        Ok(())
    }
}
// Site topology ignores ordinary expression values and generic argument alpha
// spelling, but preserves declaration/New order and exact original identities.
fn topology_type(t: &TypeDecl) -> Vec<Site> {
    let mut out = Vec::new();
    topology_members(&t.members, &mut out);
    for b in &t.static_init_blocks {
        topology_block(&b.block, &mut out);
    }
    out
}
fn topology_members_body(b: Option<&Block>) -> Vec<Site> {
    let mut out = Vec::new();
    if let Some(b) = b {
        topology_block(b, &mut out);
    }
    out
}
fn topology_members(members: &[Member], out: &mut Vec<Site>) {
    for m in members {
        match m {
            Member::Type(t) => {
                if let Some(id) = decl_id(t) {
                    out.push(Site::Declaration(id.clone()));
                }
                out.extend(topology_type(t));
            }
            Member::Method(m) => {
                if let Some(b) = &m.body {
                    topology_block(b, out);
                }
            }
            Member::Constructor(c) => {
                if let Some(b) = &c.body {
                    topology_block(b, out);
                }
            }
            Member::Field(f) => {
                if let Some(e) = &f.initializer {
                    topology_expr(e, out);
                }
            }
            Member::InstanceInitializer(i) => topology_block(i.body(), out),
            _ => {}
        }
    }
}
fn topology_block(b: &Block, out: &mut Vec<Site>) {
    let mut inner = Vec::new();
    for s in &b.statements {
        topology_stmt(s, &mut inner);
    }
    if !inner.is_empty() {
        out.push(Site::ScopeStart);
        out.extend(inner);
        out.push(Site::ScopeEnd);
    }
}
fn topology_stmt(s: &Stmt, out: &mut Vec<Site>) {
    match s {
        Stmt::LocalType(t) => {
            if let Some(id) = decl_id(t) {
                out.push(Site::Declaration(id.clone()));
            }
            out.extend(topology_type(t));
        }
        Stmt::VarDecl {
            initializer: Some(e),
            ..
        }
        | Stmt::Expr(e)
        | Stmt::Throw(e)
        | Stmt::Return(Some(e)) => topology_expr(e, out),
        Stmt::Assign { target, value } => {
            topology_expr(target, out);
            topology_expr(value, out);
        }
        Stmt::If {
            condition,
            then_block,
            else_block,
        } => {
            topology_expr(condition, out);
            topology_block(then_block, out);
            if let Some(b) = else_block {
                topology_block(b, out);
            }
        }
        Stmt::While {
            condition, body, ..
        }
        | Stmt::DoWhile {
            condition, body, ..
        } => {
            topology_expr(condition, out);
            topology_block(body, out);
        }
        Stmt::For {
            init,
            condition,
            update,
            body,
            ..
        } => {
            for s in init {
                topology_stmt(s, out);
            }
            if let Some(e) = condition {
                topology_expr(e, out);
            }
            for e in update {
                topology_expr(e, out);
            }
            topology_block(body, out);
        }
        Stmt::EnhancedFor { iterable, body, .. } => {
            topology_expr(iterable, out);
            topology_block(body, out);
        }
        Stmt::Switch { selector, cases } => {
            topology_expr(selector, out);
            for c in cases {
                for l in &c.labels {
                    if let SwitchLabel::Expr(e) = l {
                        topology_expr(e, out);
                    }
                }
                for s in &c.statements {
                    topology_stmt(s, out);
                }
            }
        }
        Stmt::Try {
            resources,
            body,
            catches,
            finally_block,
        } => {
            for s in resources {
                topology_stmt(s, out);
            }
            topology_block(body, out);
            for c in catches {
                topology_block(&c.body, out);
            }
            if let Some(b) = finally_block {
                topology_block(b, out);
            }
        }
        Stmt::ConstructorInvocation { args, .. } => {
            for e in args {
                topology_expr(e, out);
            }
        }
        Stmt::Block(b) | Stmt::LabeledBlock { body: b, .. } => topology_block(b, out),
        _ => {}
    }
}
fn topology_expr(e: &Expr, out: &mut Vec<Site>) {
    crate::semantic_analysis::walk_expr(e, &mut |e| {
        if let Expr::New { origin, .. } = e {
            if let Some(id) = origin.anonymous_class() {
                out.push(Site::Anonymous(id.clone()));
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    fn raw(source: &str) -> Program {
        let p = crate::parser::parse_java_source(source);
        assert!(!p.diagnostics.has_errors(), "{:?}", p.diagnostics);
        p.program
    }
    fn ty<'a>(p: &'a Program, name: &str) -> &'a TypeDecl {
        p.types.iter().find(|t| t.name == name).unwrap()
    }
    fn local_types(t: &TypeDecl) -> Vec<&TypeDecl> {
        fn scan<'a>(b: &'a Block, out: &mut Vec<&'a TypeDecl>) {
            for s in &b.statements {
                match s {
                    Stmt::LocalType(t) => out.push(t),
                    Stmt::Block(b) | Stmt::LabeledBlock { body: b, .. } => scan(b, out),
                    Stmt::If {
                        then_block,
                        else_block,
                        ..
                    } => {
                        scan(then_block, out);
                        if let Some(b) = else_block {
                            scan(b, out);
                        }
                    }
                    _ => {}
                }
            }
        }
        let mut out = Vec::new();
        for m in &t.members {
            if let Member::Method(m) = m {
                if let Some(b) = &m.body {
                    scan(b, &mut out);
                }
            }
        }
        out
    }
    #[test]
    fn parsed_local_declaration_identity_has_no_source_alias_and_keeps_exact_unit_site() {
        let p=raw("class Token{} class O<Token>{void f(){class Local<X>{Token value;}}}");
        let o=ty(&p,"O");let local=local_types(o)[0];
        assert!(local.source_names.is_none(),"local syntax must not publish a canonical/binary alias");
        let id=local.original_declaration.as_ref().expect("parser local declaration identity");
        assert!(id.matches_type_declaration(local));assert_eq!(id.original_name(),"Local");
        let scope=Arc::new(OriginalBinderBodyScopes::capture(&[&p]).unwrap());
        assert!(scope.class_rename(local,0).is_ok(),"actual local own binder is indexed");
        let active=scope.class_rename(o,0).unwrap();
        assert_eq!(active.declaration_body(local),RenameVisibility::Preserve);
        let symbols=crate::resolve::source_symbols_from_program(&p);
        assert!(!symbols.lexical_source_type_aliases("O").iter().any(|(raw,_)|raw=="Local"),"syntax ID must not create an unscoped lexical SOURCE alias");
    }
    #[test]
    fn parsed_local_declaration_identity_rejects_foreign_kind_span_and_named_disagreement() {
        let p=raw("class X{} class O{void f(){class Local<X>{}}}");
        let scope=Arc::new(OriginalBinderBodyScopes::capture(&[&p]).unwrap());
        let local=local_types(ty(&p,"O"))[0];assert!(scope.class_rename(local,0).is_ok());
        let foreign=raw("class X{} class O{void f(){class Local<X>{}}} /* foreign original unit */");
        let foreign_id=local_types(ty(&foreign,"O"))[0].original_declaration.clone();
        for mutation in 0..3 {
            let mut changed=local.clone();
            match mutation {
                0=>changed.span=crate::diagnostics::Span::new(changed.span.start()+1,changed.span.end()),
                1=>changed.kind=TypeKind::Interface,
                _=>changed.original_declaration=foreign_id.clone(),
            }
            let receipt=scope.class_rename(&changed,0);assert!(receipt.is_err());
            let pending=crate::java_type_substitution::rename_class_parameter_in_original_scope(&mut changed,0,"Fresh".into(),&crate::types::TypeEnv::new(),receipt);
            assert!(!pending.is_empty(),"changed empty-body local root must refuse without relying on a TYPE use");
        }
        let mut named=ty(&p,"O").clone();
        named.source_names.as_mut().unwrap().original_declaration=foreign.types[1].original_declaration.clone();
        assert!(!named.original_declaration.as_ref().unwrap().matches_type_declaration(&named));
    }
    #[test]
    fn original_body_scope_class_binder_local_and_anonymous_names_are_ordered() {
        let p = raw(
            "class Nominal{} class Base{static class Nominal{}} class O<Nominal>{void f(){class Plain{Nominal v;} class Hidden extends Base{Nominal v;} Object x=new Object(){Nominal v;};Object y=new Base(){Nominal v;};}}",
        );
        let scope = Arc::new(OriginalBinderBodyScopes::capture(&[&p]).unwrap());
        let o = ty(&p, "O");
        let active = scope.class_rename(o, 0).unwrap();
        let locals = local_types(o);
        assert_eq!(
            active.declaration_header(locals[0]),
            RenameVisibility::Preserve
        );
        assert_eq!(
            active.declaration_body(locals[0]),
            RenameVisibility::Preserve
        );
        assert_eq!(
            active.declaration_header(locals[1]),
            RenameVisibility::Preserve
        );
        assert_eq!(
            active.declaration_body(locals[1]),
            RenameVisibility::Shadowed
        );
        let mut seen = Vec::new();
        crate::semantic_analysis::walk_program_exprs(&p, &mut |e| {
            if let Expr::New {
                origin,
                ty,
                body: Some(members),
                ..
            } = e
            {
                seen.push(active.anonymous_body(origin, ty, members));
            }
        });
        assert_eq!(
            seen,
            [RenameVisibility::Preserve, RenameVisibility::Shadowed]
        );
    }
    #[test]
    fn original_body_scope_prior_local_parent_binding_does_not_escape_block() {
        let p = raw(
            "class Nominal{} class Base{} class O<Nominal>{void f(){class Before extends Base{Nominal v;} {class Base{static class Nominal{}} class Inside extends Base{Nominal v;}} class After extends Base{Nominal v;}}}",
        );
        let scope = Arc::new(OriginalBinderBodyScopes::capture(&[&p]).unwrap());
        let o = ty(&p, "O");
        let active = scope.class_rename(o, 0).unwrap();
        let locals = local_types(o);
        for (name, expected) in [
            ("Before", RenameVisibility::Preserve),
            ("Inside", RenameVisibility::Shadowed),
            ("After", RenameVisibility::Preserve),
        ] {
            assert_eq!(
                active.declaration_body(locals.iter().find(|t| t.name == name).unwrap()),
                expected,
                "{name}"
            );
        }
    }
    #[test]
    fn original_body_scope_callable_binder_and_self_header_have_distinct_frames() {
        let p = raw(
            "class Nominal{} class Base<X>{static class Nominal{}} class O{<Nominal>void f(){class Local<T extends Comparable<T>> extends Base<Local<T>>{Nominal v;} Object x=new Base<Nominal>(){Nominal v;};}}",
        );
        let scope = Arc::new(OriginalBinderBodyScopes::capture(&[&p]).unwrap());
        let o = ty(&p, "O");
        let Member::Method(m) = &o.members[0] else {
            panic!()
        };
        let active = scope.method_rename(m, 0).unwrap();
        let locals = local_types(o);
        assert_eq!(
            active.declaration_header(locals[0]),
            RenameVisibility::Preserve
        );
        assert_eq!(
            active.declaration_body(locals[0]),
            RenameVisibility::Shadowed
        );
        let own = scope.class_rename(locals[0], 0).unwrap();
        assert_eq!(
            own.declaration_header(locals[0]),
            RenameVisibility::Preserve
        );
        assert!(own.matches_class(locals[0], 0));
        assert!(!active.matches_class(locals[0], 0));
    }
    #[test]
    fn original_body_scope_changed_parent_topology_and_arbitrary_fresh_name_refuse() {
        let p = raw(
            "class Nominal{} class Base{static class Nominal{}}class O<Nominal>{void f(){class Local extends Base{Nominal v;}}}",
        );
        let scopes = Arc::new(OriginalBinderBodyScopes::capture(&[&p]).unwrap());
        let o = ty(&p, "O");
        let active = scopes.class_rename(o, 0).unwrap();
        let mut local = local_types(o)[0].clone();
        local.extends = Some("Object".into());
        assert_eq!(active.declaration_body(&local), RenameVisibility::Unproved);
        let mut fresh = o.clone();
        fresh.type_params[0] = "UnattestedFresh".into();
        assert!(scopes.class_rename(&fresh, 0).is_err());
        assert!(!active.matches_class(&fresh, 0));
    }
    #[test]
    fn original_body_scope_reserves_whole_census_and_has_no_collision_fastpath() {
        let a = raw("class O<Integer>{}");
        let b = raw("class IntegerType{} class Other{}");
        let scope = OriginalBinderBodyScopes::capture(&[&a, &b]).unwrap();
        assert!(scope.reserved_identifiers().contains("IntegerType"));
        let plain = raw("class P<T>{T value;}");
        let no = OriginalBinderBodyScopes::capture(&[&plain]).unwrap();
        assert!(no.sites.is_empty() && no.roots.is_empty());
    }
    #[test]
    fn original_body_scope_inventory_includes_initializer_local_and_anonymous_members() {
        let p = raw(
            "class O<T>{ {class Local{}} static {class StaticLocal{}} Object x=new Object(){class Member{} <U>void f(){class Inner{}}};}",
        );
        let scope = OriginalBinderBodyScopes::capture(&[&p]).unwrap();
        for name in ["Local", "StaticLocal", "Member", "Inner"] {
            assert!(scope.nominal_identifiers().contains(name), "{name}");
        }
        assert!(scope.reserved_identifiers().contains("U"));
        assert!(!scope.nominal_identifiers().contains("U"));
    }
    #[test]
    fn original_body_scope_static_callable_and_operation_local_root_are_checked() {
        let p = raw(
            "class Nominal{} class O<Nominal>{static int f(){return 1;} <Nominal>void g(){} <Nominal>O(Nominal n){}}",
        );
        let scopes = Arc::new(OriginalBinderBodyScopes::capture(&[&p]).unwrap());
        let o = ty(&p, "O");
        let active = scopes.class_rename(o, 0).unwrap();
        let f = o
            .members
            .iter()
            .find_map(|m| {
                if let Member::Method(m) = m {
                    (m.name == "f").then_some(m)
                } else {
                    None
                }
            })
            .unwrap();
        let g = o
            .members
            .iter()
            .find_map(|m| {
                if let Member::Method(m) = m {
                    (m.name == "g").then_some(m)
                } else {
                    None
                }
            })
            .unwrap();
        let c = o
            .members
            .iter()
            .find_map(|m| {
                if let Member::Constructor(c) = m {
                    Some(c)
                } else {
                    None
                }
            })
            .unwrap();
        assert_eq!(active.method_scope(f), RenameVisibility::Unproved);
        assert_eq!(active.method_scope(g), RenameVisibility::Shadowed);
        assert_eq!(active.constructor_scope(c), RenameVisibility::Shadowed);
        let own = scopes.constructor_rename(c, 0).unwrap();
        assert!(own.matches_constructor(c, 0));
        let mut renamed = c.clone();
        renamed.type_params[0] = "FreshCtorBinder".into();
        assert_eq!(
            own.with_current_name("FreshCtorBinder".into())
                .constructor_scope(&renamed),
            RenameVisibility::Preserve
        );
        let mut renamed = o.clone();
        renamed.type_params[0] = "FreshClassBinder".into();
        assert_eq!(
            active
                .with_current_name("FreshClassBinder".into())
                .declaration_body(&renamed),
            RenameVisibility::Preserve
        );
    }
    #[test]
    fn original_body_scope_package_member_is_filtered_on_every_edge_without_resurrection() {
        let a = raw("package p; public class A{static class Nominal{}}");
        let b = raw("package p; public class B extends A{}");
        let h = raw("package q; public class Host<Nominal>{class Inner extends p.B{Nominal v;}}");
        let scopes = Arc::new(OriginalBinderBodyScopes::capture(&[&a, &b, &h]).unwrap());
        let host = ty(&h, "Host");
        let Member::Type(inner) = &host.members[0] else {
            panic!()
        };
        assert_eq!(
            scopes
                .class_rename(host, 0)
                .unwrap()
                .declaration_body(inner),
            RenameVisibility::Preserve
        );
        let middle = raw("package q; public class Middle extends p.B{}");
        let child = raw("package p; public class Child extends q.Middle{}");
        let names =
            OriginalTypeNameScopes::from_original_units(&[&a, &b, &middle, &child]).unwrap();
        let (members, unknown) = names
            .inheritable_member_types("p.Child", "p.Child")
            .unwrap();
        assert!(!unknown);
        assert!(!members.contains_key("Nominal"));
    }
    #[test]
    fn original_body_scope_ambiguity_candidates_are_filtered_before_collapsing() {
        let a = raw("package p; public class A{static class Nominal{}}");
        let i = raw("package p; public interface PublicI{class Nominal{}}");
        let b = raw("package p; public class B extends A implements PublicI{}");
        let c = raw("package q; public class C extends p.B{}");
        let names = OriginalTypeNameScopes::from_original_units(&[&a, &i, &b, &c]).unwrap();
        let (same, unknown) = names.inheritable_member_types("p.B", "p.B").unwrap();
        assert!(!unknown);
        assert_eq!(same.get("Nominal"), Some(&None));
        let (cross, unknown) = names.inheritable_member_types("q.C", "q.C").unwrap();
        assert!(!unknown);
        assert_eq!(
            cross.get("Nominal"),
            Some(&Some("p.PublicI.Nominal".into()))
        );
    }
    #[test]
    fn original_body_scope_protected_inherited_but_private_not_inherited_even_in_nest() {
        let a = raw("package p; public class A{protected static class Nominal{}}");
        let b = raw("package p; public class B extends A{}");
        let h = raw("package q; public class Host<Nominal>{class Inner extends p.B{Nominal v;}}");
        let scopes = Arc::new(OriginalBinderBodyScopes::capture(&[&a, &b, &h]).unwrap());
        let host = ty(&h, "Host");
        let Member::Type(inner) = &host.members[0] else {
            panic!()
        };
        assert_eq!(
            scopes
                .class_rename(host, 0)
                .unwrap()
                .declaration_body(inner),
            RenameVisibility::Shadowed
        );
        let p = raw(
            "class O<Nominal>{static class A{private static class Nominal{}}class B extends A{Nominal v;}}",
        );
        let scopes = Arc::new(OriginalBinderBodyScopes::capture(&[&p]).unwrap());
        let o = ty(&p, "O");
        let child = o
            .members
            .iter()
            .find_map(|m| {
                if let Member::Type(t) = m {
                    (t.name == "B").then_some(t)
                } else {
                    None
                }
            })
            .unwrap();
        assert_eq!(
            scopes.class_rename(o, 0).unwrap().declaration_body(child),
            RenameVisibility::Preserve
        );
    }
    #[test]
    fn original_body_scope_inherited_member_hides_self_only_in_body_parent_lookup() {
        let p = raw(
            "class Nominal{} class Base{static class C{static class Nominal{}}}class C<Nominal> extends Base{void f(){class Local extends C{Nominal value;}}}",
        );
        let scopes = Arc::new(OriginalBinderBodyScopes::capture(&[&p]).unwrap());
        let c = ty(&p, "C");
        let active = scopes.class_rename(c, 0).unwrap();
        let locals = local_types(c);
        assert_eq!(
            active.declaration_header(locals[0]),
            RenameVisibility::Preserve
        );
        assert_eq!(
            active.declaration_body(locals[0]),
            RenameVisibility::Shadowed
        );
    }
    #[test]
    fn original_body_scope_nested_callable_trigger_does_not_need_global_nominal_collision() {
        let p = raw(
            "class Box{<T>void f(){class Local{<T>T g(T x){return x;}} Object a=new Object(){<T>T g(T x){return x;}};}}",
        );
        assert!(OriginalBinderBodyScopes::metadata_without_rename_if_proven(&[&p]).is_none());
        let scopes = Arc::new(OriginalBinderBodyScopes::capture(&[&p]).unwrap());
        let b = ty(&p, "Box");
        let local = local_types(b)[0];
        let Member::Method(g) = &local.members[0] else {
            panic!()
        };
        assert!(scopes.method_rename(g, 0).is_ok());
        let Member::Method(f) = &b.members[0] else {
            panic!()
        };
        let Stmt::VarDecl {
            initializer:
                Some(Expr::New {
                    body: Some(members),
                    ..
                }),
            ..
        } = &f.body.as_ref().unwrap().statements[1]
        else {
            panic!()
        };
        let Member::Method(g) = &members[0] else {
            panic!()
        };
        assert!(scopes.method_rename(g, 0).is_ok());
    }
    #[test]
    fn original_body_scope_zero_trigger_metadata_has_reservations_without_name_rows() {
        let p = raw("class Box<T>{T value;} class Other<T>{T another;}");
        let metadata =
            Arc::new(OriginalBinderBodyScopes::metadata_without_rename_if_proven(&[&p]).unwrap());
        assert!(metadata.reserved_identifiers().contains("value"));
        assert!(metadata.nominal_identifiers().contains("Other"));
        assert!(metadata.sites.is_empty() && metadata.roots.is_empty());
        assert!(metadata.class_rename(ty(&p, "Box"), 0).is_err());
    }
    #[test]
    fn original_body_scope_source_package_header_uses_exact_census_not_unrelated_leaf() {
        let base = raw("package q;public class Base{public static class Nominal{}}");
        let child = raw("package p;public class Child extends q.Base{}");
        let unrelated = raw("package z;public class q{}");
        let scopes =
            OriginalTypeNameScopes::from_original_units(&[&base, &child, &unrelated]).unwrap();
        let (members, unknown) = scopes
            .inheritable_member_types("p.Child", "p.Child")
            .unwrap();
        assert!(!unknown);
        assert_eq!(members.get("Nominal"), Some(&Some("q.Base.Nominal".into())));
    }
    #[test]
    fn original_body_scope_source_package_header_binder_and_import_competitors_decline() {
        let base = raw("package q;public class Base{public static class Nominal{}}");
        let competitor = raw("package z;public class q{}");
        for source in [
            "package p;class Child<q> extends q.Base{}",
            "package p;import z.q;class Child extends q.Base{}",
            "package p;import z.*;class Child extends q.Base{}",
            "package p;import missing.*;class Child extends q.Base{}",
        ] {
            let child = raw(source);
            let scopes =
                OriginalTypeNameScopes::from_original_units(&[&base, &competitor, &child]).unwrap();
            let (members, unknown) = scopes
                .inheritable_member_types("p.Child", "p.Child")
                .unwrap();
            assert!(unknown, "{source}");
            assert!(!members.contains_key("Nominal"), "{source}");
        }
        let p = raw("package p;class Host{<q>void f(){class Local extends q.Base{}}}");
        let scopes =
            Arc::new(OriginalBinderBodyScopes::capture(&[&base, &competitor, &p]).unwrap());
        let host = ty(&p, "Host");
        let Member::Method(f) = &host.members[0] else {
            panic!()
        };
        let active = scopes.method_rename(f, 0).unwrap();
        assert_eq!(
            active.declaration_body(local_types(host)[0]),
            RenameVisibility::Unproved
        );
    }
    #[test]
    fn original_body_scope_lexical_type_prefix_beats_same_package_spelling() {
        let base = raw("package q;public class Base{public static class Wrong{}}");
        let host = raw(
            "package p;class Host{static class q{static class Base{public static class Chosen{}}} class Child extends q.Base{}}",
        );
        let scopes = OriginalTypeNameScopes::from_original_units(&[&base, &host]).unwrap();
        let (members, unknown) = scopes
            .inheritable_member_types("p.Host.Child", "p.Host.Child")
            .unwrap();
        assert!(!unknown);
        assert!(members.contains_key("Chosen"));
        assert!(!members.contains_key("Wrong"));
        let parent = raw(
            "package p;public class Parent{public static class q{public static class Base{public static class Chosen{}}}}",
        );
        let host = raw("package p;class Host extends Parent{class Child extends q.Base{}}");
        let scopes = OriginalTypeNameScopes::from_original_units(&[&base, &parent, &host]).unwrap();
        let (members, unknown) = scopes
            .inheritable_member_types("p.Host.Child", "p.Host.Child")
            .unwrap();
        assert!(!unknown);
        assert!(members.contains_key("Chosen"));
        assert!(!members.contains_key("Wrong"));
    }
}
