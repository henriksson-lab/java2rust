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
    crate::original_java_authority::source_declaration_sites(program).into_iter().map(|site|site.owner()).collect()
}
fn original_id(owner:&TypeDecl)->Option<&OriginalDeclarationId>{
    owner.source_names.as_ref().and_then(|names|names.original_declaration.as_ref()).or(owner.original_declaration.as_ref())
        .filter(|id|id.matches_type_declaration(owner))
}
fn original_matches(a: &TypeDecl, b: &TypeDecl) -> bool {
    a.kind == b.kind && a.span == b.span && original_id(a).is_some()
        && original_id(a)==original_id(b) && a.source_names==b.source_names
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
    hierarchy: Option<crate::original_java_authority::PreparedOriginalHierarchyOwners>,
    current_snapshot: bool,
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
            if raw.source_names.is_none() {
                let header=self.local_header(owner).ok_or_else(||PlanError::MissingOriginalOwner(owner.name.clone()))?;
                if !original_matches(raw,header.original()) {
                    return Err(PlanError::MissingOriginalOwner(owner.name.clone()));
                }
            }
            let prepared_parameters = self.prepared_type_parameter_names(raw, owner);
            if raw.modifiers != owner.modifiers
                || (prepared_parameters.is_none() && !self.reproduced_inner_type_parameters(raw, owner))
                || raw.permits != owner.permits
            {
                return Err(PlanError::ChangedHierarchy(owner.name.clone()));
            }
            let changed = prepared_parameters.is_some()
                || raw.type_param_bounds != owner.type_param_bounds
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

    /// Accept a changed spelling only from the sealed compiler preparation
    /// of this exact original declaration. The enclosing capture suffix has
    /// a separate proof because it changes the physical parameter inventory.
    fn prepared_type_parameter_names(&self, raw: &TypeDecl, current: &TypeDecl) -> Option<&[String]> {
        if raw.type_params == current.type_params
            || raw.type_params.len() != current.type_params.len()
            || !self.published_owner(current)
        {
            return None;
        }
        let mut prepared = self.prepared?.units().iter().flat_map(declarations)
            .filter(|candidate| original_matches(raw, candidate));
        let declaration = prepared.next()?;
        (prepared.next().is_none() && declaration.type_params == current.type_params)
            .then_some(declaration.type_params.as_slice())
    }

    fn reproduced_inner_type_parameters(&self, raw: &TypeDecl, current: &TypeDecl) -> bool {
        if raw.type_params == current.type_params {
            return true;
        }
        if raw.source_names.is_none()
            || current.source_names.is_none()
            || raw.kind != TypeKind::Class
            || raw.modifiers.contains(&Modifier::Static)
            || !current.type_params.starts_with(&raw.type_params)
            || !self.published_owner(current)
        {
            return false;
        }
        let Some(child) = original_id(raw) else {
            return false;
        };
        let mut parents = self.original.iter().copied().filter(|parent| {
            parent.kind == TypeKind::Class
                && original_id(parent).is_some_and(|parent| child.is_direct_type_child_of(parent))
                && parent.members.iter().any(|member| {
                    matches!(member, Member::Type(member) if original_id(member) == Some(child))
                })
        });
        let Some(parent) = parents.next() else {
            return false;
        };
        let Some(parent_id) = original_id(parent) else {
            return false;
        };
        if parents.next().is_some() {
            return false;
        }

        let mut current_parents = self.current.iter().copied().filter(|candidate| {
            original_id(candidate) == Some(parent_id)
                && candidate.kind == TypeKind::Class
                && candidate.members.iter().any(|member| {
                    matches!(member, Member::Type(member) if original_matches(member, current))
                })
        });
        let Some(current_parent) = current_parents.next() else {
            return false;
        };
        current_parents.next().is_none()
            && self.published_owner(current_parent)
            && crate::scoped_type_parameters::declared_or_captured_parameter_surface(
                raw.type_params.len(),
                &current.type_params,
                &current.type_param_bounds,
                Some(current_parent.type_params.as_slice()),
                true,
            )
    }
    /// Stage provenance alone is insufficient: each changed SOURCE atom is
    /// independently joined to its original declaration below.
    fn local_header(&self,owner:&TypeDecl)->Option<crate::original_java_authority::OriginalLocalHierarchyHeader<'_>> {
        if owner.source_names.is_some(){return None;}
        self.hierarchy.as_ref()?.local_original_header(original_id(owner)?)
    }
    fn published_owner(&self, owner: &TypeDecl) -> bool {
        // Header projection is independent of constructor/body replay. This
        // only borrows a logical declaration from an exact compiler snapshot.
        if self.current_snapshot && self.current.iter().any(|current|std::ptr::eq(*current,owner)){return true;}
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
        if let Some(id)=declaration {
            let mut raw=self.original.iter().copied().filter(|ty|original_id(ty)==Some(id));
            let original=raw.next()?;
            if raw.next().is_some(){return None;}
            if original.source_names.is_none() {
                let mut current=self.current.iter().copied().filter(|ty|original_id(ty)==Some(id));
                let target=current.next()?;
                return current.next().is_none().then_some(target);
            }
        }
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
            return name==target.name && !self.current.iter().any(|other|
                other.name==name && original_id(other)!=original_id(target));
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
    /// Recursively transport SOURCE qualification and prepared binder names. Structure, arity,
    /// argument/bound order and wildcard variance remain unchanged. Current
    /// normalized names are never rebound in an ambient NAME scope.
    fn type_transport_matches(
        &self,
        raw_owner: &TypeDecl,
        raw: &JavaType,
        current: &JavaType,
        root: Option<&OriginalHierarchySelectedOwner>,
        prepared_parameters: Option<&[String]>,
    ) -> bool {
        if raw == current && prepared_parameters.is_none() {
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
            if root.is_none() && raw_args.is_empty()
                && let Some(prepared) = prepared_parameters
                && let Some(ordinal) = raw_owner.type_params.iter().position(|binder| binder == written)
            {
                return current_args.is_empty() && prepared.get(ordinal).is_some_and(|binder| binder == name);
            }
            if raw_args.len() != current_args.len() {
                return false;
            }
            // The prepared resolver qualifies the logical Java String in
            // nested headers. Rejoin its lexical binding before accepting
            // that exact leaf transport.
            let logical_string_leaf = root.is_none() && written == "String"
                && name == "java.lang.String" && raw_args.is_empty()
                && raw_owner.source_names.as_ref().is_some_and(|owner| matches!(
                    self.scopes.bind_name(&owner.canonical, None, None, written, Role::Header),
                    Ok(Binding::External(bound)) if bound == "java.lang.String"
                ));
            if written != name && !logical_string_leaf {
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
                .all(|(a, b)| self.type_transport_matches(raw_owner, a, b, None, prepared_parameters));
        }
        use crate::java_ir::WildcardBound;
        match (raw, current) {
            (JavaType::Array(a), JavaType::Array(b)) => {
                self.type_transport_matches(raw_owner, a, b, None, prepared_parameters)
            }
            (JavaType::Intersection(a), JavaType::Intersection(b)) => {
                a.len() == b.len()
                    && a.iter()
                        .zip(b)
                        .all(|(a, b)| self.type_transport_matches(raw_owner, a, b, None, prepared_parameters))
            }
            (
                JavaType::Wildcard(Some(WildcardBound::Extends(a))),
                JavaType::Wildcard(Some(WildcardBound::Extends(b))),
            )
            | (
                JavaType::Wildcard(Some(WildcardBound::Super(a))),
                JavaType::Wildcard(Some(WildcardBound::Super(b))),
            ) => self.type_transport_matches(raw_owner, a, b, None, prepared_parameters),
            _ => raw == current,
        }
    }
    fn header_transport_matches(&self, raw: &TypeDecl, owner: &TypeDecl) -> bool {
        let prepared_parameters = self.prepared_type_parameter_names(raw, owner);
        if (raw.type_param_bounds.len() != owner.type_param_bounds.len()
            && (raw.type_params == owner.type_params
                || !self.reproduced_inner_type_parameters(raw, owner)))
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
                (Some(a), Some(b)) => self.type_transport_matches(raw, a, b, None, prepared_parameters),
                _ => false,
            });
        let superclass = match (&raw.extends, &owner.extends) {
            (None, None) => true,
            (Some(a), Some(b)) => {
                let root = if raw.kind == TypeKind::Class {
                    let Some(prepared) = self.prepared else {
                        return false;
                    };
                    let selected=if let Some(names)=&raw.source_names {
                        prepared.original_selected_superclass_owner(names,1+raw.implements.len())
                    }else{
                        self.local_header(owner).and_then(|header|header.selected_owner(
                            crate::original_java_authority::OriginalHierarchyRelation::Extends,0,
                            &crate::parser::parse_hierarchy_type(a)))
                    };
                    let Some(selected)=selected else{return false;};
                    Some(selected)
                } else {
                    None
                };
                self.type_transport_matches(
                    raw,
                    &crate::parser::parse_hierarchy_type(a),
                    &crate::parser::parse_hierarchy_type(b),
                    root,
                    prepared_parameters,
                )
            }
            _ => false,
        };
        bounds
            && superclass
            && raw.implements.iter().zip(&owner.implements).enumerate().all(|(index, (a, b))| {
                let local_root = if raw.source_names.is_none() {
                    self.local_header(owner).and_then(|header| header.selected_owner(
                        crate::original_java_authority::OriginalHierarchyRelation::Implements,
                        index, &crate::parser::parse_hierarchy_type(a)))
                } else { None };
                self.type_transport_matches(
                    raw,
                    &crate::parser::parse_hierarchy_type(a),
                    &crate::parser::parse_hierarchy_type(b),
                    local_root,
                    prepared_parameters,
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
            self.prepared_type_parameter_names(raw, owner),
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
                        self.prepared_type_parameter_names(raw, owner),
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

    fn local_select(&self,owner:&TypeDecl,relation:crate::original_java_authority::OriginalHierarchyRelation,
        ordinal:usize,raw_header:&str,current_header:&str)->Result<Selected<'a>,PlanError> {
        let header=self.local_header(owner).ok_or_else(||PlanError::MissingOriginalOwner(owner.name.clone()))?;
        let written=crate::parser::parse_hierarchy_type(raw_header);
        let selected=header.selected_owner(relation,ordinal,&written)
            .ok_or_else(||PlanError::UnresolvedDependency(format!("owned local parent selection missing for {}",owner.name)))?;
        if raw_header!=current_header && (!self.published_owner(owner)
            || !self.type_transport_matches(header.original(),&written,&crate::parser::parse_hierarchy_type(current_header),Some(selected),
                self.prepared_type_parameter_names(header.original(), owner))) {
            return Err(PlanError::ChangedHierarchy(owner.name.clone()));
        }
        match selected {
            OriginalHierarchySelectedOwner::Source {canonical,declaration,..}=>{
                let target=self.selected_source_target(canonical,Some(declaration))
                    .ok_or_else(||PlanError::UnresolvedDependency(canonical.clone()))?;
                self.original(target)?;Ok(Selected::Source(target))
            },
            OriginalHierarchySelectedOwner::Class {canonical,..}=>Ok(Selected::External(canonical.clone())),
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
        if raw.source_names.is_none(){return self.local_select(owner,
            crate::original_java_authority::OriginalHierarchyRelation::Extends,0,raw_header,current_header);}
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
        original.iter().zip(&current).enumerate().map(|(index,(a,b))| {
            if raw.source_names.is_none(){self.local_select(owner,
                if raw.kind==TypeKind::Interface {crate::original_java_authority::OriginalHierarchyRelation::Extends}
                else {crate::original_java_authority::OriginalHierarchyRelation::Implements},index,a,b)}
            else {self.select(owner,a,b)}
        }).collect()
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
    let emitted_owner=owner;
    let needs_projection=program.types.iter().any(|owner|owner.source_names.is_none()&&owner.compiler_anonymous_origin.is_none());
    let projection=if prepared.is_some() && needs_projection {Some(crate::original_java_authority::current_capture_declaration_projection(program)
        .map_err(|_|PlanError::MissingOriginalOwner(owner.name.clone()))?)}else{None};
    let owner=if let Some(projection)=&projection {projection.logical_owner(owner)
        .ok_or_else(||PlanError::MissingOriginalOwner(owner.name.clone()))?}else{owner};
    let current=projection.as_ref().map(|view|view.declarations().iter().map(|site|site.owner()).collect::<Vec<_>>())
        .unwrap_or_else(||declarations(program));
    let mut sources = HashSet::new();
    let mut originals = Vec::new();
    for ty in &current {
        if let Some(id) = original_id(ty) {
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
        // Position comparison includes actual enclosing type/callable/lambda
        // frames. Only sealed capture copies have been quotiented above.
        let expected=originals.iter().flat_map(crate::original_java_authority::source_declaration_sites)
            .filter(|site|site.owner().source_names.is_some()).collect::<Vec<_>>();
        let unprojected=crate::original_java_authority::source_declaration_sites(program);
        let actual=projection.as_ref().map(|view|view.declarations()).unwrap_or(unprojected.as_slice());
        if expected.iter().any(|saved|actual.iter().filter(|current|
            original_id(saved.owner())==original_id(current.owner()) && saved.same_position(current)).count()!=1) {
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
        hierarchy:prepared.and_then(|prepared|prepared.hierarchy_owner_scope()),
        current_snapshot:projection.is_some(),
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
    let anonymous = owner.compiler_anonymous_origin.as_ref();
    let raw = if let Some(origin) = anonymous {
        let installed = prepared.is_some_and(|prepared| prepared.contains_current_anonymous_type(owner))
            && namespace.current.iter().filter(|candidate| {
                let lexical_owner = match origin.retained_enclosing_declaration() {
                    Some(enclosing) => original_id(candidate) == Some(enclosing)
                        && origin.matches_retained_enclosing_type(candidate),
                    None => candidate.source_names.as_ref()
                        .is_some_and(|names| names.canonical == origin.lexical_owner()),
                };
                lexical_owner && candidate.members.iter().any(|member| {
                    matches!(member, Member::Type(child) if std::ptr::eq(child, owner))
                })
            }).count() == 1;
        if !installed {
            return Err(PlanError::MissingOriginalOwner(owner.name.clone()));
        }
        None
    } else {
        Some(namespace.original(owner)?)
    };
    let mut result = ClassInitializationPlan {
        owner:emitted_owner,
        dependencies: vec![],
    };
    // Initializing an interface itself does not initialize its superinterfaces.
    if owner.kind == TypeKind::Interface {
        namespace.interfaces(owner)?;
        return Ok(result);
    }
    match (raw.and_then(|raw| raw.extends.as_ref()), &owner.extends) {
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
            Selected::Source(ty) => ty.source_names.as_ref()
                .map(|names| names.binary.clone()).unwrap_or_else(|| ty.name.clone()),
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
    let interfaces = match anonymous {
        Some(origin) if origin.retained_iterator_binder().is_some() => {
            vec![Selected::External("java.util.Iterator".into())]
        }
        Some(origin) => origin.original_source_interface().map(|interface| {
            namespace.selected_source_target(interface, None).map(Selected::Source)
                .ok_or_else(|| PlanError::UnresolvedDependency(interface.into()))
        }).transpose()?.into_iter().collect(),
        None => namespace.interfaces(owner)?,
    };
    for interface in interfaces {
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

#[cfg(test)]
#[path = "class_initialization_capture_projection_tests.rs"]
mod capture_projection_tests;
