//! Immutable original-javac constructor selections. These observations prove a
//! selected declaration/access context, never allocation or a physical JVM ABI.
use super::*;
use crate::{diagnostics::Span, java_ir::{Member, TypeDecl}};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ConstructorEdgeKind { New, This, Super, ImplicitSuper }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ConstructorTargetOrigin { Class, SourceDeclared, SourceImplicitDefault, SourceUnpositioned }
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct OwnedConstructorEdge {
    source: PathBuf,
    default_caller: bool,
    caller: Option<OriginalDeclarationId>,
    caller_owner: Option<OriginalDeclarationId>,
    caller_binary: String,
    kind: ConstructorEdgeKind,
    site: Option<Span>,
    target_binary: String,
    target_module: String,
    target_origin: ConstructorTargetOrigin,
    target_declaration: Option<OriginalDeclarationId>,
    target_owner: Option<OriginalDeclarationId>,
    descriptor: String,
    modifiers: Vec<String>,
    owner_modifiers: Vec<String>,
    caller_package: String,
    caller_module: String,
    caller_nest: String,
    target_nest: String,
    target_nesting: String,
}

/// Borrowed only from an actual completed owned analysis and exact original
/// caller. Declared erasure omits synthetic outer/enum/capture parameters.
#[derive(Debug, Clone, Copy)]
pub(crate) struct VerifiedConstructorSelection<'a> { observation: &'a OwnedConstructorEdge }
impl VerifiedConstructorSelection<'_> {
    pub(crate) fn kind(&self) -> ConstructorEdgeKind { self.observation.kind }
    pub(crate) fn caller(&self) -> &OriginalDeclarationId { self.observation.caller.as_ref().unwrap() }
    pub(crate) fn caller_owner(&self) -> &OriginalDeclarationId { self.observation.caller_owner.as_ref().unwrap() }
    pub(crate) fn caller_binary_owner(&self) -> &str { &self.observation.caller_binary }
    pub(crate) fn target_binary_owner(&self) -> &str { &self.observation.target_binary }
    pub(crate) fn target_module(&self) -> &str { &self.observation.target_module }
    pub(crate) fn target_origin(&self) -> ConstructorTargetOrigin { self.observation.target_origin }
    pub(crate) fn target_source_declaration(&self) -> Option<&OriginalDeclarationId> { self.observation.target_declaration.as_ref() }
    pub(crate) fn target_source_owner(&self) -> Option<&OriginalDeclarationId> { self.observation.target_owner.as_ref() }
    pub(crate) fn declared_erasure_descriptor(&self) -> &str { &self.observation.descriptor }
    pub(crate) fn modifiers(&self) -> &[String] { &self.observation.modifiers }
    pub(crate) fn owner_modifiers(&self) -> &[String] { &self.observation.owner_modifiers }
    pub(crate) fn caller_package(&self) -> &str { &self.observation.caller_package }
    pub(crate) fn caller_module(&self) -> &str { &self.observation.caller_module }
    pub(crate) fn caller_nest_host(&self) -> &str { &self.observation.caller_nest }
    pub(crate) fn target_nest_host(&self) -> &str { &self.observation.target_nest }
    pub(crate) fn target_nesting(&self) -> &str { &self.observation.target_nesting }
    pub(crate) fn original_site(&self) -> Option<Span> { self.observation.site }
}

fn source_path(uri: &str, sources: &BTreeMap<PathBuf, String>) -> Result<PathBuf, String> {
    let path = uri.strip_prefix("file://").ok_or("constructor source URI is not file")?;
    if path.contains('%') { return Err("encoded constructor source URI not admitted".into()); }
    let path = PathBuf::from(path).canonicalize().map_err(|error| error.to_string())?;
    sources.contains_key(&path).then_some(path).ok_or("unlisted constructor source".into())
}
fn source_span(source: &str, fields: &[String], first: usize) -> Result<Span, String> {
    let start = fields[first].parse::<usize>().map_err(|_| "bad constructor start")?;
    let end = fields[first + 1].parse::<usize>().map_err(|_| "bad constructor end")?;
    let start = utf16_to_original_utf8(source, start).ok_or("constructor start outside original unit")?;
    let end = utf16_to_original_utf8(source, end).ok_or("constructor end outside original unit")?;
    if start >= end || source.get(start..end) != Some(fields[first + 2].as_str()) {
        return Err("constructor original slice mismatch".into());
    }
    Ok(Span::new(start, end))
}
fn modifiers(value: &str) -> Result<Vec<String>, String> {
    let result = if value.is_empty() { vec![] } else { value.split(',').map(str::to_string).collect::<Vec<_>>() };
    if !result.windows(2).all(|pair| pair[0] < pair[1]) || result.iter().any(|modifier| !matches!(modifier.as_str(),
        "PUBLIC"|"PROTECTED"|"PRIVATE"|"ABSTRACT"|"DEFAULT"|"STATIC"|"SEALED"|"NON_SEALED"|"FINAL"|"TRANSIENT"|"VOLATILE"|"SYNCHRONIZED"|"NATIVE"|"STRICTFP")) {
        return Err("invalid constructor modifier inventory".into());
    }
    if result.iter().filter(|modifier| matches!(modifier.as_str(),"PUBLIC"|"PROTECTED"|"PRIVATE")).count() > 1 {
        return Err("conflicting constructor access flags".into());
    }
    Ok(result)
}
fn valid_descriptor(value: &str) -> bool {
    fn field(bytes: &[u8], at: &mut usize) -> bool {
        let mut arrays = 0;
        while bytes.get(*at) == Some(&b'[') {
            arrays += 1; *at += 1;
            if arrays > 255 { return false; }
        }
        if *at >= bytes.len() { return false; }
        let code = bytes[*at]; *at += 1;
        match code {
            b'B'|b'C'|b'D'|b'F'|b'I'|b'J'|b'S'|b'Z' => true,
            b'L' => {
                let start = *at;
                while *at < bytes.len() && bytes[*at] != b';' {
                    if matches!(bytes[*at], b'.'|b'['|b'('|b')'|b'<'|b'>'|b':') || bytes[*at].is_ascii_control() || bytes[*at].is_ascii_whitespace() { return false; }
                    *at += 1;
                }
                if *at == start || *at >= bytes.len() || bytes[start] == b'/' || bytes[*at-1] == b'/'
                    || bytes[start..*at].windows(2).any(|pair|pair==b"//") { return false; }
                *at += 1; true
            }
            _ => false,
        }
    }
    let bytes = value.as_bytes();
    if bytes.first() != Some(&b'(') { return false; }
    let mut at = 1;
    while bytes.get(at).is_some_and(|byte| *byte != b')') { if !field(bytes, &mut at) { return false; } }
    bytes.get(at..) == Some(b")V".as_slice())
}
fn named_owner<'a>(types: &'a [TypeDecl], span: Span) -> Option<(&'a TypeDecl, &'a TypeDecl)> {
    fn nested<'a>(owner: &'a TypeDecl, top: &'a TypeDecl, span: Span, out: &mut Vec<(&'a TypeDecl, &'a TypeDecl)>) {
        if owner.span == span { out.push((owner, top)); }
        for member in &owner.members { if let Member::Type(child) = member { nested(child, top, span, out); } }
    }
    let mut found = Vec::new();
    for top in types { nested(top, top, span, &mut found); }
    let first = *found.first()?; (found.len() == 1).then_some(first)
}
fn owner_identity(parsed: &crate::parser::ParsedProgram, span: Span, binary: &str, nest: &str) -> Result<Option<OriginalDeclarationId>, String> {
    let Some((owner, top)) = named_owner(&parsed.program.types, span) else { return Ok(None); };
    if owner.source_names.as_ref().map(|names| names.binary.as_str()) != Some(binary)
        || top.source_names.as_ref().map(|names| names.binary.as_str()) != Some(nest) {
        return Err("constructor binary/nest owner disagrees with original declaration".into());
    }
    Ok(parsed.original_syntax.named_type_declaration_at(span).cloned())
}

pub(super) fn parse_observation(default_caller: bool, fields: &[String], sources: &BTreeMap<PathBuf, String>,
    parsed: &mut BTreeMap<PathBuf, crate::parser::ParsedProgram>) -> Result<OwnedConstructorEdge, String> {
    if fields.len() != 32 || fields[31] != "DECLARED_ERASURE" { return Err("invalid constructor edge version/columns".into()); }
    let source = source_path(&fields[0], sources)?;
    let text = &sources[&source];
    let owner_span = source_span(text, fields, 6)?;
    let written_caller = match (default_caller, fields[1].as_str()) {
        (true, "IMPLICIT_DEFAULT") if fields[2..5].iter().all(String::is_empty) => None,
        (false, "CONSTRUCTOR" | "METHOD") => {
            let span = source_span(text, fields, 2)?;
            if !(owner_span.start() < span.start() && span.end() < owner_span.end()) {
                return Err("constructor caller outside lexical owner".into());
            }
            let kind = if fields[1] == "CONSTRUCTOR" { "constructor_declaration" } else { "method_declaration" };
            Some((span, kind))
        }
        _ => return Err("invalid constructor caller kind or coordinates".into()),
    };
    let kind = match fields[9].as_str() { "NEW"=>ConstructorEdgeKind::New,"THIS"=>ConstructorEdgeKind::This,
        "SUPER"=>ConstructorEdgeKind::Super,"IMPLICIT_SUPER"=>ConstructorEdgeKind::ImplicitSuper,_=>return Err("invalid constructor edge kind".into()) };
    let site = if kind == ConstructorEdgeKind::ImplicitSuper {
        if fields[10..13].iter().any(|field| !field.is_empty()) {
            return Err("implicit super fabricated a source site".into());
        }
        None
    } else {
        let Some((caller_span, _)) = written_caller else {
            return Err("default constructor requires an implicit super edge".into());
        };
        let site = source_span(text, fields, 10)?;
        if site.start() < caller_span.start() || site.end() > caller_span.end() {
            return Err("constructor site outside caller".into());
        }
        Some(site)
    };
    if kind != ConstructorEdgeKind::New
        && written_caller.is_some_and(|(_, kind)| kind != "constructor_declaration")
    {
        return Err("constructor chain caller is not a constructor".into());
    }
    if !valid_descriptor(&fields[16]) || fields[13].is_empty() || fields[28].is_empty() || fields[29].is_empty()
        || !matches!(fields[30].as_str(), "TOP_LEVEL"|"MEMBER"|"LOCAL"|"ANONYMOUS") {
        return Err("invalid constructor target descriptor/owner".into());
    }
    let constructor_modifiers = modifiers(&fields[17])?;
    let owner_modifiers = modifiers(&fields[18])?;
    parsed.entry(source.clone()).or_insert_with(|| crate::parser::parse_java_source(text));
    let unit = &parsed[&source];
    let caller_owner = owner_identity(unit, owner_span, &fields[5], &fields[28])?;
    if unit.program.package.as_deref().unwrap_or("") != fields[26] { return Err("constructor caller package mismatch".into()); }
    if default_caller && (caller_owner.is_none()
        || named_owner(&unit.program.types, owner_span).is_none_or(|(owner, _)| {
            owner.kind != crate::java_ir::TypeKind::Class
                || owner.members.iter().any(|member| matches!(member, Member::Constructor(_)))
        }))
    {
        return Err("default constructor lacks an exact constructor-free class declaration".into());
    }
    let caller = written_caller.and_then(|(span, kind)| {
        unit.original_syntax.named_declaration_at(span, kind).cloned().filter(|id|
            caller_owner.as_ref().is_some_and(|owner| {
                if kind == "constructor_declaration" { id.is_direct_constructor_of(owner) }
                else { id.is_direct_method_of(owner) }
            }))
    });
    let target_origin = match fields[15].as_str() { "CLASS"=>ConstructorTargetOrigin::Class,
        "SOURCE_DECLARED"=>ConstructorTargetOrigin::SourceDeclared,"SOURCE_IMPLICIT_DEFAULT"=>ConstructorTargetOrigin::SourceImplicitDefault,
        "SOURCE_UNPOSITIONED"=>ConstructorTargetOrigin::SourceUnpositioned,_=>return Err("invalid constructor target origin".into()) };
    let (target_owner, target_declaration) = if target_origin == ConstructorTargetOrigin::Class {
        if fields[19..26].iter().any(|field| !field.is_empty()) { return Err("CLASS constructor has forged SOURCE declaration".into()); }
        (None, None)
    } else {
        let path = source_path(&fields[19], sources)?; let target_text = &sources[&path];
        let target_span = source_span(target_text, fields, 23)?;
        parsed.entry(path.clone()).or_insert_with(|| crate::parser::parse_java_source(target_text));
        let unit = &parsed[&path];
        let owner = owner_identity(unit, target_span, &fields[13], &fields[29])?;
        let declaration = if target_origin == ConstructorTargetOrigin::SourceDeclared {
            let span = source_span(target_text, fields, 20)?;
            if !(target_span.start() < span.start() && span.end() < target_span.end()) { return Err("selected constructor outside original owner".into()); }
            unit.original_syntax.named_declaration_at(span,"constructor_declaration").cloned()
                .filter(|id| owner.as_ref().is_some_and(|owner| id.is_direct_constructor_of(owner)))
        } else {
            if fields[20..23].iter().any(|field| !field.is_empty()) { return Err("unpositioned constructor fabricated a declaration".into()); } None
        };
        (owner, declaration)
    };
    Ok(OwnedConstructorEdge { source, default_caller, caller, caller_owner, caller_binary:fields[5].clone(), kind, site,
        target_binary:fields[13].clone(), target_module:fields[14].clone(),target_origin,target_declaration,target_owner,
        descriptor:fields[16].clone(),modifiers:constructor_modifiers,owner_modifiers,caller_package:fields[26].clone(),
        caller_module:fields[27].clone(),caller_nest:fields[28].clone(),target_nest:fields[29].clone(),target_nesting:fields[30].clone() })
}

impl VerifiedOriginalEnvironment {
    fn selected_constructor_observation<'a>(&'a self, unit: &Path, caller: &OriginalDeclarationId,
        kind: ConstructorEdgeKind, site: Option<Span>) -> Result<Option<VerifiedConstructorSelection<'a>>, String> {
        self.validate_unchanged()?;
        let unit = unit.canonicalize().map_err(|error| error.to_string())?;
        if self.sources.get(&unit).is_none_or(|source| source.as_str() != caller.unit.as_ref()) { return Ok(None); }
        let mut rows = self.constructor_edges.iter().filter(|row| row.source == unit
            && row.caller.as_ref() == Some(caller) && row.kind == kind && row.site == site);
        let Some(row) = rows.next() else { return Ok(None); };
        if rows.next().is_some() { return Err("ambiguous original constructor edge".into()); }
        if row.caller_owner.is_none() || row.target_origin == ConstructorTargetOrigin::SourceDeclared && row.target_declaration.is_none() { return Ok(None); }
        Ok(Some(VerifiedConstructorSelection { observation:row }))
    }
    pub(super) fn constructor_chain_selection_snapshot(
        &self,
        unit: &Path,
        caller: &OriginalDeclarationId,
        kind: ConstructorEdgeKind,
    ) -> Result<Option<VerifiedConstructorSelection<'_>>, String> {
        if caller.kind != "constructor_declaration"
            || !matches!(kind, ConstructorEdgeKind::This | ConstructorEdgeKind::Super)
            || self
                .sources
                .get(unit)
                .is_none_or(|source| source.as_str() != caller.unit.as_ref())
        {
            return Ok(None);
        }
        let mut rows = self.constructor_edges.iter().filter(|row| {
            row.source == unit && row.caller.as_ref() == Some(caller) && row.kind == kind
        });
        let Some(row) = rows.next() else {
            return Ok(None);
        };
        if rows.next().is_some() {
            return Err("ambiguous original constructor chain".into());
        }
        if row.site.is_none()
            || row.caller_owner.is_none()
            || row.target_origin == ConstructorTargetOrigin::SourceDeclared
                && row.target_declaration.is_none()
        {
            return Ok(None);
        }
        Ok(Some(VerifiedConstructorSelection { observation: row }))
    }
    // Preparation owns the surrounding full environment freshness bookends.
    // Keep the older explicit-chain snapshot API's contract unchanged.
    fn constructor_chain_selection_for_preparation_snapshot(
        &self, unit: &Path, caller: &OriginalDeclarationId, kind: ConstructorEdgeKind,
    ) -> Result<Option<VerifiedConstructorSelection<'_>>, String> {
        if caller.kind != "constructor_declaration" || kind == ConstructorEdgeKind::New
            || self.sources.get(unit).is_none_or(|source| source.as_str() != caller.unit.as_ref()) {
            return Ok(None);
        }
        let mut rows = self.constructor_edges.iter().filter(|row|
            row.source == unit && row.caller.as_ref() == Some(caller) && row.kind == kind);
        let Some(row) = rows.next() else { return Ok(None); };
        if rows.next().is_some() { return Err("ambiguous original constructor chain".into()); }
        if row.caller_owner.is_none()
            || (kind == ConstructorEdgeKind::ImplicitSuper) != row.site.is_none()
            || row.target_origin == ConstructorTargetOrigin::SourceDeclared && row.target_declaration.is_none() {
            return Ok(None);
        }
        Ok(Some(VerifiedConstructorSelection { observation: row }))
    }
    pub(crate) fn constructor_chain_selection(&self, unit: &Path, caller: &OriginalDeclarationId,
        kind: ConstructorEdgeKind) -> Result<Option<VerifiedConstructorSelection<'_>>, String> {
        if caller.kind != "constructor_declaration" || kind == ConstructorEdgeKind::New { return Ok(None); }
        // Explicit chain syntax has a real site but is uniquely selected by
        // original caller + chain kind. Never infer a missing implicit edge.
        self.validate_unchanged()?;
        let path = unit.canonicalize().map_err(|error| error.to_string())?;
        let mut matching = self.constructor_edges.iter().filter(|row| row.source == path && row.caller.as_ref() == Some(caller) && row.kind == kind);
        let Some(row) = matching.next() else { return Ok(None); };
        if matching.next().is_some() { return Err("ambiguous original constructor chain".into()); }
        self.selected_constructor_observation(unit, caller, kind, row.site)
    }
    pub(crate) fn constructor_new_selection(&self, unit: &Path, caller: &OriginalDeclarationId,
        site: Span) -> Result<Option<VerifiedConstructorSelection<'_>>, String> {
        self.selected_constructor_observation(unit, caller, ConstructorEdgeKind::New, Some(site))
    }
}

#[cfg(test)]
#[path = "../original_constructor_selection_tests.rs"]
mod tests;

/// A retained declaration selection, never an allocation, effects or native
/// executable grant. Its key is the original source executable and exact site;
/// neither argument types nor the rendered owner can manufacture this receipt.
#[derive(Debug, Clone)]
pub(crate) struct PreparedOriginalConstructorSelection {
    path: PathBuf,
    role: OriginalTypeUnitRole,
    context: OriginalExecutableContext,
    kind: ConstructorEdgeKind,
    site: Option<Span>,
    target_binary: String,
    target_module: String,
    target_origin: ConstructorTargetOrigin,
    target_declaration: Option<OriginalDeclarationId>,
    target_owner: Option<OriginalDeclarationId>,
    descriptor: String,
    // Already observed by the owned protocol; retain instead of discarding
    // access and lexical owner information during internal publication.
    modifiers: Vec<String>,
    owner_modifiers: Vec<String>,
    caller_owner: Option<OriginalDeclarationId>,
    anonymous_method_owner: Option<OriginalAnonymousClassId>,
}
impl PreparedOriginalConstructorSelection {
    pub(crate) fn modifiers(&self) -> &[String] { &self.modifiers }
    pub(crate) fn owner_modifiers(&self) -> &[String] { &self.owner_modifiers }
    pub(crate) fn caller_owner(&self) -> Option<&OriginalDeclarationId> { self.caller_owner.as_ref() }
    pub(crate) fn kind(&self) -> ConstructorEdgeKind { self.kind }
    pub(crate) fn context(&self) -> &OriginalExecutableContext { &self.context }
    pub(crate) fn original_site(&self) -> Option<Span> { self.site }
    pub(crate) fn target_binary_owner(&self) -> &str { &self.target_binary }
    pub(crate) fn target_module(&self) -> &str { &self.target_module }
    pub(crate) fn target_origin(&self) -> ConstructorTargetOrigin { self.target_origin }
    pub(crate) fn target_source_declaration(&self) -> Option<&OriginalDeclarationId> { self.target_declaration.as_ref() }
    pub(crate) fn target_source_owner(&self) -> Option<&OriginalDeclarationId> { self.target_owner.as_ref() }
    pub(crate) fn declared_erasure_descriptor(&self) -> &str { &self.descriptor }
}

/// A javac-selected super call in a generated default constructor.
pub(crate) struct PreparedDefaultSuperSelection<'a>(&'a OwnedConstructorEdge);
impl PreparedDefaultSuperSelection<'_> {
    pub(crate) fn target_binary_owner(&self) -> &str { &self.0.target_binary }
    pub(crate) fn target_module(&self) -> &str { &self.0.target_module }
    pub(crate) fn target_origin(&self) -> ConstructorTargetOrigin { self.0.target_origin }
    pub(crate) fn target_source_owner(&self) -> Option<&OriginalDeclarationId> { self.0.target_owner.as_ref() }
    pub(crate) fn target_source_declaration(&self) -> Option<&OriginalDeclarationId> { self.0.target_declaration.as_ref() }
    pub(crate) fn declared_erasure_descriptor(&self) -> &str { &self.0.descriptor }
}

/// Captured only after the complete raw path/role/source/program census has
/// joined an owned analysis. Missing observations stay missing. In particular,
/// implicit super edges are retained only when actually reported by javac.
#[derive(Debug)]
pub(crate) struct PreparedOriginalConstructorSelections {
    environment: Arc<VerifiedOriginalEnvironment>,
    rows: Vec<PreparedOriginalConstructorSelection>,
    default_supers: Vec<OwnedConstructorEdge>,
}
impl PreparedOriginalConstructorSelections {
    pub(crate) fn default_super_for_class_snapshot(
        &self, class: &OriginalDeclarationId,
    ) -> Result<Option<PreparedDefaultSuperSelection<'_>>, String> {
        let mut rows = self.default_supers.iter().filter(|row| row.caller_owner.as_ref() == Some(class));
        let row = rows.next();
        if rows.next().is_some() {
            return Err("duplicate prepared default-constructor super selection".into());
        }
        Ok(row.map(PreparedDefaultSuperSelection))
    }

    pub(crate) fn new_context_for_owner_snapshot(&self, owner: &OriginalDeclarationId,
        site: Span,
    ) -> Result<Option<&OriginalExecutableContext>, String> {
        if site.start() < owner.start || site.end() > owner.end { return Ok(None); }
        let mut rows = self.rows.iter().filter(|row| row.kind == ConstructorEdgeKind::New
            && row.site == Some(site) && row.context.original_source() == owner.unit.as_ref()
            && match &row.context {
                OriginalExecutableContext::NamedCallable(caller) => caller.is_direct_method_of(owner)
                    || caller.is_direct_constructor_of(owner),
                OriginalExecutableContext::FieldInitializer { field, .. } => field.is_direct_field_of(owner),
                OriginalExecutableContext::InitializerBlock { owner: selected, .. } => selected == owner,
            });
        let selected = rows.next();
        if rows.next().is_some() { return Err("ambiguous original constructor site for source owner".into()); }
        Ok(selected.map(|row| &row.context))
    }
    pub(crate) fn validate_environment(&self) -> Result<(), String> { self.environment.validate_unchanged() }
    pub(crate) fn anonymous_allocation_descriptor_snapshot(
        &self, context: &OriginalExecutableContext, site: Span, anonymous: &VerifiedAnonymousClass,
    ) -> Result<Option<&str>, String> {
        self.environment.anonymous_allocation_descriptor_snapshot(context, site, anonymous)
    }
    // Used only after a checked replay scope has authenticated the current
    // complete program. Unit path/role are retained, never supplied by a caller.
    pub(crate) fn selection_in_context_snapshot(&self, context: &OriginalExecutableContext,
        kind: ConstructorEdgeKind, site: Option<Span>,
    ) -> Result<Option<&PreparedOriginalConstructorSelection>, String> {
        let mut rows = self.rows.iter().filter(|row| &row.context == context && row.kind == kind
            && row.anonymous_method_owner.is_none()
            && (kind != ConstructorEdgeKind::New || row.site == site));
        let selected = rows.next();
        if rows.next().is_some() { return Err("ambiguous original constructor context across captured units".into()); }
        Ok(selected)
    }
    pub(crate) fn new_selection_for_anonymous_method_snapshot(
        &self,
        owner: &OriginalAnonymousClassId,
        context: &OriginalExecutableContext,
        site: Span,
    ) -> Result<Option<&PreparedOriginalConstructorSelection>, String> {
        let mut rows = self.rows.iter().filter(|row| {
            row.kind == ConstructorEdgeKind::New
                && row.anonymous_method_owner.as_ref() == Some(owner)
                && &row.context == context
                && row.site == Some(site)
        });
        let selected = rows.next();
        if rows.next().is_some() {
            return Err("ambiguous original anonymous constructor site across captured units".into());
        }
        Ok(selected)
    }
    pub(crate) fn new_selection(&self, path: &Path, role: OriginalTypeUnitRole,
        context: &OriginalExecutableContext, site: Span,
    ) -> Result<Option<&PreparedOriginalConstructorSelection>, String> {
        self.selection(path, role, context, ConstructorEdgeKind::New, Some(site))
    }
    pub(crate) fn chain_selection(&self, path: &Path, role: OriginalTypeUnitRole,
        caller: &OriginalDeclarationId, kind: ConstructorEdgeKind, site: Option<Span>,
    ) -> Result<Option<&PreparedOriginalConstructorSelection>, String> {
        if caller.kind != "constructor_declaration" || kind == ConstructorEdgeKind::New { return Ok(None); }
        self.selection(path, role, &OriginalExecutableContext::NamedCallable(caller.clone()), kind, site)
    }
    /// ConstructorInvocation currently has no attached source-site token. One
    /// exact original constructor can nevertheless have only one selected
    /// chain of a given kind. Return its observed site; never invent one from
    /// arity or infer an unreported implicit-super invocation.
    pub(crate) fn chain_selection_for_caller(&self, path: &Path, role: OriginalTypeUnitRole,
        caller: &OriginalDeclarationId, kind: ConstructorEdgeKind,
    ) -> Result<Option<&PreparedOriginalConstructorSelection>, String> {
        if caller.kind != "constructor_declaration" || kind == ConstructorEdgeKind::New { return Ok(None); }
        self.environment.validate_unchanged()?;
        let path = path.canonicalize().map_err(|error| error.to_string())?;
        let context = OriginalExecutableContext::NamedCallable(caller.clone());
        let mut rows = self.rows.iter().filter(|row| row.path == path && row.role == role
            && row.context == context && row.kind == kind);
        let selected = rows.next();
        if rows.next().is_some() { return Err("ambiguous prepared original constructor chain".into()); }
        Ok(selected)
    }
    fn selection(&self, path: &Path, role: OriginalTypeUnitRole,
        context: &OriginalExecutableContext, kind: ConstructorEdgeKind, site: Option<Span>,
    ) -> Result<Option<&PreparedOriginalConstructorSelection>, String> {
        self.environment.validate_unchanged()?;
        let path = path.canonicalize().map_err(|error| error.to_string())?;
        let mut rows = self.rows.iter().filter(|row| row.path == path && row.role == role
            && &row.context == context && row.kind == kind && row.site == site
            && row.anonymous_method_owner.is_none());
        let selected = rows.next();
        if rows.next().is_some() { return Err("ambiguous prepared original constructor selection".into()); }
        Ok(selected)
    }
}
impl OriginalTypeSelectionCensus<'_> {
    pub(crate) fn constructor_selections(&self) -> Result<PreparedOriginalConstructorSelections, String> {
        let environment = &self.context.environment;
        environment.validate_unchanged()?;
        let mut rows = Vec::new();
        let mut default_supers = Vec::new();
        for index in &self.association {
            let unit = &self.context.units[*index];
            let parsed = crate::parser::parse_exact_original(&unit.source, &unit.program)
                .ok_or("constructor selection requires the exact original parser image")?;
            // EXE NEW observations also cover field and initializer contexts;
            // constructor-edge rows alone intentionally do not cover those.
            for (context, site) in &parsed.original_syntax.executable_new_sites {
                let ordinary = environment.executable_selection_snapshot(&unit.path, context, *site, "NEW")?;
                let (selected, anonymous_method_owner) = if let Some(selected) = ordinary {
                    (selected, None)
                } else if let Some((selected, owner)) = environment.anonymous_constructor_selection_snapshot(&unit.path, context, *site)? {
                    (selected, Some(owner.clone()))
                } else {
                    continue;
                };
                let target_origin = match selected.target_origin() {
                    "CLASS" => ConstructorTargetOrigin::Class,
                    "SOURCE_DECLARED" => ConstructorTargetOrigin::SourceDeclared,
                    "SOURCE_IMPLICIT_DEFAULT" => ConstructorTargetOrigin::SourceImplicitDefault,
                    "SOURCE_UNPOSITIONED" => ConstructorTargetOrigin::SourceUnpositioned,
                    _ => return Err("unknown verified constructor target origin".into()),
                };
                rows.push(PreparedOriginalConstructorSelection {
                    path: unit.path.clone(), role: unit.role, context: context.clone(),
                    kind: ConstructorEdgeKind::New, site: Some(*site),
                    target_binary: selected.target_binary_owner().to_owned(), target_module: selected.target_module().to_owned(),
                    target_origin, target_declaration: selected.target_source_declaration().cloned(),
                    target_owner: selected.target_source_owner().cloned(), descriptor: selected.declared_erasure_descriptor().to_owned(),
                    modifiers: selected.modifiers().to_vec(), owner_modifiers: selected.owner_modifiers().to_vec(),
                    caller_owner: None,
                    anonymous_method_owner,
                });
            }
            for edge in environment.constructor_edges.iter().filter(|edge| edge.source == unit.path && edge.kind != ConstructorEdgeKind::New) {
                if edge.default_caller {
                    if edge.target_origin != ConstructorTargetOrigin::SourceDeclared
                        || edge.target_owner.is_some() && edge.target_declaration.is_some()
                    {
                        default_supers.push(edge.clone());
                    }
                    continue;
                }
                let Some(caller) = &edge.caller else { continue; };
                let Some(selected) = environment.constructor_chain_selection_for_preparation_snapshot(&unit.path, caller, edge.kind)? else { continue; };
                rows.push(PreparedOriginalConstructorSelection {
                    path: unit.path.clone(), role: unit.role,
                    context: OriginalExecutableContext::NamedCallable(caller.clone()), kind: edge.kind, site: selected.original_site(),
                    target_binary: selected.target_binary_owner().to_owned(), target_module: selected.target_module().to_owned(),
                    target_origin: selected.target_origin(), target_declaration: selected.target_source_declaration().cloned(),
                    target_owner: selected.target_source_owner().cloned(), descriptor: selected.declared_erasure_descriptor().to_owned(),
                    modifiers: selected.modifiers().to_vec(), owner_modifiers: selected.owner_modifiers().to_vec(),
                    caller_owner: Some(selected.caller_owner().clone()),
                    anonymous_method_owner: None,
                });
            }
        }
        for (index, row) in rows.iter().enumerate() {
            if rows[..index].iter().any(|other| other.path == row.path && other.role == row.role
                && other.context == row.context && other.kind == row.kind && other.site == row.site) {
                return Err("duplicate prepared original constructor site".into());
            }
        }
        environment.validate_unchanged()?;
        Ok(PreparedOriginalConstructorSelections { environment: environment.clone(), rows, default_supers })
    }
}

#[cfg(test)]
#[path = "../original_prepared_constructor_selection_tests.rs"]
mod prepared_tests;

#[cfg(test)]
mod anonymous_method_tests {
    use super::*;
    use crate::java_ir::{Expr, Literal, Stmt};

    #[test]
    fn anonymous_constructor_requires_its_exact_creation_method_and_operand() {
        const SOURCE: &str = r#"class Anon {
            static Runnable one;
            static Runnable two;
            static {
                one = new Runnable() {
                    public void run() { throw new ArithmeticException("same"); }
                };
                two = new Runnable() {
                    public void run() { throw new ArithmeticException("same"); }
                };
            }
        }"#;
        let unique = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let scratch = std::env::temp_dir().join(format!("anonymous-constructor-{}-{unique}", std::process::id()));
        std::fs::create_dir(&scratch).unwrap();
        let path = scratch.join("Anon.java");
        std::fs::write(&path, SOURCE).unwrap();
        let parsed = crate::parser::parse_java_source(SOURCE);
        let environment = Arc::new(VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest {
            jdk_home: std::env::var_os("JAVA_HOME").map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from("/usr/lib/jvm/java-19-openjdk-amd64")),
            source_files: vec![path.clone()],
            encoding: OriginalEncoding::Utf8,
            workspace: scratch.join("analysis"),
        }).unwrap());
        let context = environment.type_selection_context(&[(path.clone(), OriginalTypeUnitRole::Primary, &parsed)]).unwrap();
        use crate::original_string_type_binding::{OriginalTypeContextBinding, PreparedNamespaceMerge};
        let mut program = parsed.program.clone();
        let receipt = crate::original_string_type_binding::bind_raw_units_with_receipt_and_original_type_context(
            &mut [(&mut program, SOURCE)], Some(OriginalTypeContextBinding {
                context: &context, units: &[(Some(path.as_path()), OriginalTypeUnitRole::Primary)],
            }),
        ).unwrap();
        let replay = receipt.seal_prepared(&program, &[&program], PreparedNamespaceMerge::PrimaryInput).unwrap();
        let symbols = crate::resolve::source_symbols_from_prepared_original_types(&program, Arc::clone(&replay)).unwrap();
        let resolved = crate::resolve::resolve_prepared_program_with_source_symbols_and_facts(
            &program, crate::diagnostics::DiagnosticBag::new(), &symbols, &crate::stdlib::rust_stdlib_signature_facts(),
        );
        assert!(!resolved.diagnostics.has_errors(), "{:?}", resolved.diagnostics);
        let program = &resolved.program;
        let scope = replay.constructor_body_scope(&program).unwrap().unwrap();
        let owner = &program.types[0];
        let initializer = crate::class_initialization::initializer(owner).unwrap();
        let [Stmt::Block(synthetic)] = initializer.body.as_ref().unwrap().statements.as_slice() else {
            panic!("expected a single static block copy");
        };
        let [original] = owner.static_init_blocks.as_slice() else {
            panic!("expected the preserved original static block");
        };
        assert!(!std::ptr::eq(synthetic, &original.block));
        assert!(crate::original_java_authority::exact_block_image(synthetic, &original.block));
        let frames = synthetic.statements.iter().filter_map(|statement| {
            let Stmt::Assign { value: creation @ Expr::New { body: Some(members), .. }, .. } = statement else {
                return None;
            };
            let [Member::Method(method)] = members.as_slice() else { return None; };
            let [Stmt::Throw(raised)] = method.body.as_ref()?.statements.as_slice() else { return None; };
            Some((creation, method, raised))
        }).collect::<Vec<_>>();
        let [(first, first_method, first_throw), (second, _, second_throw)] = frames.as_slice() else {
            panic!("expected two direct anonymous method frames");
        };
        let selected = scope.new_selection_for_anonymous_method(first, first_method, first_throw)
            .unwrap().unwrap();
        assert_eq!(selected.original_selection().target_binary_owner(), "java.lang.ArithmeticException");
        assert_eq!(selected.original_selection().declared_erasure_descriptor(), "(Ljava/lang/String;)V");
        assert!(scope.new_selection_for_type(owner, first_throw).unwrap().is_none());
        assert!(scope.new_selection_for_anonymous_method(second, first_method, first_throw).unwrap().is_none());
        assert!(scope.new_selection_for_anonymous_method(first, first_method, second_throw).unwrap().is_none());
        let mut changed = (**first_throw).clone();
        let Expr::New { args, .. } = &mut changed else { unreachable!() };
        args[0] = Expr::Literal(Literal::Null);
        assert!(scope.new_selection_for_anonymous_method(first, first_method, &changed).unwrap().is_none());
        std::fs::remove_dir_all(scratch).unwrap();
    }
}
