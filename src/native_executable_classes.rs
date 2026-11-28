//! Packet-owned SOURCE catalogue preparation. Names alone grant no execution.
//!
//! This seed preserves declarations and construction demands before storage and
//! signature solving. It deliberately does not render runtime entries or claim
//! an executable allocation/header/initializer receipt.
use crate::{
    java_ir::{ConstructorDecl, Member, Modifier, Program, TypeDecl, TypeKind},
    original_java_authority::OriginalDeclarationId,
    source_emission::SourceEmissionPlan,
};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum JavaAccess {
    Public,
    Protected,
    Package,
    Private,
}

fn access(modifiers: &[Modifier]) -> Result<JavaAccess, String> {
    let flags = [
        (Modifier::Public, JavaAccess::Public),
        (Modifier::Protected, JavaAccess::Protected),
        (Modifier::Private, JavaAccess::Private),
    ];
    let mut selected = None;
    for (flag, value) in flags {
        if modifiers.contains(&flag) {
            if selected.is_some() {
                return Err("conflicting SOURCE catalogue access modifiers".into());
            }
            selected = Some(value);
        }
    }
    Ok(selected.unwrap_or(JavaAccess::Package))
}

fn owner_id(ty: &TypeDecl) -> Option<&OriginalDeclarationId> {
    let id = ty.source_names.as_ref()?.original_declaration.as_ref()?;
    id.matches_type_declaration(ty).then_some(id)
}

fn constructor_id<'a>(
    owner: &OriginalDeclarationId,
    ctor: &'a ConstructorDecl,
) -> Option<&'a OriginalDeclarationId> {
    let context = ctor.original_type_context.as_ref()?;
    if !context.valid_original_syntax()
        || context.original_source_text() != owner.original_source_arc().as_ref()
    {
        return None;
    }
    context
        .named_declaration_at(ctor.span, "constructor_declaration")
        .filter(|id| id.is_direct_constructor_of(owner))
}

fn declarations(program: &Program) -> Vec<&TypeDecl> {
    fn add<'a>(ty: &'a TypeDecl, out: &mut Vec<&'a TypeDecl>) {
        out.push(ty);
        for member in &ty.members {
            if let Member::Type(child) = member {
                add(child, out);
            }
        }
    }
    let mut out = Vec::new();
    for ty in &program.types {
        add(ty, &mut out);
    }
    out
}

#[derive(Clone, Debug, PartialEq)]
struct OwnerSnapshot {
    id: OriginalDeclarationId,
    declaration: Arc<TypeDecl>,
}
impl OwnerSnapshot {
    fn resolve<'a>(&self, program: &'a Program) -> Option<&'a TypeDecl> {
        let mut found = declarations(program)
            .into_iter()
            .filter(|ty| owner_id(ty) == Some(&self.id));
        let current = found.next()?;
        if found.next().is_some() || current != self.declaration.as_ref() {
            return None;
        }
        Some(current)
    }
}

#[derive(Clone, Debug, PartialEq)]
enum ConstructorOrigin {
    Declared {
        id: OriginalDeclarationId,
        declaration: Arc<ConstructorDecl>,
    },
    // A real language-defined default owned by this exact original class.
    // No source constructor AST, source member ID or fake invocation is made.
    ImplicitDefault,
}

/// A declaration target, never a selected Java `new` call or an allocation
/// receipt. Consumers must still obtain the solved ordinary constructor ABI,
/// class initializer and original-header publication operation.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ValidatedSourceConstructorTarget {
    owner: OwnerSnapshot,
    origin: ConstructorOrigin,
}
impl ValidatedSourceConstructorTarget {
    pub(crate) fn owner_id(&self) -> &OriginalDeclarationId {
        &self.owner.id
    }
    pub(crate) fn member_id(&self) -> Option<&OriginalDeclarationId> {
        match &self.origin {
            ConstructorOrigin::Declared { id, .. } => Some(id),
            ConstructorOrigin::ImplicitDefault => None,
        }
    }
    pub(crate) fn is_implicit(&self) -> bool {
        matches!(self.origin, ConstructorOrigin::ImplicitDefault)
    }
    pub(crate) fn resolve<'a>(
        &self,
        program: &'a Program,
    ) -> Option<(&'a TypeDecl, Option<&'a ConstructorDecl>)> {
        let owner = self.owner.resolve(program)?;
        match &self.origin {
            ConstructorOrigin::ImplicitDefault => (owner.kind == TypeKind::Class
                && !owner
                    .members
                    .iter()
                    .any(|m| matches!(m, Member::Constructor(_))))
            .then_some((owner, None)),
            ConstructorOrigin::Declared { id, declaration } => {
                let mut found = owner.members.iter().filter_map(|member| {
                    let Member::Constructor(ctor) = member else {
                        return None;
                    };
                    (constructor_id(&self.owner.id, ctor) == Some(id)).then_some(ctor)
                });
                let ctor = found.next()?;
                if found.next().is_some() || ctor != declaration.as_ref() {
                    return None;
                }
                Some((owner, Some(ctor)))
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct SourceConstructorRow {
    target: ValidatedSourceConstructorTarget,
    access: JavaAccess,
    // Includes the enclosing-instance parameter for a non-static member class.
    // Enum/record models remain unknown, not an invented noarg absence.
    runtime_parameter_count: Option<usize>,
    varargs: bool,
}
impl SourceConstructorRow {
    pub(crate) fn target(&self) -> &ValidatedSourceConstructorTarget {
        &self.target
    }
    pub(crate) fn access(&self) -> JavaAccess {
        self.access
    }
    pub(crate) fn runtime_parameter_count(&self) -> Option<usize> {
        self.runtime_parameter_count
    }
    pub(crate) fn is_varargs(&self) -> bool {
        self.varargs
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum PublicRuntimeNoarg {
    KnownPublicNoarg(ValidatedSourceConstructorTarget),
    ProvedNoPublicRuntimeNoarg,
    UnsupportedRuntimeConstructorModel(&'static str),
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct SourceClassRow {
    owner: OwnerSnapshot,
    canonical: String,
    binary: String,
    package: String,
    nest_host: String,
    enclosing_binary: Option<String>,
    access: JavaAccess,
    kind: TypeKind,
    abstract_class: bool,
    enclosing_instance: bool,
    constructors: Vec<SourceConstructorRow>,
    public_noarg: PublicRuntimeNoarg,
}
impl SourceClassRow {
    pub(crate) fn owner_id(&self) -> &OriginalDeclarationId {
        &self.owner.id
    }
    pub(crate) fn owner<'a>(&self, program: &'a Program) -> Option<&'a TypeDecl> {
        self.owner.resolve(program)
    }
    pub(crate) fn canonical_name(&self) -> &str {
        &self.canonical
    }
    pub(crate) fn binary_name(&self) -> &str {
        &self.binary
    }
    pub(crate) fn package(&self) -> &str {
        &self.package
    }
    pub(crate) fn nest_host(&self) -> &str {
        &self.nest_host
    }
    pub(crate) fn enclosing_binary_name(&self) -> Option<&str> {
        self.enclosing_binary.as_deref()
    }
    pub(crate) fn access(&self) -> JavaAccess {
        self.access
    }
    pub(crate) fn kind(&self) -> TypeKind {
        self.kind
    }
    pub(crate) fn is_abstract(&self) -> bool {
        self.abstract_class
    }
    pub(crate) fn has_enclosing_instance(&self) -> bool {
        self.enclosing_instance
    }
    pub(crate) fn constructors(&self) -> &[SourceConstructorRow] {
        &self.constructors
    }
    pub(crate) fn public_runtime_noarg(&self) -> &PublicRuntimeNoarg {
        &self.public_noarg
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct NativeExecutableCatalogueSeed {
    rows: Vec<SourceClassRow>,
}

struct OriginalOwner<'a> {
    ty: &'a TypeDecl,
    top: &'a TypeDecl,
    enclosing: Option<&'a TypeDecl>,
}
fn original_owner<'a>(
    program: &'a Program,
    id: &OriginalDeclarationId,
) -> Option<OriginalOwner<'a>> {
    fn add<'a>(
        ty: &'a TypeDecl,
        top: &'a TypeDecl,
        enclosing: Option<&'a TypeDecl>,
        id: &OriginalDeclarationId,
        found: &mut Vec<OriginalOwner<'a>>,
    ) {
        if owner_id(ty) == Some(id) {
            found.push(OriginalOwner { ty, top, enclosing });
        }
        for member in &ty.members {
            if let Member::Type(child) = member {
                add(child, top, Some(ty), id, found);
            }
        }
    }
    let mut found = Vec::new();
    for ty in &program.types {
        add(ty, ty, None, id, &mut found);
    }
    (found.len() == 1).then(|| found.remove(0))
}

impl NativeExecutableCatalogueSeed {
    pub(crate) fn from_emitted_program(
        program: &Program,
        emission: &SourceEmissionPlan,
    ) -> Result<Self, String> {
        let mut units = Vec::<(Arc<str>, crate::parser::ParsedProgram)>::new();
        let mut rows = Vec::<SourceClassRow>::new();
        for current in declarations(program) {
            if !emission.contains_exact_named_declaration(current) {
                continue;
            }
            let id = owner_id(current)
                .ok_or("emitted SOURCE catalogue class has no original identity")?;
            let text = id.original_source_arc();
            let position =
                if let Some(position) = units.iter().position(|(source, _)| source == &text) {
                    position
                } else {
                    let parsed = crate::parser::parse_java_source(&text);
                    if parsed.diagnostics.has_errors() {
                        return Err("SOURCE catalogue original unit cannot be parsed".into());
                    }
                    units.push((text, parsed));
                    units.len() - 1
                };
            let original_program = &units[position].1.program;
            let original = original_owner(original_program, id)
                .ok_or("SOURCE catalogue owner is not an original named declaration")?;
            let names = current.source_names.as_ref().unwrap();
            let original_names = original
                .ty
                .source_names
                .as_ref()
                .ok_or("original SOURCE catalogue owner has no binary name")?;
            if names != original_names
                || current.kind != original.ty.kind
                || access(&current.modifiers)? != access(&original.ty.modifiers)?
                || current.modifiers.contains(&Modifier::Abstract)
                    != original.ty.modifiers.contains(&Modifier::Abstract)
                || current.modifiers.contains(&Modifier::Static)
                    != original.ty.modifiers.contains(&Modifier::Static)
            {
                return Err(
                    "SOURCE catalogue owner metadata differs from its original declaration".into(),
                );
            }
            if rows
                .iter()
                .any(|row| row.binary == names.binary || row.owner.id == *id)
            {
                return Err("duplicate SOURCE catalogue binary name or original owner".into());
            }
            let enclosing_instance = original
                .enclosing
                .is_some_and(|parent| original.ty.has_enclosing_instance_in(parent.kind));
            let owner = OwnerSnapshot {
                id: id.clone(),
                declaration: Arc::new(current.clone()),
            };
            let current_ctors = current
                .members
                .iter()
                .filter_map(|m| {
                    if let Member::Constructor(c) = m {
                        Some(c)
                    } else {
                        None
                    }
                })
                .collect::<Vec<_>>();
            let original_ctors = original
                .ty
                .members
                .iter()
                .filter_map(|m| {
                    if let Member::Constructor(c) = m {
                        Some(c)
                    } else {
                        None
                    }
                })
                .collect::<Vec<_>>();
            if current_ctors.len() != original_ctors.len() {
                return Err(
                    "SOURCE catalogue constructor inventory differs from original declaration"
                        .into(),
                );
            }
            let runtime_model = matches!(current.kind, TypeKind::Class | TypeKind::Interface);
            let mut constructors = Vec::new();
            let mut constructor_ids = Vec::new();
            for ctor in current_ctors {
                let Some(member_id) = constructor_id(id, ctor) else {
                    // Record canonical/compact constructors can be parser
                    // materializations without a declared constructor ID. Keep
                    // their owner snapshot and explicit unsupported model; do
                    // not fabricate a source member or constructor absence.
                    if !runtime_model {
                        continue;
                    }
                    return Err(
                        "SOURCE catalogue constructor has no direct original member identity"
                            .into(),
                    );
                };
                if constructor_ids.contains(member_id) {
                    return Err("duplicate SOURCE catalogue constructor identity".into());
                }
                constructor_ids.push(member_id.clone());
                let mut matches = original_ctors
                    .iter()
                    .copied()
                    .filter(|original| constructor_id(id, original) == Some(member_id));
                let original_ctor = matches
                    .next()
                    .ok_or("SOURCE catalogue constructor does not belong to original owner")?;
                if matches.next().is_some()
                    || access(&ctor.modifiers)? != access(&original_ctor.modifiers)?
                    || ctor.params.len() != original_ctor.params.len()
                    || ctor
                        .params
                        .iter()
                        .map(|p| p.is_varargs)
                        .ne(original_ctor.params.iter().map(|p| p.is_varargs))
                {
                    return Err(
                        "SOURCE catalogue constructor header differs from original declaration"
                            .into(),
                    );
                }
                constructors.push(SourceConstructorRow {
                    target: ValidatedSourceConstructorTarget {
                        owner: owner.clone(),
                        origin: ConstructorOrigin::Declared {
                            id: member_id.clone(),
                            declaration: Arc::new(ctor.clone()),
                        },
                    },
                    access: access(&original_ctor.modifiers)?,
                    runtime_parameter_count: runtime_model
                        .then_some(ctor.params.len() + usize::from(enclosing_instance)),
                    varargs: ctor.params.iter().any(|p| p.is_varargs),
                });
            }
            let class_access = if original
                .enclosing
                .is_some_and(|parent| parent.kind == TypeKind::Interface)
            {
                JavaAccess::Public
            } else {
                access(&original.ty.modifiers)?
            };
            if current.kind == TypeKind::Class && constructors.is_empty() {
                constructors.push(SourceConstructorRow {
                    target: ValidatedSourceConstructorTarget {
                        owner: owner.clone(),
                        origin: ConstructorOrigin::ImplicitDefault,
                    },
                    access: class_access,
                    runtime_parameter_count: Some(usize::from(enclosing_instance)),
                    varargs: false,
                });
            }
            let public_noarg = match current.kind {
                TypeKind::Record => PublicRuntimeNoarg::UnsupportedRuntimeConstructorModel(
                    "record canonical/compact constructor runtime inventory is not supplied",
                ),
                TypeKind::Enum => PublicRuntimeNoarg::UnsupportedRuntimeConstructorModel(
                    "enum synthetic constructor runtime inventory is not supplied",
                ),
                TypeKind::Interface => PublicRuntimeNoarg::ProvedNoPublicRuntimeNoarg,
                TypeKind::Class => {
                    let candidates = constructors
                        .iter()
                        .filter(|c| {
                            c.access == JavaAccess::Public && c.runtime_parameter_count == Some(0)
                        })
                        .collect::<Vec<_>>();
                    match candidates.as_slice() {
                        [] => PublicRuntimeNoarg::ProvedNoPublicRuntimeNoarg,
                        [one] => PublicRuntimeNoarg::KnownPublicNoarg(one.target.clone()),
                        _ => return Err("multiple public runtime noarg SOURCE constructors".into()),
                    }
                }
            };
            rows.push(SourceClassRow {
                owner,
                canonical: names.canonical.clone(),
                binary: names.binary.clone(),
                package: original_program.package.clone().unwrap_or_default(),
                nest_host: original
                    .top
                    .source_names
                    .as_ref()
                    .ok_or("SOURCE catalogue nest host has no binary name")?
                    .binary
                    .clone(),
                enclosing_binary: original
                    .enclosing
                    .and_then(|parent| parent.source_names.as_ref().map(|n| n.binary.clone())),
                access: class_access,
                kind: current.kind,
                abstract_class: current.modifiers.contains(&Modifier::Abstract)
                    || current.kind == TypeKind::Interface,
                enclosing_instance,
                constructors,
                public_noarg,
            });
        }
        rows.sort_by(|a, b| a.binary.cmp(&b.binary));
        Ok(Self { rows })
    }
    pub(crate) fn rows(&self) -> &[SourceClassRow] {
        &self.rows
    }
    /// Actual allocation roots only. Abstract constructor descriptors remain in
    /// rows, but reflective invocation must fail without constructing an object.
    pub(crate) fn constructor_roots(
        &self,
    ) -> impl Iterator<Item = &ValidatedSourceConstructorTarget> {
        self.rows
            .iter()
            .filter(|row| !row.abstract_class)
            .filter_map(|row| match &row.public_noarg {
                PublicRuntimeNoarg::KnownPublicNoarg(target) => Some(target),
                _ => None,
            })
    }
    pub(crate) fn replays(&self, program: &Program, emission: &SourceEmissionPlan) -> bool {
        Self::from_emitted_program(program, emission).is_ok_and(|current| current == *self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn seed(source: &str) -> (Program, SourceEmissionPlan, NativeExecutableCatalogueSeed) {
        let parsed = crate::parser::parse_java_source(source);
        assert!(!parsed.diagnostics.has_errors(), "{:?}", parsed.diagnostics);
        let mut emission = SourceEmissionPlan::default();
        emission.add_program(&parsed.program);
        let seed = NativeExecutableCatalogueSeed::from_emitted_program(&parsed.program, &emission)
            .unwrap();
        (parsed.program, emission, seed)
    }
    #[test]
    fn noarg_inventory_preserves_nonpublic_abstract_and_inner_classes() {
        let (program, emission, seed) = seed(
            "package p; public class Outer { public Outer() {} public static class Default {} public class Inner { public Inner() {} } public static class Private { private Private() {} } public abstract static class Abstract { public Abstract() {} } public static class Args { public Args(String... x) {} } public interface Contract {} }",
        );
        assert!(seed.replays(&program, &emission));
        assert_eq!(seed.rows().len(), 7);
        let row = |name: &str| {
            seed.rows()
                .iter()
                .find(|r| r.binary_name() == name)
                .unwrap()
        };
        assert!(
            matches!(row("p.Outer$Default").public_runtime_noarg(), PublicRuntimeNoarg::KnownPublicNoarg(t) if t.is_implicit())
        );
        for name in [
            "p.Outer$Inner",
            "p.Outer$Private",
            "p.Outer$Args",
            "p.Outer$Contract",
        ] {
            assert_eq!(
                row(name).public_runtime_noarg(),
                &PublicRuntimeNoarg::ProvedNoPublicRuntimeNoarg
            );
        }
        assert!(row("p.Outer$Inner").has_enclosing_instance());
        assert_eq!(
            row("p.Outer$Inner").constructors()[0].runtime_parameter_count(),
            Some(1)
        );
        assert!(matches!(
            row("p.Outer$Abstract").public_runtime_noarg(),
            PublicRuntimeNoarg::KnownPublicNoarg(_)
        ));
        assert_eq!(seed.constructor_roots().count(), 2);
        for target in seed.constructor_roots() {
            assert!(target.resolve(&program).is_some());
        }
    }
    #[test]
    fn declaration_targets_reject_body_mutation_and_member_transplant() {
        let (mut program, emission, seed) =
            seed("package p; public class A { public A() {} } class B { B() {} }");
        let target = seed.constructor_roots().next().unwrap();
        assert!(
            target
                .member_id()
                .unwrap()
                .is_direct_constructor_of(target.owner_id())
        );
        let changed = program.types[0]
            .members
            .iter_mut()
            .find_map(|m| {
                if let Member::Constructor(c) = m {
                    Some(c)
                } else {
                    None
                }
            })
            .unwrap();
        changed
            .body
            .as_mut()
            .unwrap()
            .statements
            .push(crate::java_ir::Stmt::Return(None));
        assert!(target.resolve(&program).is_none());
        assert!(!seed.replays(&program, &emission));
        let foreign = program.types[1]
            .members
            .iter()
            .find(|m| matches!(m, Member::Constructor(_)))
            .unwrap()
            .clone();
        program.types[0].members[0] = foreign;
        assert!(NativeExecutableCatalogueSeed::from_emitted_program(&program, &emission).is_err());
    }
    #[test]
    fn nonemitted_same_name_source_cannot_borrow_catalogue_identity() {
        let (original, emission, _) = seed("package p; public class A { public A() {} }");
        let foreign = crate::parser::parse_java_source(
            "package p; public class A { public A() { int changed = 1; } }",
        )
        .program;
        assert_ne!(owner_id(&original.types[0]), owner_id(&foreign.types[0]));
        assert!(
            NativeExecutableCatalogueSeed::from_emitted_program(&foreign, &emission)
                .unwrap()
                .rows()
                .is_empty()
        );
    }
    #[test]
    fn interface_member_default_is_public_static_and_record_is_not_invented_absence() {
        let (_, _, seed) =
            seed("package p; public interface I { class Member {} } record R(int value) {}");
        let member = seed
            .rows()
            .iter()
            .find(|row| row.binary_name() == "p.I$Member")
            .unwrap();
        assert_eq!(member.access(), JavaAccess::Public);
        assert!(!member.has_enclosing_instance());
        assert!(matches!(
            member.public_runtime_noarg(),
            PublicRuntimeNoarg::KnownPublicNoarg(_)
        ));
        let record = seed
            .rows()
            .iter()
            .find(|row| row.binary_name() == "p.R")
            .unwrap();
        assert!(matches!(
            record.public_runtime_noarg(),
            PublicRuntimeNoarg::UnsupportedRuntimeConstructorModel(_)
        ));
    }
}
