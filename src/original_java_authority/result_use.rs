//! Owned direct-invocation completion observations. These do not authorize an
//! enclosing cast/conversion, a helper definition or a changed current body.
use super::*;
use crate::diagnostics::Span;
use executable_selection::{descriptor, path, span};
#[path = "vararg_consumers.rs"]
mod vararg_consumers;
#[path = "lambda_return_consumers.rs"]
mod lambda_return_consumers;
pub(super) fn validate_lambda_return_consumers(environment:&VerifiedOriginalEnvironment)->Result<(),String>{lambda_return_consumers::validate(environment)}
pub(super) fn validate_vararg_consumers(
    environment: &VerifiedOriginalEnvironment,
) -> Result<(), String> {
    vararg_consumers::validate(environment)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ResultUseKind {
    NoCheck,
    ReferenceTape,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ResultUseTarget {
    descriptor: String,
    binary: String,
    canonical: String,
    module: String,
    origin: String,
    nesting: String,
    enclosing: String,
    depth: usize,
    public: bool,
    source_declaration: Option<OriginalDeclarationId>,
}
impl ResultUseTarget {
    pub(crate) fn descriptor(&self) -> &str {
        &self.descriptor
    }
    pub(crate) fn erased_descriptor(&self) -> &str {
        &self.descriptor
    }
    pub(crate) fn component_binary(&self) -> &str {
        &self.binary
    }
    pub(crate) fn component_canonical(&self) -> &str {
        &self.canonical
    }
    pub(crate) fn component_module(&self) -> &str {
        &self.module
    }
    pub(crate) fn origin(&self) -> &str {
        &self.origin
    }
    pub(crate) fn nesting(&self) -> &str {
        &self.nesting
    }
    pub(crate) fn enclosing(&self) -> &str {
        &self.enclosing
    }
    pub(crate) fn array_depth(&self) -> usize {
        self.depth
    }
    pub(crate) fn is_public(&self) -> bool {
        self.public
    }
    pub(crate) fn is_top_level(&self) -> bool {
        self.nesting == "TOP_LEVEL"
    }
    pub(crate) fn source_declaration(&self) -> Option<&OriginalDeclarationId> {
        self.source_declaration.as_ref()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct OwnedResultUse {
    pub(super) source: PathBuf,
    pub(super) context: Option<OriginalExecutableContext>,
    pub(super) site: Option<OriginalCallSiteId>,
    pub(super) span: Span,
    name: String,
    declared: String,
    instantiated: String,
    logical: String,
    logical_graph: Option<OriginalJavaTypeSelection>,
    owner: String,
    module: String,
    origin: String,
    expected_event_owner: String,
    observed_event_owner: String,
    observed_positive: bool,
    observations: usize,
    mode: InvocationMode,
    pub(super) kind: Option<ResultUseKind>,
    reason: String,
    pub(super) targets: Vec<ResultUseTarget>,
    pub(super) iteration_consumer: bool,
    vararg_consumer: bool,
    lambda_return_consumer: bool,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct ResultUseEpoch {
    pub(super) rows: Vec<OwnedResultUse>,
    outputs: BTreeMap<String, String>,
    dependencies: Vec<Vec<String>>,
    vararg_consumers: Vec<vararg_consumers::OwnedVarargConsumer>,
    lambda_return_consumers: Vec<lambda_return_consumers::OwnedLambdaReturnConsumer>,
}
#[derive(Clone, Copy, Debug)]
pub(crate) struct VerifiedResultUse<'a> {
    row: &'a OwnedResultUse,
}
impl VerifiedResultUse<'_> {
    pub(crate) fn kind(&self) -> ResultUseKind {
        self.row.kind.unwrap()
    }
    pub(crate) fn targets(&self) -> &[ResultUseTarget] {
        &self.row.targets
    }
    pub(crate) fn original_site(&self) -> &OriginalCallSiteId {
        self.row.site.as_ref().unwrap()
    }
    pub(crate) fn context(&self) -> &OriginalExecutableContext {
        self.row.context.as_ref().unwrap()
    }
    pub(crate) fn source(&self) -> &Path {
        &self.row.source
    }
    pub(crate) fn logical_result_descriptor(&self) -> &str {
        &self.row.logical
    }
    pub(crate) fn declared_result_descriptor(&self) -> &str {
        self.row.declared.split_once(')').unwrap().1
    }
    pub(crate) fn declared_erasure_descriptor(&self) -> &str {
        &self.row.declared
    }
    pub(crate) fn instantiated_descriptor(&self) -> &str {
        &self.row.instantiated
    }
    pub(crate) fn logical_type(&self) -> &OriginalJavaTypeSelection {
        self.row.logical_graph.as_ref().unwrap()
    }
    pub(crate) fn selected_owner(&self) -> &str {
        &self.row.owner
    }
    pub(crate) fn selected_module(&self) -> &str {
        &self.row.module
    }
    pub(crate) fn selected_name(&self) -> &str {
        &self.row.name
    }
    pub(crate) fn invocation_mode(&self) -> InvocationMode {
        self.row.mode
    }
}

fn bool_field(text: &str) -> Result<bool, String> {
    match text {
        "true" => Ok(true),
        "false" => Ok(false),
        _ => Err("invalid result-use boolean".into()),
    }
}
fn sha256(text: &str) -> bool {
    text.len() == 64
        && text
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
fn parsed_unit<'a>(
    path: &Path,
    sources: &BTreeMap<PathBuf, String>,
    parsed: &'a mut BTreeMap<PathBuf, crate::parser::ParsedProgram>,
) -> &'a crate::parser::ParsedProgram {
    parsed
        .entry(path.to_owned())
        .or_insert_with(|| crate::parser::parse_java_source(&sources[path]))
}
fn source_type<'a>(
    types: &'a [crate::java_ir::TypeDecl],
    id: &OriginalDeclarationId,
) -> Option<&'a crate::java_ir::TypeDecl> {
    for ty in types {
        if ty
            .source_names
            .as_ref()
            .and_then(|n| n.original_declaration.as_ref())
            == Some(id)
        {
            return Some(ty);
        }
        for member in &ty.members {
            if let crate::java_ir::Member::Type(child) = member {
                if let Some(found) = source_type(std::slice::from_ref(child), id) {
                    return Some(found);
                }
            }
        }
    }
    None
}
pub(super) fn parse_target(
    text: &str,
    sources: &BTreeMap<PathBuf, String>,
    parsed: &mut BTreeMap<PathBuf, crate::parser::ParsedProgram>,
) -> Result<ResultUseTarget, String> {
    let columns = text.split('\t').collect::<Vec<_>>();
    if columns.len() != 14 || columns[0] != "ERASED_TARGET_V2" {
        return Err("invalid framed result-use target schema".into());
    }
    let f = columns[1..]
        .iter()
        .map(|x| decode64(x))
        .collect::<Result<Vec<_>, _>>()?;
    let depth = f[7]
        .parse::<usize>()
        .map_err(|_| "invalid result target array depth")?;
    if depth > 255
        || !descriptor(&f[0], false, false)
        || !matches!(f[0].as_bytes().first(), Some(b'L' | b'['))
        || f[0].bytes().take_while(|b| *b == b'[').count() != depth
    {
        return Err("result target descriptor/depth is not a reference Class".into());
    }
    let public = bool_field(&f[8])?;
    let component = &f[0][depth..];
    let mut declaration = None;
    if f[4] == "PRIMITIVE" {
        if depth == 0
            || !matches!(component, "Z" | "B" | "S" | "C" | "I" | "J" | "F" | "D")
            || public
            || f[1..4].iter().any(|s| !s.is_empty())
            || f[5..7].iter().any(|s| !s.is_empty())
            || f[9..13].iter().any(|s| !s.is_empty())
        {
            return Err("invalid primitive-array result target".into());
        }
    } else {
        if !matches!(f[4].as_str(), "SOURCE" | "CLASS")
            || f[1].is_empty()
            || !matches!(
                f[5].as_str(),
                "TOP_LEVEL" | "MEMBER" | "LOCAL" | "ANONYMOUS"
            )
            || component != format!("L{};", f[1].replace('.', "/"))
        {
            return Err("invalid declared result target identity".into());
        }
        if f[5] == "TOP_LEVEL" && (!f[6].is_empty() || f[2] != f[1]) {
            return Err("result target top-level identity mismatch".into());
        }
        if f[5] == "MEMBER" && (f[6].is_empty() || f[2].is_empty()) {
            return Err("result target member identity incomplete".into());
        }
        if f[4] == "CLASS" {
            if f[9..13].iter().any(|s| !s.is_empty()) {
                return Err("CLASS result target claims a source declaration".into());
            }
        } else {
            let target_source = path(&f[9], sources)?;
            let target_span = span(&sources[&target_source], &f, 10)?;
            let unit = parsed_unit(&target_source, sources, parsed);
            declaration = executable_types::original_owner(unit, target_span, &f[1])?;
            if f[5] == "TOP_LEVEL" {
                let id = declaration
                    .as_ref()
                    .ok_or("result target lacks exact SOURCE declaration")?;
                let ty = source_type(&unit.program.types, id)
                    .ok_or("SOURCE result target declaration missing")?;
                let names = ty
                    .source_names
                    .as_ref()
                    .ok_or("SOURCE result target names missing")?;
                if names.canonical != f[2]
                    || ty.modifiers.contains(&crate::java_ir::Modifier::Public) != public
                {
                    return Err("SOURCE result target public/canonical identity mismatch".into());
                }
            }
        }
    }
    Ok(ResultUseTarget {
        descriptor: f[0].clone(),
        binary: f[1].clone(),
        canonical: f[2].clone(),
        module: f[3].clone(),
        origin: f[4].clone(),
        nesting: f[5].clone(),
        enclosing: f[6].clone(),
        depth,
        public,
        source_declaration: declaration,
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct ResultUsePrefix {
    source: PathBuf,
    context: Option<OriginalExecutableContext>,
    site: Option<OriginalCallSiteId>,
    span: Span,
    mode: InvocationMode,
}
/// Original invocation identity only; this never supplies completion evidence.
fn parse_prefix(
    f: &[String],
    sources: &BTreeMap<PathBuf, String>,
    parsed: &mut BTreeMap<PathBuf, crate::parser::ParsedProgram>,
) -> Result<ResultUsePrefix, String> {
    if f.len() != 23 {
        return Err("invalid result-use original invocation prefix".into());
    }
    let source = path(&f[0], sources)?;
    let text = &sources[&source];
    let cs = span(text, f, 2)?;
    let os = span(text, f, 6)?;
    let call_span = span(text, f, 10)?;
    if os.start() > cs.start()
        || cs.end() > os.end()
        || cs.start() > call_span.start()
        || call_span.end() > cs.end()
    {
        return Err("result-use outside original context".into());
    }
    if !matches!(
        f[1].as_str(),
        "METHOD"
            | "CONSTRUCTOR"
            | "FIELD_INITIALIZER"
            | "STATIC_INITIALIZER"
            | "INSTANCE_INITIALIZER"
    ) || f[9].is_empty()
        || f[13].is_empty()
        || f[18].is_empty()
        || f[19].is_empty()
        || !descriptor(&f[14], true, true)
        || !descriptor(&f[15], true, true)
        || !descriptor(&f[16], false, true)
    {
        return Err("invalid result-use selected invocation".into());
    }
    let mode = match f[22].as_str() {
        "STATIC" => InvocationMode::Static,
        "VIRTUAL" => InvocationMode::Virtual,
        "INTERFACE" => InvocationMode::Interface,
        "SPECIAL" => InvocationMode::Special,
        _ => return Err("invalid result-use dispatch".into()),
    };
    if !matches!(f[21].as_str(), "SOURCE" | "CLASS") {
        return Err("invalid result-use selected origin".into());
    }
    let unit = parsed_unit(&source, sources, parsed);
    let owner = executable_types::original_owner(unit, os, &f[9])?;
    let context = unit
        .original_syntax
        .executable_context_at(&f[1], cs, &f[5])
        .cloned()
        .filter(|context| {
            owner.as_ref().is_some_and(|owner| match context {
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
    let site = unit
        .original_syntax
        .call_site_at(call_span)
        .cloned()
        .filter(|site| {
            Some(site.executable_context()) == context.as_ref() && site.original_name() == f[13]
        });
    if unit
        .original_syntax
        .call_site_at(call_span)
        .is_some_and(|raw| {
            raw.original_name() != f[13]
                || context
                    .as_ref()
                    .is_some_and(|c| raw.executable_context() != c)
        })
    {
        return Err("result-use original invocation syntax contradicts its context/name".into());
    }
    Ok(ResultUsePrefix {
        source,
        context,
        site,
        span: call_span,
        mode,
    })
}
fn parse_row(
    f: &[String],
    sources: &BTreeMap<PathBuf, String>,
    parsed: &mut BTreeMap<PathBuf, crate::parser::ParsedProgram>,
) -> Result<OwnedResultUse, String> {
    if f.len() != 29
        || !matches!(
            f[28].as_str(),
            "PUBLIC_JAVAC_STARTED_GENERATE_IDENTITY_V1"
                | "PUBLIC_JAVAC_STARTED_GENERATE_ITERATION_IDENTITY_V1"
                | "PUBLIC_JAVAC_STARTED_GENERATE_VARARG_IDENTITY_V1"
                | "PUBLIC_JAVAC_STARTED_GENERATE_LAMBDA_RETURN_IDENTITY_V1"
        )
    {
        return Err("invalid result-use schema/proof".into());
    }
    let ResultUsePrefix {
        source,
        context,
        site,
        span: call_span,
        mode,
    } = parse_prefix(&f[..23], sources, parsed)?;
    let observations = f[26]
        .parse::<usize>()
        .map_err(|_| "invalid result-use observation count")?;
    let mut kind = match f[24].as_str() {
        "POSITIVE_NO_CHECK" => Some(ResultUseKind::NoCheck),
        "POSITIVE_REFERENCE_TAPE" => Some(ResultUseKind::ReferenceTape),
        "UNSUPPORTED" => None,
        _ => return Err("invalid result-use status".into()),
    };
    let observed_positive = kind.is_some();
    let logical_graph = decode_original_type_selection(&f[17]);
    if kind.is_some()
        && (observations != 1
            || f[18] != f[23]
            || !f[25].is_empty()
            || !matches!(f[16].as_bytes().first(), Some(b'L' | b'[')))
    {
        return Err("invalid positive result-use completion".into());
    }
    if kind.is_none() && (f[25].is_empty() || !f[27].is_empty()) {
        return Err("unsupported result-use lacks its explicit frontier".into());
    }
    let targets = if f[27].is_empty() {
        vec![]
    } else {
        f[27]
            .split('\n')
            .map(|t| parse_target(t, sources, parsed))
            .collect::<Result<Vec<_>, _>>()?
    };
    if kind == Some(ResultUseKind::NoCheck) && !targets.is_empty()
        || kind == Some(ResultUseKind::ReferenceTape) && targets.is_empty()
    {
        return Err("result-use kind/tape mismatch".into());
    }
    if kind.is_some() {
        // TYPEVAR/capture erasure comes from the genuine attributed descriptor
        // joined to executable selection, never from parsing the identity text.
        if let Some(derived) = logical_graph
            .as_ref()
            .and_then(executable_types::graph_descriptor)
        {
            if derived != f[16] {
                return Err("result-use logical graph/descriptor mismatch".into());
            }
        }
        if logical_graph.is_none() {
            kind = None;
        }
    }
    let reason = if kind.is_none() && f[25].is_empty() {
        "UNSUPPORTED_LOGICAL_RESULT_GRAPH".to_owned()
    } else {
        f[25].clone()
    };
    Ok(OwnedResultUse {
        source,
        context,
        site,
        span: call_span,
        name: f[13].clone(),
        declared: f[14].clone(),
        instantiated: f[15].clone(),
        logical: f[16].clone(),
        logical_graph,
        owner: f[19].clone(),
        module: f[20].clone(),
        origin: f[21].clone(),
        expected_event_owner: f[18].clone(),
        observed_event_owner: f[23].clone(),
        observed_positive,
        observations,
        mode,
        kind,
        reason,
        targets,
        iteration_consumer: f[28] == "PUBLIC_JAVAC_STARTED_GENERATE_ITERATION_IDENTITY_V1",
        vararg_consumer: f[28] == "PUBLIC_JAVAC_STARTED_GENERATE_VARARG_IDENTITY_V1",
        lambda_return_consumer: f[28] == "PUBLIC_JAVAC_STARTED_GENERATE_LAMBDA_RETURN_IDENTITY_V1",
    })
}

/// The existing source-census validator still sees exactly its legacy prefix.
pub(super) fn split_observations(observations: &str) -> Result<(&str, &str), String> {
    let mut end = 0;
    for line in observations.split_inclusive('\n') {
        end += line.len();
        if line.starts_with("SUMMARY\t") {
            return Ok((&observations[..end], &observations[end..]));
        }
    }
    Err("result-use execution lacks legacy SUMMARY".into())
}
pub(super) fn parse_epoch(
    tail: &str,
    sources: &BTreeMap<PathBuf, String>,
    parsed: &mut BTreeMap<PathBuf, crate::parser::ParsedProgram>,
) -> Result<ResultUseEpoch, String> {
    let mut rows = vec![];
    let mut outputs = BTreeMap::new();
    let mut dependencies = vec![];
    let mut vararg_consumers = vec![];
    let mut lambda_return_consumers = vec![];
    let mut summary = None;
    let mut sites = std::collections::BTreeSet::new();
    let mut dependency_keys = std::collections::BTreeSet::new();
    for line in tail.lines() {
        if summary.is_some() {
            return Err("observations after result-use epoch summary".into());
        }
        let mut c = line.split('\t');
        let kind = c.next().unwrap_or("");
        let f = c.map(decode64).collect::<Result<Vec<_>, _>>()?;
        match kind {
            "EXECUTABLE_RESULT_USE_V1" => {
                let row = parse_row(&f, sources, parsed)?;
                if !sites.insert((row.source.clone(), row.span.start(), row.span.end())) {
                    return Err("duplicate result-use invocation".into());
                }
                rows.push(row);
            }
            "RESULT_USE_LAMBDA_RETURN_CONSUMER_V1" => {
                let row=lambda_return_consumers::parse(&f,sources,parsed)?;
                if lambda_return_consumers.iter().any(|old:&lambda_return_consumers::OwnedLambdaReturnConsumer|old.same_child(&row)){
                    return Err("duplicate lambda return result consumer".into())
                }
                lambda_return_consumers.push(row);
            }
            "RESULT_USE_VARARG_CONSUMER_V1" => {
                let row = vararg_consumers::parse(&f, sources, parsed)?;
                if vararg_consumers
                    .iter()
                    .any(|old: &vararg_consumers::OwnedVarargConsumer| old.same_child(&row))
                {
                    return Err("duplicate vararg result consumer sidecar".into());
                }
                vararg_consumers.push(row);
            }
            "RESULT_USE_DEPENDENCY_V1" => {
                if f.len() != 3
                    || f[0].is_empty()
                    || f[1].is_empty()
                    || !sha256(&f[2])
                    || !dependency_keys.insert((f[0].clone(), f[1].clone()))
                {
                    return Err("invalid result-use dependency".into());
                }
                dependencies.push(f);
            }
            "RESULT_USE_CLASS_OUTPUT_V1" => {
                if f.len() != 2
                    || f[0].is_empty()
                    || !sha256(&f[1])
                    || outputs.insert(f[0].clone(), f[1].clone()).is_some()
                {
                    return Err("invalid/duplicate result-use class output".into());
                }
            }
            "RESULT_USE_EPOCH_V1" => {
                if f.len() != 3 {
                    return Err("invalid result-use epoch summary".into());
                }
                let count = f
                    .iter()
                    .map(|x| {
                        x.parse::<usize>()
                            .map_err(|_| "invalid result-use epoch count")
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                if count != [rows.len(), outputs.len(), 0] {
                    return Err("incomplete or erroneous result-use epoch".into());
                }
                summary = Some(());
            }
            _ => return Err("unknown result-use epoch record".into()),
        }
    }
    if summary.is_none() {
        return Err("missing result-use epoch summary".into());
    }
    Ok(ResultUseEpoch {
        rows,
        outputs,
        dependencies,
        vararg_consumers,
        lambda_return_consumers,
    })
}
pub(super) fn validate_dependency_epoch(
    legacy: &str,
    epoch: &ResultUseEpoch,
) -> Result<(), String> {
    for line in legacy
        .lines()
        .filter(|line| line.starts_with("DEPENDENCY\t"))
    {
        let row = line
            .split('\t')
            .skip(1)
            .map(decode64)
            .collect::<Result<Vec<_>, _>>()?;
        if row.len() != 3 || !epoch.dependencies.contains(&row) {
            return Err("result-use epoch omitted/changed an original CLASS input".into());
        }
    }
    // This owned compiler API deliberately supplies an empty classpath. Its
    // platform inputs are covered by the retained complete JDK modules image.
    // Other URI schemes cannot become uncaptured file dependencies silently.
    for row in &epoch.dependencies {
        let path = row[1]
            .strip_prefix("jrt:/")
            .ok_or("result-use dependency has no retained JDK input recipe")?;
        let (module, entry) = path
            .split_once('/')
            .ok_or("invalid result-use JRT dependency")?;
        if module.is_empty() || entry != format!("{}.class", row[0].replace('.', "/")) {
            return Err("result-use dependency binary/JRT identity mismatch".into());
        }
    }
    Ok(())
}

impl OwnedResultUse {
    fn matches(&self, selected: VerifiedExecutableSelection<'_>) -> bool {
        self.context.as_ref() == Some(selected.context())
            && self.span == selected.original_site()
            && self.name == selected.name()
            && self.owner == selected.target_binary_owner()
            && self.module == selected.target_module()
            && self.declared == selected.declared_erasure_descriptor()
            && self.instantiated == selected.instantiated_descriptor()
            && self.logical == selected.invocation_result_descriptor()
            && self.mode == selected.invocation_mode()
            && match selected.target_origin() {
                "CLASS" => self.origin == "CLASS",
                "SOURCE_DECLARED" | "SOURCE_IMPLICIT_DEFAULT" | "SOURCE_UNPOSITIONED" => {
                    self.origin == "SOURCE"
                }
                _ => false,
            }
    }
}

#[cfg(test)]
#[path = "../original_result_use_tests.rs"]
mod tests;
impl VerifiedOriginalEnvironment {
    pub(crate) fn has_result_use_epoch(&self) -> bool {
        self.result_uses.is_some()
    }
    pub(crate) fn result_use_inventory(&self) -> Result<Vec<VerifiedResultUse<'_>>, String> {
        self.validate_unchanged()?;
        let Some(epoch) = &self.result_uses else {
            return Ok(vec![]);
        };
        Ok(epoch
            .rows
            .iter()
            .filter(|row| row.kind.is_some() && row.site.is_some() && row.context.is_some())
            .map(|row| VerifiedResultUse { row })
            .collect())
    }
    pub(super) fn validate_result_use_selections(&self) -> Result<(), String> {
        let Some(epoch) = &self.result_uses else {
            return Ok(());
        };
        for row in &epoch.rows {
            let (Some(context), Some(site)) = (&row.context, &row.site) else {
                continue;
            };
            let selected = self
                .method_selection_snapshot(&row.source, context, site)?
                .ok_or("result-use has no same-site original selected method")?;
            if !row.matches(selected) {
                return Err("result-use original selected owner/ABI differs".into());
            }
        }
        Ok(())
    }
    pub(super) fn result_use_for_selected_snapshot(
        &self,
        path: &Path,
        context: &OriginalExecutableContext,
        site: &OriginalCallSiteId,
        selected: VerifiedExecutableSelection<'_>,
    ) -> Result<Option<VerifiedResultUse<'_>>, String> {
        if !self.owns_executable_selection(selected) {
            return Err("result-use selection belongs to another owned environment".into());
        }
        if site.executable_context() != context
            || site.original_source() != context.original_source()
            || self.sources.get(path).map(String::as_str) != Some(site.original_source())
            || selected.original_site() != site.source_span()
            || selected.context() != context
        {
            return Err("result-use current source/context/site mismatch".into());
        }
        let Some(epoch) = &self.result_uses else {
            return Ok(None);
        };
        let row = epoch
            .rows
            .iter()
            .find(|row| row.source.as_path() == path && row.site.as_ref() == Some(site))
            .ok_or("missing original result-use observation")?;
        if !row.matches(selected) {
            return Err("result-use selected callable differs".into());
        }
        if row.kind.is_none() {
            return Err(format!("unsupported original result-use: {}", row.reason));
        }
        Ok(Some(VerifiedResultUse { row }))
    }
}
