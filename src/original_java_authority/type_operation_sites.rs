//! Original operator syntax only; no target or body execution authority.
use super::*;
use crate::diagnostics::Span;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TypeOperationKind {
    Cast,
    InstanceOf,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OriginalTypeOperationSiteId {
    unit: Arc<str>,
    context: OriginalExecutableContext,
    kind: TypeOperationKind,
    whole: Span,
    operand: Span,
    written: Span,
}
impl OriginalTypeOperationSiteId {
    pub fn original_source(&self) -> &str {
        &self.unit
    }
    pub fn executable_context(&self) -> &OriginalExecutableContext {
        &self.context
    }
    pub fn kind(&self) -> TypeOperationKind {
        self.kind
    }
    pub fn whole_span(&self) -> Span {
        self.whole
    }
    pub fn operand_span(&self) -> Span {
        self.operand
    }
    pub fn written_type_span(&self) -> Span {
        self.written
    }
}
#[derive(Clone, Default, Debug, PartialEq, Eq)]
pub struct TypeOperationExprOrigin {
    span: Option<Span>,
    kind: Option<TypeOperationKind>,
    site: Option<OriginalTypeOperationSiteId>,
    attached: bool,
}
impl TypeOperationExprOrigin {
    pub(crate) fn parsed(span: Span, kind: TypeOperationKind) -> Self {
        Self {
            span: Some(span),
            kind: Some(kind),
            ..Self::default()
        }
    }
    pub fn source_span(&self) -> Option<Span> {
        self.span
    }
    pub fn original_site(&self) -> Option<&OriginalTypeOperationSiteId> {
        self.site
            .as_ref()
            .filter(|s| Some(s.whole) == self.span && Some(s.kind) == self.kind)
    }
    pub(crate) fn attach(&mut self, index: &OriginalSyntaxIndex, kind: TypeOperationKind) {
        let Some(span) = self.span else {
            return;
        };
        let mut candidates = index
            .type_operation_sites
            .iter()
            .filter(|s| s.whole == span && s.kind == kind);
        let selected = if index.valid_syntax && self.kind == Some(kind) {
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
) -> Vec<OriginalTypeOperationSiteId> {
    fn walk(
        node: tree_sitter::Node<'_>,
        index: &OriginalSyntaxIndex,
        current: Option<&OriginalExecutableContext>,
        out: &mut Vec<OriginalTypeOperationSiteId>,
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
        let kind = match node.kind() {
            "cast_expression" => Some(TypeOperationKind::Cast),
            "instanceof_expression" => Some(TypeOperationKind::InstanceOf),
            _ => None,
        };
        if let (Some(context), Some(kind)) = (current, kind) {
            let operand = node.child_by_field_name(if kind == TypeOperationKind::Cast {
                "value"
            } else {
                "left"
            });
            let written = node.child_by_field_name(if kind == TypeOperationKind::Cast {
                "type"
            } else {
                "right"
            });
            if let (Some(operand), Some(written)) = (operand, written) {
                out.push(OriginalTypeOperationSiteId {
                    unit: index.unit.clone(),
                    context: context.clone(),
                    kind,
                    whole: here,
                    operand: Span::new(operand.start_byte(), operand.end_byte()),
                    written: Span::new(written.start_byte(), written.end_byte()),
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
    pub fn type_operation_sites(&self) -> &[OriginalTypeOperationSiteId] {
        &self.type_operation_sites
    }
}
