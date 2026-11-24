//! Original-unit hierarchy binding; never rebuild from merged imports.
//! Bound trees are copies: original MethodDecl/JavaCallableKey values are untouched.
use crate::java_ir::{JavaType, Member, Program, TypeDecl, WildcardBound};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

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
    original:TypeDecl, package:Option<String>, imports:Vec<crate::java_ir::ImportDecl>,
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
/// Canonical NAME spelling of an already selected facet. Calling this does
/// not select that facet or grant native layout/backend permission.
fn native_facet_name(facet: NativeFacet) -> &'static str {
    match facet {
        NativeFacet::Object => "java.util.Spliterator",
        NativeFacet::OfPrimitive => "java.util.Spliterator.OfPrimitive",
        NativeFacet::Int => "java.util.Spliterator.OfInt",
        NativeFacet::Long => "java.util.Spliterator.OfLong",
        NativeFacet::Double => "java.util.Spliterator.OfDouble",
    }
}
/// The Native enum also occurs after constructed lexical-name classification.
/// Publish NAME only when this exact original single import selected the head.
fn original_imported_native_name(written: &str, scope: &DeclarationScope<'_>, facet: NativeFacet) -> Option<&'static str> {
    if original_visible_scope_unknown(scope) { return None; }
    let (head, tail) = written.split_once('.').unwrap_or((written, ""));
    let imports = scope.unit.imports.iter()
        .filter(|import| !import.is_wildcard && import.path.rsplit('.').next() == Some(head))
        .map(|import| (import.path.as_str(), import.is_static)).collect::<BTreeSet<_>>();
    if imports.len() != 1 { return None; }
    let (path, is_static) = imports.into_iter().next()?;
    if is_static { return None; }
    let selected = if tail.is_empty() { path.to_string() } else { format!("{path}.{tail}") };
    let canonical = native_facet_name(facet);
    (selected == canonical).then_some(canonical)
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
    select_owner_with_on_demand(written, scope, sources, true)
}
// NAME-only lookup reuses the exact strong-precedence prefix; semantic bound
// selection always retains its existing on-demand behavior through select_owner.
fn select_owner_with_on_demand(
    written: &str,
    scope: &DeclarationScope<'_>,
    sources: &HashSet<String>,
    include_on_demand: bool,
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
    if !include_on_demand {
        return if written.contains('.') {
            Err(BindError::UnresolvedQualifiedTypeScope(written.into()))
        }else{Ok(BoundOwner::External(written.into()))};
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
/// An owned observation resolves only the parent root name. Arguments keep
/// the old AST/BinderId/variance binding path and all transitive closure checks.
fn bind_parent_owner(ty:&JavaType,scope:&DeclarationScope<'_>,sources:&HashSet<String>,position:usize,
    owner_scope:Option<&crate::original_java_authority::PreparedOriginalHierarchyOwners>,used_owned:&mut bool)->Result<BoundType,BindError>{
    use crate::original_java_authority::{OriginalHierarchyRelation as R,OriginalHierarchySelectedOwner as O};
    let JavaType::Named{name,args}=ty else{return bind(ty,scope,sources);};
    if args.is_empty()&&scope.binders.contains_key(name){return bind(ty,scope,sources);}
    let owner=match select_owner(name,scope,sources){
        Ok(owner)=>owner,
        Err(original)=>{
            let(relation,ordinal)=if scope.ty.kind==crate::java_ir::TypeKind::Interface{(R::Extends,position)}
                else if scope.ty.extends.is_some()&&position==0{(R::Extends,0)}
                else{(R::Implements,position-usize::from(scope.ty.extends.is_some()))};
            let Some(selected)=owner_scope.and_then(|context|context.selected_owner(scope.unit,scope.ty,relation,ordinal,ty))else{return Err(original);};
            *used_owned=true;
            match selected{
                O::Source{canonical,..}if sources.contains(canonical)=>BoundOwner::Source(canonical.clone()),
                O::Class{canonical,module,..}if !sources.contains(canonical)=>{
                    if let Some(facet)=native(canonical){if module!="java.base"{return Err(original);}BoundOwner::Native(facet)}
                    else if canonical=="java.lang.Object"&&module=="java.base"{BoundOwner::External(canonical.clone())}
                    else{return Err(original);}
                },
                _=>return Err(original),
            }
        },
    };
    Ok(BoundType::Named{owner,args:args.iter().map(|argument|bind(argument,scope,sources)).collect::<Result<Vec<_>,_>>()?})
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
        Self::bind_original_units_partial_with_owner_scope(units,None)
    }
    pub(crate) fn bind_original_units_partial_with_owner_scope(
        units:&[&Program],owner_scope:Option<&crate::original_java_authority::PreparedOriginalHierarchyOwners>,
    )->(Self,Vec<(String,BindError)>){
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
            owner_scope:Option<&crate::original_java_authority::PreparedOriginalHierarchyOwners>,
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
                    resolve_scope(enclosing, scopes, catalog, states, errors,owner_scope)?;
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
                let mut used_owned_owner=false;
                let parents = scope
                    .ty
                    .extends
                    .iter()
                    .chain(&scope.ty.implements)
                    .enumerate().map(|(position,edge)| {
                        bind_parent_owner(&crate::parser::parse_hierarchy_type(edge),&scope,&catalog.sources,position,owner_scope,&mut used_owned_owner)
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
                            resolve_scope(parent_index, scopes, catalog, states, errors,owner_scope)?;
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
                // A new owner selection closes only a name, never an unknown
                // transitive hierarchy. Existing strong legacy routes retain
                // their behavior; newly repaired parents require closure.
                if used_owned_owner&&(unknown||scope.enclosing_inherited.values().any(|(_,unknown)|*unknown)){return Err(BindError::UnresolvedInheritedMemberScope(scope.key.clone()));}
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
                        original:scope.ty.clone(),package:scope.unit.package.clone(),imports:scope.unit.imports.clone(),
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
            let _ = resolve_scope(index, &scopes, &mut catalog, &mut states, &mut errors,owner_scope);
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

    /// Return only this exact written parent slot from the already closed
    /// declaration. It cannot lend a parent owner receipt to a formal/body use.
    pub(crate) fn original_parent_binding(&self,unit:&Program,owner:&str,position:usize)->Result<BoundType,BindError>{
        let mut scopes=Vec::new();for ty in &unit.types{inventory(ty,unit,unit.package.as_deref().unwrap_or(""),&[],&BTreeMap::new(),&mut scopes);}
        let mut selected=scopes.iter().filter(|scope|scope.key==owner);let scope=selected.next().ok_or_else(||BindError::MissingSourceOwner(owner.into()))?;
        let declaration=self.declarations.get(owner).ok_or_else(||BindError::MissingSourceOwner(owner.into()))?;
        if selected.next().is_some()||scope.ty!=&declaration.original||unit.package!=declaration.package||unit.imports!=declaration.imports{
            return Err(BindError::MissingSourceOwner(owner.into()));
        }
        declaration.parents.get(position).cloned().ok_or_else(||BindError::MissingSourceOwner(owner.into()))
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
    fn name(facet: NativeFacet) -> &'static str { native_facet_name(facet) }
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
        for source in [
            "package p; import java.util.Spliterator; abstract class Source implements Spliterator<java.lang.String> {}",
            "package p; import java.util.Spliterator; import java.lang.String; abstract class Source implements Spliterator<java.lang.String> {}",
        ] {
            let program=crate::parser::parse_java_source(source).program;
            let JavaType::Named{args,..}=crate::parser::parse_hierarchy_type(&program.types[0].implements[0]) else{panic!()};
            assert_eq!(args,vec![JavaType::Named{name:"java.lang.String".into(),args:vec![]}],"original qualified spelling is retained");
            let (_,errors)=BoundHierarchy::bind_original_units_partial(&[&program]);
            assert!(errors.iter().any(|(owner,error)|owner=="p.Source"&&matches!(error,BindError::UnresolvedQualifiedTypeScope(name)if name=="java.lang.String")),"{errors:?}");
            // Preserving syntax is not a semantic package-prefix certificate;
            // even a single String import does not prove the head `java`.
        }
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

#[path = "jdk_member_type_names.rs"]
mod jdk_member_type_names;
#[path = "jdk_package_type_names.rs"]
mod jdk_package_type_names;

/// Positive public JDK declaration spelling from the owned package inventory.
/// `None` conveys no absence or ownership authority: consumers must retain
/// their current source, binder, backend, and operation-specific admission.
/// The private catalogue and its negative results remain private to this module.
pub(crate) fn positive_public_jdk_type_name(
    package: &str,
    simple: &str,
) -> Option<&'static str> {
    match jdk_package_type_names::public_top_level_name(package, simple) {
        Some(jdk_package_type_names::PackageTypeName::Present(name)) => Some(name),
        _ => None,
    }
}


/// A TYPE-name result only. It cannot be converted into NativeParent,
/// BoundType, a storage domain or an owning-header/copy capability.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum OriginalTypeNameBinding {
    Source(String),
    External(String),
    Binder(OriginalTypeParameterName),
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct OriginalTypeParameterName {
    declaration: crate::original_java_authority::OriginalDeclarationId,
    index: usize,
    java_name: String,
}
impl OriginalTypeParameterName {
    pub(crate) fn java_name(&self) -> &str { &self.java_name }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum OriginalTypeNameRole { Header, Body }
#[derive(Clone, Debug)]
struct OriginalNameParent {
    // Kept verbatim: ignoring arguments for name visibility does not erase
    // their future owner/substitution/layout obligations.
    _original_header: String,
    _selected_owner: String,
}
#[derive(Clone, Debug, Default)]
struct OriginalNameFrame {
    inherited: BTreeMap<String, Option<String>>,
    inherited_candidates: BTreeMap<String, BTreeSet<String>>,
    unknown: bool,
    _parents: Vec<OriginalNameParent>,
}
/// Borrows an exact immutable ORIGINAL-unit census. This separate namespace
/// context never constructs semantic BoundDeclarations or bound type trees.
/// Generic arguments and bounds remain in the borrowed declarations verbatim;
/// only selected parent TYPE owners/member-name visibility are examined here.
#[derive(Clone)]
struct OriginalPackageSource {
    canonical: String,
    package: String,
    public: bool,
}
/// A closed source NAME census is not the owned TYPE-selection receipt used
/// by original String/platform interpretation. Keep the consumer explicit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum OriginalNameScopePurpose {
    OwnedNameOnly,
    TypeSelection,
}
pub(crate) struct OriginalTypeNameScopes<'a> {
    scopes: Vec<DeclarationScope<'a>>,
    sources: HashSet<String>,
    package_types: BTreeMap<String, OriginalPackageSource>,
    frames: BTreeMap<String, OriginalNameFrame>,
    has_owned_header_transport: bool,
    purpose: OriginalNameScopePurpose,
}
impl<'a> OriginalTypeNameScopes<'a> {
    pub(crate) fn from_original_units(units: &[&'a Program]) -> Result<Self, BindError> {
        Self::from_original_units_for_purpose(units, None, OriginalNameScopePurpose::OwnedNameOnly)
    }
    /// TYPE-selection consumes owned qualified-header transport when supplied;
    /// absence never falls back to the independent NAME-only census recipe.
    pub(crate) fn from_original_units_with_type_census(
        units: &[&'a Program],
        census: Option<&crate::original_java_authority::OriginalTypeSelectionCensus<'_>>,
    ) -> Result<Self, BindError> {
        Self::from_original_units_for_purpose(units, census, OriginalNameScopePurpose::TypeSelection)
    }
    fn from_original_units_for_purpose(
        units: &[&'a Program],
        census: Option<&crate::original_java_authority::OriginalTypeSelectionCensus<'_>>,
        purpose: OriginalNameScopePurpose,
    ) -> Result<Self, BindError> {
        let mut scopes=Vec::new();
        for unit in units {
            if let Some(first)=unit.types.first() {
                let source=first.source_names.as_ref().and_then(|names|names.original_declaration.as_ref())
                    .ok_or_else(||BindError::MissingSourceOwner(first.name.clone()))?.original_source_arc();
                let parsed=crate::parser::parse_java_source(&source);
                if parsed.diagnostics.has_errors() || parsed.program != **unit {
                    return Err(BindError::MissingSourceOwner("non-original TYPE namespace census".into()));
                }
            }
            for ty in &unit.types { inventory(ty,unit,unit.package.as_deref().unwrap_or(""),&[],&BTreeMap::new(),&mut scopes); }
        }
        let mut sources=HashSet::new();
        for scope in &scopes { if !sources.insert(scope.key.clone()) {return Err(BindError::AmbiguousOwner(scope.key.clone()));} }
        let mut package_types=BTreeMap::new();
        for scope in &scopes {
            if !scope.enclosing.is_empty(){continue;}
            let Some(package)=scope.unit.package.as_deref().filter(|package|!package.is_empty())else{continue};
            let names=scope.ty.source_names.as_ref().ok_or_else(||BindError::MissingSourceOwner(scope.key.clone()))?;
            // Package imports select true binary top-level names, never a
            // nested unnamed source's canonical dots.
            let entry=OriginalPackageSource{canonical:scope.key.clone(),package:package.into(),public:scope.ty.modifiers.contains(&crate::java_ir::Modifier::Public)};
            if package_types.insert(names.binary.clone(),entry).is_some(){return Err(BindError::AmbiguousOwner(names.binary.clone()));}
        }
        // The prepared transport owns no new observations. Preparation checks
        // all raw units/roles/original declarations/headers, not just this edge.
        let owned_headers = match census {
            Some(census) => {
                let originals = units.iter().map(|unit| (**unit).clone()).collect::<Vec<_>>();
                Some(census.hierarchy_owners().prepare_captured_units(&originals)
                    .ok_or_else(|| BindError::MissingSourceOwner(
                        "owned raw TYPE hierarchy census mismatch".into()))?)
            }
            None => None,
        };
        let mut context=Self {scopes,sources,package_types,frames:BTreeMap::new(),has_owned_header_transport:owned_headers.is_some(),purpose};
        let mut states=HashMap::new();
        for index in 0..context.scopes.len() { context.resolve_names(index,&mut states,owned_headers.as_ref()); }
        Ok(context)
    }
    fn visible_package_sources(&self,scope:&DeclarationScope<'_>)->std::borrow::Cow<'_,HashSet<String>> {
        if scope.unit.package.as_deref().is_none_or(str::is_empty){return std::borrow::Cow::Borrowed(&self.sources);}
        // Types in the unnamed package cannot be named/imported from a named
        // package. Their canonical dots are not external package authority.
        std::borrow::Cow::Owned(self.scopes.iter().filter(|candidate|candidate.unit.package.as_deref().is_some_and(|package|!package.is_empty())).map(|candidate|candidate.key.clone()).collect())
    }
    fn resolve_names(&mut self,index:usize,states:&mut HashMap<String,u8>,
        owned_headers:Option<&crate::original_java_authority::PreparedOriginalHierarchyOwners>) {
        let raw=self.scopes[index].clone();
        match states.get(&raw.key) {Some(2)=>return,Some(1)|Some(3)=>{self.frames.entry(raw.key).or_default().unknown=true;return},_=>{}}
        states.insert(raw.key.clone(),1);
        let mut scope=raw.clone();
        let mut frame=OriginalNameFrame::default();
        for owner in &scope.enclosing {
            let Some(enclosing)=self.scopes.iter().position(|s|&s.key==owner) else {frame.unknown=true;continue};
            self.resolve_names(enclosing,states,owned_headers);
            let inherited=self.frames.get(owner).cloned().unwrap_or_else(||OriginalNameFrame{unknown:true,..Default::default()});
            scope.enclosing_inherited.insert(owner.clone(),(inherited.inherited,inherited.unknown));
        }
        // Header lookup excludes the declaration's own future inherited frame.
        scope.header=true;
        for (position,edge) in raw.ty.extends.iter().chain(&raw.ty.implements).enumerate() {
            let Some(written)=original_parent_owner_path(edge) else {frame.unknown=true;continue};
            let selected=match self.lexical_name(&scope,&written) {
                Ok(Some(OriginalTypeNameBinding::Source(owner)))=>Some(BoundOwner::Source(owner)),
                Ok(Some(OriginalTypeNameBinding::External(owner)))=>Some(BoundOwner::External(owner)),
                Ok(Some(OriginalTypeNameBinding::Binder(_)))|Err(_)=>None,
                Ok(None)=>match original_name_selected_owner(&written,&scope,&self.visible_package_sources(&scope),&self.package_types,&self.scopes,&self.frames) {
                    Ok(owner)=>Some(owner),
                    // Only the unresolved package-qualified header route may
                    // consume this receipt. Known lexical/import/binder TYPE
                    // prefixes above keep precedence, including their errors.
                    Err(BindError::UnresolvedQualifiedTypeScope(_)) if written.contains('.') => {
                        if owned_headers.is_some() {
                            self.owned_source_header_owner(&scope,edge,position,owned_headers)
                        } else {
                            self.source_package_header_owner(&scope,&written).map(BoundOwner::Source)
                        }
                    },
                    Err(_)=>None,
                },
            };
            let Some(selected)=selected else {frame.unknown=true;continue};
            let mut members:BTreeMap<String,BTreeSet<String>>=BTreeMap::new();
            let owner=match selected {
                BoundOwner::Source(owner)=>{
                    let Some(parent)=self.scopes.iter().position(|s|s.key==owner) else {frame.unknown=true;continue};
                    self.resolve_names(parent,states,owned_headers);
                    let parent_frame=self.frames.get(&owner).cloned().unwrap_or_else(||OriginalNameFrame{unknown:true,..Default::default()});
                    // Inherited visibility is rechecked at EACH edge. A package
                    // member lost across a foreign package cannot reappear in
                    // a later subclass that returns to its original package.
                    for (name, targets) in parent_frame.inherited_candidates {
                        for target in targets {
                            match self.inherited_member_visible(&Some(target.clone()), &scope) {
                                Ok(true) => { members.entry(name.clone()).or_default().insert(target); },
                                Ok(false) => {},
                                Err(()) => { frame.unknown=true; },
                            }
                        }
                    }
                    frame.unknown|=parent_frame.unknown;
                    let parent_scope=&self.scopes[parent];
                    for member in &parent_scope.ty.members {if let Member::Type(child)=member {
                        let key=source_key(child,&owner);let leaf=key.rsplit('.').next().unwrap().to_string();members.remove(&leaf);
                        let private=child.modifiers.contains(&crate::java_ir::Modifier::Private);
                        let visible=parent_scope.ty.kind==crate::java_ir::TypeKind::Interface
                            || child.modifiers.iter().any(|m|matches!(m,crate::java_ir::Modifier::Public|crate::java_ir::Modifier::Protected))
                            || parent_scope.unit.package==scope.unit.package;
                        if !private&&visible {members.insert(leaf,[key].into_iter().collect());}
                    }}
                    owner
                }
                BoundOwner::Native(facet)=>{
                    for leaf in ["OfPrimitive","OfInt","OfLong","OfDouble"] {members.insert(leaf.into(),[format!("java.util.Spliterator.{leaf}")].into_iter().collect());}
                    native_facet_name(facet).into()
                }
                BoundOwner::External(owner)=>{
                    if original_visible_scope_unknown(&scope) {frame.unknown=true;}
                    match jdk_member_type_names::inherited_types(&owner, scope.unit.package.as_deref()) {
                        Some(inventory) => members.extend(inventory.iter().map(|(leaf, owner)| ((*leaf).into(), [(*owner).into()].into_iter().collect()))),
                        None => frame.unknown=true,
                    }
                    owner
                }
            };
            frame._parents.push(OriginalNameParent{_original_header:edge.clone(),_selected_owner:owner});
            for(name,selected)in members {frame.inherited_candidates.entry(name).or_default().extend(selected);}
            frame.inherited=frame.inherited_candidates.iter().map(|(name,targets)|
                (name.clone(),if targets.len()==1{targets.first().cloned()}else{None})).collect();
        }
        if states.get(&raw.key)==Some(&3) {frame.unknown=true;}
        self.frames.insert(raw.key.clone(),frame);states.insert(raw.key,2);
    }
    /// SOURCE-only package-qualified NAME proof from the complete original
    /// census. It cannot rescue a failed supplied owned hierarchy transport.
    fn source_package_header_owner(&self,scope:&DeclarationScope<'a>,written:&str)->Option<String>{
        if self.purpose != OriginalNameScopePurpose::OwnedNameOnly
            || self.has_owned_header_transport || !scope.header || original_visible_scope_unknown(scope){return None;}
        let(head,_)=written.split_once('.')?;
        if scope.binders.contains_key(head) || !matches!(self.lexical_name(scope,head),Ok(None)){return None;}
        // Compilation-unit and package peers are lexical; an unrelated same
        // leaf in another package contributes no competing TYPE name.
        if scope.unit.types.iter().any(|t|source_key(t,scope.unit.package.as_deref().unwrap_or("")).rsplit('.').next()==Some(head)){return None;}
        let same_package=scope.unit.package.as_deref().filter(|p|!p.is_empty()).map_or_else(||head.into(),|p|format!("{p}.{head}"));
        if self.sources.contains(&same_package){return None;}
        if scope.unit.imports.iter().any(|i|!i.is_wildcard&&i.path.rsplit('.').next()==Some(head)){return None;}
        if !matches!(original_on_demand_owner(head,scope,&self.package_types),Ok(None)){return None;}
        let rows=self.scopes.iter().filter(|s|s.key==written||s.ty.source_names.as_ref().is_some_and(|n|n.binary==written)).collect::<Vec<_>>();
        if rows.len()!=1{return None;}let selected=rows[0];
        let names=selected.ty.source_names.as_ref()?;let id=names.original_declaration.as_ref()?;
        if !id.matches_declaration_span(selected.ty.span)||names.canonical!=selected.key{return None;}
        let top=if let Some(top)=selected.enclosing.first(){self.scopes.iter().find(|s|&s.key==top)?}else{selected};
        let package=top.unit.package.as_deref().filter(|p|!p.is_empty())?;
        if !top.key.starts_with(&format!("{package}."))||(!top.ty.modifiers.contains(&crate::java_ir::Modifier::Public)&&top.unit.package!=scope.unit.package){return None;}
        let top_names=top.ty.source_names.as_ref()?;let top_id=top_names.original_declaration.as_ref()?;
        if !top_id.matches_declaration_span(top.ty.span){return None;}
        if selected.key==top.key{return Some(selected.key.clone());}
        let tail=selected.key.strip_prefix(&format!("{}.",top.key))?;
        let actual=original_source_member_chain(&top.key,tail,scope,&self.scopes,&self.frames).ok()?;
        (actual==selected.key).then_some(actual)
    }
    fn owned_source_header_owner(
        &self, scope:&DeclarationScope<'a>, edge:&str, position:usize,
        owned_headers:Option<&crate::original_java_authority::PreparedOriginalHierarchyOwners>,
    )->Option<BoundOwner> {
        use crate::original_java_authority::{OriginalHierarchyRelation as R, OriginalHierarchySelectedOwner as O};
        let (relation,ordinal)=if scope.ty.kind==crate::java_ir::TypeKind::Interface {(R::Extends,position)}
            else if scope.ty.extends.is_some()&&position==0 {(R::Extends,0)}
            else {(R::Implements,position-usize::from(scope.ty.extends.is_some()))};
        // Preserve the entire original argument AST. The stripped owner path
        // used for lexical lookup is never an original-header witness.
        let written=crate::parser::parse_hierarchy_type(edge);
        let O::Source{canonical,binary,declaration}=owned_headers?
            .selected_owner(scope.unit,scope.ty,relation,ordinal,&written)? else{return None};
        // A dotted source alias is not enough. The selected original SOURCE
        // declaration must be unique independently in both naming domains.
        if self.scopes.iter().filter(|candidate|candidate.ty.source_names.as_ref()
            .is_some_and(|names|&names.canonical==canonical)).count()!=1
            || self.scopes.iter().filter(|candidate|candidate.ty.source_names.as_ref()
                .is_some_and(|names|&names.binary==binary)).count()!=1
            || self.scopes.iter().filter(|candidate|candidate.ty.source_names.as_ref()
                .is_some_and(|names|names.original_declaration.as_ref()==Some(declaration))).count()!=1 {
            return None;
        }
        let selected=self.scopes.iter().find(|candidate|candidate.key==*canonical
            &&candidate.ty.source_names.as_ref().is_some_and(|names|
                &names.canonical==canonical&&&names.binary==binary
                &&names.original_declaration.as_ref()==Some(declaration)))?;
        // NAME-only source parent identity. No generic/native ABI capability.
        Some(BoundOwner::Source(selected.key.clone()))
    }
    fn scope(&self,owner:&str,role:OriginalTypeNameRole)->Result<DeclarationScope<'a>,BindError> {
        let mut matches=self.scopes.iter().filter(|scope|scope.key==owner);
        let mut scope=matches.next().cloned().ok_or_else(||BindError::MissingSourceOwner(owner.into()))?;
        if matches.next().is_some(){return Err(BindError::AmbiguousOwner(owner.into()));}
        let frame=self.frames.get(owner).ok_or_else(||BindError::MissingSourceOwner(owner.into()))?;
        scope.inherited_members=frame.inherited.clone();scope.unknown_inherited_scope=frame.unknown;
        scope.header=role==OriginalTypeNameRole::Header;
        for enclosing in &scope.enclosing {
            let frame=self.frames.get(enclosing).ok_or_else(||BindError::MissingSourceOwner(enclosing.clone()))?;
            scope.enclosing_inherited.insert(enclosing.clone(),(frame.inherited.clone(),frame.unknown));
        }
        Ok(scope)
    }
    fn publish_name(&self, selected:OriginalTypeNameBinding)->Result<OriginalTypeNameBinding,BindError> {
        let OriginalTypeNameBinding::Source(owner)=selected else {return Ok(selected)};
        let declaration=self.scopes.iter().find(|scope|scope.key==owner)
            .ok_or_else(||BindError::MissingSourceOwner(owner.clone()))?;
        let names=declaration.ty.source_names.as_ref().ok_or_else(||BindError::MissingSourceOwner(owner.clone()))?;
        // Canonical source spelling can equal a platform QName (a source
        // class `java` with nested lang.String). The retained binary alias
        // denotes the selected SOURCE declaration without changing original
        // canonical names, declarations or logical callable metadata.
        if names.binary.is_empty() || self.scopes.iter().filter(|scope|scope.ty.source_names.as_ref().is_some_and(|n|n.binary==names.binary)).count()!=1 {
            return Err(BindError::AmbiguousOwner(owner));
        }
        Ok(OriginalTypeNameBinding::Source(names.binary.clone()))
    }
    fn lexical_name(&self, scope:&DeclarationScope<'a>, written:&str)->Result<Option<OriginalTypeNameBinding>,BindError> {
        let (head,tail)=written.split_once('.').unwrap_or((written,""));
        for owner in std::iter::once(&scope.key).chain(scope.enclosing.iter().rev()) {
            let declared=self.scopes.iter().find(|s|&s.key==owner).ok_or_else(||BindError::MissingSourceOwner(owner.clone()))?;
            if let Some(index)=declared.ty.type_params.iter().position(|name|name==head) {
                let accessible=scope.binders.get(head).is_some_and(|id|id.owner==BinderOwner::Type(owner.clone())&&id.index==index);
                if !accessible || !tail.is_empty(){return Err(BindError::AmbiguousOwner(written.into()));}
                let declaration=declared.ty.source_names.as_ref().and_then(|n|n.original_declaration.clone()).ok_or_else(||BindError::MissingSourceOwner(owner.clone()))?;
                return Ok(Some(OriginalTypeNameBinding::Binder(OriginalTypeParameterName{declaration,index,java_name:head.into()})));
            }
            if owner!=&scope.key || !scope.header {
                let candidate=format!("{owner}.{head}");
                if self.sources.contains(&candidate) {
                    let full=if tail.is_empty(){candidate}else{format!("{candidate}.{tail}")};
                    if !self.sources.contains(&full){return Err(BindError::MissingSourceOwner(full));}
                    return Ok(Some(OriginalTypeNameBinding::Source(full)));
                }
                let frame=self.frames.get(owner).ok_or_else(||BindError::MissingSourceOwner(owner.clone()))?;
                if frame.unknown{return Err(BindError::UnresolvedInheritedMemberScope(written.into()));}
                if let Some(selected)=frame.inherited.get(head) {
                    let selected=selected.as_ref().ok_or_else(||BindError::AmbiguousOwner(written.into()))?;
                    let full=if tail.is_empty(){selected.clone()}else{format!("{selected}.{tail}")};
                    return Ok(Some(if self.sources.contains(&full){OriginalTypeNameBinding::Source(full)}else{OriginalTypeNameBinding::External(full)}));
                }
            }
            if owner.rsplit('.').next()==Some(head) {
                let full=if tail.is_empty(){owner.clone()}else{format!("{owner}.{tail}")};
                if !self.sources.contains(&full){return Err(BindError::MissingSourceOwner(full));}
                return Ok(Some(OriginalTypeNameBinding::Source(full)));
            }
        }
        Ok(None)
    }
    /// Checks an already-selected inherited member against the NEXT actual
    /// subclass frame. This never performs a same-leaf search or reintroduces
    /// a declaration absent from the parent's inherited inventory.
    fn inherited_member_visible(
        &self, target:&Option<String>, requester:&DeclarationScope<'_>,
    )->Result<bool,()> {
        let Some(target)=target else { return Ok(true); }; // ambiguity stays a tombstone
        let rows=self.scopes.iter().filter(|s|&s.key==target).collect::<Vec<_>>();
        if rows.is_empty() {
            // External rows originate only in the existing finite public/
            // protected member inventory. No source declaration is guessed.
            return if self.sources.contains(target) { Err(()) } else { Ok(true) };
        }
        if rows.len()!=1 { return Err(()); }
        let member=rows[0];
        let id=member.ty.source_names.as_ref().and_then(|n|n.original_declaration.as_ref()).ok_or(())?;
        if !id.matches_declaration_span(member.ty.span) { return Err(()); }
        let parent=member.enclosing.last().and_then(|name|self.scopes.iter().find(|s|&s.key==name)).ok_or(())?;
        // The canonical row must be that actual parent's direct TYPE member.
        if !parent.ty.members.iter().any(|m|matches!(m,Member::Type(t)
            if t.source_names.as_ref().and_then(|n|n.original_declaration.as_ref())==Some(id)
                && t.span==member.ty.span && t.kind==member.ty.kind
                && t.modifiers==member.ty.modifiers)) { return Err(()); }
        if member.ty.modifiers.contains(&crate::java_ir::Modifier::Private) { return Ok(false); }
        Ok(parent.ty.kind==crate::java_ir::TypeKind::Interface
            || member.ty.modifiers.iter().any(|m|matches!(m,crate::java_ir::Modifier::Public|crate::java_ir::Modifier::Protected))
            || member.unit.package==requester.unit.package)
    }
    /// NAME inventory only: inheritable member TYPEs of an exact selected
    /// original parent. No type parameters/imports or runtime permission.
    pub(crate) fn inheritable_member_types(
        &self, parent: &str, from_original_owner: &str,
    ) -> Result<(BTreeMap<String, Option<String>>, bool), String> {
        let from=self.scopes.iter().find(|s|s.key==from_original_owner)
            .ok_or_else(||"missing original requesting owner".to_string())?;
        let selected=self.scopes.iter().filter(|s|s.key==parent
            || s.ty.source_names.as_ref().is_some_and(|n|n.binary==parent)).collect::<Vec<_>>();
        if selected.len()>1 { return Err("ambiguous original member parent".into()); }
        if let Some(scope)=selected.first() {
            let frame=self.frames.get(&scope.key).ok_or_else(||"missing original member frame".to_string())?;
            let mut members=BTreeMap::new();
            for (name,targets) in &frame.inherited_candidates {
                let mut visible=BTreeSet::new();
                for target in targets {
                    if self.inherited_member_visible(&Some(target.clone()),from)
                        .map_err(|()|"unproved inherited member visibility".to_string())? {
                        visible.insert(target.clone());
                    }
                }
                if !visible.is_empty(){members.insert(name.clone(),if visible.len()==1{visible.first().cloned()}else{None});}
            }
            for member in &scope.ty.members {if let Member::Type(child)=member {
                let Some(id)=child.source_names.as_ref().and_then(|n|n.original_declaration.as_ref())else{return Err("unproved original member identity".into())};
                if !id.matches_declaration_span(child.span){return Err("stale original member identity".into());}
                let raw=id.original_name().to_string();members.remove(&raw);
                let visible=scope.ty.kind==crate::java_ir::TypeKind::Interface
                    || child.modifiers.iter().any(|m|matches!(m,crate::java_ir::Modifier::Public|crate::java_ir::Modifier::Protected))
                    || scope.unit.package==from.unit.package;
                if !child.modifiers.contains(&crate::java_ir::Modifier::Private)&&visible {
                    let key=child.source_names.as_ref().ok_or_else(||"missing member SOURCE name".to_string())?.canonical.clone();
                    members.insert(raw,Some(key));
                }
            }}
            return Ok((members,frame.unknown));
        }
        if self.sources.contains(parent){return Err("unproved original source parent".into());}
        let members=jdk_member_type_names::inherited_types(parent,from.unit.package.as_deref())
            .ok_or_else(||"unproved external member TYPE inventory".to_string())?;
        Ok((members.iter().map(|(raw,owner)|((*raw).to_string(),Some((*owner).to_string()))).collect(),false))
    }
    pub(crate) fn bind_name(&self,owner:&str,method:Option<&crate::java_ir::MethodDecl>,constructor:Option<&crate::java_ir::ConstructorDecl>,written:&str,role:OriginalTypeNameRole)->Result<OriginalTypeNameBinding,BindError> {
        let mut scope=self.scope(owner,role)?;
        let mut direct=None;
        if let Some(method)=method {
            if !scope.ty.members.iter().any(|member|matches!(member,Member::Method(actual)if actual==method)){return Err(BindError::MissingSourceOwner(owner.into()));}
            for(index,name)in method.type_params.iter().enumerate(){
                if written.contains('.') && written.split('.').next()==Some(name.as_str()) {return Err(BindError::AmbiguousOwner(written.into()));}
                let id=BinderId{owner:BinderOwner::Method(crate::java_signature::JavaCallableKey::source_method_in_program(scope.unit,scope.ty,method)),index};scope.binders.insert(name.clone(),id);
                if name==written {
                    let declaration=method.original_type_context.as_ref().and_then(|context|context.named_declaration_at(method.span,"method_declaration")).cloned().ok_or_else(||BindError::UnboundBinder(BinderId{owner:BinderOwner::Method(crate::java_signature::JavaCallableKey::source_method_in_program(scope.unit,scope.ty,method)),index}))?;
                    if direct.is_some(){return Err(BindError::AmbiguousOwner(written.into()));}direct=Some(OriginalTypeParameterName{declaration,index,java_name:name.clone()});
                }
            }
        }
        if let Some(constructor)=constructor {
            if !scope.ty.members.iter().any(|member|matches!(member,Member::Constructor(actual)if actual==constructor)){return Err(BindError::MissingSourceOwner(owner.into()));}
            for(index,name)in constructor.type_params.iter().enumerate(){
                if name==written {
                    let declaration=constructor.original_type_context.as_ref().and_then(|context|context.named_declaration_at(constructor.span,"constructor_declaration")).cloned().ok_or_else(||BindError::MissingSourceOwner(owner.into()))?;
                    if direct.is_some(){return Err(BindError::AmbiguousOwner(written.into()));}direct=Some(OriginalTypeParameterName{declaration,index,java_name:name.clone()});
                }
                // A constructor binder can also hide the head of a qualified
                // TYPE name; no bound/member layout is inferred from it.
                if written.split('.').next()==Some(name.as_str()) && written.contains('.') {return Err(BindError::AmbiguousOwner(written.into()));}
            }
        }
        if let Some(proof)=direct{return Ok(OriginalTypeNameBinding::Binder(proof));}
        if let Some(selected)=self.lexical_name(&scope,written)? {
            return self.publish_name(selected);
        }
        // A nested type in the unnamed package cannot be imported. Its
        // canonical dots may still equal an explicit platform import path.
        // Preserve the import's binary owner instead of borrowing that source
        // declaration's canonical alias.
        if let Some(import)=scope.unit.imports.iter().find(|import|!import.is_static&&!import.is_wildcard&&import.path.rsplit('.').next()==Some(written)) {
            if self.scopes.iter().any(|s|s.key==import.path && s.unit.package.is_none() && s.ty.source_names.as_ref().is_some_and(|n|n.binary!=n.canonical)) {
                return Ok(OriginalTypeNameBinding::External(import.path.clone()));
            }
        }
        let visible_sources=self.visible_package_sources(&scope);
        let selected=match original_name_selected_owner(written,&scope,&visible_sources,&self.package_types,&self.scopes,&self.frames) {
            Ok(owner)=>owner,
            Err(BindError::UnresolvedQualifiedTypeScope(_)) if role==OriginalTypeNameRole::Header
                && !self.has_owned_header_transport && self.source_package_header_owner(&scope,written).is_some()=>
                BoundOwner::Source(self.source_package_header_owner(&scope,written).expect("checked original SOURCE header proof")),
            Err(BindError::UnresolvedQualifiedTypeScope(_)) if written=="java.lang.String" && original_unshadowed_java_prefix(&scope,&visible_sources,&self.package_types)=>BoundOwner::External(written.into()),
            // An exact known java.base TYPE, not a complete java.net package
            // census. Unknown wildcard imports remain unresolved independently.
            Err(BindError::UnresolvedQualifiedTypeScope(_)) if written=="java.net.URL"
                && original_unshadowed_java_prefix(&scope,&visible_sources,&self.package_types)=>BoundOwner::External(written.into()),
            // Exact public platform owner, selected in the original raw scope.
            // This is name authority only: native storage/calls separately
            // require the canonical owner and their own backend/header proof.
            Err(BindError::UnresolvedQualifiedTypeScope(_))
                if matches!(written, "java.util.HashSet" | "java.util.Properties" | "java.util.Date")
                    && matches!(jdk_package_type_names::public_top_level_name("java.util", written.rsplit('.').next().expect("fixed platform owner")), Some(jdk_package_type_names::PackageTypeName::Present(owner)) if owner == written)
                    && original_unshadowed_java_prefix(&scope, &visible_sources, &self.package_types) => BoundOwner::External(written.into()),
            Err(error)=>return Err(error),
        };
        match selected {
            BoundOwner::Source(name)=>self.publish_name(OriginalTypeNameBinding::Source(name)),
            BoundOwner::External(name)=>{
                if original_visible_scope_unknown(&scope){return Err(BindError::UnresolvedInheritedMemberScope(written.into()));}
                if scope.unit.imports.iter().any(|import|import.is_static&&!import.is_wildcard&&import.path.rsplit('.').next()==written.split('.').next()) {return Err(BindError::UnresolvedExternalTypeBinding(written.into()));}
                Ok(OriginalTypeNameBinding::External(name))
            }
            BoundOwner::Native(facet) => original_imported_native_name(written, &scope, facet)
                .map(|canonical| OriginalTypeNameBinding::External(canonical.into()))
                .ok_or_else(|| BindError::UnresolvedExternalTypeBinding(written.into())),
        }
    }
}
// This finite namespace-only catalog never certifies a constructor, method,
// generic layout, storage placement or native owning-header operation.
fn original_name_selected_owner(written:&str, scope:&DeclarationScope<'_>, sources:&HashSet<String>, package_types:&BTreeMap<String,OriginalPackageSource>,declarations:&[DeclarationScope<'_>],frames:&BTreeMap<String,OriginalNameFrame>)->Result<BoundOwner,BindError> {
    match select_owner_with_on_demand(written,scope,sources,false) {
        Ok(BoundOwner::External(name)) if name==written && !written.contains('.') => {
            // Single imports beat on-demand imports, including unknown ones.
            if scope.unit.imports.iter().any(|i|!i.is_wildcard&&i.path.rsplit('.').next()==Some(written)) {
                return Ok(BoundOwner::External(name));
            }
            original_on_demand_owner(written,scope,package_types)
                .map(|owner|owner.unwrap_or(BoundOwner::External(name)))
        }
        Err(BindError::UnresolvedQualifiedTypeScope(_))=>{
            let (head,tail)=written.split_once('.').ok_or_else(||BindError::UnresolvedQualifiedTypeScope(written.into()))?;
            match original_on_demand_owner(head,scope,package_types)? {
                Some(BoundOwner::Source(owner))=>original_source_member_chain(&owner,tail,scope,declarations,frames).map(BoundOwner::Source),
                Some(_)=>Err(BindError::UnresolvedQualifiedTypeScope(written.into())),
                None if written.starts_with("java.")&&original_unshadowed_java_prefix(scope,sources,package_types)=>{
                    if sources.contains(written){Ok(BoundOwner::Source(written.into()))}
                    else if jdk_member_type_names::inherited_types(written,scope.unit.package.as_deref()).is_some(){Ok(BoundOwner::External(written.into()))}
                    else{Err(BindError::UnresolvedQualifiedTypeScope(written.into()))}
                }
                None=>Err(BindError::UnresolvedQualifiedTypeScope(written.into())),
            }
        }
        result=>result,
    }
}
// A selected package-import SOURCE head is not a package prefix. Every
// remaining member must be an exact original declaration with current access;
// inherited lookup uses its existing closed member inventory, never a suffix.
fn original_source_member_chain(owner:&str,tail:&str,scope:&DeclarationScope<'_>,declarations:&[DeclarationScope<'_>],frames:&BTreeMap<String,OriginalNameFrame>)->Result<String,BindError> {
    let mut owner=owner.to_string();
    let caller_nest=scope.enclosing.first().unwrap_or(&scope.key);
    for member in tail.split('.') {
        let direct=format!("{owner}.{member}");
        let selected=if declarations.iter().any(|decl|decl.key==direct&&decl.enclosing.last()==Some(&owner)){direct}else{
            let frame=frames.get(&owner).filter(|frame|!frame.unknown).ok_or_else(||BindError::UnresolvedInheritedMemberScope(owner.clone()))?;
            frame.inherited.get(member).and_then(|selected|selected.clone()).ok_or_else(||BindError::UnresolvedExternalTypeBinding(direct.clone()))?
        };
        let mut matches=declarations.iter().filter(|decl|decl.key==selected);
        let declared=matches.next().ok_or_else(||BindError::MissingSourceOwner(selected.clone()))?;
        if matches.next().is_some(){return Err(BindError::AmbiguousOwner(selected));}
        let parent=declared.enclosing.last().and_then(|parent|declarations.iter().find(|decl|&decl.key==parent));
        let implicit_public=parent.is_some_and(|parent|parent.ty.kind==crate::java_ir::TypeKind::Interface);
        let same_nest=declared.enclosing.first().unwrap_or(&declared.key)==caller_nest;
        let private=declared.ty.modifiers.contains(&crate::java_ir::Modifier::Private);
        let visible=same_nest||(!private&&(implicit_public||declared.ty.modifiers.contains(&crate::java_ir::Modifier::Public)||declared.unit.package==scope.unit.package));
        if !visible{return Err(BindError::UnresolvedExternalTypeBinding(selected));}
        owner=selected;
    }
    Ok(owner)
}
fn original_on_demand_owner(written:&str,scope:&DeclarationScope<'_>,package_types:&BTreeMap<String,OriginalPackageSource>)->Result<Option<BoundOwner>,BindError> {
    use jdk_package_type_names::PackageTypeName;
    if scope.unit.imports.iter().any(|import|import.is_static&&import.is_wildcard){return Err(BindError::UnresolvedOnDemandTypeScope(written.into()));}
    let mut packages=std::collections::BTreeSet::from(["java.lang"]);
    for import in &scope.unit.imports {
        if import.is_wildcard {packages.insert(import.path.as_str());}
    }
    let mut candidates=BTreeMap::new();
    for package in packages {
        let binary=format!("{package}.{written}");
        if let Some(source)=package_types.get(&binary) {
            if source.public||scope.unit.package.as_deref()==Some(source.package.as_str()) {
                candidates.insert(binary,BoundOwner::Source(source.canonical.clone()));
            }
            // An exact known nonpublic top-level declaration cannot become
            // an accessible same-binary type through this package import.
            continue;
        }
        match jdk_package_type_names::public_top_level_name(package,written) {
            Some(PackageTypeName::Present(binary))=>{candidates.insert(binary.into(),BoundOwner::External(binary.into()));}
            Some(PackageTypeName::ProvenAbsent)=>{},
            None=>return Err(BindError::UnresolvedOnDemandTypeScope(written.into())),
        }
    }
    match candidates.len() {
        0=>Ok(None),
        1=>Ok(candidates.into_values().next()),
        _=>Err(BindError::AmbiguousOwner(written.into())),
    }
}
fn original_visible_scope_unknown(scope:&DeclarationScope<'_>)->bool {
    (!scope.header&&scope.unknown_inherited_scope)||scope.enclosing_inherited.values().any(|(_,unknown)|*unknown)
}
fn original_unshadowed_java_prefix(scope:&DeclarationScope<'_>,sources:&HashSet<String>,package_types:&BTreeMap<String,OriginalPackageSource>)->bool {
    if original_visible_scope_unknown(scope)||scope.binders.contains_key("java"){return false;}
    matches!(select_owner_with_on_demand("java",scope,sources,false),Ok(BoundOwner::External(name))if name=="java")
        && matches!(original_on_demand_owner("java",scope,package_types),Ok(None))
}
fn original_parent_owner_path(header:&str)->Option<String> {
    let mut depth=0usize;let mut name=String::new();
    for ch in header.trim().chars(){match ch {
        '<'=>depth=depth.checked_add(1)?,
        '>'=>depth=depth.checked_sub(1)?,
        _ if depth!=0=>{},
        _ if ch.is_whitespace()=>{},
        '.'|'$'|'_'=>name.push(ch),
        _ if ch.is_alphanumeric()=>name.push(ch),
        _=>return None,
    }}
    (depth==0&&!name.is_empty()&&name.split('.').all(|part|!part.is_empty()&&part.chars().next().is_some_and(|c|!c.is_numeric()))).then_some(name)
}

#[cfg(test)]
mod parent_name_import_contracts {
    use super::*;
    fn raw(source: &str) -> Program {
        let parsed = crate::parser::parse_java_source(source);
        assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
        parsed.program
    }
    #[test]
    fn source_parent_with_stream_wildcard_has_exact_cross_package_identity() {
        let provider = raw("package p; public interface Provider {}");
        let user = raw("import java.util.*; import java.util.stream.*; import p.*; class C implements Provider {}");
        let scopes = OriginalTypeNameScopes::from_original_units(&[&provider, &user]).unwrap();
        assert_eq!(scopes.bind_name("C", None, None, "Provider", OriginalTypeNameRole::Header).unwrap(), OriginalTypeNameBinding::Source("p.Provider".into()));
        let (_, unknown) = scopes.inheritable_member_types("C", "C").unwrap();
        assert!(!unknown, "closed stream NAME inventory must not poison the known SOURCE parent frame");
    }
    #[test]
    fn source_parent_unknown_competitor_and_true_ambiguity_remain_unproved() {
        let p = raw("package p; public interface Provider {}");
        let q = raw("package q; public interface Provider {}");
        let unknown = raw("import p.*; import unknown.external.*; class U implements Provider {}");
        let scopes = OriginalTypeNameScopes::from_original_units(&[&p, &unknown]).unwrap();
        assert!(matches!(scopes.bind_name("U", None, None, "Provider", OriginalTypeNameRole::Header), Err(BindError::UnresolvedOnDemandTypeScope(_))));
        let ambiguous = raw("import p.*; import q.*; import java.util.stream.*; class A implements Provider {}");
        let scopes = OriginalTypeNameScopes::from_original_units(&[&p, &q, &ambiguous]).unwrap();
        assert!(matches!(scopes.bind_name("A", None, None, "Provider", OriginalTypeNameRole::Header), Err(BindError::AmbiguousOwner(_))));
        let single = raw("import p.Provider; import unknown.external.*; class S implements Provider {}");
        let scopes = OriginalTypeNameScopes::from_original_units(&[&p, &single]).unwrap();
        assert_eq!(scopes.bind_name("S", None, None, "Provider", OriginalTypeNameRole::Header).unwrap(), OriginalTypeNameBinding::Source("p.Provider".into()));
        let hidden = raw("package hidden; interface Provider {}");
        let outsider = raw("package elsewhere; import hidden.*; import java.util.stream.*; class Outside implements Provider {}");
        let scopes = OriginalTypeNameScopes::from_original_units(&[&hidden, &outsider]).unwrap();
        assert_ne!(scopes.bind_name("elsewhere.Outside", None, None, "Provider", OriginalTypeNameRole::Header), Ok(OriginalTypeNameBinding::Source("hidden.Provider".into())));
        assert!(scopes.inheritable_member_types("elsewhere.Outside", "elsewhere.Outside").unwrap().1);
    }
    #[test]
    fn native_parent_name_requires_exact_original_single_import_selection() {
        for (written, import, facet) in [
            ("Spliterator", "java.util.Spliterator", NativeFacet::Object),
            ("Spliterator.OfPrimitive", "java.util.Spliterator", NativeFacet::OfPrimitive),
            ("Spliterator.OfInt", "java.util.Spliterator", NativeFacet::Int),
            ("Spliterator.OfLong", "java.util.Spliterator", NativeFacet::Long),
            ("Spliterator.OfDouble", "java.util.Spliterator", NativeFacet::Double),
            ("OfInt", "java.util.Spliterator.OfInt", NativeFacet::Int),
        ] {
            let unit = raw(&format!("import {import}; abstract class C implements {written} {{}}"));
            let scopes = OriginalTypeNameScopes::from_original_units(&[&unit]).unwrap();
            assert_eq!(native(native_facet_name(facet)), Some(facet));
            assert_eq!(scopes.bind_name("C", None, None, written, OriginalTypeNameRole::Header).unwrap(), OriginalTypeNameBinding::External(native_facet_name(facet).into()));
            // The result is External NAME, not BoundType/NativeParent. Raw
            // generic arity remains the unchanged semantic binder's concern.
        }
    }
    #[test]
    fn native_parent_name_preserves_source_shadows_and_exact_qualified_member() {
        let source = raw("class Spliterator { interface OfInt {} } class C implements Spliterator.OfInt {}");
        let scopes = OriginalTypeNameScopes::from_original_units(&[&source]).unwrap();
        assert_eq!(scopes.bind_name("C", None, None, "Spliterator.OfInt", OriginalTypeNameRole::Header).unwrap(), OriginalTypeNameBinding::Source("Spliterator$OfInt".into()));
        let java = raw("class java { static class util { interface Spliterator { interface OfInt {} } } } class C implements java.util.Spliterator.OfInt {}");
        let scopes = OriginalTypeNameScopes::from_original_units(&[&java]).unwrap();
        assert_eq!(scopes.bind_name("C", None, None, "java.util.Spliterator.OfInt", OriginalTypeNameRole::Header).unwrap(), OriginalTypeNameBinding::Source("java$util$Spliterator$OfInt".into()));
        let qualified = raw("abstract class Q implements java.util.Spliterator.OfInt {}");
        let scopes = OriginalTypeNameScopes::from_original_units(&[&qualified]).unwrap();
        assert_eq!(scopes.bind_name("Q", None, None, "java.util.Spliterator.OfInt", OriginalTypeNameRole::Header).unwrap(), OriginalTypeNameBinding::External("java.util.Spliterator.OfInt".into()));
    }
    #[test]
    fn native_parent_name_declines_unknown_frames_binders_and_unwitnessed_facets() {
        let unknown = raw("import java.util.Spliterator; class Outer extends missing.Parent { abstract class C implements Spliterator.OfInt {} }");
        let scopes = OriginalTypeNameScopes::from_original_units(&[&unknown]).unwrap();
        assert!(scopes.bind_name("Outer.C", None, None, "Spliterator.OfInt", OriginalTypeNameRole::Header).is_err());
        let binder = raw("import java.util.Spliterator; abstract class C<Spliterator> implements Spliterator.OfInt {}");
        let scopes = OriginalTypeNameScopes::from_original_units(&[&binder]).unwrap();
        assert!(scopes.bind_name("C", None, None, "Spliterator.OfInt", OriginalTypeNameRole::Header).is_err());
        let plain = raw("package p; class C {}");
        let scopes = OriginalTypeNameScopes::from_original_units(&[&plain]).unwrap();
        let scope = scopes.scope("p.C", OriginalTypeNameRole::Header).unwrap();
        for written in ["Spliterator", "Spliterator.OfInt", "java.util.Spliterator.OfInt"] {
            assert_eq!(original_imported_native_name(written, &scope, NativeFacet::Int), None);
        }
        let other = raw("import foreign.Spliterator; class C {}");
        let scopes = OriginalTypeNameScopes::from_original_units(&[&other]).unwrap();
        let scope = scopes.scope("C", OriginalTypeNameRole::Header).unwrap();
        assert_eq!(original_imported_native_name("Spliterator.OfInt", &scope, NativeFacet::Int), None);
        assert_ne!(scopes.bind_name("C", None, None, "Spliterator.OfInt", OriginalTypeNameRole::Header), Ok(OriginalTypeNameBinding::External("java.util.Spliterator.OfInt".into())));
        let static_import = raw("import static java.util.Spliterator.OfInt; class C {}");
        let scopes = OriginalTypeNameScopes::from_original_units(&[&static_import]).unwrap();
        let scope = scopes.scope("C", OriginalTypeNameRole::Header).unwrap();
        assert_eq!(original_imported_native_name("OfInt", &scope, NativeFacet::Int), None);
    }
}

#[cfg(test)]
mod parent_name_purpose_contracts {
    use super::*;
    fn raw(source: &str) -> Program {
        let parsed = crate::parser::parse_java_source(source);
        assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
        parsed.program
    }
    #[test]
    fn qualified_source_header_name_recipe_cannot_close_default_type_selection() {
        let provider = raw("package q.api; import java.util.function.Supplier; public interface Builder<T> extends Supplier<T> {}");
        let user = raw("package p; import java.util.HashSet; public class Outer { public static abstract class Builder implements q.api.Builder<String> { Object make(){return new HashSet<>();} } }");
        let units = [&provider, &user];
        let names = OriginalTypeNameScopes::from_original_units(&units).unwrap();
        assert_eq!(names.purpose, OriginalNameScopePurpose::OwnedNameOnly);
        assert_eq!(names.bind_name("p.Outer.Builder", None, None, "q.api.Builder", OriginalTypeNameRole::Header).unwrap(), OriginalTypeNameBinding::Source("q.api.Builder".into()));
        assert!(!names.inheritable_member_types("p.Outer.Builder", "p.Outer.Builder").unwrap().1);
        // The same raw units deliberately lack an owned TYPE context. Their
        // NAME identity must not unblock inherited-scope String/HashSet TYPE
        // interpretation by closing this qualified header from the raw census.
        let types = OriginalTypeNameScopes::from_original_units_with_type_census(&units, None).unwrap();
        assert_eq!(types.purpose, OriginalNameScopePurpose::TypeSelection);
        assert!(types.bind_name("p.Outer.Builder", None, None, "q.api.Builder", OriginalTypeNameRole::Header).is_err());
        assert!(types.inheritable_member_types("p.Outer.Builder", "p.Outer.Builder").unwrap().1);
        assert!(matches!(types.bind_name("p.Outer.Builder", None, None, "HashSet", OriginalTypeNameRole::Body), Err(BindError::UnresolvedInheritedMemberScope(_))));
    }
    #[test]
    fn default_type_selection_keeps_independent_single_import_proof() {
        let provider = raw("package q.api; import java.util.function.Supplier; public interface Builder<T> extends Supplier<T> {}");
        let user = raw("package p; import q.api.Builder; import java.util.HashSet; abstract class Child implements Builder<String> { Object make(){return new HashSet<>();} }");
        let units = [&provider, &user];
        let types = OriginalTypeNameScopes::from_original_units_with_type_census(&units, None).unwrap();
        assert_eq!(types.bind_name("p.Child", None, None, "Builder", OriginalTypeNameRole::Header).unwrap(), OriginalTypeNameBinding::Source("q.api.Builder".into()));
        assert!(!types.inheritable_member_types("p.Child", "p.Child").unwrap().1);
        assert_eq!(types.bind_name("p.Child", None, None, "HashSet", OriginalTypeNameRole::Body).unwrap(), OriginalTypeNameBinding::External("java.util.HashSet".into()));
    }
}
