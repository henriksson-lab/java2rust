//! Immutable foreach syntax identity; no derived member or execution grant.
use super::*;
use crate::diagnostics::Span;
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OriginalEnhancedForSiteId {
    unit: Arc<str>,
    context: OriginalExecutableContext,
    whole: Span,
    iterable: Span,
    variable: Span,
    written: Span,
    name: Span,
    body: Span,
}
impl OriginalEnhancedForSiteId {
    pub fn original_source(&self) -> &str {
        &self.unit
    }
    pub fn executable_context(&self) -> &OriginalExecutableContext {
        &self.context
    }
    pub fn source_span(&self) -> Span {
        self.whole
    }
    pub fn whole_span(&self) -> Span {
        self.whole
    }
    pub fn iterable_span(&self) -> Span {
        self.iterable
    }
    pub fn variable_span(&self) -> Span {
        self.variable
    }
    pub fn written_type_span(&self) -> Span {
        self.written
    }
    pub fn name_span(&self) -> Span {
        self.name
    }
    pub fn body_span(&self) -> Span {
        self.body
    }
}
#[derive(Clone, Default, Debug, PartialEq, Eq)]
pub struct EnhancedForOrigin {
    span: Option<Span>,
    site: Option<OriginalEnhancedForSiteId>,
    attached: bool,
}
impl EnhancedForOrigin {
    pub(crate) fn parsed(span: Span) -> Self {
        Self {
            span: Some(span),
            ..Self::default()
        }
    }
    pub fn source_span(&self) -> Option<Span> {
        self.span
    }
    pub fn original_site(&self) -> Option<&OriginalEnhancedForSiteId> {
        self.site
            .as_ref()
            .filter(|site| Some(site.whole) == self.span)
    }
    pub(crate) fn attach(&mut self, index: &OriginalSyntaxIndex) {
        let Some(span) = self.span else {
            return;
        };
        let mut rows = index
            .enhanced_for_sites
            .iter()
            .filter(|site| site.whole == span);
        let selected = if index.valid_syntax {
            rows.next().filter(|_| rows.next().is_none()).cloned()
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
) -> Vec<OriginalEnhancedForSiteId> {
    fn walk(
        node: tree_sitter::Node<'_>,
        index: &OriginalSyntaxIndex,
        current: Option<&OriginalExecutableContext>,
        out: &mut Vec<OriginalEnhancedForSiteId>,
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
        if node.kind() == "enhanced_for_statement" {
            if let (Some(context), Some(iterable), Some(ty), Some(name), Some(body)) = (
                current,
                node.child_by_field_name("value"),
                node.child_by_field_name("type"),
                node.child_by_field_name("name"),
                node.child_by_field_name("body"),
            ) {
                let mut cursor = node.walk();
                let modifiers = node
                    .named_children(&mut cursor)
                    .find(|child| child.kind() == "modifiers");
                let end = node
                    .child_by_field_name("dimensions")
                    .map(|n| n.end_byte())
                    .unwrap_or(name.end_byte());
                out.push(OriginalEnhancedForSiteId {
                    unit: index.unit.clone(),
                    context: context.clone(),
                    whole: here,
                    iterable: Span::new(iterable.start_byte(), iterable.end_byte()),
                    variable: Span::new(
                        modifiers.map(|n| n.start_byte()).unwrap_or(ty.start_byte()),
                        end,
                    ),
                    written: Span::new(ty.start_byte(), ty.end_byte()),
                    name: Span::new(name.start_byte(), name.end_byte()),
                    body: Span::new(body.start_byte(), body.end_byte()),
                });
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
    pub fn enhanced_for_sites(&self) -> &[OriginalEnhancedForSiteId] {
        &self.enhanced_for_sites
    }
}
