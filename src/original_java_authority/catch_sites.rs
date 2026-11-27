//! Exact original catch syntax. Names and current bindings alone carry no authority.
use super::*;
use crate::diagnostics::Span;
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OriginalCatchSiteId {
    unit: Arc<str>,
    context: OriginalExecutableContext,
    whole: Span,
    parameter: Span,
    body: Span,
    parameter_name: String,
    alternatives: Vec<Span>,
}
impl OriginalCatchSiteId {
    pub fn original_source(&self) -> &str {
        &self.unit
    }
    pub fn executable_context(&self) -> &OriginalExecutableContext {
        &self.context
    }
    pub fn whole_span(&self) -> Span {
        self.whole
    }
    pub fn parameter_span(&self) -> Span {
        self.parameter
    }
    pub fn body_span(&self) -> Span {
        self.body
    }
    pub fn parameter_name(&self) -> &str {
        &self.parameter_name
    }
    pub fn alternative_spans(&self) -> &[Span] {
        &self.alternatives
    }
}
#[derive(Clone, Default, Debug, PartialEq, Eq)]
pub struct CatchClauseOrigin {
    span: Option<Span>,
    site: Option<OriginalCatchSiteId>,
    attached: bool,
}
impl CatchClauseOrigin {
    pub(crate) fn parsed(span: Span) -> Self {
        Self {
            span: Some(span),
            ..Self::default()
        }
    }
    pub fn source_span(&self) -> Option<Span> {
        self.span
    }
    pub fn original_site(&self) -> Option<&OriginalCatchSiteId> {
        self.site.as_ref().filter(|s| Some(s.whole) == self.span)
    }
    pub(crate) fn attach(&mut self, index: &OriginalSyntaxIndex) {
        let Some(span) = self.span else { return };
        let mut candidates = index.catch_sites.iter().filter(|s| s.whole == span);
        let selected = if index.valid_syntax {
            candidates
                .next()
                .filter(|_| candidates.next().is_none())
                .cloned()
        } else {
            None
        };
        if self.attached {
            if self.site != selected {
                self.site = None;
            }
            return;
        }
        self.attached = true;
        self.site = selected;
    }
}
pub(super) fn capture(
    root: tree_sitter::Node<'_>,
    index: &OriginalSyntaxIndex,
) -> Vec<OriginalCatchSiteId> {
    fn walk(
        node: tree_sitter::Node<'_>,
        index: &OriginalSyntaxIndex,
        current: Option<&OriginalExecutableContext>,
        out: &mut Vec<OriginalCatchSiteId>,
    ) {
        let here = Span::new(node.start_byte(), node.end_byte());
        let own = index
            .executable_contexts
            .iter()
            .find(|context| match context {
                OriginalExecutableContext::NamedCallable(id) => {
                    matches!(
                        node.kind(),
                        "method_declaration" | "constructor_declaration"
                    ) && id.matches_declaration_span(here)
                }
                OriginalExecutableContext::FieldInitializer { field, .. } => {
                    node.kind() == "variable_declarator" && field.matches_declaration_span(here)
                }
                OriginalExecutableContext::InitializerBlock { span, .. } => {
                    matches!(node.kind(), "block" | "static_initializer") && *span == here
                }
            });
        let current = own.or(
            if matches!(
                node.kind(),
                "class_declaration"
                    | "interface_declaration"
                    | "enum_declaration"
                    | "record_declaration"
                    | "annotation_type_declaration"
                    | "class_body"
                    | "interface_body"
                    | "annotation_type_body"
                    | "enum_body"
                    | "enum_body_declarations"
            ) {
                None
            } else {
                current
            },
        );
        if node.kind() == "catch_clause" {
            if let Some(context) = current {
                let mut cursor = node.walk();
                let parameter = node
                    .named_children(&mut cursor)
                    .find(|n| n.kind() == "catch_formal_parameter");
                if let (Some(parameter), Some(body)) = (parameter, node.child_by_field_name("body"))
                {
                    let mut cursor = parameter.walk();
                    if let Some(written) = parameter
                        .named_children(&mut cursor)
                        .find(|n| n.kind() == "catch_type")
                    {
                        let mut cursor = written.walk();
                        let alternatives = written
                            .named_children(&mut cursor)
                            .map(|n| Span::new(n.start_byte(), n.end_byte()))
                            .collect::<Vec<_>>();
                        out.push(OriginalCatchSiteId {
                            unit: index.unit.clone(),
                            context: context.clone(),
                            whole: here,
                            parameter: Span::new(parameter.start_byte(), parameter.end_byte()),
                            body: Span::new(body.start_byte(), body.end_byte()),
                            parameter_name: parameter
                                .child_by_field_name("name")
                                .and_then(|n| index.unit.get(n.byte_range()))
                                .unwrap_or("")
                                .to_owned(),
                            alternatives,
                        });
                    }
                }
            }
        }
        let mut cursor = node.walk();
        for child in node.named_children(&mut cursor) {
            walk(child, index, current, out);
        }
    }
    let mut out = vec![];
    if index.valid_syntax {
        walk(root, index, None, &mut out);
    }
    out
}
impl OriginalSyntaxIndex {
    pub fn catch_sites(&self) -> &[OriginalCatchSiteId] {
        &self.catch_sites
    }
}
