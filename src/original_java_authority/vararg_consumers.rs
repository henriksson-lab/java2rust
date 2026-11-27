//! Compiler-derived expanded METHOD-argument consumers. No synthetic call IDs.
use super::*;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct OwnedVarargConsumer {
    child: ResultUsePrefix,
    prefix: Vec<String>,
    outer: OriginalCallSiteId,
    argument_index: usize,
    fixed: usize,
    array: String,
    original_argument_count: usize,
}
impl OwnedVarargConsumer {
    pub(super) fn same_child(&self, other: &Self) -> bool {
        self.child.source == other.child.source && self.child.site == other.child.site
    }
    fn matches_result(&self, row: &OwnedResultUse) -> bool {
        self.child.source == row.source
            && self.child.context == row.context
            && self.child.site == row.site
            && self.child.span == row.span
            && self.child.mode == row.mode
            && self.prefix[13] == row.name
            && self.prefix[14] == row.declared
            && self.prefix[15] == row.instantiated
            && self.prefix[16] == row.logical
            && decode_original_type_selection(&self.prefix[17]) == row.logical_graph
            && self.prefix[18] == row.expected_event_owner
            && self.prefix[19] == row.owner
            && self.prefix[20] == row.module
            && self.prefix[21] == row.origin
    }
}
fn arguments(text: &str, outer: Span) -> Result<Vec<Span>, String> {
    let mut parser = tree_sitter::Parser::new();
    parser
        .set_language(&tree_sitter_java::LANGUAGE.into())
        .map_err(|error| error.to_string())?;
    let tree = parser
        .parse(text, None)
        .ok_or("vararg consumer syntax missing")?;
    fn locate(node: tree_sitter::Node<'_>, span: Span) -> Option<tree_sitter::Node<'_>> {
        if node.kind() == "method_invocation"
            && node.start_byte() == span.start()
            && node.end_byte() == span.end()
        {
            return Some(node);
        }
        let mut cursor = node.walk();
        let found = node
            .named_children(&mut cursor)
            .find_map(|child| locate(child, span));
        found
    }
    let call = locate(tree.root_node(), outer)
        .ok_or("vararg consumer outer original method call missing")?;
    let args = call
        .child_by_field_name("arguments")
        .ok_or("vararg consumer original argument list missing")?;
    let mut cursor = args.walk();
    let mut out = Vec::new();
    for mut argument in args
        .named_children(&mut cursor)
        .filter(|node| !matches!(node.kind(), "line_comment" | "block_comment"))
    {
        while argument.kind() == "parenthesized_expression" {
            let mut cursor = argument.walk();
            let children = argument
                .named_children(&mut cursor)
                .filter(|node| !matches!(node.kind(), "line_comment" | "block_comment"))
                .collect::<Vec<_>>();
            let [child] = children.as_slice() else {
                return Err("vararg consumer original parentheses malformed".into());
            };
            argument = *child;
        }
        out.push(Span::new(argument.start_byte(), argument.end_byte()));
    }
    Ok(out)
}
pub(super) fn parse(
    f: &[String],
    sources: &BTreeMap<PathBuf, String>,
    parsed: &mut BTreeMap<PathBuf, crate::parser::ParsedProgram>,
) -> Result<OwnedVarargConsumer, String> {
    if f.len() != 30 || f[29] != "EXACT_ORIGINAL_EXPANDED_METHOD_ARGUMENT_V1" {
        return Err("invalid expanded vararg consumer schema/proof".into());
    }
    let child = parse_prefix(&f[..23], sources, parsed)?;
    let context = child
        .context
        .as_ref()
        .ok_or("vararg consumer has no represented original executable context")?;
    let child_site = child
        .site
        .as_ref()
        .ok_or("vararg consumer has no original child call site")?;
    let text = &sources[&child.source];
    let outer_span = span(text, f, 23)?;
    let unit = parsed_unit(&child.source, sources, parsed);
    let outer = unit
        .original_syntax
        .call_site_at(outer_span)
        .filter(|site| site.executable_context() == context)
        .cloned()
        .ok_or("vararg consumer lacks same-context original outer method call")?;
    if outer == *child_site
        || outer_span.start() > child.span.start()
        || child.span.end() > outer_span.end()
    {
        return Err("vararg consumer child is not inside its distinct original invocation".into());
    }
    let index = f[26]
        .parse::<usize>()
        .map_err(|_| "invalid vararg consumer argument index")?;
    let fixed = f[27]
        .parse::<usize>()
        .map_err(|_| "invalid vararg consumer fixed count")?;
    if index < fixed || !descriptor(&f[28], false, false) || !f[28].starts_with('[') {
        return Err("vararg consumer is not an expanded tail operand".into());
    }
    let args = arguments(text, outer_span)?;
    if args.get(index) != Some(&child.span) {
        return Err("vararg consumer child differs from exact original argument root/index".into());
    }
    Ok(OwnedVarargConsumer {
        child,
        prefix: f[..23].to_vec(),
        outer,
        argument_index: index,
        fixed,
        array: f[28].clone(),
        original_argument_count: args.len(),
    })
}
// A structurally valid GEN observation may remain a diagnostic when its logical
// type graph cannot be represented. Such a row never mints VerifiedResultUse.
fn completed_or_unrepresented_logical_graph(row: &OwnedResultUse) -> bool {
    row.kind.is_some()
        || (row.observed_positive
            && row.logical_graph.is_none()
            && row.reason == "UNSUPPORTED_LOGICAL_RESULT_GRAPH"
            && row.observations == 1)
}
pub(super) fn validate(environment: &VerifiedOriginalEnvironment) -> Result<(), String> {
    let Some(epoch) = &environment.result_uses else {
        return Ok(());
    };
    for sidecar in &epoch.vararg_consumers {
        let mut results = epoch.rows.iter().filter(|row| sidecar.matches_result(row));
        let row = results
            .next()
            .ok_or("expanded vararg sidecar lacks same original child result-use observation")?;
        if results.next().is_some()
            || !row.vararg_consumer
            || row.iteration_consumer
            || !completed_or_unrepresented_logical_graph(row)
        {
            return Err("expanded vararg consumer has no unique positive tagged completion".into());
        }
        let context = sidecar
            .child
            .context
            .as_ref()
            .ok_or("vararg consumer original context missing")?;
        let selected = environment
            .method_selection_snapshot(&sidecar.child.source, context, &sidecar.outer)?
            .ok_or("expanded vararg consumer outer selected method missing")?;
        let mut outer_results = epoch.rows.iter().filter(|row| {
            row.source == sidecar.child.source
                && row.context.as_ref() == Some(context)
                && row.site.as_ref() == Some(&sidecar.outer)
        });
        let outer_result = outer_results
            .next()
            .ok_or("expanded vararg consumer outer GEN observation missing")?;
        if outer_results.next().is_some()
            || outer_result.observations != 1
            || outer_result.expected_event_owner != row.expected_event_owner
            || outer_result.observed_event_owner != outer_result.expected_event_owner
        {
            return Err(
                "expanded vararg consumer outer GEN identity is not unique/same owner".into(),
            );
        }
        let adaptation = environment
            .selected_invocation_adaptation_snapshot(&sidecar.child.source, selected, "METHOD")?
            .ok_or("expanded vararg consumer lacks original applicability/conversion receipt")?;
        if adaptation.frontier().is_some()
            || adaptation.arity() != InvocationArity::Expanded
            || adaptation.fixed_argument_count() != sidecar.fixed
            || adaptation.vararg_array_descriptor() != Some(sidecar.array.as_str())
            || adaptation.vararg_component_descriptor() != sidecar.array.strip_prefix('[')
            || selected.argument_descriptors().len() != sidecar.original_argument_count
            || adaptation.conversions().len() != sidecar.original_argument_count
            || sidecar.argument_index >= sidecar.original_argument_count
            || adaptation.conversions()[sidecar.argument_index].argument_index()
                != sidecar.argument_index
            || adaptation.conversions()[sidecar.argument_index].target_descriptor()
                != sidecar.array.strip_prefix('[').unwrap()
        {
            return Err(
                "expanded vararg consumer differs from exact outer selected adaptation/layout"
                    .into(),
            );
        }
    }
    for row in epoch.rows.iter().filter(|row| row.vararg_consumer) {
        if !completed_or_unrepresented_logical_graph(row)
            || epoch
                .vararg_consumers
                .iter()
                .filter(|sidecar| sidecar.matches_result(row))
                .count()
                != 1
        {
            return Err(
                "tagged vararg result lacks unique original operand identity sidecar".into(),
            );
        }
    }
    Ok(())
}
#[cfg(test)]
#[path = "../original_vararg_consumer_tests.rs"]
mod tests;
