//! Exact original syntax identities; these grant no execution or access rights.
use super::*;
use crate::diagnostics::Span;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OriginalExecutableContext {
    NamedCallable(OriginalDeclarationId),
    FieldInitializer {
        field: OriginalDeclarationId,
        span: Span,
    },
    InitializerBlock {
        owner: OriginalDeclarationId,
        span: Span,
        ordinal: usize,
        is_static: bool,
    },
}
impl OriginalExecutableContext {
    pub fn source_span(&self) -> Span {
        match self {
            Self::NamedCallable(id) => Span::new(id.start, id.end),
            Self::FieldInitializer { span, .. } | Self::InitializerBlock { span, .. } => *span,
        }
    }
    pub fn original_source(&self) -> &str {
        match self {
            Self::NamedCallable(id)
            | Self::FieldInitializer { field: id, .. }
            | Self::InitializerBlock { owner: id, .. } => &id.unit,
        }
    }
    pub(crate) fn kind(&self) -> &'static str {
        match self {
            Self::NamedCallable(id) if id.kind == "constructor_declaration" => "CONSTRUCTOR",
            Self::NamedCallable(_) => "METHOD",
            Self::FieldInitializer { .. } => "FIELD_INITIALIZER",
            Self::InitializerBlock {
                is_static: true, ..
            } => "STATIC_INITIALIZER",
            Self::InitializerBlock { .. } => "INSTANCE_INITIALIZER",
        }
    }
    fn name(&self) -> &str {
        match self {
            Self::FieldInitializer { field, .. } => &field.raw_name,
            _ => "",
        }
    }
}
#[derive(Clone, PartialEq, Eq)]
pub struct OriginalCallSiteId {
    unit: Arc<str>,
    span: Span,
    context: OriginalExecutableContext,
    name: String,
}
impl std::fmt::Debug for OriginalCallSiteId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OriginalCallSiteId")
            .field("span", &self.span)
            .field("context", &self.context)
            .finish()
    }
}
impl OriginalCallSiteId {
    pub fn source_span(&self) -> Span {
        self.span
    }
    pub fn original_name(&self) -> &str {
        &self.name
    }
    pub fn original_source(&self) -> &str {
        &self.unit
    }
    pub fn executable_context(&self) -> &OriginalExecutableContext {
        &self.context
    }
}
#[derive(Clone, Default, Debug, PartialEq, Eq)]
pub struct CallExprOrigin {
    source_span: Option<Span>,
    site: Option<OriginalCallSiteId>,
    attached: bool,
}
impl CallExprOrigin {
    pub(crate) fn parsed(span: Span) -> Self {
        Self {
            source_span: Some(span),
            ..Self::default()
        }
    }
    pub fn source_span(&self) -> Option<Span> {
        self.source_span
    }
    pub fn original_site(&self) -> Option<&OriginalCallSiteId> {
        self.site
            .as_ref()
            .filter(|site| Some(site.span) == self.source_span)
    }
    pub(crate) fn attach(&mut self, index: &OriginalSyntaxIndex) {
        if self.source_span.is_none() {
            return;
        }
        let selected = self
            .source_span
            .and_then(|span| index.call_site_at(span))
            .cloned();
        if self.attached {
            if self.site.as_ref() != selected.as_ref() {
                self.site = None;
            }
            return;
        }
        self.attached = true;
        self.site = selected;
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OriginalExecutableTypeSiteId {
    unit: Arc<str>,
    context: OriginalExecutableContext,
    anchor: Span,
    written: Span,
}
/// Exact original class-literal syntax identity, never a current-body grant.
#[derive(Clone, Default, Debug, PartialEq, Eq)]
pub struct ClassLiteralExprOrigin {
    source_span: Option<Span>,
    site: Option<OriginalExecutableTypeSiteId>,
    attached: bool,
}
impl ClassLiteralExprOrigin {
    pub(crate) fn parsed(span: Span) -> Self {
        Self {
            source_span: Some(span),
            ..Self::default()
        }
    }
    pub fn source_span(&self) -> Option<Span> {
        self.source_span
    }
    pub fn original_site(&self) -> Option<&OriginalExecutableTypeSiteId> {
        self.site
            .as_ref()
            .filter(|site| Some(site.anchor) == self.source_span)
    }
    pub(crate) fn attach(&mut self, index: &OriginalSyntaxIndex) {
        let Some(span) = self.source_span else {
            return;
        };
        let mut sites = index
            .executable_type_sites
            .iter()
            .filter(|site| site.anchor == span);
        let selected = if index.valid_syntax {
            sites.next().filter(|_| sites.next().is_none()).cloned()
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
impl OriginalExecutableTypeSiteId {
    pub fn original_source(&self) -> &str {
        &self.unit
    }
    pub fn executable_context(&self) -> &OriginalExecutableContext {
        &self.context
    }
    pub fn anchor_span(&self) -> Span {
        self.anchor
    }
    pub fn written_type_span(&self) -> Span {
        self.written
    }
}
fn body_owner<'a>(
    mut body: tree_sitter::Node<'_>,
    index: &'a OriginalSyntaxIndex,
) -> Option<&'a OriginalDeclarationId> {
    if body.kind() == "enum_body_declarations" {
        body = body.parent()?;
    }
    if !matches!(
        body.kind(),
        "class_body" | "interface_body" | "annotation_type_body" | "enum_body"
    ) {
        return None;
    }
    let declaration = body.parent()?;
    index.named_type_declaration_at(Span::new(declaration.start_byte(), declaration.end_byte()))
}
pub(super) fn capture(
    root: tree_sitter::Node<'_>,
    index: &OriginalSyntaxIndex,
) -> (
    Vec<OriginalExecutableContext>,
    Vec<OriginalCallSiteId>,
    Vec<(OriginalExecutableContext, Span)>,
    Vec<OriginalExecutableTypeSiteId>,
) {
    fn walk(
        node: tree_sitter::Node<'_>,
        index: &OriginalSyntaxIndex,
        current: Option<&OriginalExecutableContext>,
        contexts: &mut Vec<OriginalExecutableContext>,
        sites: &mut Vec<OriginalCallSiteId>,
        news: &mut Vec<(OriginalExecutableContext, Span)>,
        types: &mut Vec<OriginalExecutableTypeSiteId>,
    ) {
        let span = Span::new(node.start_byte(), node.end_byte());
        let own = match node.kind() {
            "method_declaration" | "constructor_declaration" => index
                .named_declaration_at(span, node.kind())
                .cloned()
                .map(OriginalExecutableContext::NamedCallable),
            "variable_declarator"
                if node.parent().is_some_and(|p| {
                    matches!(p.kind(), "field_declaration" | "constant_declaration")
                }) =>
            {
                let name = node
                    .child_by_field_name("name")
                    .and_then(|n| index.unit.get(n.byte_range()));
                let owner = node
                    .parent()
                    .and_then(|p| p.parent())
                    .and_then(|body| body_owner(body, index));
                // Fields live in the exact declared-TYPE census, not the named
                // callable/type census. Join the original declarator and role
                // with its actual lexical type owner; never infer by leaf name.
                let mut fields = index.uses.iter().filter(|use_| {
                    use_.declaration.matches_declaration_span(span)
                        && use_.declaration.kind == "variable_declarator"
                        && name.is_some_and(|name| {
                            use_.role == format!("VARIABLE:{name}")
                                && use_.declaration.raw_name == name
                        })
                        && owner.is_some_and(|owner| use_.declaration.is_direct_field_of(owner))
                });
                let field = fields
                    .next()
                    .filter(|_| fields.next().is_none())
                    .map(|use_| use_.declaration.clone());
                field
                    .zip(node.child_by_field_name("value"))
                    .map(
                        |(field, value)| OriginalExecutableContext::FieldInitializer {
                            field,
                            span: Span::new(value.start_byte(), value.end_byte()),
                        },
                    )
            }
            "block" | "static_initializer"
                if node
                    .parent()
                    .is_some_and(|p| body_owner(p, index).is_some()) =>
            {
                let body = node.parent().unwrap();
                let owner = body_owner(body, index).cloned();
                let mut cursor = body.walk();
                let ordinal = body
                    .named_children(&mut cursor)
                    .filter(|p| matches!(p.kind(), "block" | "static_initializer"))
                    .position(|p| p.id() == node.id());
                owner.zip(ordinal).map(|(owner, ordinal)| {
                    OriginalExecutableContext::InitializerBlock {
                        owner,
                        span,
                        ordinal,
                        is_static: node.kind() == "static_initializer",
                    }
                })
            }
            _ => None,
        };
        if let Some(context) = &own {
            contexts.push(context.clone());
        }
        // A distinct class body cannot borrow its enclosing callable context.
        let current = own.as_ref().or(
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
        if node.kind() == "method_invocation"
            && let Some(context) = current
        {
            sites.push(OriginalCallSiteId {
                unit: index.unit.clone(),
                span,
                context: context.clone(),
                name: node
                    .child_by_field_name("name")
                    .and_then(|n| index.unit.get(n.byte_range()))
                    .unwrap_or("")
                    .to_string(),
            });
        }
        if node.kind() == "object_creation_expression"
            && let Some(context) = current
        {
            news.push((context.clone(), span));
        }
        if node.kind() == "class_literal"
            && let Some(context) = current
            && let Some(written) = node.named_child(0)
        {
            types.push(OriginalExecutableTypeSiteId {
                unit: index.unit.clone(),
                context: context.clone(),
                anchor: span,
                written: Span::new(written.start_byte(), written.end_byte()),
            });
        }
        let mut cursor = node.walk();
        for child in node.named_children(&mut cursor) {
            walk(child, index, current, contexts, sites, news, types);
        }
    }
    let mut contexts = Vec::new();
    let mut sites = Vec::new();
    let mut news = Vec::new();
    let mut types = Vec::new();
    if index.valid_syntax {
        walk(
            root,
            index,
            None,
            &mut contexts,
            &mut sites,
            &mut news,
            &mut types,
        );
    }
    (contexts, sites, news, types)
}
impl OriginalSyntaxIndex {
    pub fn executable_type_sites(&self) -> &[OriginalExecutableTypeSiteId] {
        &self.executable_type_sites
    }
    pub fn call_sites(&self) -> &[OriginalCallSiteId] {
        &self.call_sites
    }
    pub fn executable_contexts(&self) -> &[OriginalExecutableContext] {
        &self.executable_contexts
    }
    pub(crate) fn executable_new_context_at(&self, span: Span) -> Option<&OriginalExecutableContext> {
        if !self.valid_syntax {
            return None;
        }
        let mut rows = self.executable_new_sites.iter().filter(|(_, site)| *site == span);
        let (context, _) = rows.next()?;
        rows.next().is_none().then_some(context)
    }
    pub(crate) fn call_site_at(&self, span: Span) -> Option<&OriginalCallSiteId> {
        if !self.valid_syntax {
            return None;
        }
        let mut rows = self.call_sites.iter().filter(|site| site.span == span);
        let row = rows.next()?;
        rows.next().is_none().then_some(row)
    }
    pub(super) fn executable_context_at(
        &self,
        kind: &str,
        span: Span,
        name: &str,
    ) -> Option<&OriginalExecutableContext> {
        let mut rows = self.executable_contexts.iter().filter(|context| {
            context.kind() == kind && context.source_span() == span && context.name() == name
        });
        let row = rows.next()?;
        rows.next().is_none().then_some(row)
    }
}
