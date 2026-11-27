//! Original explicit this/super argument capabilities, separate from METHOD/NEW.
//! No current-body, allocation, or uninitialized receiver permission is implied.
use super::*;
use crate::diagnostics::Span;
use executable_adaptation::{parameters, parse_conversion, ArgumentConversion};
use executable_selection::{descriptor, path, span};
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct OwnedConstructorArgumentAdaptation {
    source: PathBuf,
    caller: Option<OriginalDeclarationId>,
    kind: ConstructorEdgeKind,
    chain: Span,
    argument: Span,
    index: usize,
    count: usize,
    owner: String,
    module: String,
    declared: String,
    instantiated: String,
    actual: String,
    formal: String,
    conversion: Option<ArgumentConversion>,
    readonly: bool,
    frontier: String,
}
#[derive(Clone, Copy, Debug)]
pub(crate) struct VerifiedConstructorArgumentAdaptation<'a> {
    row: &'a OwnedConstructorArgumentAdaptation,
    target: VerifiedConstructorSelection<'a>,
}
impl<'a> VerifiedConstructorArgumentAdaptation<'a> {
    pub(crate) fn argument_index(&self) -> usize {
        self.row.index
    }
    pub(crate) fn argument_count(&self) -> usize {
        self.row.count
    }
    pub(crate) fn chain_kind(&self) -> ConstructorEdgeKind {
        self.row.kind
    }
    pub(crate) fn chain_span(&self) -> Span {
        self.row.chain
    }
    pub(crate) fn argument_span(&self) -> Span {
        self.row.argument
    }
    pub(crate) fn caller(&self) -> &OriginalDeclarationId {
        self.row.caller.as_ref().unwrap()
    }
    pub(crate) fn target(&self) -> VerifiedConstructorSelection<'a> {
        self.target
    }
    pub(crate) fn declared_erasure_descriptor(&self) -> &str {
        &self.row.declared
    }
    pub(crate) fn instantiated_descriptor(&self) -> &str {
        &self.row.instantiated
    }
    pub(crate) fn actual_descriptor(&self) -> &str {
        &self.row.actual
    }
    pub(crate) fn formal_descriptor(&self) -> &str {
        &self.row.formal
    }
    pub(crate) fn conversion(&self) -> Option<&ArgumentConversion> {
        self.row.conversion.as_ref()
    }
    pub(crate) fn frontier(&self) -> Option<&str> {
        (!self.row.frontier.is_empty()).then_some(self.row.frontier.as_str())
    }
    pub(crate) fn frame_readonly(&self) -> bool {
        self.row.readonly
    }
}
fn arguments(
    text: &str,
    caller: Span,
    chain: Span,
    kind: ConstructorEdgeKind,
    positive: bool,
) -> Result<Vec<Span>, String> {
    let mut parser = tree_sitter::Parser::new();
    parser
        .set_language(&tree_sitter_java::LANGUAGE.into())
        .map_err(|e| e.to_string())?;
    let tree = parser
        .parse(text, None)
        .ok_or("constructor argument syntax missing")?;
    fn find(n: tree_sitter::Node<'_>, span: Span) -> Option<tree_sitter::Node<'_>> {
        if n.kind() == "constructor_declaration"
            && n.start_byte() == span.start()
            && n.end_byte() == span.end()
        {
            return Some(n);
        }
        let mut c = n.walk();
        let found = n.named_children(&mut c).find_map(|child| find(child, span));
        found
    }
    let constructor =
        find(tree.root_node(), caller).ok_or("constructor declaration syntax missing")?;
    let body = constructor
        .child_by_field_name("body")
        .ok_or("constructor body missing")?;
    let mut c = body.walk();
    let first = body
        .named_children(&mut c)
        .find(|n| !matches!(n.kind(), "line_comment" | "block_comment"))
        .ok_or("constructor has no explicit chain")?;
    if first.kind() != "explicit_constructor_invocation"
        || first.start_byte() != chain.start()
        || first.end_byte() < chain.end()
        || text
            .get(chain.end()..first.end_byte())
            .is_none_or(|suffix| suffix.trim() != ";")
    {
        return Err("argument chain is not exact first original constructor statement".into());
    }
    let args = first
        .child_by_field_name("arguments")
        .ok_or("constructor argument list missing")?;
    let spelling = text
        .get(first.start_byte()..args.start_byte())
        .ok_or("constructor chain prefix missing")?
        .trim();
    // Generic/qualified chains need their own syntax/hidden-argument recipe.
    if positive
        && spelling
            != match kind {
                ConstructorEdgeKind::This => "this",
                ConstructorEdgeKind::Super => "super",
                _ => return Err("not an explicit constructor chain".into()),
            }
    {
        return Err("constructor chain kind/qualifier differs from original syntax".into());
    }
    let mut c = args.walk();
    Ok(args
        .named_children(&mut c)
        .filter(|n| !matches!(n.kind(), "line_comment" | "block_comment"))
        .map(|n| Span::new(n.start_byte(), n.end_byte()))
        .collect())
}
fn parse_row(
    f: &[String],
    sources: &BTreeMap<PathBuf, String>,
    parsed: &mut BTreeMap<PathBuf, crate::parser::ParsedProgram>,
) -> Result<OwnedConstructorArgumentAdaptation, String> {
    if f.len() != 31 || f[27] != "PUBLIC_JAVAC_CHAIN_ARGUMENT_V1" {
        return Err("invalid constructor argument schema/proof".into());
    }
    let source = path(&f[0], sources)?;
    let text = &sources[&source];
    let caller_span = span(text, f, 1)?;
    let owner_span = span(text, f, 5)?;
    let chain = span(text, f, 9)?;
    let argument = span(text, f, 14)?;
    if owner_span.start() > caller_span.start()
        || caller_span.end() > owner_span.end()
        || caller_span.start() > chain.start()
        || chain.end() > caller_span.end()
        || chain.start() > argument.start()
        || argument.end() > chain.end()
    {
        return Err("constructor argument outside original caller/chain".into());
    }
    let kind = match f[8].as_str() {
        "THIS" => ConstructorEdgeKind::This,
        "SUPER" => ConstructorEdgeKind::Super,
        _ => return Err("invalid constructor argument edge kind".into()),
    };
    let index = f[12]
        .parse::<usize>()
        .map_err(|_| "bad constructor argument index")?;
    let count = f[13]
        .parse::<usize>()
        .map_err(|_| "bad constructor argument count")?;
    if index >= count || count > 65535 {
        return Err("constructor argument index/count mismatch".into());
    }
    parsed
        .entry(source.clone())
        .or_insert_with(|| crate::parser::parse_java_source(text));
    let unit = &parsed[&source];
    let owner = executable_types::original_owner(unit, owner_span, &f[4])?;
    let caller = unit
        .original_syntax
        .named_declaration_at(caller_span, "constructor_declaration")
        .cloned()
        .filter(|c| {
            owner
                .as_ref()
                .is_some_and(|owner| c.is_direct_constructor_of(owner))
        });
    let readonly = match f[24].as_str() {
        "true" => true,
        "false" => false,
        _ => return Err("bad constructor frame-readonly proof".into()),
    };
    if !matches!(f[25].as_str(), "SELECT_EXECUTABLE_V1" | "UNAVAILABLE")
        || f[28].parse::<usize>().is_err()
        || !descriptor(&f[19], true, true)
        || !f[19].ends_with(")V")
        || f[17].is_empty()
    {
        return Err("invalid constructor argument selected target/provenance".into());
    }
    let actual_ok = f[21] == "NULL" || descriptor(&f[21], false, false);
    if !actual_ok {
        return Err("invalid constructor actual argument descriptor".into());
    }
    let conversion = if f[23].is_empty() {
        None
    } else {
        Some(parse_conversion(&f[23], index)?)
    };
    let instantiated = if f[20].is_empty() {
        None
    } else {
        Some(parameters(&f[20]).ok_or("invalid constructor instantiated descriptor")?)
    };
    if !f[20].is_empty() && !f[20].ends_with(")V") {
        return Err("constructor instantiated return must be void".into());
    }
    if let Some(c) = &conversion {
        if c.source_descriptor() != f[21] || c.target_descriptor() != f[22] {
            return Err("constructor conversion source/formal mismatch".into());
        }
    }
    for (graph, desc) in [(&f[29], &f[21]), (&f[30], &f[22])] {
        if let Some(graph) = decode_original_type_selection(graph) {
            if executable_types::graph_descriptor(&graph).is_some_and(|actual| actual != *desc) {
                return Err("constructor argument graph/descriptor mismatch".into());
            }
        }
    }
    if f[26].is_empty() {
        let formals = instantiated
            .as_ref()
            .ok_or("positive constructor argument lacks instantiated signature")?;
        if !readonly
            || f[25] != "SELECT_EXECUTABLE_V1"
            || caller.is_none()
            || conversion.is_none()
            || formals.len() != count
            || formals.get(index) != Some(&f[22])
            || f[21] != "NULL" && decode_original_type_selection(&f[29]).is_none()
            || decode_original_type_selection(&f[30]).is_none()
        {
            return Err("positive constructor argument lacks exact typed readonly frame".into());
        }
    }
    if caller.is_some() {
        let original = arguments(text, caller_span, chain, kind, f[26].is_empty())?;
        if original.len() != count || original.get(index) != Some(&argument) {
            return Err("constructor argument is not exact original indexed expression".into());
        }
    }
    Ok(OwnedConstructorArgumentAdaptation {
        source,
        caller,
        kind,
        chain,
        argument,
        index,
        count,
        owner: f[17].clone(),
        module: f[18].clone(),
        declared: f[19].clone(),
        instantiated: f[20].clone(),
        actual: f[21].clone(),
        formal: f[22].clone(),
        conversion,
        readonly,
        frontier: f[26].clone(),
    })
}
pub(super) fn parse_epoch(
    tail: &str,
    sources: &BTreeMap<PathBuf, String>,
    parsed: &mut BTreeMap<PathBuf, crate::parser::ParsedProgram>,
) -> Result<(String, Vec<OwnedConstructorArgumentAdaptation>), String> {
    let mut rest = String::new();
    let mut rows: Vec<OwnedConstructorArgumentAdaptation> = vec![];
    let mut summary = false;
    for line in tail.split_inclusive('\n') {
        let mut columns = line.trim_end_matches('\n').split('\t');
        let tag = columns.next().unwrap_or("");
        if tag.starts_with("CONSTRUCTOR_ARGUMENT_") {
            if summary {
                return Err("constructor argument rows after terminal epoch".into());
            }
            let f = columns.map(decode64).collect::<Result<Vec<_>, _>>()?;
            match tag {
                "CONSTRUCTOR_ARGUMENT_ADAPTATION_V1" => {
                    let row = parse_row(&f, sources, parsed)?;
                    if rows.iter().any(|r| {
                        r.source == row.source && r.chain == row.chain && r.index == row.index
                    }) {
                        return Err("duplicate constructor argument receipt".into());
                    }
                    rows.push(row);
                }
                "CONSTRUCTOR_ARGUMENT_EPOCH_V1" => {
                    if f.len() != 3
                        || f[0].parse::<usize>().ok() != Some(rows.len())
                        || f[1] != "0"
                        || f[2] != "PUBLIC_JAVAC_CHAIN_ARGUMENT_V1"
                    {
                        return Err("invalid constructor argument epoch".into());
                    }
                    summary = true;
                }
                _ => return Err("unknown constructor argument record".into()),
            }
        } else {
            rest.push_str(line);
        }
    }
    if !summary {
        return Err("missing constructor argument epoch".into());
    }
    for row in &rows {
        let group = rows
            .iter()
            .filter(|r| r.source == row.source && r.chain == row.chain)
            .collect::<Vec<_>>();
        if group.len() != row.count
            || group.iter().any(|r| {
                r.count != row.count
                    || r.caller != row.caller
                    || r.kind != row.kind
                    || r.owner != row.owner
                    || r.module != row.module
                    || r.declared != row.declared
                    || r.instantiated != row.instantiated
                    || r.readonly != row.readonly
            })
        {
            return Err("incomplete/inconsistent constructor argument frame".into());
        }
    }
    Ok((rest, rows))
}
impl VerifiedOriginalEnvironment {
    pub(crate) fn has_constructor_argument_epoch(&self) -> bool {
        self.constructor_argument_adaptations.is_some()
    }
    pub(crate) fn constructor_chain_argument(
        &self,
        path_: &Path,
        caller: &OriginalDeclarationId,
        kind: ConstructorEdgeKind,
        index: usize,
    ) -> Result<Option<VerifiedConstructorArgumentAdaptation<'_>>, String> {
        self.validate_unchanged()?;
        let path = path_.canonicalize().map_err(|e| e.to_string())?;
        self.constructor_chain_argument_snapshot(&path, caller, kind, index)
    }
    pub(super) fn constructor_chain_argument_snapshot(
        &self,
        path: &Path,
        caller: &OriginalDeclarationId,
        kind: ConstructorEdgeKind,
        index: usize,
    ) -> Result<Option<VerifiedConstructorArgumentAdaptation<'_>>, String> {
        let Some(target) = self.constructor_chain_selection_snapshot(path, caller, kind)? else {
            return Ok(None);
        };
        let mut rows = self
            .constructor_argument_adaptations
            .iter()
            .flatten()
            .filter(|r| {
                r.source == path
                    && r.caller.as_ref() == Some(caller)
                    && r.kind == kind
                    && r.index == index
            });
        let Some(row) = rows.next() else {
            return Ok(None);
        };
        if rows.next().is_some() {
            return Err("ambiguous constructor argument adaptation".into());
        }
        if target.original_site() != Some(row.chain)
            || target.target_binary_owner() != row.owner
            || target.target_module() != row.module
            || target.declared_erasure_descriptor() != row.declared
        {
            return Err("constructor argument selected target/site mismatch".into());
        }
        Ok(Some(VerifiedConstructorArgumentAdaptation { row, target }))
    }
}
#[cfg(test)]
#[path = "../original_constructor_argument_adaptation_tests.rs"]
mod tests;
