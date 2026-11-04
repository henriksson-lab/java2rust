//! Original-unit hierarchy binding; never rebuild from merged imports.
//! Bound trees are copies: original MethodDecl/JavaCallableKey values are untouched.
use crate::java_ir::{JavaType, Member, Program, TypeDecl, WildcardBound};
use std::collections::{BTreeMap, HashMap, HashSet};

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) enum BinderOwner {
    Type(String),
    Method(crate::java_signature::JavaCallableKey),
}
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct BinderId {
    pub owner: BinderOwner,
    pub index: usize,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum NativeFacet {
    Object,
    OfPrimitive,
    Int,
    Long,
    Double,
}
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) enum BoundOwner {
    Source(String),
    Native(NativeFacet),
    External(String),
}
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) enum BoundType {
    Named {
        owner: BoundOwner,
        args: Vec<BoundType>,
    },
    Binder(BinderId),
    Array(Box<BoundType>),
    Nullable(Box<BoundType>),
    Intersection(Vec<BoundType>),
    Wildcard {
        is_super: bool,
        bound: Option<Box<BoundType>>,
    },
    Atom(JavaType),
    /// Parser scalar aliases have lost the original qualified spelling. They
    /// are not a nominal type/binder certificate and cannot be exported.
    UnresolvedAtom(JavaType),
}
#[derive(Clone, Debug)]
struct BoundDeclaration {
    parameters: Vec<BinderId>,
    parents: Vec<BoundType>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct NativeParent {
    pub facet: NativeFacet,
    /// Object facet only; scoped binders survive, never flattened to an
    /// ambiguous spelling shared with another declaration's type variable.
    pub item: Option<BoundType>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum BindError {
    AmbiguousOwner(String),
    MissingSourceOwner(String),
    RawSourceNeedsErasure(String),
    InvalidNativeArity,
    UnboundBinder(BinderId),
    CyclicSourceHierarchy(String),
    UnresolvedInheritedMemberScope(String),
    UnresolvedOnDemandTypeScope(String),
    UnresolvedQualifiedTypeScope(String),
    UnresolvedExternalTypeBinding(String),
    UnresolvedScalarSpelling(JavaType),
}
#[derive(Clone, Default)]
pub(crate) struct BoundHierarchy {
    declarations: BTreeMap<String, BoundDeclaration>,
    bounds: HashMap<BinderId, Vec<BoundType>>,
    sources: HashSet<String>,
    inherited_scopes: BTreeMap<String, (BTreeMap<String, Option<String>>, bool)>,
}
#[derive(Clone)]
struct DeclarationScope<'a> {
    key: String,
    ty: &'a TypeDecl,
    unit: &'a Program,
    enclosing: Vec<String>,
    binders: BTreeMap<String, BinderId>,
    inherited_members: BTreeMap<String, Option<String>>,
    unknown_inherited_scope: bool,
    header: bool,
    enclosing_inherited: BTreeMap<String, (BTreeMap<String, Option<String>>, bool)>,
}
fn source_key(ty: &TypeDecl, parent: &str) -> String {
    ty.source_names
        .as_ref()
        .map(|n| n.canonical.clone())
        .unwrap_or_else(|| {
            if parent.is_empty() || ty.name.contains('.') {
                ty.name.clone()
            } else {
                format!("{parent}.{}", ty.name)
            }
        })
}
fn inventory<'a>(
    ty: &'a TypeDecl,
    unit: &'a Program,
    parent: &str,
    enclosing: &[String],
    outer_binders: &BTreeMap<String, BinderId>,
    out: &mut Vec<DeclarationScope<'a>>,
) {
    let key = source_key(ty, parent);
    let mut binders = outer_binders.clone();
    for (index, name) in ty.type_params.iter().enumerate() {
        binders.insert(
            name.clone(),
            BinderId {
                owner: BinderOwner::Type(key.clone()),
                index,
            },
        );
    }
    out.push(DeclarationScope {
        key: key.clone(),
        ty,
        unit,
        enclosing: enclosing.to_vec(),
        binders: binders.clone(),
        inherited_members: BTreeMap::new(),
        unknown_inherited_scope: false,
        header: true,
        enclosing_inherited: BTreeMap::new(),
    });
    let mut child_enclosing = enclosing.to_vec();
    child_enclosing.push(key.clone());
    for member in &ty.members {
        if let Member::Type(child) = member {
            let child_binders = if child.has_enclosing_instance_in(ty.kind) {
                binders.clone()
            } else {
                BTreeMap::new()
            };
            inventory(child, unit, &key, &child_enclosing, &child_binders, out);
        }
    }
}
fn native(owner: &str) -> Option<NativeFacet> {
    Some(match owner {
        "java.util.Spliterator" => NativeFacet::Object,
        "java.util.Spliterator.OfPrimitive" => NativeFacet::OfPrimitive,
        "java.util.Spliterator.OfInt" => NativeFacet::Int,
        "java.util.Spliterator.OfLong" => NativeFacet::Long,
        "java.util.Spliterator.OfDouble" => NativeFacet::Double,
        _ => return None,
    })
}
fn classify_exact(owner: String, sources: &HashSet<String>) -> BoundOwner {
    if sources.contains(&owner) {
        BoundOwner::Source(owner)
    } else if let Some(facet) = native(&owner) {
        BoundOwner::Native(facet)
    } else {
        BoundOwner::External(owner)
    }
}
fn admit_imported(
    owner: String,
    written: &str,
    scope: &DeclarationScope<'_>,
    sources: &HashSet<String>,
) -> Result<BoundOwner, BindError> {
    let selected = classify_exact(owner, sources);
    let unknown_visible_scope = (!scope.header && scope.unknown_inherited_scope)
        || scope
            .enclosing_inherited
            .values()
            .any(|(_, unknown)| *unknown);
    if unknown_visible_scope && matches!(selected, BoundOwner::Native(_)) {
        // Until inherited member-type lookup is supplied by the original-unit
        // resolver, decline. A source ancestor's nested Spliterator may hide
        // an imported platform spelling. Explicit FQ java.* remains exact.
        return Err(BindError::UnresolvedInheritedMemberScope(written.into()));
    }
    Ok(selected)
}
fn select_owner(
    written: &str,
    scope: &DeclarationScope<'_>,
    sources: &HashSet<String>,
) -> Result<BoundOwner, BindError> {
    // A qualified name begins with a TypeName when its head resolves to a
    // lexical/imported type. Even `java.util.Spliterator` may denote members
    // of an imported q.java; only an unshadowed prefix denotes package java.
    let (head, tail) = written.split_once('.').unwrap_or((written, ""));
    if !tail.is_empty() && scope.binders.contains_key(head) {
        return Err(BindError::AmbiguousOwner(written.into()));
    }
    for owner in std::iter::once(&scope.key).chain(scope.enclosing.iter().rev()) {
        // A declaration's own member frame is scoped to its BODY, not its
        // superclass/interface header. Enclosing member frames remain visible.
        if owner != &scope.key || !scope.header {
            let candidate = format!("{owner}.{head}");
            if sources.contains(&candidate) {
                return Ok(classify_exact(
                    if tail.is_empty() {
                        candidate
                    } else {
                        format!("{candidate}.{tail}")
                    },
                    sources,
                ));
            }
            let inherited = if owner == &scope.key {
                Some(&scope.inherited_members)
            } else {
                scope
                    .enclosing_inherited
                    .get(owner)
                    .map(|(members, _)| members)
            };
            if let Some(Some(selected)) = inherited.map(|members| members.get(head)) {
                let selected = selected
                    .as_ref()
                    .ok_or_else(|| BindError::AmbiguousOwner(written.into()))?;
                let full = if tail.is_empty() {
                    selected.clone()
                } else {
                    format!("{selected}.{tail}")
                };
                return Ok(classify_exact(full, sources));
            }
        }
        if owner.rsplit('.').next() == Some(head) {
            return Ok(classify_exact(
                if tail.is_empty() {
                    owner.clone()
                } else {
                    format!("{owner}.{tail}")
                },
                sources,
            ));
        }
    }
    // Top-level declarations of THIS compilation unit are lexical, not peers
    // discovered through a union of every unit's imports.
    for ty in &scope.unit.types {
        let key = source_key(ty, scope.unit.package.as_deref().unwrap_or(""));
        if key.rsplit('.').next() == Some(head) {
            let selected = if tail.is_empty() {
                key
            } else {
                format!("{key}.{tail}")
            };
            return Ok(classify_exact(selected, sources));
        }
    }
    // Unknown single-static imports might be member types. Do not discard
    // them and then guess a native wildcard import. A field/method-only
    // external import may be declined until a type inventory disambiguates it.
    let imported: HashSet<_> = scope
        .unit
        .imports
        .iter()
        .filter(|i| !i.is_wildcard && i.path.rsplit('.').next() == Some(head))
        .map(|i| {
            if tail.is_empty() {
                i.path.clone()
            } else {
                format!("{}.{tail}", i.path)
            }
        })
        .collect();
    if imported.len() > 1 {
        return Err(BindError::AmbiguousOwner(written.into()));
    }
    if let Some(owner) = imported.into_iter().next() {
        return admit_imported(owner, written, scope, sources);
    }
    let package = scope.unit.package.as_deref().unwrap_or("");
    let same_package_head = if package.is_empty() {
        head.into()
    } else {
        format!("{package}.{head}")
    };
    if sources.contains(&same_package_head) {
        return Ok(classify_exact(
            if tail.is_empty() {
                same_package_head
            } else {
                format!("{same_package_head}.{tail}")
            },
            sources,
        ));
    }
    let wildcard: Vec<_> = scope
        .unit
        .imports
        .iter()
        .filter(|i| !i.is_static && i.is_wildcard)
        .collect();
    let candidates: Vec<_> = wildcard
        .iter()
        .map(|i| format!("{}.{written}", i.path))
        .filter(|name| sources.contains(name) || native(name).is_some())
        .collect();
    // An unknown competing wildcard package cannot be proved not to export
    // the same name without an authoritative external type catalog.
    if !candidates.is_empty() && wildcard.len() != 1 {
        return Err(BindError::AmbiguousOwner(written.into()));
    }
    if let [candidate] = candidates.as_slice() {
        if matches!(
            classify_exact(candidate.clone(), sources),
            BoundOwner::Native(_)
        ) {
            // Missing parsed types do not prove an externally supplied
            // same-package/member type absent. Preserve this as Pending.
            return Err(BindError::UnresolvedOnDemandTypeScope(written.into()));
        }
        return admit_imported(candidate.clone(), written, scope, sources);
    }
    // No type prefix was selected: resolve an original package-qualified
    // spelling exactly, never by suffix. Unknown inherited member types may
    // still define its head; decline a native guess without their inventory.
    if written.contains('.') {
        // Raw qualified syntax is not a canonical package-binding witness:
        // an unlisted same-package type `java` can own util.Spliterator.
        // Explicit single-type imports above have canonical import authority;
        // direct spelling needs an authoritative external prefix inventory.
        return Err(BindError::UnresolvedQualifiedTypeScope(written.into()));
    }
    // Without an import or a parsed declaration this remains an opaque
    // spelling, including Object/boxed names: absence does not prove java.lang.
    Ok(BoundOwner::External(written.into()))
}
fn bind(
    ty: &JavaType,
    scope: &DeclarationScope<'_>,
    sources: &HashSet<String>,
) -> Result<BoundType, BindError> {
    Ok(match ty {
        JavaType::String => BoundType::UnresolvedAtom(ty.clone()),
        JavaType::Named { name, args } => {
            if args.is_empty()
                && let Some(id) = scope.binders.get(name)
            {
                return Ok(BoundType::Binder(id.clone()));
            }
            BoundType::Named {
                owner: select_owner(name, scope, sources)?,
                args: args
                    .iter()
                    .map(|a| bind(a, scope, sources))
                    .collect::<Result<_, _>>()?,
            }
        }
        JavaType::Nullable(t) => BoundType::Nullable(Box::new(bind(t, scope, sources)?)),
        JavaType::Array(t) => BoundType::Array(Box::new(bind(t, scope, sources)?)),
        JavaType::Intersection(ts) => BoundType::Intersection(
            ts.iter()
                .map(|t| bind(t, scope, sources))
                .collect::<Result<_, _>>()?,
        ),
        JavaType::Wildcard(bound) => BoundType::Wildcard {
            is_super: matches!(bound, Some(WildcardBound::Super(_))),
            bound: bound
                .as_ref()
                .map(|b| match b {
                    WildcardBound::Super(t) | WildcardBound::Extends(t) => {
                        bind(t, scope, sources).map(Box::new)
                    }
                })
                .transpose()?,
        },
        other => BoundType::Atom(other.clone()),
    })
}
fn substitute(ty: &BoundType, substitutions: &HashMap<BinderId, BoundType>) -> BoundType {
    match ty {
        BoundType::Binder(id) => substitutions.get(id).cloned().unwrap_or_else(|| ty.clone()),
        BoundType::Named { owner, args } => BoundType::Named {
            owner: owner.clone(),
            args: args.iter().map(|a| substitute(a, substitutions)).collect(),
        },
        BoundType::Nullable(t) => BoundType::Nullable(Box::new(substitute(t, substitutions))),
        BoundType::Array(t) => BoundType::Array(Box::new(substitute(t, substitutions))),
        BoundType::Intersection(ts) => {
            BoundType::Intersection(ts.iter().map(|t| substitute(t, substitutions)).collect())
        }
        BoundType::Wildcard { is_super, bound } => BoundType::Wildcard {
            is_super: *is_super,
            bound: bound
                .as_ref()
                .map(|t| Box::new(substitute(t, substitutions))),
        },
        BoundType::Atom(_) | BoundType::UnresolvedAtom(_) => ty.clone(),
    }
}
impl BoundHierarchy {
    /// Original units MUST still have distinct imports. No AST is mutated and
    /// declaration/member keys stay queryable from the caller's original AST.
    pub(crate) fn bind_original_units(units: &[&Program]) -> Result<Self, BindError> {
        let (catalog, errors) = Self::bind_original_units_partial(units);
        if let Some((_, error)) = errors.into_iter().next() {
            return Err(error);
        }
        Ok(catalog)
    }

    /// A failed declaration must not discard unrelated original-unit proofs.
    /// Keep failed owners in the source namespace, but give them no bound
    /// declaration: descendants then decline instead of traversing guessed edges.
    pub(crate) fn bind_original_units_partial(
        units: &[&Program],
    ) -> (Self, Vec<(String, BindError)>) {
        let mut scopes = Vec::new();
        for unit in units {
            for ty in &unit.types {
                inventory(
                    ty,
                    unit,
                    unit.package.as_deref().unwrap_or(""),
                    &[],
                    &BTreeMap::new(),
                    &mut scopes,
                );
            }
        }
        let mut catalog = Self::default();
        catalog.sources = scopes.iter().map(|scope| scope.key.clone()).collect();
        let mut states = HashMap::<String, u8>::new();
        let mut errors = Vec::new();
        fn resolve_scope(
            index: usize,
            scopes: &[DeclarationScope<'_>],
            catalog: &mut BoundHierarchy,
            states: &mut HashMap<String, u8>,
            errors: &mut Vec<(String, BindError)>,
        ) -> Result<(), BindError> {
            let raw = &scopes[index];
            match states.get(&raw.key).copied() {
                Some(2) => return Ok(()),
                Some(1) => return Err(BindError::CyclicSourceHierarchy(raw.key.clone())),
                Some(3) => return Err(BindError::MissingSourceOwner(raw.key.clone())),
                _ => {}
            }
            states.insert(raw.key.clone(), 1);
            let result: Result<(), BindError> = (|| {
                let mut scope = raw.clone();
                // Header lookup depends on enclosing scopes, never on the
                // declaration's own inherited frame. Resolve that dependency
                // before choosing any imported parent, rather than walking
                // ancestors through empty raw member inventories.
                for owner in &scope.enclosing {
                    let enclosing = scopes
                        .iter()
                        .position(|s| &s.key == owner)
                        .ok_or_else(|| BindError::MissingSourceOwner(owner.clone()))?;
                    resolve_scope(enclosing, scopes, catalog, states, errors)?;
                    scope
                        .enclosing_inherited
                        .insert(owner.clone(), catalog.inherited_scopes[owner].clone());
                }
                let parameters = scope
                    .ty
                    .type_params
                    .iter()
                    .enumerate()
                    .map(|(index, _)| BinderId {
                        owner: BinderOwner::Type(scope.key.clone()),
                        index,
                    })
                    .collect::<Vec<_>>();
                let parents = scope
                    .ty
                    .extends
                    .iter()
                    .chain(&scope.ty.implements)
                    .map(|edge| {
                        bind(
                            &crate::parser::parse_hierarchy_type(edge),
                            &scope,
                            &catalog.sources,
                        )
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                let mut inherited = BTreeMap::<String, Option<String>>::new();
                let mut unknown = false;
                for parent in &parents {
                    let mut members = BTreeMap::new();
                    match parent {
                        BoundType::Named {
                            owner: BoundOwner::Source(owner),
                            ..
                        } => {
                            let parent_index = scopes
                                .iter()
                                .position(|s| &s.key == owner)
                                .ok_or_else(|| BindError::MissingSourceOwner(owner.clone()))?;
                            resolve_scope(parent_index, scopes, catalog, states, errors)?;
                            let (parent_members, parent_unknown) = &catalog.inherited_scopes[owner];
                            members.extend(parent_members.clone());
                            unknown |= parent_unknown;
                            // A parent's own member hides its inherited member
                            // with that name. Ambiguity is joined only between
                            // distinct parent branches, not between depths.
                            let parent_scope = &scopes[parent_index];
                            for member in &parent_scope.ty.members {
                                if let Member::Type(child) = member {
                                    let key = source_key(child, owner);
                                    let leaf = key.rsplit('.').next().unwrap().to_string();
                                    // An own declaration hides the farther
                                    // inherited member even if it is private.
                                    members.remove(&leaf);
                                    let private = child
                                        .modifiers
                                        .contains(&crate::java_ir::Modifier::Private);
                                    let visible = parent_scope.ty.kind
                                        == crate::java_ir::TypeKind::Interface
                                        || child.modifiers.iter().any(|modifier| {
                                            matches!(
                                                modifier,
                                                crate::java_ir::Modifier::Public
                                                    | crate::java_ir::Modifier::Protected
                                            )
                                        })
                                        || parent_scope.unit.package == scope.unit.package;
                                    if !private && visible {
                                        members.insert(leaf, Some(key));
                                    }
                                }
                            }
                        }
                        BoundType::Named {
                            owner: BoundOwner::Native(_),
                            ..
                        } => {
                            for leaf in ["OfPrimitive", "OfInt", "OfLong", "OfDouble"] {
                                members.insert(
                                    leaf.to_string(),
                                    Some(format!("java.util.Spliterator.{leaf}")),
                                );
                            }
                        }
                        BoundType::Named {
                            owner: BoundOwner::External(owner),
                            ..
                        } if owner == "java.lang.Object" => {}
                        _ => unknown = true,
                    }
                    for (name, selected) in members {
                        inherited
                            .entry(name)
                            .and_modify(|old| {
                                if old != &selected {
                                    *old = None;
                                }
                            })
                            .or_insert(selected);
                    }
                }
                let mut bounds = Vec::new();
                for (id, bound) in parameters.iter().cloned().zip(&scope.ty.type_param_bounds) {
                    if let Some(bound) = bound {
                        bounds.push((id, vec![bind(bound, &scope, &catalog.sources)?]));
                    }
                }
                catalog.declarations.insert(
                    scope.key.clone(),
                    BoundDeclaration {
                        parameters,
                        parents,
                    },
                );
                catalog
                    .inherited_scopes
                    .insert(scope.key.clone(), (inherited, unknown));
                catalog.bounds.extend(bounds);
                Ok(())
            })();
            states.insert(raw.key.clone(), if result.is_ok() { 2 } else { 3 });
            if let Err(error) = &result {
                errors.push((raw.key.clone(), error.clone()));
            }
            result
        }
        for index in 0..scopes.len() {
            let _ = resolve_scope(index, &scopes, &mut catalog, &mut states, &mut errors);
        }
        (catalog, errors)
    }
    /// Bind a producer's actual type WHILE its original unit is available.
    /// Record the returned tree in producer facts; do not call with a merged
    /// support program. The explicit owner is a canonical declaration key.
    /// A selected External owner is a name binding, not by itself a platform
    /// admission. Consumers admitting an imported platform External type must
    /// additionally know that no unknown ancestor can hide it with a member
    /// type. Keep this explicit instead of treating External as Native.
    pub(crate) fn original_member_type_scope_complete(
        &self, original_unit: &Program, owner: &str,
    ) -> bool {
        let mut scopes = Vec::new();
        for ty in &original_unit.types {
            inventory(ty, original_unit, original_unit.package.as_deref().unwrap_or(""),
                &[], &BTreeMap::new(), &mut scopes);
        }
        let mut selected = scopes.iter().filter(|scope| scope.key == owner);
        let Some(scope) = selected.next() else { return false; };
        if selected.next().is_some() { return false; }
        std::iter::once(owner).chain(scope.enclosing.iter().map(String::as_str))
            .all(|key| self.inherited_scopes.get(key).is_some_and(|(_, unknown)| !unknown))
    }

    pub(crate) fn bind_original_type(
        &self,
        original_unit: &Program,
        owner: &str,
        ty: &JavaType,
    ) -> Result<BoundType, BindError> {
        let mut scopes = Vec::new();
        for ty in &original_unit.types {
            inventory(
                ty,
                original_unit,
                original_unit.package.as_deref().unwrap_or(""),
                &[],
                &BTreeMap::new(),
                &mut scopes,
            );
        }
        let mut scope = scopes
            .into_iter()
            .find(|s| s.key == owner)
            .ok_or_else(|| BindError::MissingSourceOwner(owner.into()))?;
        let (members, unknown) = self
            .inherited_scopes
            .get(owner)
            .ok_or_else(|| BindError::MissingSourceOwner(owner.into()))?;
        scope.inherited_members = members.clone();
        scope.unknown_inherited_scope = *unknown;
        scope.header = false;
        for enclosing in &scope.enclosing {
            let inherited = self
                .inherited_scopes
                .get(enclosing)
                .ok_or_else(|| BindError::MissingSourceOwner(enclosing.clone()))?;
            scope
                .enclosing_inherited
                .insert(enclosing.clone(), inherited.clone());
        }
        bind(ty, &scope, &self.sources)
    }
    /// Method binders use the exact unchanged original declaration key.
    /// No erased parameter descriptor is recomputed on a normalized clone.
    pub(crate) fn bind_original_method_type(
        &mut self,
        original_unit: &Program,
        owner: &str,
        method: &crate::java_ir::MethodDecl,
        ty: &JavaType,
    ) -> Result<BoundType, BindError> {
        let mut scopes = Vec::new();
        for declaration in &original_unit.types {
            inventory(
                declaration,
                original_unit,
                original_unit.package.as_deref().unwrap_or(""),
                &[],
                &BTreeMap::new(),
                &mut scopes,
            );
        }
        let mut scope = scopes
            .into_iter()
            .find(|s| s.key == owner)
            .ok_or_else(|| BindError::MissingSourceOwner(owner.into()))?;
        let (members, unknown) = self
            .inherited_scopes
            .get(owner)
            .ok_or_else(|| BindError::MissingSourceOwner(owner.into()))?;
        scope.inherited_members = members.clone();
        scope.unknown_inherited_scope = *unknown;
        scope.header = false;
        for enclosing in &scope.enclosing {
            let inherited = self
                .inherited_scopes
                .get(enclosing)
                .ok_or_else(|| BindError::MissingSourceOwner(enclosing.clone()))?;
            scope
                .enclosing_inherited
                .insert(enclosing.clone(), inherited.clone());
        }
        let key = crate::java_signature::JavaCallableKey::source_method_in_program(
            original_unit,
            scope.ty,
            method,
        );
        let ids: Vec<_> = method
            .type_params
            .iter()
            .enumerate()
            .map(|(index, name)| {
                let id = BinderId {
                    owner: BinderOwner::Method(key.clone()),
                    index,
                };
                scope.binders.insert(name.clone(), id.clone());
                id
            })
            .collect();
        for (id, bound) in ids.into_iter().zip(&method.type_param_bounds) {
            if let Some(bound) = bound {
                self.bounds
                    .insert(id, vec![bind(bound, &scope, &self.sources)?]);
            }
        }
        bind(ty, &scope, &self.sources)
    }
    pub(crate) fn source_template(&self, owner: &str) -> Result<BoundType, BindError> {
        let declaration = self
            .declarations
            .get(owner)
            .ok_or_else(|| BindError::MissingSourceOwner(owner.into()))?;
        Ok(BoundType::Named {
            owner: BoundOwner::Source(owner.into()),
            args: declaration
                .parameters
                .iter()
                .cloned()
                .map(BoundType::Binder)
                .collect(),
        })
    }
    pub(crate) fn instantiated_native_parents(
        &self,
        actual: BoundType,
    ) -> Result<Vec<NativeParent>, BindError> {
        let mut out = Vec::new();
        let mut seen = HashSet::new();
        let mut pending = vec![(actual, Vec::<String>::new())];
        while let Some((current, path)) = pending.pop() {
            if let BoundType::Named {
                owner: BoundOwner::Source(owner),
                ..
            } = &current
                && path.contains(owner)
            {
                return Err(BindError::CyclicSourceHierarchy(owner.clone()));
            }
            if !seen.insert(current.clone()) {
                continue;
            }
            match current {
                BoundType::Named {
                    owner: BoundOwner::Source(owner),
                    args,
                } => {
                    if path.contains(&owner) {
                        return Err(BindError::CyclicSourceHierarchy(owner));
                    }
                    let decl = self
                        .declarations
                        .get(&owner)
                        .ok_or_else(|| BindError::MissingSourceOwner(owner.clone()))?;
                    if args.len() != decl.parameters.len() {
                        return Err(BindError::RawSourceNeedsErasure(owner));
                    }
                    let map = decl.parameters.iter().cloned().zip(args).collect();
                    let mut path = path;
                    path.push(owner);
                    pending.extend(
                        decl.parents
                            .iter()
                            .map(|p| (substitute(p, &map), path.clone())),
                    );
                }
                BoundType::Named {
                    owner: BoundOwner::Native(facet),
                    args,
                } => match facet {
                    NativeFacet::Object => {
                        let item = match args.as_slice() {
                            [] => BoundType::Named {
                                owner: BoundOwner::External("java.lang.Object".into()),
                                args: vec![],
                            },
                            [item] => item.clone(),
                            _ => return Err(BindError::InvalidNativeArity),
                        };
                        let parent = NativeParent {
                            facet,
                            item: Some(item),
                        };
                        if !out.contains(&parent) {
                            out.push(parent);
                        }
                    }
                    NativeFacet::OfPrimitive => {
                        let [item, _, _] = args.as_slice() else {
                            return Err(BindError::InvalidNativeArity);
                        };
                        pending.push((
                            BoundType::Named {
                                owner: BoundOwner::Native(NativeFacet::Object),
                                args: vec![item.clone()],
                            },
                            path,
                        ));
                    }
                    NativeFacet::Int | NativeFacet::Long | NativeFacet::Double => {
                        if !args.is_empty() {
                            return Err(BindError::InvalidNativeArity);
                        }
                        let parent = NativeParent { facet, item: None };
                        if !out.contains(&parent) {
                            out.push(parent);
                        }
                        let boxed = match facet {
                            NativeFacet::Int => "Integer",
                            NativeFacet::Long => "Long",
                            _ => "Double",
                        };
                        pending.push((
                            BoundType::Named {
                                owner: BoundOwner::Native(NativeFacet::Object),
                                args: vec![BoundType::Named {
                                    owner: BoundOwner::External(format!("java.lang.{boxed}")),
                                    args: vec![],
                                }],
                            },
                            path,
                        ));
                    }
                },
                BoundType::Binder(id) => pending.extend(
                    self.bounds
                        .get(&id)
                        .into_iter()
                        .flatten()
                        .map(|b| (b.clone(), path.clone())),
                ),
                BoundType::Intersection(ts) => {
                    pending.extend(ts.into_iter().map(|t| (t, path.clone())))
                }
                BoundType::Nullable(t) => pending.push((*t, path)),
                _ => {}
            }
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn parsed(source: &str) -> Program {
        crate::parser::parse_java_source(source).program
    }
    fn args(ty: &BoundType) -> &[BoundType] {
        match ty {
            BoundType::Named { args, .. } => args,
            _ => panic!("not named: {ty:?}"),
        }
    }
    #[test]
    fn native_ancestry_transitive_renamed_binders_preserve_nested_arguments() {
        let unit = parsed(
            "import java.util.Spliterator; import java.util.Map; abstract class Base<A,B> implements Spliterator<Map<B,A>> {} abstract class Mid<X,Y> extends Base<Y,X> {} abstract class Leaf<C,D> extends Mid<C,D> {}",
        );
        let h = BoundHierarchy::bind_original_units(&[&unit]).unwrap();
        let result = h
            .instantiated_native_parents(h.source_template("Leaf").unwrap())
            .unwrap();
        assert_eq!(result.len(), 1);
        let item = result[0].item.as_ref().unwrap();
        assert_eq!(
            args(item),
            &[
                BoundType::Binder(BinderId {
                    owner: BinderOwner::Type("Leaf".into()),
                    index: 0
                }),
                BoundType::Binder(BinderId {
                    owner: BinderOwner::Type("Leaf".into()),
                    index: 1
                }),
            ]
        );
    }
    #[test]
    fn native_ancestry_slot_export_requires_exact_binder_instantiation() {
        let id = BinderId {
            owner: BinderOwner::Type("Leaf".into()),
            index: 0,
        };
        let parent = NativeParent {
            facet: NativeFacet::Object,
            item: Some(BoundType::Binder(id.clone())),
        };
        assert!(matches!(
            native_parent_java_type(&parent, &HashMap::new()),
            Err(BindError::UnboundBinder(_))
        ));
        let map = [(id, JavaType::String)].into_iter().collect();
        assert_eq!(
            native_parent_java_type(&parent, &map).unwrap(),
            JavaType::Named {
                name: "java.util.Spliterator".into(),
                args: vec![JavaType::String]
            }
        );
    }
    #[test]
    fn native_ancestry_per_unit_imports_do_not_merge() {
        let native_unit = parsed(
            "import java.util.Spliterator; abstract class Native implements Spliterator<String> {}",
        );
        let foreign_unit = parsed(
            "import q.Spliterator; abstract class Foreign implements Spliterator<String> {}",
        );
        let h = BoundHierarchy::bind_original_units(&[&native_unit, &foreign_unit]).unwrap();
        assert_eq!(
            h.instantiated_native_parents(h.source_template("Native").unwrap())
                .unwrap()
                .len(),
            1
        );
        assert!(
            h.instantiated_native_parents(h.source_template("Foreign").unwrap())
                .unwrap()
                .is_empty()
        );
    }
    #[test]
    fn native_ancestry_qualified_platform_spelling_needs_prefix_authority() {
        let unit = parsed(
            "class Host { interface Spliterator<T> {} abstract static class Yes implements java.util.Spliterator<String> {} abstract static class No implements Spliterator<String> {} }",
        );
        let (h, errors) = BoundHierarchy::bind_original_units_partial(&[&unit]);
        assert!(errors.iter().any(|(owner, error)| owner == "Host.Yes"
            && matches!(error, BindError::UnresolvedQualifiedTypeScope(_))));
        assert!(
            h.instantiated_native_parents(h.source_template("Host.No").unwrap())
                .unwrap()
                .is_empty()
        );
        // The Java target is native when its prefix binding is established;
        // an absent parsed `java` type alone does not establish that fact.
        let imported = parsed(
            "import java.util.Spliterator; abstract class Native implements Spliterator<String> {}",
        );
        let h = BoundHierarchy::bind_original_units(&[&imported]).unwrap();
        assert_eq!(
            h.instantiated_native_parents(h.source_template("Native").unwrap())
                .unwrap()
                .len(),
            1
        );
    }
    #[test]
    fn native_ancestry_all_primitive_facets_include_boxed_object_parent() {
        let unit = parsed(
            "import java.util.Spliterator; abstract class I implements Spliterator.OfInt {} abstract class L implements Spliterator.OfLong {} abstract class D implements Spliterator.OfDouble {}",
        );
        let h = BoundHierarchy::bind_original_units(&[&unit]).unwrap();
        for (owner, facet, boxed) in [
            ("I", NativeFacet::Int, "Integer"),
            ("L", NativeFacet::Long, "Long"),
            ("D", NativeFacet::Double, "Double"),
        ] {
            let result = h
                .instantiated_native_parents(h.source_template(owner).unwrap())
                .unwrap();
            assert!(result.contains(&NativeParent { facet, item: None }));
            assert!(result.contains(&NativeParent {
                facet: NativeFacet::Object,
                item: Some(BoundType::Named {
                    owner: BoundOwner::External(format!("java.lang.{boxed}")),
                    args: vec![]
                })
            }));
        }
    }
    #[test]
    fn native_ancestry_binder_bounds_and_nested_outer_identity_remain_scoped() {
        let unit = parsed(
            "import java.util.Spliterator; abstract class Base<A> implements Spliterator<A> {} class Outer<T> { abstract class Inner<U> extends Base<T> {} } class Bound<V extends Spliterator<Long>> {} class Shadow<OfInt> {}",
        );
        let h = BoundHierarchy::bind_original_units(&[&unit]).unwrap();
        let result = h
            .instantiated_native_parents(h.source_template("Outer.Inner").unwrap())
            .unwrap();
        assert_eq!(
            result[0].item,
            Some(BoundType::Binder(BinderId {
                owner: BinderOwner::Type("Outer".into()),
                index: 0
            }))
        );
        let result = h
            .instantiated_native_parents(BoundType::Binder(BinderId {
                owner: BinderOwner::Type("Bound".into()),
                index: 0,
            }))
            .unwrap();
        assert_eq!(result.len(), 1);
        assert!(
            h.instantiated_native_parents(BoundType::Binder(BinderId {
                owner: BinderOwner::Type("Shadow".into()),
                index: 0
            }))
            .unwrap()
            .is_empty()
        );
    }
    #[test]
    fn native_ancestry_method_binder_shadow_uses_original_callable_key() {
        let unit = parsed(
            "import java.util.Spliterator; class Factory<T> { <T extends Spliterator<String>> T make(T value) { return value; } }",
        );
        let method = unit.types[0]
            .members
            .iter()
            .find_map(|m| match m {
                Member::Method(m) => Some(m),
                _ => None,
            })
            .unwrap();
        let original_key = crate::java_signature::JavaCallableKey::source_method_in_program(
            &unit,
            &unit.types[0],
            method,
        );
        let mut h = BoundHierarchy::bind_original_units(&[&unit]).unwrap();
        let actual = h
            .bind_original_method_type(
                &unit,
                "Factory",
                method,
                &JavaType::Named {
                    name: "T".into(),
                    args: vec![],
                },
            )
            .unwrap();
        assert_eq!(
            actual,
            BoundType::Binder(BinderId {
                owner: BinderOwner::Method(original_key.clone()),
                index: 0
            })
        );
        assert_eq!(h.instantiated_native_parents(actual).unwrap().len(), 1);
        assert_eq!(
            crate::java_signature::JavaCallableKey::source_method_in_program(
                &unit,
                &unit.types[0],
                method
            ),
            original_key
        );
    }
    #[test]
    fn native_ancestry_native_provider_with_source_state_parent_remains_admitted() {
        let unit = parsed(
            "import java.util.Spliterator; class State { long position; } abstract class Provider extends State implements Spliterator.OfInt {}",
        );
        let h = BoundHierarchy::bind_original_units(&[&unit]).unwrap();
        let result = h
            .instantiated_native_parents(h.source_template("Provider").unwrap())
            .unwrap();
        assert!(result.iter().any(|parent| parent.facet == NativeFacet::Int));
        let opaque = parsed(
            "import java.util.Spliterator; import q.State; abstract class Provider extends State implements Spliterator.OfInt {}",
        );
        // Its own inherited members are outside the declaration-header frame.
        let h = BoundHierarchy::bind_original_units(&[&opaque]).unwrap();
        assert!(
            h.instantiated_native_parents(h.source_template("Provider").unwrap())
                .unwrap()
                .iter()
                .any(|parent| parent.facet == NativeFacet::Int)
        );
        let enclosing = parsed(
            "import java.util.Spliterator; import q.State; class Outer extends State { abstract static class Provider implements Spliterator.OfInt {} }",
        );
        assert!(matches!(
            BoundHierarchy::bind_original_units(&[&enclosing]),
            Err(BindError::UnresolvedInheritedMemberScope(_))
        ));
    }
    #[test]
    fn native_ancestry_own_inherited_member_is_not_in_header_scope() {
        let unit = parsed(
            "import java.util.Spliterator; class Parent { interface Spliterator<T> {} } abstract class Child extends Parent implements Spliterator<String> {}",
        );
        let h = BoundHierarchy::bind_original_units(&[&unit]).unwrap();
        assert_eq!(
            h.instantiated_native_parents(h.source_template("Child").unwrap())
                .unwrap()
                .len(),
            1
        );
    }

    #[test]
    fn native_ancestry_partial_failures_keep_independent_owners() {
        let good = parsed(
            "import java.util.Spliterator; abstract class Good implements Spliterator<String> {}",
        );
        let bad = parsed(
            "import java.util.*; abstract class Bad implements Spliterator<String> {} abstract class Child extends Bad {}",
        );
        let (h, errors) = BoundHierarchy::bind_original_units_partial(&[&good, &bad]);
        assert!(errors.iter().any(|(owner, _)| owner == "Bad"));
        assert_eq!(
            h.instantiated_native_parents(h.source_template("Good").unwrap())
                .unwrap()
                .len(),
            1
        );
        assert!(h.source_template("Child").is_err());
    }

    #[test]
    fn native_ancestry_cycle_is_rejected_before_global_deduplication() {
        let unit = parsed("abstract class A extends B {} abstract class B extends A {}");
        assert!(matches!(
            BoundHierarchy::bind_original_units(&[&unit]),
            Err(BindError::CyclicSourceHierarchy(_))
        ));
    }
}

/// Only cross back to ordinary JavaType with the exact caller-scope binder
/// instantiations. Dropping BinderId to the string `T` would undo this helper.
pub(crate) fn native_parent_java_type(
    parent: &NativeParent,
    bindings: &HashMap<BinderId, JavaType>,
) -> Result<JavaType, BindError> {
    fn name(facet: NativeFacet) -> &'static str {
        match facet {
            NativeFacet::Object => "java.util.Spliterator",
            NativeFacet::OfPrimitive => "java.util.Spliterator.OfPrimitive",
            NativeFacet::Int => "java.util.Spliterator.OfInt",
            NativeFacet::Long => "java.util.Spliterator.OfLong",
            NativeFacet::Double => "java.util.Spliterator.OfDouble",
        }
    }
    fn lower(
        ty: &BoundType,
        bindings: &HashMap<BinderId, JavaType>,
    ) -> Result<JavaType, BindError> {
        Ok(match ty {
            BoundType::Binder(id) => {
                return bindings
                    .get(id)
                    .cloned()
                    .ok_or_else(|| BindError::UnboundBinder(id.clone()));
            }
            BoundType::Named {
                owner: BoundOwner::External(name),
                ..
            } if !name.contains('.') => {
                return Err(BindError::UnresolvedExternalTypeBinding(name.clone()));
            }
            BoundType::Named { owner, args } => JavaType::Named {
                name: match owner {
                    BoundOwner::Source(n) | BoundOwner::External(n) => n.clone(),
                    BoundOwner::Native(f) => name(*f).into(),
                },
                args: args
                    .iter()
                    .map(|a| lower(a, bindings))
                    .collect::<Result<_, _>>()?,
            },
            BoundType::Array(t) => JavaType::Array(Box::new(lower(t, bindings)?)),
            BoundType::Nullable(t) => crate::types::nullable_java_type(lower(t, bindings)?),
            BoundType::Intersection(ts) => JavaType::Intersection(
                ts.iter()
                    .map(|t| lower(t, bindings))
                    .collect::<Result<_, _>>()?,
            ),
            BoundType::Wildcard { is_super, bound } => JavaType::Wildcard(
                bound
                    .as_ref()
                    .map(|t| {
                        lower(t, bindings).map(|t| {
                            if *is_super {
                                WildcardBound::Super(Box::new(t))
                            } else {
                                WildcardBound::Extends(Box::new(t))
                            }
                        })
                    })
                    .transpose()?,
            ),
            BoundType::UnresolvedAtom(t) => {
                return Err(BindError::UnresolvedScalarSpelling(t.clone()));
            }
            BoundType::Atom(t) => t.clone(),
        })
    }
    Ok(JavaType::Named {
        name: name(parent.facet).into(),
        args: parent
            .item
            .as_ref()
            .map(|item| lower(item, bindings))
            .transpose()?
            .into_iter()
            .collect(),
    })
}

#[cfg(test)]
mod native_ancestry_independent_prefix_tests {
    use super::*;
    fn parsed(source: &str) -> Program {
        crate::parser::parse_java_source(source).program
    }
    #[test]
    fn native_ancestry_qualified_java_head_obeys_imported_source_type() {
        let provider = parsed(
            "package q; public class java { public static class util { public interface Spliterator<T> {} } }",
        );
        let user = parsed("import q.java; class C implements java.util.Spliterator<String> {}");
        let h = BoundHierarchy::bind_original_units(&[&provider, &user]).unwrap();
        assert!(
            h.instantiated_native_parents(h.source_template("C").unwrap())
                .unwrap()
                .is_empty()
        );
    }
    #[test]
    fn native_ancestry_unknown_static_member_import_does_not_guess_wildcard_native() {
        // q.Outer is provided on the JVM classpath, not parsed in this context.
        let user = parsed(
            "import static q.Outer.Spliterator; import java.util.*; class StaticImported implements Spliterator<String> {}",
        );
        let h = BoundHierarchy::bind_original_units(&[&user]).unwrap();
        assert!(
            h.instantiated_native_parents(h.source_template("StaticImported").unwrap())
                .unwrap()
                .is_empty()
        );
    }
    #[test]
    fn native_ancestry_unknown_qualified_prefix_stays_pending() {
        let user = parsed(
            "class Host { interface Spliterator<T> {} abstract static class Native implements java.util.Spliterator<String> {} }",
        );
        let (_, errors) = BoundHierarchy::bind_original_units_partial(&[&user]);
        assert!(errors.iter().any(|(owner, error)| owner == "Host.Native"
            && matches!(error, BindError::UnresolvedQualifiedTypeScope(_))));
    }
    #[test]
    fn native_ancestry_qualified_java_head_obeys_same_package_source_type() {
        let user = parsed(
            "package q; class java { static class util { interface Spliterator<T> {} } } class C implements java.util.Spliterator<String> {}",
        );
        let h = BoundHierarchy::bind_original_units(&[&user]).unwrap();
        assert!(
            h.instantiated_native_parents(h.source_template("q.C").unwrap())
                .unwrap()
                .is_empty()
        );
    }
}

#[cfg(test)]
mod native_ancestry_unknown_package_tests {
    use super::*;
    #[test]
    fn native_ancestry_unknown_same_package_type_keeps_native_wildcard_pending() {
        // JVM classpath may contain q.Spliterator; it is intentionally absent
        // from parsed units. Both legal source variants must avoid a native guess.
        let user = crate::parser::parse_java_source(
            "package q; import java.util.*; class SamePackage implements Spliterator<String> {}",
        )
        .program;
        assert!(matches!(
            BoundHierarchy::bind_original_units(&[&user]),
            Err(BindError::UnresolvedOnDemandTypeScope(_))
        ));
    }
}

#[cfg(test)]
mod declaration_header_body_scope_contract_tests {
    use super::*;
    fn declaration<'a>(types: &'a [TypeDecl], parent: &str, target: &str) -> Option<&'a TypeDecl> {
        for ty in types {
            let key = source_key(ty, parent);
            if key == target {
                return Some(ty);
            }
            for member in &ty.members {
                if let Member::Type(nested) = member {
                    if let Some(found) = declaration(std::slice::from_ref(nested), &key, target) {
                        return Some(found);
                    }
                }
            }
        }
        None
    }
    fn check(source: &str, target: &str, native_header: bool, body_owner: &str) {
        let parsed = crate::parser::parse_java_source(source);
        assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
        let unit = parsed.program;
        let (hierarchy, errors) = BoundHierarchy::bind_original_units_partial(&[&unit]);
        assert!(
            errors.is_empty(),
            "valid javap-proven scope fixture: {errors:?}"
        );
        let parents = hierarchy
            .instantiated_native_parents(hierarchy.source_template(target).unwrap())
            .unwrap();
        if native_header {
            assert_eq!(
                parents.len(),
                1,
                "header must bind explicit native import: {parents:?}"
            );
            assert_eq!(parents[0].facet, NativeFacet::Object);
        } else {
            assert!(
                parents.is_empty(),
                "enclosing member owns header type: {parents:?}"
            );
        }
        let ty = declaration(&unit.types, unit.package.as_deref().unwrap_or(""), target).unwrap();
        let field = ty
            .members
            .iter()
            .find_map(|m| match m {
                Member::Field(f) if f.name == "body" => Some(f),
                _ => None,
            })
            .unwrap();
        let actual = hierarchy
            .bind_original_type(&unit, target, &field.ty)
            .unwrap();
        assert!(
            matches!(&actual,BoundType::Named{owner:BoundOwner::Source(owner),..} if owner==body_owner),
            "body uses nearest own/inherited member: {actual:?}"
        );
    }
    #[test]
    fn native_ancestry_scope_class_own_member_header_vs_body() {
        check(
            "import java.util.Spliterator; abstract class OwnClass implements Spliterator<String> { interface Spliterator<T> {} Spliterator<String> body; }",
            "OwnClass",
            true,
            "OwnClass.Spliterator",
        );
    }
    #[test]
    fn native_ancestry_scope_class_own_inherited_header_vs_body() {
        check(
            "import java.util.Spliterator; class ClassParent { interface Spliterator<T> {} } abstract class InheritedClass extends ClassParent implements Spliterator<String> { Spliterator<String> body; }",
            "InheritedClass",
            true,
            "ClassParent.Spliterator",
        );
    }
    #[test]
    fn native_ancestry_scope_class_enclosing_own_header_and_body() {
        check(
            "import java.util.Spliterator; class ClassOuter { interface Spliterator<T> {} abstract static class Nested implements Spliterator<String> { Spliterator<String> body; } }",
            "ClassOuter.Nested",
            false,
            "ClassOuter.Spliterator",
        );
    }
    #[test]
    fn native_ancestry_scope_class_enclosing_inherited_header_and_body() {
        check(
            "import java.util.Spliterator; class OuterParent { interface Spliterator<T> {} } class ClassInheritedOuter extends OuterParent { abstract static class Nested implements Spliterator<String> { Spliterator<String> body; } }",
            "ClassInheritedOuter.Nested",
            false,
            "OuterParent.Spliterator",
        );
    }
    #[test]
    fn native_ancestry_scope_interface_own_member_header_vs_body() {
        check(
            "import java.util.Spliterator; interface OwnInterface extends Spliterator<String> { interface Spliterator<T> {} Spliterator<String> body=null; }",
            "OwnInterface",
            true,
            "OwnInterface.Spliterator",
        );
    }
    #[test]
    fn native_ancestry_scope_interface_own_inherited_header_vs_body() {
        check(
            "import java.util.Spliterator; interface InterfaceParent { interface Spliterator<T> {} } interface InheritedInterface extends InterfaceParent,Spliterator<String> { Spliterator<String> body=null; }",
            "InheritedInterface",
            true,
            "InterfaceParent.Spliterator",
        );
    }
    #[test]
    fn native_ancestry_scope_interface_enclosing_own_header_and_body() {
        check(
            "import java.util.Spliterator; interface InterfaceOuter { interface Spliterator<T> {} interface Nested extends Spliterator<String> { Spliterator<String> body=null; } }",
            "InterfaceOuter.Nested",
            false,
            "InterfaceOuter.Spliterator",
        );
    }
    #[test]
    fn native_ancestry_scope_interface_enclosing_inherited_header_and_body() {
        check(
            "import java.util.Spliterator; interface InterfaceOuterParent { interface Spliterator<T> {} } interface InterfaceInheritedOuter extends InterfaceOuterParent { interface Nested extends Spliterator<String> { Spliterator<String> body=null; } }",
            "InterfaceInheritedOuter.Nested",
            false,
            "InterfaceOuterParent.Spliterator",
        );
    }
    #[test]
    fn native_ancestry_scope_enclosing_header_priority_differs_from_body_parent() {
        check(
            "import java.util.Spliterator; class OwnParent { interface Spliterator<T> {} } class PrecedenceOuter { interface Spliterator<T> {} abstract static class Nested extends OwnParent implements Spliterator<String> { Spliterator<String> body; } }",
            "PrecedenceOuter.Nested",
            false,
            "OwnParent.Spliterator",
        );
    }
}

#[cfg(test)]
mod native_ancestry_external_binding_tests {
    use super::*;
    #[test]
    fn native_ancestry_qualified_item_without_prefix_authority_is_pending() {
        let program = crate::parser::parse_java_source("package p; import java.util.Spliterator; abstract class Source implements Spliterator<java.lang.String> {}").program;
        let h = BoundHierarchy::bind_original_units(&[&program]).unwrap();
        let parents = h
            .instantiated_native_parents(h.source_template("p.Source").unwrap())
            .unwrap();
        assert!(matches!(
            native_parent_java_type(&parents[0], &HashMap::new()),
            Err(BindError::UnresolvedScalarSpelling(JavaType::String))
        ));
        // An unrelated single String import cannot restore the spelling that
        // the parser discarded from the explicit qualified argument.
        let imported = crate::parser::parse_java_source("package p; import java.util.Spliterator; import java.lang.String; abstract class Source implements Spliterator<java.lang.String> {}").program;
        let h = BoundHierarchy::bind_original_units(&[&imported]).unwrap();
        let parents = h
            .instantiated_native_parents(h.source_template("p.Source").unwrap())
            .unwrap();
        assert!(matches!(
            native_parent_java_type(&parents[0], &HashMap::new()),
            Err(BindError::UnresolvedScalarSpelling(JavaType::String))
        ));
    }
    #[test]
    fn native_ancestry_unknown_enclosing_object_parent_does_not_prove_jdk_root() {
        let program = crate::parser::parse_java_source("package p; import java.util.Spliterator; class Host extends Object { abstract static class Source implements Spliterator<String> {} }").program;
        let (_, errors) = BoundHierarchy::bind_original_units_partial(&[&program]);
        assert!(errors.iter().any(|(owner, error)| owner == "p.Host.Source"
            && matches!(error, BindError::UnresolvedInheritedMemberScope(_))));
    }
}

#[cfg(test)]
mod inherited_member_access_contract_tests {
    use super::*;
    fn check(sources: &[&str], target: &str, native: bool) {
        let units = sources
            .iter()
            .map(|source| crate::parser::parse_java_source(source))
            .collect::<Vec<_>>();
        assert!(units.iter().all(|unit| !unit.diagnostics.has_errors()));
        let refs = units.iter().map(|unit| &unit.program).collect::<Vec<_>>();
        let (hierarchy, errors) = BoundHierarchy::bind_original_units_partial(&refs);
        assert!(errors.is_empty(), "javap-proven valid source: {errors:?}");
        let parents = hierarchy
            .instantiated_native_parents(hierarchy.source_template(target).unwrap())
            .unwrap();
        assert_eq!(
            parents
                .iter()
                .any(|parent| parent.facet == NativeFacet::Object),
            native,
            "target={target}, parents={parents:?}"
        );
    }
    #[test]
    fn native_ancestry_access_private_parent_member_is_not_inherited() {
        check(
            &[
                "package q; public class Base {}",
                "import java.util.Spliterator; import q.Base; class PrivateParent { private abstract static class Base implements Spliterator<String> {} } class PrivateHost extends PrivateParent { abstract static class Nested extends Base {} }",
            ],
            "PrivateHost.Nested",
            false,
        );
    }
    #[test]
    fn native_ancestry_access_private_hider_does_not_reveal_public_grand_member() {
        check(
            &[
                "package q; public class Base {}",
                "import java.util.Spliterator; import q.Base; class PublicGrand { public abstract static class Base implements Spliterator<String> {} } class HidingParent extends PublicGrand { private static class Base {} } class PrivateHidingHost extends HidingParent { abstract static class Nested extends Base {} }",
            ],
            "PrivateHidingHost.Nested",
            false,
        );
    }
    #[test]
    fn native_ancestry_access_package_hider_does_not_reveal_public_grand_member() {
        check(
            &[
                "package q; public class Base {}",
                "package p; import java.util.Spliterator; public class PublicGrand { public abstract static class Base implements Spliterator<String> {} }",
                "package p; public class PackageParent extends PublicGrand { static class Base {} }",
                "package q; import p.PackageParent; import q.Base; class PackageHost extends PackageParent { abstract static class Nested extends Base {} }",
            ],
            "q.PackageHost.Nested",
            false,
        );
    }
    #[test]
    fn native_ancestry_access_private_lexical_enclosing_member_remains_visible() {
        check(
            &[
                "import java.util.Spliterator; class PrivateLexicalHost { private abstract static class Base implements Spliterator<String> {} abstract static class Nested extends Base {} }",
            ],
            "PrivateLexicalHost.Nested",
            true,
        );
    }
    #[test]
    fn native_ancestry_access_interface_member_is_implicitly_public() {
        check(
            &[
                "import java.util.Spliterator; interface PublicIface { abstract class Base implements Spliterator<String> {} } class ImplicitPublicHost implements PublicIface { abstract static class Nested extends Base {} }",
            ],
            "ImplicitPublicHost.Nested",
            true,
        );
    }
}

#[cfg(test)]
mod native_ancestry_item_binding_tests {
    use super::*;
    #[test]
    fn native_ancestry_scalar_alias_needs_original_spelling_evidence() {
        let unit = crate::parser::parse_java_source("import java.util.Spliterator; abstract class Source<String> implements Spliterator<String> {}").program;
        let h = BoundHierarchy::bind_original_units(&[&unit]).unwrap();
        let parents = h
            .instantiated_native_parents(h.source_template("Source").unwrap())
            .unwrap();
        assert_eq!(
            parents[0].item,
            Some(BoundType::UnresolvedAtom(JavaType::String))
        );
        assert!(matches!(
            native_parent_java_type(&parents[0], &HashMap::new()),
            Err(BindError::UnresolvedScalarSpelling(JavaType::String))
        ));
    }
    #[test]
    fn native_ancestry_slot_export_declines_unbound_external_spelling() {
        let unit = crate::parser::parse_java_source("import java.util.Spliterator; abstract class Source implements Spliterator<ExternalItem> {}").program;
        let h = BoundHierarchy::bind_original_units(&[&unit]).unwrap();
        let parents = h
            .instantiated_native_parents(h.source_template("Source").unwrap())
            .unwrap();
        assert!(matches!(
            native_parent_java_type(&parents[0], &HashMap::new()),
            Err(BindError::UnresolvedExternalTypeBinding(_))
        ));
    }
}
