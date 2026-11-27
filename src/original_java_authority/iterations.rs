//! Owned javac-derived foreach translation. These are statement capabilities,
//! never fabricated original invocation sites or current-body permissions.
use super::*;
use crate::diagnostics::Span;
use executable_selection::{descriptor, path, span};
use std::collections::BTreeSet;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum IterationKind {
    Array,
    Iterable,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum IterationMemberRole {
    Iterator,
    HasNext,
    Next,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct VerifiedIterationMember {
    role: IterationMemberRole,
    owner: String,
    module: String,
    name: String,
    declared: String,
    instantiated: String,
    interface: bool,
}
impl VerifiedIterationMember {
    pub(crate) fn role(&self) -> IterationMemberRole {
        self.role
    }
    pub(crate) fn owner_binary(&self) -> &str {
        &self.owner
    }
    pub(crate) fn module(&self) -> &str {
        &self.module
    }
    pub(crate) fn origin(&self) -> &str {
        "CLASS"
    }
    pub(crate) fn name(&self) -> &str {
        &self.name
    }
    pub(crate) fn declared_erasure_descriptor(&self) -> &str {
        &self.declared
    }
    pub(crate) fn instantiated_descriptor(&self) -> &str {
        &self.instantiated
    }
    pub(crate) fn owner_is_public(&self) -> bool {
        true
    }
    pub(crate) fn owner_is_top_level(&self) -> bool {
        true
    }
    pub(crate) fn owner_is_interface(&self) -> bool {
        self.interface
    }
    pub(crate) fn member_is_public(&self) -> bool {
        true
    }
    pub(crate) fn is_static(&self) -> bool {
        false
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
struct OwnedIteration {
    source: PathBuf,
    context: Option<OriginalExecutableContext>,
    site: Option<OriginalEnhancedForSiteId>,
    whole: Span,
    kind: IterationKind,
    iterable: Option<OriginalJavaTypeSelection>,
    iterable_descriptor: String,
    variable: Option<OriginalJavaTypeSelection>,
    variable_descriptor: String,
    members: Vec<VerifiedIterationMember>,
    elements: Vec<ReferenceTypeTarget>,
    pre: Vec<ReferenceTypeTarget>,
    root: Option<OriginalCallSiteId>,
    positive: bool,
    frontier: String,
}
#[derive(Clone, Debug, PartialEq, Eq)]
struct Consumer {
    source: PathBuf,
    context: OriginalExecutableContext,
    loop_site: OriginalEnhancedForSiteId,
    call: OriginalCallSiteId,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct IterationEpoch {
    rows: Vec<OwnedIteration>,
    consumers: Vec<Consumer>,
}
#[derive(Clone, Copy, Debug)]
pub(crate) struct VerifiedIteration<'a> {
    row: &'a OwnedIteration,
}
impl VerifiedIteration<'_> {
    pub(crate) fn original_site(&self) -> &OriginalEnhancedForSiteId {
        self.row.site.as_ref().unwrap()
    }
    pub(crate) fn kind(&self) -> IterationKind {
        self.row.kind
    }
    pub(crate) fn iterable_descriptor(&self) -> &str {
        &self.row.iterable_descriptor
    }
    pub(crate) fn variable_descriptor(&self) -> &str {
        &self.row.variable_descriptor
    }
    pub(crate) fn iterator_member(&self) -> Option<&VerifiedIterationMember> {
        self.row
            .members
            .iter()
            .find(|m| m.role == IterationMemberRole::Iterator)
    }
    pub(crate) fn has_next_member(&self) -> Option<&VerifiedIterationMember> {
        self.row
            .members
            .iter()
            .find(|m| m.role == IterationMemberRole::HasNext)
    }
    pub(crate) fn next_member(&self) -> Option<&VerifiedIterationMember> {
        self.row
            .members
            .iter()
            .find(|m| m.role == IterationMemberRole::Next)
    }
    pub(crate) fn element_targets(&self) -> &[ReferenceTypeTarget] {
        &self.row.elements
    }
    pub(crate) fn pre_iterator_targets(&self) -> &[ReferenceTypeTarget] {
        &self.row.pre
    }
}
#[derive(Clone, Copy, Debug)]
pub(crate) struct IterationObservation<'a> {
    row: &'a OwnedIteration,
}
impl IterationObservation<'_> {
    pub(crate) fn source(&self) -> &Path {
        &self.row.source
    }
    pub(crate) fn original_site(&self) -> Option<&OriginalEnhancedForSiteId> {
        self.row.site.as_ref()
    }
    pub(crate) fn kind(&self) -> IterationKind {
        self.row.kind
    }
    pub(crate) fn is_supported(&self) -> bool {
        self.row.positive
    }
    pub(crate) fn frontier(&self) -> &str {
        &self.row.frontier
    }
}
fn member(value: &str, role: IterationMemberRole) -> Result<VerifiedIterationMember, String> {
    let mut f = value.split('\t');
    if f.next() != Some("DERIVED_ITERATION_MEMBER_V1") {
        return Err("invalid iteration member frame".into());
    }
    let f = f.map(decode64).collect::<Result<Vec<_>, _>>()?;
    let (tag, name, abi) = match role {
        IterationMemberRole::Iterator => ("ITERATOR", "iterator", "()Ljava/util/Iterator;"),
        IterationMemberRole::HasNext => ("HAS_NEXT", "hasNext", "()Z"),
        IterationMemberRole::Next => ("NEXT", "next", "()Ljava/lang/Object;"),
    };
    if f.len() != 13
        || f[0] != tag
        || f[1].is_empty()
        || f[2] != "java.base"
        || f[3] != "CLASS"
        || f[4] != name
        || f[5] != abi
        || !descriptor(&f[6], true, true)
        || f[7] != "true"
        || f[8] != "true"
        || !matches!(f[9].as_str(), "true" | "false")
        || f[10] != "true"
        || f[11] != "false"
        || f[12] != "PUBLIC_JAVAC_DERIVED_MEMBER_V1"
    {
        return Err("iteration member role/owner/ABI/access proof mismatch".into());
    }
    let inst = crate::jvm_class_metadata::method_descriptor(&f[6])?;
    if !inst.parameters().is_empty()
        || (role == IterationMemberRole::HasNext && f[6] != "()Z")
        || (role != IterationMemberRole::HasNext
            && !matches!(
                inst.result(),
                crate::jvm_class_metadata::ValueType::Reference(_)
            ))
    {
        return Err("iteration member instantiated ABI mismatch".into());
    }
    Ok(VerifiedIterationMember {
        role,
        owner: f[1].clone(),
        module: f[2].clone(),
        name: f[4].clone(),
        declared: f[5].clone(),
        instantiated: f[6].clone(),
        interface: f[9] == "true",
    })
}
fn context(
    f: &[String],
    sources: &BTreeMap<PathBuf, String>,
    parsed: &mut BTreeMap<PathBuf, crate::parser::ParsedProgram>,
) -> Result<(PathBuf, Option<OriginalExecutableContext>), String> {
    let source = path(&f[0], sources)?;
    let text = &sources[&source];
    let cs = span(text, f, 2)?;
    let os = span(text, f, 6)?;
    if os.start() > cs.start()
        || cs.end() > os.end()
        || !matches!(
            f[1].as_str(),
            "METHOD"
                | "CONSTRUCTOR"
                | "FIELD_INITIALIZER"
                | "INSTANCE_INITIALIZER"
                | "STATIC_INITIALIZER"
        )
    {
        return Err("invalid iteration executable context".into());
    }
    parsed
        .entry(source.clone())
        .or_insert_with(|| crate::parser::parse_java_source(text));
    let unit = &parsed[&source];
    let owner = executable_types::original_owner(unit, os, &f[9])?;
    let context = unit
        .original_syntax
        .executable_context_at(&f[1], cs, &f[5])
        .cloned()
        .filter(|c| {
            owner.as_ref().is_some_and(|owner| match c {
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
    Ok((source, context))
}
fn tape(
    value: &str,
    sources: &BTreeMap<PathBuf, String>,
    parsed: &mut BTreeMap<PathBuf, crate::parser::ParsedProgram>,
) -> Result<Vec<ReferenceTypeTarget>, String> {
    if value.is_empty() {
        return Ok(vec![]);
    }
    value
        .split('\n')
        .map(|row| result_use::parse_target(row, sources, parsed))
        .collect()
}
fn root_call(text: &str, whole: Span) -> Result<Option<Span>, String> {
    let mut parser = tree_sitter::Parser::new();
    parser
        .set_language(&tree_sitter_java::LANGUAGE.into())
        .map_err(|e| e.to_string())?;
    let tree = parser
        .parse(text, None)
        .ok_or("iteration source syntax missing")?;
    fn find<'a>(n: tree_sitter::Node<'a>, span: Span) -> Option<tree_sitter::Node<'a>> {
        if n.kind() == "enhanced_for_statement"
            && n.start_byte() == span.start()
            && n.end_byte() == span.end()
        {
            return Some(n);
        }
        let mut cursor = n.walk();
        let found = n
            .named_children(&mut cursor)
            .find_map(|child| find(child, span));
        found
    }
    let Some(node) = find(tree.root_node(), whole) else {
        return Err("iteration has no exact loop tree".into());
    };
    let mut value = node
        .child_by_field_name("value")
        .ok_or("loop iterable missing")?;
    while value.kind() == "parenthesized_expression" {
        let mut cursor = value.walk();
        value = value
            .named_children(&mut cursor)
            .next()
            .ok_or("empty parenthesized iterable")?;
    }
    Ok((value.kind() == "method_invocation")
        .then(|| Span::new(value.start_byte(), value.end_byte())))
}
fn parse_row(
    f: &[String],
    sources: &BTreeMap<PathBuf, String>,
    parsed: &mut BTreeMap<PathBuf, crate::parser::ParsedProgram>,
) -> Result<OwnedIteration, String> {
    if f.len() != 46 || f[43] != "PUBLIC_JAVAC_DERIVED_ITERATION_V1" {
        return Err("invalid iteration schema/proof".into());
    }
    let (source, context) = context(f, sources, parsed)?;
    let text = &sources[&source];
    let whole = span(text, f, 10)?;
    let iterable_span = span(text, f, 13)?;
    let variable_span = span(text, f, 16)?;
    let body_span = span(text, f, 22)?;
    let written = if f[19..22].iter().all(String::is_empty) {
        None
    } else {
        Some(span(text, f, 19)?)
    };
    let cs = span(text, f, 2)?;
    if cs.start() > whole.start()
        || whole.end() > cs.end()
        || [iterable_span, variable_span, body_span]
            .iter()
            .any(|s| whole.start() > s.start() || s.end() > whole.end())
        || variable_span.end() > iterable_span.start()
        || iterable_span.end() > body_span.start()
    {
        return Err("iteration spans outside original loop/context".into());
    }
    let unit = &parsed[&source];
    let mut candidates = unit
        .original_syntax
        .enhanced_for_sites()
        .iter()
        .filter(|s| {
            Some(s.executable_context()) == context.as_ref()
                && s.whole_span() == whole
                && s.iterable_span() == iterable_span
                && s.variable_span() == variable_span
                && s.body_span() == body_span
                && written.is_none_or(|w| s.written_type_span() == w)
        });
    let site = candidates.next().cloned();
    if candidates.next().is_some() {
        return Err("ambiguous original iteration site".into());
    }
    if let Some(site) = &site {
        if text.get(site.name_span().start()..site.name_span().end()) != Some(f[25].as_str()) {
            return Err("iteration variable syntax differs".into());
        }
    }
    let positive = match f[41].as_str() {
        "POSITIVE" | "ARRAY_ROUTE" => true,
        "UNSUPPORTED" => false,
        _ => return Err("invalid iteration status".into()),
    };
    if positive != f[42].is_empty()
        || !matches!(f[45].as_str(), "true" | "false")
        || f[44].parse::<usize>().is_err()
    {
        return Err("iteration status/reason/count/binding mismatch".into());
    }
    if !matches!(
        f[26].as_str(),
        "ARRAY" | "DECLARED" | "TYPEVAR" | "INTERSECTION"
    ) {
        return Err("invalid attributed iterable kind".into());
    }
    let kind = if f[26] == "ARRAY" {
        IterationKind::Array
    } else {
        IterationKind::Iterable
    };
    let iterable = decode_original_type_selection(&f[27]);
    let variable = decode_original_type_selection(&f[30]);
    let observed_call = if f[38..41].iter().all(String::is_empty) {
        None
    } else {
        Some(span(text, f, 38)?)
    };
    if root_call(text, whole)? != observed_call {
        return Err("iteration root call presence/span differs from original syntax".into());
    }
    let root = if let Some(call) = observed_call {
        let mut calls = unit.original_syntax.call_sites.iter().filter(|s| {
            s.source_span() == call && Some(s.executable_context()) == context.as_ref()
        });
        let found = calls.next().cloned();
        if context.is_some() && (calls.next().is_some() || found.is_none()) {
            return Err("iteration root invocation identity missing/ambiguous".into());
        }
        found
    } else {
        None
    };
    let members = if f[41] == "POSITIVE" {
        vec![
            member(&f[33], IterationMemberRole::Iterator)?,
            member(&f[34], IterationMemberRole::HasNext)?,
            member(&f[35], IterationMemberRole::Next)?,
        ]
    } else {
        if f[33..38].iter().any(|v| !v.is_empty()) {
            return Err("nonpositive loop carries executable protocol".into());
        }
        vec![]
    };
    let elements = tape(&f[36], sources, parsed)?;
    let pre = tape(&f[37], sources, parsed)?;
    if positive {
        if context.is_none()
            || site.is_none()
            || written.is_none()
            || iterable.is_none()
            || variable.is_none()
            || !descriptor(&f[28], false, false)
            || !descriptor(&f[31], false, false)
        {
            return Err("positive loop lacks exact original syntax/types".into());
        }
        for (graph, desc) in [
            (iterable.as_ref().unwrap(), &f[28]),
            (variable.as_ref().unwrap(), &f[31]),
        ] {
            if executable_types::graph_descriptor(graph).is_some_and(|d| d != *desc) {
                return Err("iteration graph/descriptor disagreement".into());
            }
        }
        if f[41] == "ARRAY_ROUTE" {
            if kind != IterationKind::Array
                || !f[28].starts_with('[')
                || f[44] != "0"
                || f[45] != "false"
                || !f[32].is_empty()
            {
                return Err("invalid array iteration route".into());
            }
        } else {
            if kind != IterationKind::Iterable
                || f[44] != "1"
                || f[45] != "true"
                || !f[28].starts_with(['L', '['])
                || !f[31].starts_with(['L', '['])
            {
                return Err("invalid positive reference iteration proof".into());
            }
            let view = decode_original_type_selection(&f[32])
                .ok_or("iteration Iterable view graph missing")?;
            if !matches!(view,OriginalJavaTypeSelection::Declared{binary_name,module,origin:OriginalSelectedTypeOrigin::Class,enclosing:None,..}if binary_name=="java.lang.Iterable"&&module=="java.base")
            {
                return Err("iteration view is not genuine JDK Iterable".into());
            }
            if elements
                .last()
                .is_some_and(|target| target.descriptor() != f[31])
            {
                return Err("iteration final element target differs from variable erasure".into());
            }
            if !pre.is_empty() && root.is_none() {
                return Err("iteration pre-tape without original call".into());
            }
        }
    }
    Ok(OwnedIteration {
        source,
        context,
        site,
        whole,
        kind,
        iterable,
        iterable_descriptor: f[28].clone(),
        variable,
        variable_descriptor: f[31].clone(),
        members,
        elements,
        pre,
        root,
        positive,
        frontier: f[42].clone(),
    })
}
fn parse_consumer(
    f: &[String],
    sources: &BTreeMap<PathBuf, String>,
    parsed: &mut BTreeMap<PathBuf, crate::parser::ParsedProgram>,
) -> Result<Consumer, String> {
    if f.len() != 17 || f[16] != "EXACT_ORIGINAL_ITERABLE_CALL_RECEIVER_V1" {
        return Err("invalid iteration consumer schema/proof".into());
    }
    let (source, context) = context(f, sources, parsed)?;
    let context = context.ok_or("iteration consumer has no original caller")?;
    let text = &sources[&source];
    let whole = span(text, f, 10)?;
    let call_span = span(text, f, 13)?;
    if root_call(text, whole)? != Some(call_span) {
        return Err("iteration consumer is not exact original iterable invocation".into());
    }
    let index = &parsed[&source].original_syntax;
    let mut loops = index
        .enhanced_for_sites()
        .iter()
        .filter(|site| site.whole_span() == whole && site.executable_context() == &context);
    let loop_site = loops
        .next()
        .cloned()
        .ok_or("iteration consumer loop syntax missing")?;
    if loops.next().is_some() {
        return Err("ambiguous iteration consumer loop".into());
    }
    let mut calls = index
        .call_sites
        .iter()
        .filter(|site| site.source_span() == call_span && site.executable_context() == &context);
    let call = calls
        .next()
        .cloned()
        .ok_or("iteration consumer original invocation missing")?;
    if calls.next().is_some() {
        return Err("ambiguous iteration consumer invocation".into());
    }
    Ok(Consumer {
        source,
        context,
        loop_site,
        call,
    })
}
pub(super) fn parse_epoch(
    tail: &str,
    sources: &BTreeMap<PathBuf, String>,
    parsed: &mut BTreeMap<PathBuf, crate::parser::ParsedProgram>,
) -> Result<(String, IterationEpoch), String> {
    let mut rest = String::new();
    let mut rows = vec![];
    let mut consumers = vec![];
    let mut keys = BTreeSet::new();
    let mut consumer_keys = BTreeSet::new();
    let mut summary = false;
    let mut final_summary = false;
    for line in tail.split_inclusive('\n') {
        let mut columns = line.trim_end_matches('\n').split('\t');
        let tag = columns.next().unwrap_or("");
        if tag.starts_with("EXECUTABLE_ITERATION")
            || tag.starts_with("ITERATION_")
            || tag.starts_with("RESULT_USE_ITERATION")
        {
            if summary || final_summary {
                return Err("iteration record after its terminal epoch".into());
            }
            let f = columns.map(decode64).collect::<Result<Vec<_>, _>>()?;
            match tag {
                "EXECUTABLE_ITERATION_V1" => {
                    let row = parse_row(&f, sources, parsed)?;
                    if !keys.insert((row.source.clone(), row.whole.start(), row.whole.end())) {
                        return Err("duplicate original iteration row".into());
                    }
                    rows.push(row);
                }
                "RESULT_USE_ITERATION_CONSUMER_V1" => {
                    let row = parse_consumer(&f, sources, parsed)?;
                    if !consumer_keys.insert((
                        row.source.clone(),
                        row.loop_site.whole_span().start(),
                        row.call.source_span().start(),
                    )) {
                        return Err("duplicate iteration result consumer".into());
                    }
                    consumers.push(row);
                }
                "ITERATION_EPOCH_V1" => {
                    if f.len() != 3
                        || f[0].parse::<usize>().ok() != Some(rows.len())
                        || f[1] != "0"
                        || f[2] != "PUBLIC_JAVAC_DERIVED_ITERATION_V1"
                    {
                        return Err("invalid/incomplete iteration epoch".into());
                    }
                    summary = true;
                }
                _ => return Err("unknown iteration epoch record".into()),
            }
        } else {
            if tag == "RESULT_USE_EPOCH_V1" {
                final_summary = true;
            }
            rest.push_str(line);
        }
    }
    if !summary || !final_summary {
        return Err("missing iteration/final generation epoch".into());
    }
    for (source, text) in sources {
        parsed
            .entry(source.clone())
            .or_insert_with(|| crate::parser::parse_java_source(text));
        for site in parsed[source].original_syntax.enhanced_for_sites() {
            if rows
                .iter()
                .filter(|row| row.source == *source && row.site.as_ref() == Some(site))
                .count()
                != 1
            {
                return Err("iteration epoch omits represented original loop".into());
            }
        }
    }
    Ok((rest, IterationEpoch { rows, consumers }))
}
impl VerifiedOriginalEnvironment {
    pub(crate) fn has_iteration_epoch(&self) -> bool {
        self.iterations.is_some()
    }
    pub(crate) fn iteration_observations(&self) -> Vec<IterationObservation<'_>> {
        self.iterations
            .iter()
            .flat_map(|epoch| epoch.rows.iter())
            .map(|row| IterationObservation { row })
            .collect()
    }
    pub(crate) fn iteration_inventory(&self) -> Result<Vec<VerifiedIteration<'_>>, String> {
        Ok(self
            .iterations
            .iter()
            .flat_map(|epoch| epoch.rows.iter())
            .filter(|row| row.positive && row.site.is_some() && row.context.is_some())
            .map(|row| VerifiedIteration { row })
            .collect())
    }
    pub(crate) fn iteration_selection(
        &self,
        path_: &Path,
        context: &OriginalExecutableContext,
        site: &OriginalEnhancedForSiteId,
    ) -> Result<Option<VerifiedIteration<'_>>, String> {
        self.validate_unchanged()?;
        let source = path_.canonicalize().map_err(|e| e.to_string())?;
        let Some(text) = self.sources.get(&source) else {
            return Ok(None);
        };
        let parsed = crate::parser::parse_java_source(text);
        self.iteration_selection_snapshot(&source, context, site, &parsed)
    }
    pub(super) fn iteration_selection_snapshot(
        &self,
        source: &Path,
        context: &OriginalExecutableContext,
        site: &OriginalEnhancedForSiteId,
        parsed: &crate::parser::ParsedProgram,
    ) -> Result<Option<VerifiedIteration<'_>>, String> {
        let Some(text) = self.sources.get(source) else {
            return Ok(None);
        };
        if site.original_source() != text
            || context.original_source() != text
            || site.executable_context() != context
            || !parsed.original_syntax.valid_syntax
            || parsed.original_syntax.unit.as_ref() != text
            || parsed
                .original_syntax
                .enhanced_for_sites()
                .iter()
                .filter(|s| *s == site)
                .count()
                != 1
        {
            return Ok(None);
        }
        let mut rows = self
            .iterations
            .iter()
            .flat_map(|e| e.rows.iter())
            .filter(|row| {
                row.source == source
                    && row.context.as_ref() == Some(context)
                    && row.site.as_ref() == Some(site)
            });
        let Some(row) = rows.next() else {
            return Ok(None);
        };
        if rows.next().is_some() {
            return Err("ambiguous original iteration selection".into());
        }
        if !row.positive {
            return Err(format!(
                "unsupported original derived iteration: {}",
                row.frontier
            ));
        }
        Ok(Some(VerifiedIteration { row }))
    }
    pub(super) fn validate_iteration_consumers(&self) -> Result<(), String> {
        let Some(epoch) = &self.iterations else {
            return Ok(());
        };
        let result = self.result_uses.as_ref();
        for consumer in &epoch.consumers {
            let mut loops = epoch.rows.iter().filter(|row| {
                row.source == consumer.source
                    && row.context.as_ref() == Some(&consumer.context)
                    && row.site.as_ref() == Some(&consumer.loop_site)
            });
            let loop_ = loops
                .next()
                .ok_or("iteration consumer loop observation missing")?;
            if loops.next().is_some()
                || !loop_.positive
                || loop_.kind != IterationKind::Iterable
                || loop_.root.as_ref() != Some(&consumer.call)
            {
                return Err("iteration consumer lacks same positive loop/root".into());
            }
            let result = result.ok_or("iteration consumer lacks result-use epoch")?;
            let mut calls = result.rows.iter().filter(|row| {
                row.source == consumer.source
                    && row.context.as_ref() == Some(&consumer.context)
                    && row.site.as_ref() == Some(&consumer.call)
            });
            let call = calls
                .next()
                .ok_or("iteration consumer result observation missing")?;
            if calls.next().is_some()
                || !call.iteration_consumer
                || call.kind.is_none()
                || call.span != consumer.call.source_span()
                || call.targets != loop_.pre
            {
                return Err(
                    "iteration consumer result/tape/tag differs from exact loop receiver".into(),
                );
            }
        }
        if let Some(result) = result {
            for row in result.rows.iter().filter(|row| row.iteration_consumer) {
                if row.kind.is_none()
                    || epoch
                        .consumers
                        .iter()
                        .filter(|c| {
                            c.source == row.source
                                && Some(&c.context) == row.context.as_ref()
                                && Some(&c.call) == row.site.as_ref()
                        })
                        .count()
                        != 1
                {
                    return Err(
                        "tagged iteration result lacks unique original receiver sidecar".into(),
                    );
                }
            }
        }
        Ok(())
    }
}
#[cfg(test)]
#[path = "../original_iteration_tests.rs"]
mod tests;
