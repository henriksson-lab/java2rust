//! Additive original-javac executable observations, not backend execution grants.
use super::*;
use crate::diagnostics::Span;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum InvocationMode {
    Static,
    Virtual,
    Interface,
    Special,
    Constructor,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ReceiverRole {
    None,
    Type,
    Expression,
    Super,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct OwnedExecutableEdge {
    source: PathBuf,
    context: Option<OriginalExecutableContext>,
    anonymous_constructor_context: Option<(OriginalAnonymousClassId, OriginalExecutableContext)>,
    anonymous_field_initializer: Option<(Span, String)>,
    site: Span,
    method_site: Option<OriginalCallSiteId>,
    edge: String,
    name: String,
    target_binary: String,
    target_module: String,
    target_origin: String,
    declaration: Option<OriginalDeclarationId>,
    owner: Option<OriginalDeclarationId>,
    descriptor: String,
    modifiers: Vec<String>,
    owner_modifiers: Vec<String>,
    caller_binary: String,
    caller_package: String,
    caller_module: String,
    caller_nest: String,
    target_nest: String,
    target_nesting: String,
    mode: InvocationMode,
    receiver_role: ReceiverRole,
    receiver_span: Option<Span>,
    instantiated_descriptor: String,
    result_descriptor: String,
    argument_descriptors: Vec<String>,
    varargs: bool,
    instantiation_provenance: String,
}
#[derive(Debug, Clone, Copy)]
pub(crate) struct VerifiedExecutableSelection<'a> {
    row: &'a OwnedExecutableEdge,
}
impl VerifiedExecutableSelection<'_> {
    pub(crate) fn context(&self) -> &OriginalExecutableContext {
        self.row.context.as_ref().or_else(|| {
            self.row.anonymous_constructor_context.as_ref().map(|(_, context)| context)
        }).expect("verified executable context")
    }
    pub(crate) fn original_site(&self) -> Span {
        self.row.site
    }
    pub(crate) fn name(&self) -> &str {
        &self.row.name
    }
    pub(crate) fn target_binary_owner(&self) -> &str {
        &self.row.target_binary
    }
    pub(crate) fn target_module(&self) -> &str {
        &self.row.target_module
    }
    pub(crate) fn target_origin(&self) -> &str {
        &self.row.target_origin
    }
    pub(crate) fn target_source_declaration(&self) -> Option<&OriginalDeclarationId> {
        self.row.declaration.as_ref()
    }
    pub(crate) fn target_source_owner(&self) -> Option<&OriginalDeclarationId> {
        self.row.owner.as_ref()
    }
    pub(crate) fn declared_erasure_descriptor(&self) -> &str {
        &self.row.descriptor
    }
    pub(crate) fn instantiated_descriptor(&self) -> &str {
        &self.row.instantiated_descriptor
    }
    pub(crate) fn invocation_result_descriptor(&self) -> &str {
        &self.row.result_descriptor
    }
    pub(crate) fn argument_descriptors(&self) -> &[String] {
        &self.row.argument_descriptors
    }
    pub(crate) fn declared_varargs(&self) -> bool {
        self.row.varargs
    }
    /// ATTRIBUTED_TYPES_ONLY is not a conversion/boxing/expanded-varargs proof.
    pub(crate) fn instantiation_provenance(&self) -> &str {
        &self.row.instantiation_provenance
    }
    pub(crate) fn invocation_mode(&self) -> InvocationMode {
        self.row.mode
    }
    pub(crate) fn receiver_role(&self) -> ReceiverRole {
        self.row.receiver_role
    }
    pub(crate) fn receiver_span(&self) -> Option<Span> {
        self.row.receiver_span
    }
    pub(crate) fn modifiers(&self) -> &[String] {
        &self.row.modifiers
    }
    pub(crate) fn owner_modifiers(&self) -> &[String] {
        &self.row.owner_modifiers
    }
    pub(crate) fn caller_binary_owner(&self) -> &str {
        &self.row.caller_binary
    }
    pub(crate) fn caller_package(&self) -> &str {
        &self.row.caller_package
    }
    pub(crate) fn caller_module(&self) -> &str {
        &self.row.caller_module
    }
    pub(crate) fn caller_nest_host(&self) -> &str {
        &self.row.caller_nest
    }
    pub(crate) fn target_nest_host(&self) -> &str {
        &self.row.target_nest
    }
    pub(crate) fn target_nesting(&self) -> &str {
        &self.row.target_nesting
    }
}
pub(super) fn path(value: &str, sources: &BTreeMap<PathBuf, String>) -> Result<PathBuf, String> {
    let raw = value
        .strip_prefix("file://")
        .ok_or("executable source URI not file")?;
    if raw.contains('%') {
        return Err("encoded executable source URI not admitted".into());
    }
    let path = PathBuf::from(raw)
        .canonicalize()
        .map_err(|e| e.to_string())?;
    sources
        .contains_key(&path)
        .then_some(path)
        .ok_or("unlisted executable source".into())
}
pub(super) fn span(text: &str, f: &[String], at: usize) -> Result<Span, String> {
    let n = |at: usize| {
        f[at]
            .parse::<usize>()
            .map_err(|_| "invalid executable position".to_string())
    };
    let a =
        utf16_to_original_utf8(text, n(at)?).ok_or("executable start is not scalar boundary")?;
    let b =
        utf16_to_original_utf8(text, n(at + 1)?).ok_or("executable end is not scalar boundary")?;
    if a >= b || text.get(a..b) != Some(f[at + 2].as_str()) {
        return Err("executable original slice mismatch".into());
    }
    Ok(Span::new(a, b))
}
fn flags(value: &str) -> Result<Vec<String>, String> {
    let out = if value.is_empty() {
        vec![]
    } else {
        value.split(',').map(str::to_owned).collect::<Vec<_>>()
    };
    if !out.windows(2).all(|p| p[0] < p[1])
        || out.iter().any(|s| {
            !matches!(
                s.as_str(),
                "PUBLIC"
                    | "PROTECTED"
                    | "PRIVATE"
                    | "ABSTRACT"
                    | "DEFAULT"
                    | "STATIC"
                    | "SEALED"
                    | "NON_SEALED"
                    | "FINAL"
                    | "TRANSIENT"
                    | "VOLATILE"
                    | "SYNCHRONIZED"
                    | "NATIVE"
                    | "STRICTFP"
            )
        })
        || out
            .iter()
            .filter(|s| matches!(s.as_str(), "PUBLIC" | "PROTECTED" | "PRIVATE"))
            .count()
            > 1
    {
        return Err("invalid executable modifier inventory".into());
    }
    Ok(out)
}
fn descriptor_field(bytes: &[u8], at: &mut usize, allow_void: bool) -> bool {
    let mut arrays = 0;
    while bytes.get(*at) == Some(&b'[') {
        arrays += 1;
        *at += 1;
        if arrays > 255 {
            return false;
        }
    }
    let Some(code) = bytes.get(*at).copied() else {
        return false;
    };
    *at += 1;
    match code {
        b'V' => allow_void && arrays == 0,
        b'B' | b'C' | b'D' | b'F' | b'I' | b'J' | b'S' | b'Z' => true,
        b'L' => {
            let start = *at;
            while let Some(&b) = bytes.get(*at) {
                if b == b';' {
                    break;
                }
                if b.is_ascii_whitespace()
                    || b.is_ascii_control()
                    || matches!(b, b'.' | b'[' | b'(' | b')' | b'<' | b'>' | b':')
                {
                    return false;
                }
                *at += 1;
            }
            if *at == start
                || bytes.get(*at) != Some(&b';')
                || bytes[start] == b'/'
                || bytes[*at - 1] == b'/'
                || bytes[start..*at].windows(2).any(|s| s == b"//")
            {
                return false;
            }
            *at += 1;
            true
        }
        _ => false,
    }
}
pub(super) fn descriptor(value: &str, method: bool, allow_void: bool) -> bool {
    let b = value.as_bytes();
    let mut at = 0;
    if method {
        if b.first() != Some(&b'(') {
            return false;
        }
        at = 1;
        while b.get(at) != Some(&b')') {
            if !descriptor_field(b, &mut at, false) {
                return false;
            }
        }
        at += 1;
    }
    descriptor_field(b, &mut at, allow_void) && at == b.len()
}
fn identity(
    unit: &crate::parser::ParsedProgram,
    span: Span,
    binary: &str,
    nest: &str,
) -> Result<Option<OriginalDeclarationId>, String> {
    fn visit<'a>(
        t: &'a crate::java_ir::TypeDecl,
        top: &'a crate::java_ir::TypeDecl,
        s: Span,
        out: &mut Vec<(&'a crate::java_ir::TypeDecl, &'a crate::java_ir::TypeDecl)>,
    ) {
        if t.span == s {
            out.push((t, top));
        }
        for m in &t.members {
            if let crate::java_ir::Member::Type(c) = m {
                visit(c, top, s, out);
            }
        }
    }
    let mut found = vec![];
    for t in &unit.program.types {
        visit(t, t, span, &mut found);
    }
    let [(owner, top)] = found.as_slice() else {
        return Ok(None);
    };
    if owner.source_names.as_ref().map(|s| s.binary.as_str()) != Some(binary)
        || top.source_names.as_ref().map(|s| s.binary.as_str()) != Some(nest)
    {
        return Err("executable original owner binary/nest mismatch".into());
    }
    Ok(unit
        .original_syntax
        .named_type_declaration_at(span)
        .cloned())
}
pub(super) fn parse_observation(
    f: &[String],
    sources: &BTreeMap<PathBuf, String>,
    parsed: &mut BTreeMap<PathBuf, crate::parser::ParsedProgram>,
) -> Result<OwnedExecutableEdge, String> {
    if f.len() != 45
        || f[42] != "ATTRIBUTED_TYPES_ONLY"
        || f[43] != "DECLARED_ERASURE"
        || !matches!(
            f[44].as_str(),
            "SELECT_EXECUTABLE" | "DECLARED_ONLY" | "OWNER_MEMBER_EXECUTABLE_V1"
        )
    {
        return Err("invalid executable observation schema/provenance".into());
    }
    let source = path(&f[0], sources)?;
    let text = &sources[&source];
    let context_span = span(text, f, 2)?;
    let owner_span = span(text, f, 6)?;
    let site = span(text, f, 11)?;
    if context_span.start() < owner_span.start()
        || context_span.end() > owner_span.end()
        || site.start() < context_span.start()
        || site.end() > context_span.end()
    {
        return Err("executable site outside original context".into());
    }
    if !matches!(
        f[1].as_str(),
        "METHOD"
            | "CONSTRUCTOR"
            | "FIELD_INITIALIZER"
            | "INSTANCE_INITIALIZER"
            | "STATIC_INITIALIZER"
    ) || !matches!(f[10].as_str(), "METHOD" | "NEW")
        || f[14].is_empty()
        || f[15].is_empty()
        || f[30].is_empty()
        || f[31].is_empty()
        || !matches!(
            f[32].as_str(),
            "TOP_LEVEL" | "MEMBER" | "LOCAL" | "ANONYMOUS"
        )
    {
        return Err("invalid executable context/owner/kind".into());
    }
    if !descriptor(&f[18], true, true)
        || !descriptor(&f[38], true, true)
        || !descriptor(&f[39], false, true)
    {
        return Err("invalid executable descriptor".into());
    }
    let argument_descriptors = if f[40].is_empty() {
        vec![]
    } else {
        f[40].split('\n').map(str::to_owned).collect::<Vec<_>>()
    };
    if argument_descriptors
        .iter()
        .any(|s| s != "NULL" && !descriptor(s, false, false))
    {
        return Err("invalid executable argument descriptor".into());
    }
    let varargs = match f[41].as_str() {
        "true" => true,
        "false" => false,
        _ => return Err("invalid executable varargs observation".into()),
    };
    let modifiers = flags(&f[19])?;
    let owner_modifiers = flags(&f[20])?;
    let mode = match f[33].as_str() {
        "STATIC" => InvocationMode::Static,
        "VIRTUAL" => InvocationMode::Virtual,
        "INTERFACE" => InvocationMode::Interface,
        "SPECIAL" => InvocationMode::Special,
        "CONSTRUCTOR" => InvocationMode::Constructor,
        _ => return Err("invalid invocation mode".into()),
    };
    let receiver_role = match f[34].as_str() {
        "NONE" => ReceiverRole::None,
        "TYPE" => ReceiverRole::Type,
        "EXPR" => ReceiverRole::Expression,
        "SUPER" => ReceiverRole::Super,
        _ => return Err("invalid receiver role".into()),
    };
    let receiver_span = if f[35..38].iter().all(|s| s.is_empty()) {
        None
    } else {
        let s = span(text, f, 35)?;
        if s.start() < site.start() || s.end() > site.end() {
            return Err("receiver outside invocation".into());
        }
        Some(s)
    };
    if matches!(
        receiver_role,
        ReceiverRole::Type | ReceiverRole::Expression | ReceiverRole::Super
    ) != receiver_span.is_some()
    {
        return Err("receiver role/span mismatch".into());
    }
    if f[10] == "NEW"
        && (f[14] != "<init>" || mode != InvocationMode::Constructor || !f[18].ends_with(")V"))
    {
        return Err("invalid constructor executable edge".into());
    }
    if f[10] == "NEW" && f[44] == "SELECT_EXECUTABLE" {
        return Err("method-select instantiation provenance cannot authorize NEW".into());
    }
    if f[44] == "OWNER_MEMBER_EXECUTABLE_V1"
        && (f[10] != "NEW"
            || mode != InvocationMode::Constructor
            || receiver_role != ReceiverRole::None
            || receiver_span.is_some()
            || !(f[32] == "TOP_LEVEL"
                || f[32] == "MEMBER" && owner_modifiers.iter().any(|m| m == "STATIC"))
            || f[39] != format!("L{};", f[15].replace('.', "/"))
            || !f[38].ends_with(")V"))
    {
        return Err("owner-member constructor provenance is outside ordinary exact NEW".into());
    }
    if f[10] == "METHOD"
        && (f[14] == "<init>"
            || mode == InvocationMode::Constructor
            || modifiers.iter().any(|s| s == "STATIC") != (mode == InvocationMode::Static))
    {
        return Err("method mode/modifiers mismatch".into());
    }
    parsed
        .entry(source.clone())
        .or_insert_with(|| crate::parser::parse_java_source(text));
    let unit = &parsed[&source];
    let caller_owner = identity(unit, owner_span, &f[9], &f[30])?;
    if unit.program.package.as_deref().unwrap_or("") != f[28] {
        return Err("executable caller package mismatch".into());
    }
    let original_context = unit
        .original_syntax
        .executable_context_at(&f[1], context_span, &f[5])
        .cloned();
    let mut context = original_context.clone().filter(|context| {
            caller_owner.as_ref().is_some_and(|owner| match context {
                OriginalExecutableContext::NamedCallable(id) => {
                    if f[1] == "CONSTRUCTOR" {
                        id.is_direct_constructor_of(owner)
                    } else {
                        id.is_direct_method_of(owner)
                    }
                }
                OriginalExecutableContext::FieldInitializer { field, .. } => {
                    field.is_direct_field_of(owner)
                }
                OriginalExecutableContext::InitializerBlock { owner: id, .. } => id == owner,
            })
        });
    if context.is_none() && caller_owner.is_none() && f[10] == "METHOD"
        && let Some(candidate @ OriginalExecutableContext::NamedCallable(method)) = original_context.as_ref()
        && f[1] == "METHOD"
        && unit.original_syntax.call_site_at(site).is_some_and(|call| {
            call.executable_context() == candidate && call.original_name() == f[14]
        })
        && unit.original_syntax.anonymous_classes.iter().any(|owner| {
            owner.body_byte_range() == (owner_span.start()..owner_span.end()) && owner.has_direct_method(method)
        })
    {
        context = Some(candidate.clone());
    }
    let anonymous_constructor_context = if context.is_none()
        && caller_owner.is_none()
        && f[10] == "NEW"
        && let Some(context @ OriginalExecutableContext::NamedCallable(method)) = original_context.as_ref()
        && f[1] == "METHOD"
        && unit.original_syntax.executable_new_sites.iter().any(|(candidate, span)| {
            candidate == context && *span == site
        })
    {
        let mut owners = unit.original_syntax.anonymous_classes.iter().filter(|owner| {
            owner.body_byte_range() == (owner_span.start()..owner_span.end())
                && owner.has_direct_method(method)
        });
        let first = owners.next();
        if owners.next().is_some() {
            return Err("ambiguous original anonymous constructor caller".into());
        }
        first.map(|owner| (owner.clone(), context.clone()))
    } else {
        None
    };
    if f[10] == "NEW"
        && context.is_some()
        && !unit
            .original_syntax
            .executable_new_sites
            .iter()
            .any(|(c, s)| Some(c) == context.as_ref() && *s == site)
    {
        return Err("constructor executable site is not exact original new syntax".into());
    }
    let method_site = unit
        .original_syntax
        .call_site_at(site)
        .cloned()
        .filter(|id| context.as_ref() == Some(id.executable_context()));
    if method_site
        .as_ref()
        .is_some_and(|site| site.original_name() != f[14])
    {
        return Err("method name disagrees with original call syntax".into());
    }
    if !matches!(
        f[17].as_str(),
        "CLASS" | "SOURCE_DECLARED" | "SOURCE_IMPLICIT_DEFAULT" | "SOURCE_UNPOSITIONED"
    ) {
        return Err("invalid executable target origin".into());
    }
    let (owner, declaration) = if f[17] == "CLASS" {
        if f[21..28].iter().any(|s| !s.is_empty()) {
            return Err("CLASS executable fabricated SOURCE identity".into());
        }
        (None, None)
    } else {
        let p = path(&f[21], sources)?;
        let t = &sources[&p];
        let os = span(t, f, 25)?;
        parsed
            .entry(p.clone())
            .or_insert_with(|| crate::parser::parse_java_source(t));
        let u = &parsed[&p];
        let owner = identity(u, os, &f[15], &f[31])?;
        let declaration = if f[17] == "SOURCE_DECLARED" {
            let s = span(t, f, 22)?;
            if s.start() <= os.start() || s.end() >= os.end() {
                return Err("selected executable outside original owner".into());
            }
            u.original_syntax
                .named_declaration_at(
                    s,
                    if f[10] == "NEW" {
                        "constructor_declaration"
                    } else {
                        "method_declaration"
                    },
                )
                .cloned()
                .filter(|id| {
                    owner.as_ref().is_some_and(|owner| {
                        if f[10] == "NEW" {
                            id.is_direct_constructor_of(owner)
                        } else {
                            id.is_direct_method_of(owner)
                        }
                    })
                })
        } else {
            if f[22..25].iter().any(|s| !s.is_empty()) {
                return Err("unpositioned executable fabricated declaration".into());
            }
            None
        };
        (owner, declaration)
    };
    Ok(OwnedExecutableEdge {
        source,
        anonymous_constructor_context,
        anonymous_field_initializer: (context.is_none() && caller_owner.is_none() && f[1] == "FIELD_INITIALIZER")
            .then(|| (context_span, f[5].clone())),
        context,
        site,
        method_site,
        edge: f[10].clone(),
        name: f[14].clone(),
        target_binary: f[15].clone(),
        target_module: f[16].clone(),
        target_origin: f[17].clone(),
        declaration,
        owner,
        descriptor: f[18].clone(),
        modifiers,
        owner_modifiers,
        caller_binary: f[9].clone(),
        caller_package: f[28].clone(),
        caller_module: f[29].clone(),
        caller_nest: f[30].clone(),
        target_nest: f[31].clone(),
        target_nesting: f[32].clone(),
        mode,
        receiver_role,
        receiver_span,
        instantiated_descriptor: f[38].clone(),
        result_descriptor: f[39].clone(),
        argument_descriptors,
        varargs,
        instantiation_provenance: f[44].clone(),
    })
}
impl VerifiedOriginalEnvironment {
    pub(super) fn anonymous_allocation_descriptor_snapshot(
        &self, context: &OriginalExecutableContext, site: Span, anonymous: &VerifiedAnonymousClass,
    ) -> Result<Option<&str>, String> {
        let id = anonymous.original();
        if site.start() != id.construction_start || site.end() != id.construction_end
            || context.original_source() != id.unit.as_ref()
        {
            return Ok(None);
        }
        let mut rows = self.executable_edges.iter().filter(|row| {
            row.edge == "NEW" && row.site == site && row.context.as_ref() == Some(context)
                && row.target_origin == "SOURCE_UNPOSITIONED" && row.target_nesting == "ANONYMOUS"
                && row.target_binary == anonymous.binary_owner() && row.declaration.is_none() && row.owner.is_none()
                && row.mode == InvocationMode::Constructor && row.receiver_role == ReceiverRole::None
                && self.sources.get(&row.source).is_some_and(|source| source.as_str() == id.unit.as_ref()
                    && self.anonymous_classes.iter().any(|class| {
                        class.source == row.source && class.binary_owner == row.target_binary
                            && class.base_descriptor == anonymous.base_descriptor()
                            && utf16_to_original_utf8(source, class.new_start_utf16) == Some(id.construction_start)
                            && utf16_to_original_utf8(source, class.new_end_utf16) == Some(id.construction_end)
                            && utf16_to_original_utf8(source, class.body_start_utf16) == Some(id.body_start)
                            && utf16_to_original_utf8(source, class.body_end_utf16) == Some(id.body_end)
                    }))
        });
        let selected = rows.next();
        if rows.next().is_some() { return Err("ambiguous original anonymous allocation".into()); }
        Ok(selected.map(|row| row.descriptor.as_str()))
    }

    pub(super) fn anonymous_stock_sorted_key_initializer(
        &self,
        anonymous: &VerifiedAnonymousClass,
        field: &OriginalDeclarationId,
        iterator: Span,
        allocation: Span,
        key_view: Span,
    ) -> bool {
        let owner = anonymous.original();
        if !owner.has_direct_field(field)
            || iterator.start() <= field.start || iterator.end() > field.end
            || allocation.start() != iterator.start() || allocation.end() >= iterator.end()
            || key_view.start() <= allocation.start() || key_view.end() >= allocation.end()
            || self.validate_unchanged().is_err()
        {
            return false;
        }
        let find = |span| {
            let mut rows = self.executable_edges.iter().filter(|row| {
                row.site == span && row.context.is_none()
                    && row.caller_binary == anonymous.binary_owner()
                    && row.anonymous_field_initializer.as_ref().is_some_and(|(root, name)| {
                        *root == iterator && name == field.original_name()
                    })
                    && self.sources.get(&row.source).is_some_and(|source| source.as_str() == owner.unit.as_ref())
            });
            let row = rows.next()?;
            (rows.next().is_none()
                && row.target_origin == "CLASS" && row.target_module == "java.base"
                && row.owner.is_none() && row.declaration.is_none() && !row.varargs)
                .then_some(row)
        };
        let (Some(next), Some(new), Some(keys)) = (find(iterator), find(allocation), find(key_view))
        else { return false; };
        next.edge == "METHOD" && next.name == "iterator" && next.target_binary == "java.util.TreeSet"
            && next.mode == InvocationMode::Virtual && next.receiver_role == ReceiverRole::Expression
            && next.receiver_span == Some(allocation) && next.argument_descriptors.is_empty()
            && next.descriptor == "()Ljava/util/Iterator;"
            && next.instantiated_descriptor == next.descriptor && next.result_descriptor == "Ljava/util/Iterator;"
            && new.edge == "NEW" && new.name == "<init>" && new.target_binary == "java.util.TreeSet"
            && new.mode == InvocationMode::Constructor && new.receiver_role == ReceiverRole::None
            && new.receiver_span.is_none() && new.argument_descriptors == ["Ljava/util/Set;"]
            && new.descriptor == "(Ljava/util/Collection;)V"
            && new.instantiated_descriptor == new.descriptor && new.result_descriptor == "Ljava/util/TreeSet;"
            && keys.edge == "METHOD" && keys.name == "keySet" && keys.target_binary == "java.util.Map"
            && keys.mode == InvocationMode::Interface && keys.receiver_role == ReceiverRole::Expression
            && keys.receiver_span.is_some() && keys.argument_descriptors.is_empty()
            && keys.descriptor == "()Ljava/util/Set;"
            && keys.instantiated_descriptor == keys.descriptor && keys.result_descriptor == "Ljava/util/Set;"
    }

    /// The caller is a verified anonymous frame with no named class
    /// declaration key. Join its allocation attribution, direct Java method,
    /// and exact nested constructor site to the original executable edge.
    pub(super) fn anonymous_stock_remove_constructor(
        &self,
        anonymous: &VerifiedAnonymousClass,
        method: &OriginalDeclarationId,
        site: Span,
    ) -> bool {
        let owner = anonymous.original();
        if !owner.has_direct_method(method)
            || method.original_name() != "remove"
            || site.start() <= method.start
            || site.end() >= method.end
            || self.validate_unchanged().is_err()
        {
            return false;
        }
        let mut candidates = self.executable_edges.iter().filter(|row| {
            row.site == site && row.edge == "NEW" && row.caller_binary == anonymous.binary_owner()
                && self.sources.get(&row.source).is_some_and(|source| source.as_str() == owner.unit.as_ref())
        });
        let Some(row) = candidates.next() else {
            return false;
        };
        candidates.next().is_none()
            && row.name == "<init>"
            && row.mode == InvocationMode::Constructor
            && row.receiver_role == ReceiverRole::None
            && row.target_binary == "java.lang.UnsupportedOperationException"
            && row.target_origin == "CLASS"
            && row.target_module == "java.base"
            && row.owner.is_none()
            && row.declaration.is_none()
            && row.descriptor == "()V"
            && row.instantiated_descriptor == "()V"
            && row.argument_descriptors.is_empty()
            && !row.varargs
    }

    pub(super) fn owns_executable_selection(
        &self,
        selected: VerifiedExecutableSelection<'_>,
    ) -> bool {
        self.executable_edges
            .iter()
            .any(|row| std::ptr::eq(row, selected.row))
    }
    fn executable_selection<'a>(
        &'a self,
        path: &Path,
        context: &OriginalExecutableContext,
        site: Span,
        edge: &str,
    ) -> Result<Option<VerifiedExecutableSelection<'a>>, String> {
        self.validate_unchanged()?;
        let path = path.canonicalize().map_err(|e| e.to_string())?;
        self.executable_selection_snapshot(&path, context, site, edge)
    }
    pub(super) fn executable_selection_snapshot<'a>(
        &'a self,
        path: &Path,
        context: &OriginalExecutableContext,
        site: Span,
        edge: &str,
    ) -> Result<Option<VerifiedExecutableSelection<'a>>, String> {
        if self
            .sources
            .get(path)
            .is_none_or(|s| s.as_str() != context.original_source())
        {
            return Ok(None);
        }
        let mut rows = self.executable_edges.iter().filter(|row| {
            row.source.as_path() == path
                && row.context.as_ref() == Some(context)
                && row.site == site
                && row.edge == edge
        });
        let Some(row) = rows.next() else {
            return Ok(None);
        };
        if rows.next().is_some() {
            return Err("ambiguous original executable edge".into());
        }
        if row.target_origin != "CLASS" && row.owner.is_none()
            || row.target_origin == "SOURCE_DECLARED" && row.declaration.is_none()
        {
            return Ok(None);
        }
        Ok(Some(VerifiedExecutableSelection { row }))
    }

    /// Constructor selection in a direct anonymous method requires both the
    /// exact executable row and the independently recorded anonymous owner.
    /// Keep this separate from named-method selection and its other clients.
    pub(super) fn anonymous_constructor_selection_snapshot<'a>(
        &'a self,
        path: &Path,
        context: &OriginalExecutableContext,
        site: Span,
    ) -> Result<Option<(VerifiedExecutableSelection<'a>, &'a OriginalAnonymousClassId)>, String> {
        let Some(source) = self.sources.get(path).filter(|source| source.as_str() == context.original_source()) else {
            return Ok(None);
        };
        let mut rows = self.executable_edges.iter().filter_map(|row| {
            let (owner, method) = row.anonymous_constructor_context.as_ref()?;
            (row.source.as_path() == path && row.site == site && method == context).then_some((row, owner))
        });
        let Some((row, owner)) = rows.next() else { return Ok(None); };
        if rows.next().is_some() {
            return Err("ambiguous original anonymous constructor executable edge".into());
        }
        if row.target_origin != "CLASS" && row.owner.is_none()
            || row.target_origin == "SOURCE_DECLARED" && row.declaration.is_none()
        {
            return Ok(None);
        }
        let mut classes = self.anonymous_classes.iter().filter(|class| {
            class.source.as_path() == path
                && class.binary_owner == row.caller_binary
                && utf16_to_original_utf8(source, class.new_start_utf16) == Some(owner.construction_start)
                && utf16_to_original_utf8(source, class.new_end_utf16) == Some(owner.construction_end)
                && utf16_to_original_utf8(source, class.body_start_utf16) == Some(owner.body_start)
                && utf16_to_original_utf8(source, class.body_end_utf16) == Some(owner.body_end)
        });
        if classes.next().is_none() {
            return Ok(None);
        }
        if classes.next().is_some() {
            return Err("ambiguous original anonymous constructor owner observation".into());
        }
        Ok(Some((VerifiedExecutableSelection { row }, owner)))
    }

    pub(crate) fn method_selection(
        &self,
        path: &Path,
        context: &OriginalExecutableContext,
        site: &OriginalCallSiteId,
    ) -> Result<Option<VerifiedExecutableSelection<'_>>, String> {
        if site.executable_context() != context
            || site.original_source() != context.original_source()
        {
            return Ok(None);
        }
        let result = self.executable_selection(path, context, site.source_span(), "METHOD")?;
        Ok(result.filter(|value| value.row.method_site.as_ref() == Some(site)))
    }
    pub(super) fn method_selection_snapshot(
        &self,
        path: &Path,
        context: &OriginalExecutableContext,
        site: &OriginalCallSiteId,
    ) -> Result<Option<VerifiedExecutableSelection<'_>>, String> {
        if site.executable_context() != context
            || site.original_source() != context.original_source()
        {
            return Ok(None);
        }
        let result =
            self.executable_selection_snapshot(path, context, site.source_span(), "METHOD")?;
        Ok(result.filter(|value| value.row.method_site.as_ref() == Some(site)))
    }
    pub(crate) fn constructor_new_selection_in_context(
        &self,
        path: &Path,
        context: &OriginalExecutableContext,
        site: Span,
    ) -> Result<Option<VerifiedExecutableSelection<'_>>, String> {
        self.executable_selection(path, context, site, "NEW")
    }
}
#[cfg(test)]
#[path = "../original_executable_selection_tests.rs"]
mod tests;
