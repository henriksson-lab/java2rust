//! Owned original field selection. Syntax sites and selected variable facts do
//! not grant assignment conversion, result checkcast, receiver or execution ABI.
use super::*;
use crate::diagnostics::Span;
use executable_selection::{descriptor, path, span};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldSiteKind {
    Name,
    Field,
}
#[derive(Clone, PartialEq, Eq)]
pub struct OriginalFieldSiteId {
    unit: Arc<str>,
    context: OriginalExecutableContext,
    span: Span,
    kind: FieldSiteKind,
    name: String,
}
impl std::fmt::Debug for OriginalFieldSiteId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OriginalFieldSiteId")
            .field("context", &self.context)
            .field("span", &self.span)
            .field("kind", &self.kind)
            .field("name", &self.name)
            .finish()
    }
}
impl OriginalFieldSiteId {
    pub fn source_span(&self) -> Span {
        self.span
    }
    pub fn original_source(&self) -> &str {
        &self.unit
    }
    pub fn executable_context(&self) -> &OriginalExecutableContext {
        &self.context
    }
    pub fn kind(&self) -> FieldSiteKind {
        self.kind
    }
    pub fn original_name(&self) -> &str {
        &self.name
    }
}
#[derive(Clone, Default, Debug)]
pub struct ValueExprOrigin {
    source_span: Option<Span>,
    kind: Option<FieldSiteKind>,
    site: Option<OriginalFieldSiteId>,
    attached: bool,
    jvm_value_origin: bool,
}
impl ValueExprOrigin {
    pub(crate) fn parsed_name(span: Span) -> Self {
        Self {
            jvm_value_origin: true,
            source_span: Some(span),
            kind: Some(FieldSiteKind::Name),
            ..Self::default()
        }
    }
    pub(crate) fn parsed_field(span: Span) -> Self {
        Self {
            jvm_value_origin: true,
            source_span: Some(span),
            kind: Some(FieldSiteKind::Field),
            ..Self::default()
        }
    }
    pub(crate) fn parsed_native_name(span: Span) -> Self {
        Self { jvm_value_origin: false, ..Self::parsed_name(span) }
    }
    pub(crate) fn parsed_native_field(span: Span) -> Self {
        Self { jvm_value_origin: false, ..Self::parsed_field(span) }
    }
    pub fn source_span(&self) -> Option<Span> {
        self.jvm_value_origin.then_some(self.source_span).flatten()
    }
    pub fn original_site(&self) -> Option<&OriginalFieldSiteId> {
        self.jvm_value_origin.then(|| self.field_selection_site()).flatten()
    }
    /// Original FIELD syntax authority, independent of JVM VALUE transport.
    pub fn field_selection_site(&self) -> Option<&OriginalFieldSiteId> {
        self.site
            .as_ref()
            .filter(|site| Some(site.span) == self.source_span && Some(site.kind) == self.kind)
    }
    pub(crate) fn attach(&mut self, index: &OriginalSyntaxIndex) {
        let Some((span, kind)) = self.source_span.zip(self.kind) else {
            return;
        };
        let selected = index.field_site_at(span, kind).cloned();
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
// Native value equality deliberately preserves the pre-provenance contract.
// Authority joins must use the exact image helpers below instead.
impl PartialEq for ValueExprOrigin {
    fn eq(&self, other: &Self) -> bool {
        (!self.jvm_value_origin && !other.jvm_value_origin) || self.same_metadata_image(other)
    }
}
impl Eq for ValueExprOrigin {}
impl ValueExprOrigin {
    fn same_metadata_image(&self, other: &Self) -> bool {
        self.jvm_value_origin == other.jvm_value_origin
            && self.source_span == other.source_span && self.kind == other.kind
            && self.site == other.site && self.attached == other.attached
    }
}
fn metadata_image(walk: impl FnOnce(&mut dyn FnMut(&crate::java_ir::Expr))) -> Vec<ValueExprOrigin> {
    let mut image = Vec::new();
    walk(&mut |expr| { if let Some(origin) = expr.value_origin() { image.push(origin.clone()); } });
    image
}
fn same_images(left: Vec<ValueExprOrigin>, right: Vec<ValueExprOrigin>) -> bool {
    left.len() == right.len() && left.iter().zip(&right).all(|(a,b)| a.same_metadata_image(b))
}
pub(crate) fn exact_program_image(a: &crate::java_ir::Program, b: &crate::java_ir::Program) -> bool {
    a == b && same_images(
        metadata_image(|visit| crate::semantic_analysis::walk_program_exprs(a, &mut |expr| visit(expr))),
        metadata_image(|visit| crate::semantic_analysis::walk_program_exprs(b, &mut |expr| visit(expr))))
}
pub(crate) fn exact_type_image(a: &crate::java_ir::TypeDecl, b: &crate::java_ir::TypeDecl) -> bool {
    a == b && same_images(
        metadata_image(|visit| crate::semantic_analysis::walk_type_exprs(a, &mut |expr| visit(expr))),
        metadata_image(|visit| crate::semantic_analysis::walk_type_exprs(b, &mut |expr| visit(expr))))
}
pub(crate) fn exact_expr_image(a: &crate::java_ir::Expr, b: &crate::java_ir::Expr) -> bool {
    a == b && same_images(
        metadata_image(|visit| crate::semantic_analysis::walk_expr(a, &mut |expr| visit(expr))),
        metadata_image(|visit| crate::semantic_analysis::walk_expr(b, &mut |expr| visit(expr))))
}
pub(crate) fn exact_block_image(a: &crate::java_ir::Block, b: &crate::java_ir::Block) -> bool {
    a == b && same_images(
        metadata_image(|visit| crate::semantic_analysis::walk_block_exprs(a, &mut |expr| visit(expr))),
        metadata_image(|visit| crate::semantic_analysis::walk_block_exprs(b, &mut |expr| visit(expr))))
}
pub(super) fn logical_name(name: &str) -> String {
    crate::java_literal::normalize_unicode_escape_spelling(name)
        .map(|normal| normal.source.to_string())
        .unwrap_or_else(|_| name.to_string())
}
pub(super) fn capture(
    root: tree_sitter::Node<'_>,
    index: &OriginalSyntaxIndex,
) -> Vec<OriginalFieldSiteId> {
    fn walk(
        node: tree_sitter::Node<'_>,
        index: &OriginalSyntaxIndex,
        current: Option<&OriginalExecutableContext>,
        out: &mut Vec<OriginalFieldSiteId>,
    ) {
        let here = Span::new(node.start_byte(), node.end_byte());
        let own = index
            .executable_contexts()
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
        if let Some(context) = current.filter(|context| {
            context.source_span().start() <= here.start()
                && here.end() <= context.source_span().end()
        }) {
            let shape = match node.kind() {
                "identifier" => Some((
                    FieldSiteKind::Name,
                    index.unit.get(node.byte_range()).unwrap_or(""),
                )),
                "field_access" => node
                    .child_by_field_name("field")
                    .and_then(|field| index.unit.get(field.byte_range()))
                    .map(|name| (FieldSiteKind::Field, name)),
                _ => None,
            };
            if let Some((kind, name)) = shape {
                out.push(OriginalFieldSiteId {
                    unit: index.unit.clone(),
                    context: context.clone(),
                    span: here,
                    kind,
                    name: logical_name(name),
                });
            }
        }
        let mut cursor = node.walk();
        for child in node.named_children(&mut cursor) {
            walk(child, index, current, out);
        }
    }
    let mut out = Vec::new();
    walk(root, index, None, &mut out);
    out
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FieldReceiverRole {
    Implicit,
    Type,
    Package,
    Value,
    Super,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum FieldConstantValue {
    Boolean(bool),
    Byte(i8),
    Short(i16),
    Char(u16),
    Int(i32),
    Long(i64),
    FloatBits(u32),
    DoubleBits(u64),
    String(Vec<u16>),
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct OwnedFieldSelection {
    source: PathBuf,
    context: Option<OriginalExecutableContext>,
    site: Option<OriginalFieldSiteId>,
    name: String,
    binary_owner: String,
    canonical_owner: String,
    module: String,
    origin: String,
    descriptor: String,
    use_descriptor: String,
    declared_type: OriginalJavaTypeSelection,
    use_type: OriginalJavaTypeSelection,
    modifiers: Vec<String>,
    enum_constant: bool,
    owner: Option<OriginalDeclarationId>,
    declaration: Option<OriginalDeclarationId>,
    receiver_role: FieldReceiverRole,
    receiver_span: Option<Span>,
    receiver_type: Option<OriginalJavaTypeSelection>,
    constant: Option<FieldConstantValue>,
    caller_binary: String,
    can_view_as_declared_storage: bool,
}
#[derive(Clone, Copy, Debug)]
pub(crate) struct VerifiedFieldSelection<'a> {
    row: &'a OwnedFieldSelection,
}
impl VerifiedFieldSelection<'_> {
    pub(crate) fn context(&self) -> &OriginalExecutableContext {
        self.row.context.as_ref().unwrap()
    }
    pub(crate) fn original_site(&self) -> &OriginalFieldSiteId {
        self.row.site.as_ref().unwrap()
    }
    pub(crate) fn name(&self) -> &str {
        &self.row.name
    }
    pub(crate) fn target_binary_owner(&self) -> &str {
        &self.row.binary_owner
    }
    pub(crate) fn target_canonical_owner(&self) -> &str {
        &self.row.canonical_owner
    }
    pub(crate) fn target_module(&self) -> &str {
        &self.row.module
    }
    pub(crate) fn target_origin(&self) -> &str {
        &self.row.origin
    }
    pub(crate) fn target_source_owner(&self) -> Option<&OriginalDeclarationId> {
        self.row.owner.as_ref()
    }
    pub(crate) fn target_source_declaration(&self) -> Option<&OriginalDeclarationId> {
        self.row.declaration.as_ref()
    }
    pub(crate) fn declared_erasure_descriptor(&self) -> &str {
        &self.row.descriptor
    }
    pub(crate) fn use_erasure_descriptor(&self) -> &str {
        &self.row.use_descriptor
    }
    /// Genuine javac assignability plus exact erasure identity establishes only
    /// a conservative declared STORAGE view. It is not expression-TYPE equality
    /// and grants no consumer assignment, call, checkcast or method capability.
    pub(crate) fn can_view_as_declared_storage(&self) -> bool {
        self.row.can_view_as_declared_storage
    }
    pub(crate) fn declared_type(&self) -> &OriginalJavaTypeSelection {
        &self.row.declared_type
    }
    pub(crate) fn use_type(&self) -> &OriginalJavaTypeSelection {
        &self.row.use_type
    }
    pub(crate) fn receiver_role(&self) -> FieldReceiverRole {
        self.row.receiver_role
    }
    pub(crate) fn receiver_span(&self) -> Option<Span> {
        self.row.receiver_span
    }
    pub(crate) fn receiver_type(&self) -> Option<&OriginalJavaTypeSelection> {
        self.row.receiver_type.as_ref()
    }
    pub(crate) fn constant_value(&self) -> Option<&FieldConstantValue> {
        self.row.constant.as_ref()
    }
    pub(crate) fn is_static(&self) -> bool {
        self.row.modifiers.iter().any(|flag| flag == "STATIC")
    }
    pub(crate) fn is_final(&self) -> bool {
        self.row.modifiers.iter().any(|flag| flag == "FINAL")
    }
    pub(crate) fn is_volatile(&self) -> bool {
        self.row.modifiers.iter().any(|flag| flag == "VOLATILE")
    }
    pub(crate) fn is_enum_constant(&self) -> bool {
        self.row.enum_constant
    }
    pub(crate) fn caller_binary_owner(&self) -> &str {
        &self.row.caller_binary
    }
}
fn type_descriptor(graph: &OriginalJavaTypeSelection) -> Option<String> {
    Some(match graph {
        OriginalJavaTypeSelection::Declared { binary_name, .. } => {
            format!("L{};", binary_name.replace('.', "/"))
        }
        OriginalJavaTypeSelection::Array(element) => format!("[{}", type_descriptor(element)?),
        OriginalJavaTypeSelection::Primitive(name) => match name.as_str() {
            "boolean" => "Z",
            "byte" => "B",
            "short" => "S",
            "char" => "C",
            "int" => "I",
            "long" => "J",
            "float" => "F",
            "double" => "D",
            _ => return None,
        }
        .into(),
        _ => return None,
    })
}
fn source_owner<'a>(
    types: &'a [crate::java_ir::TypeDecl],
    range: Span,
    binary: &str,
    out: &mut Vec<&'a crate::java_ir::TypeDecl>,
) {
    for owner in types {
        if owner.span == range
            && owner
                .source_names
                .as_ref()
                .is_some_and(|names| names.binary == binary)
        {
            out.push(owner);
        }
        for member in &owner.members {
            if let crate::java_ir::Member::Type(child) = member {
                source_owner(std::slice::from_ref(child), range, binary, out);
            }
        }
    }
}
pub(super) fn original_owner(
    unit: &crate::parser::ParsedProgram,
    range: Span,
    binary: &str,
) -> Result<Option<OriginalDeclarationId>, String> {
    let mut found = Vec::new();
    source_owner(&unit.program.types, range, binary, &mut found);
    if found.len() > 1 {
        return Err("ambiguous original field owner".into());
    }
    Ok(found
        .first()
        .and_then(|owner| owner.source_names.as_ref()?.original_declaration.clone()))
}
/// javac VariableTree includes its declaration's type/modifiers, whereas the
/// original TYPE census owns the exact variable_declarator. Join the genuine
/// owner, selected name AND containing compiler tree span; never scan text for a
/// nearest identifier or manufacture a declaration from the selected binary.
pub(super) fn original_field(
    unit: &crate::parser::ParsedProgram,
    owner: &OriginalDeclarationId,
    range: Span,
    name: &str,
    enum_constant: bool,
) -> Result<Option<OriginalDeclarationId>, String> {
    let mut ids = unit
        .original_syntax
        .uses
        .iter()
        .filter(|use_| {
            use_.declaration.is_direct_field_of(owner)
                && range.start() <= use_.declaration.start
                && use_.declaration.end <= range.end()
                && logical_name(&use_.declaration.raw_name) == name
        })
        .map(|use_| use_.declaration.clone())
        .collect::<Vec<_>>();
    ids.dedup();
    if ids.len() > 1 {
        return Err("ambiguous original field declaration".into());
    }
    if let Some(id) = ids.pop() {
        return Ok(Some(id));
    }
    if enum_constant {
        // Enums have genuine enum_constant syntax, not an invented variable
        // declaration. Other consumers must explicitly support this kind.
        let normalized =
            crate::java_literal::normalize_unicode_escape_spelling(&unit.original_syntax.unit)?;
        let mut parser = tree_sitter::Parser::new();
        parser
            .set_language(&tree_sitter_java::LANGUAGE.into())
            .map_err(|e| e.to_string())?;
        let mut tree = parser
            .parse(normalized.source.as_ref(), None)
            .ok_or("enum field syntax missing")?;
        normalized.restore_tree_ranges(&mut tree);
        fn visit(
            node: tree_sitter::Node<'_>,
            range: Span,
            owner: &OriginalDeclarationId,
            name: &str,
            source: &str,
            found: &mut Vec<Span>,
        ) {
            if node.kind() == "enum_constant"
                && range.start() <= node.start_byte()
                && node.end_byte() <= range.end()
                && owner.start <= node.start_byte()
                && node.end_byte() <= owner.end
                && node
                    .child_by_field_name("name")
                    .and_then(|n| source.get(n.byte_range()))
                    .is_some_and(|raw| logical_name(raw) == name)
            {
                found.push(Span::new(node.start_byte(), node.end_byte()));
            }
            let mut cursor = node.walk();
            for child in node.named_children(&mut cursor) {
                visit(child, range, owner, name, source, found);
            }
        }
        let mut found = Vec::new();
        visit(
            tree.root_node(),
            range,
            owner,
            name,
            &unit.original_syntax.unit,
            &mut found,
        );
        if found.len() > 1 {
            return Err("ambiguous original enum constant".into());
        }
        if let Some(span) = found.pop() {
            return Ok(Some(OriginalDeclarationId {
                unit: owner.unit.clone(),
                start: span.start(),
                end: span.end(),
                kind: "enum_constant".into(),
                raw_name: name.into(),
                lexical_owners: owner.lexical_owners.clone(),
                enclosing_callable: None,
            }));
        }
    }
    Ok(None)
}
pub(super) fn constant(
    kind: &str,
    value: &str,
    descriptor: &str,
    final_: bool,
) -> Result<Option<FieldConstantValue>, String> {
    let bad = || "invalid owned field ConstantValue".to_string();
    if kind == "NONE" {
        if value.is_empty() {
            return Ok(None);
        }
        return Err(bad());
    }
    if !final_
        || kind != "STRING" && kind != descriptor
        || kind == "STRING" && descriptor != "Ljava/lang/String;"
    {
        return Err(bad());
    }
    Ok(Some(match kind {
        "Z" => FieldConstantValue::Boolean(match value {
            "true" => true,
            "false" => false,
            _ => return Err(bad()),
        }),
        "B" => FieldConstantValue::Byte(value.parse().map_err(|_| bad())?),
        "S" => FieldConstantValue::Short(value.parse().map_err(|_| bad())?),
        "C" => FieldConstantValue::Char(value.parse().map_err(|_| bad())?),
        "I" => FieldConstantValue::Int(value.parse().map_err(|_| bad())?),
        "J" => FieldConstantValue::Long(value.parse().map_err(|_| bad())?),
        "F" => FieldConstantValue::FloatBits(u32::from_str_radix(value, 16).map_err(|_| bad())?),
        "D" => FieldConstantValue::DoubleBits(u64::from_str_radix(value, 16).map_err(|_| bad())?),
        "STRING" => {
            if value.len() % 4 != 0 || !value.is_ascii() {
                return Err(bad());
            }
            FieldConstantValue::String(
                value
                    .as_bytes()
                    .chunks(4)
                    .map(|chunk| {
                        u16::from_str_radix(std::str::from_utf8(chunk).map_err(|_| bad())?, 16)
                            .map_err(|_| bad())
                    })
                    .collect::<Result<Vec<_>, _>>()?,
            )
        }
        _ => return Err(bad()),
    }))
}
pub(super) fn parse_observation(
    f: &[String],
    sources: &BTreeMap<PathBuf, String>,
    parsed: &mut BTreeMap<PathBuf, crate::parser::ParsedProgram>,
) -> Result<OwnedFieldSelection, String> {
    if f.len() != 48 || f[43] != "DECLARED_FIELD_ERASURE_ATTRIBUTED_USE_V1" {
        return Err("invalid owned field schema/provenance".into());
    }
    let bool_field = |value: &str| match value {
        "true" => Ok(true),
        "false" => Ok(false),
        _ => Err("invalid owned field storage-view boolean".to_string()),
    };
    let storage_assignable = bool_field(&f[45])?;
    let storage_same_erasure = bool_field(&f[46])?;
    let storage_view = storage_assignable && storage_same_erasure;
    if f[47]
        != if storage_view {
            "DECLARED_STORAGE_VIEW"
        } else {
            "NO_DECLARED_STORAGE_VIEW"
        }
        || storage_same_erasure && f[19] != f[22]
    {
        return Err("inconsistent owned field declared-storage proof".into());
    }
    let source = path(&f[0], sources)?;
    let text = &sources[&source];
    let cs = span(text, f, 2)?;
    let os = span(text, f, 6)?;
    let at = span(text, f, 11)?;
    if os.start() > cs.start()
        || cs.end() > os.end()
        || cs.start() > at.start()
        || at.end() > cs.end()
    {
        return Err("field site outside original owner/context".into());
    }
    let kind = match f[10].as_str() {
        "NAME" => FieldSiteKind::Name,
        "FIELD" => FieldSiteKind::Field,
        _ => return Err("invalid original field site kind".into()),
    };
    if !matches!(
        f[1].as_str(),
        "METHOD"
            | "CONSTRUCTOR"
            | "FIELD_INITIALIZER"
            | "INSTANCE_INITIALIZER"
            | "STATIC_INITIALIZER"
    ) || f[14].is_empty()
        || f[15].is_empty()
        || !matches!(
            f[18].as_str(),
            "CLASS" | "SOURCE_DECLARED" | "SOURCE_UNPOSITIONED"
        )
        || !matches!(f[24].as_str(), "FIELD" | "ENUM_CONSTANT")
        || !descriptor(&f[19], false, false)
        || !descriptor(&f[22], false, false)
    {
        return Err("invalid field context/target/descriptors".into());
    }
    let declared_type =
        decode_original_type_selection(&f[20]).ok_or("invalid declared field TYPE graph")?;
    let use_type =
        decode_original_type_selection(&f[21]).ok_or("invalid attributed field TYPE graph")?;
    if type_descriptor(&declared_type).is_some_and(|descriptor| descriptor != f[19])
        || type_descriptor(&use_type).is_some_and(|descriptor| descriptor != f[22])
    {
        return Err("field TYPE graph/descriptor mismatch".into());
    }
    let modifiers = if f[23].is_empty() {
        Vec::new()
    } else {
        f[23].split(',').map(str::to_owned).collect::<Vec<_>>()
    };
    if !modifiers.windows(2).all(|pair| pair[0] < pair[1])
        || modifiers.iter().any(|flag| {
            !matches!(
                flag.as_str(),
                "PUBLIC" | "PRIVATE" | "PROTECTED" | "STATIC" | "FINAL" | "VOLATILE" | "TRANSIENT"
            )
        })
        || modifiers
            .iter()
            .filter(|flag| matches!(flag.as_str(), "PUBLIC" | "PRIVATE" | "PROTECTED"))
            .count()
            > 1
    {
        return Err("invalid field modifiers".into());
    }
    let has = |flag: &str| modifiers.iter().any(|value| value == flag);
    if has("FINAL") && has("VOLATILE") {
        return Err("field cannot be final and volatile".into());
    }
    let constant = constant(&f[36], &f[37], &f[19], has("FINAL"))?;
    let receiver_role = match f[32].as_str() {
        "IMPLICIT" => FieldReceiverRole::Implicit,
        "TYPE" => FieldReceiverRole::Type,
        "PACKAGE" => FieldReceiverRole::Package,
        "VALUE" => FieldReceiverRole::Value,
        "SUPER" => FieldReceiverRole::Super,
        _ => return Err("invalid field receiver role".into()),
    };
    let receiver_span = if f[33..36].iter().all(String::is_empty) {
        None
    } else {
        Some(span(text, f, 33)?)
    };
    if (kind == FieldSiteKind::Name) != (receiver_role == FieldReceiverRole::Implicit)
        || (receiver_role == FieldReceiverRole::Implicit) != receiver_span.is_none()
        || receiver_span
            .is_some_and(|receiver| receiver.start() != at.start() || receiver.end() >= at.end())
        || matches!(
            receiver_role,
            FieldReceiverRole::Type | FieldReceiverRole::Package
        ) && !has("STATIC")
    {
        return Err("field receiver role/span/staticness mismatch".into());
    }
    let receiver_type = if f[44] == "<none>" {
        None
    } else {
        Some(decode_original_type_selection(&f[44]).ok_or("invalid field receiver TYPE graph")?)
    };
    parsed
        .entry(source.clone())
        .or_insert_with(|| crate::parser::parse_java_source(text));
    let unit = &parsed[&source];
    let caller = original_owner(unit, os, &f[9])?;
    if unit.program.package.as_deref().unwrap_or("") != f[38] {
        return Err("field caller package mismatch".into());
    }
    let context = unit
        .original_syntax
        .executable_context_at(&f[1], cs, &f[5])
        .cloned()
        .filter(|context| {
            (caller.is_none() && f[1] == "METHOD"
                && unit.original_syntax.field_site_at(at, kind).is_some_and(|field| {
                    field.executable_context() == context && field.original_name() == f[14]
                })
                && matches!(context, OriginalExecutableContext::NamedCallable(method)
                    if unit.original_syntax.anonymous_classes.iter().any(|owner| {
                        owner.body_byte_range() == (os.start()..os.end()) && owner.has_direct_method(method)
                    })))
            || caller.as_ref().is_some_and(|owner| match context {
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
        .field_site_at(at, kind)
        .cloned()
        .filter(|site| {
            Some(site.executable_context()) == context.as_ref() && site.original_name() == f[14]
        });
    if context.is_some() && site.is_none() {
        return Err("field use is not exact original value syntax/context".into());
    }
    let (owner, declaration) = if f[18] == "CLASS" {
        if f[25..32].iter().any(|value| !value.is_empty()) {
            return Err("platform field fabricated source declaration".into());
        }
        (None, None)
    } else {
        let target_path = path(&f[25], sources)?;
        let target_text = &sources[&target_path];
        let range = span(target_text, f, 29)?;
        parsed
            .entry(target_path.clone())
            .or_insert_with(|| crate::parser::parse_java_source(target_text));
        let target_unit = &parsed[&target_path];
        let owner = original_owner(target_unit, range, &f[15])?;
        let declaration = if f[18] == "SOURCE_DECLARED" {
            let declared = span(target_text, f, 26)?;
            if declared.start() < range.start() || declared.end() > range.end() {
                return Err("selected field declaration outside original owner".into());
            }
            owner
                .as_ref()
                .map(|owner| {
                    original_field(
                        target_unit,
                        owner,
                        declared,
                        &f[14],
                        f[24] == "ENUM_CONSTANT",
                    )
                })
                .transpose()?
                .flatten()
        } else {
            if f[26..29].iter().any(|value| !value.is_empty()) {
                return Err("unpositioned field fabricated declaration".into());
            }
            None
        };
        (owner, declaration)
    };
    Ok(OwnedFieldSelection {
        source,
        context,
        site,
        name: f[14].clone(),
        binary_owner: f[15].clone(),
        canonical_owner: f[16].clone(),
        module: f[17].clone(),
        origin: f[18].clone(),
        descriptor: f[19].clone(),
        use_descriptor: f[22].clone(),
        declared_type,
        use_type,
        modifiers,
        enum_constant: f[24] == "ENUM_CONSTANT",
        owner,
        declaration,
        receiver_role,
        receiver_span,
        receiver_type,
        constant,
        caller_binary: f[9].clone(),
        can_view_as_declared_storage: storage_view,
    })
}
impl VerifiedOriginalEnvironment {
    pub(crate) fn field_selection<'a>(
        &'a self,
        path_: &Path,
        context: &OriginalExecutableContext,
        site: &OriginalFieldSiteId,
    ) -> Result<Option<VerifiedFieldSelection<'a>>, String> {
        self.validate_unchanged()?;
        let source = path_.canonicalize().map_err(|e| e.to_string())?;
        if site.executable_context() != context
            || site.original_source() != context.original_source()
            || self.sources.get(&source).is_none_or(|text| text != site.original_source())
        {
            return Ok(None);
        }
        let unit = crate::parser::parse_java_source(site.original_source());
        self.field_selection_snapshot(&source, context, site, &unit)
    }
    pub(super) fn field_selection_snapshot<'a>(
        &'a self,
        source: &Path,
        context: &OriginalExecutableContext,
        site: &OriginalFieldSiteId,
        unit: &crate::parser::ParsedProgram,
    ) -> Result<Option<VerifiedFieldSelection<'a>>, String> {
        if site.executable_context() != context
            || site.original_source() != context.original_source()
            || self
                .sources
                .get(source)
                .is_none_or(|text| text != site.original_source())
        {
            return Ok(None);
        }
        // Reconstruct the exact raw parser/index before binding a sealed
        // observation. Neither a copied ID nor a caller-provided row can re-own
        // a foreign unit/context or turn a local variable into a field.
        if unit.diagnostics.has_errors()
            || unit
                .original_syntax
                .field_site_at(site.source_span(), site.kind())
                != Some(site)
        {
            return Ok(None);
        }
        let mut rows = self.field_selections.iter().filter(|row| {
            row.source.as_path() == source
                && row.context.as_ref() == Some(context)
                && row.site.as_ref() == Some(site)
        });
        let Some(row) = rows.next() else {
            return Ok(None);
        };
        if rows.next().is_some() {
            return Err("ambiguous owned field selection".into());
        }
        if row.origin != "CLASS" && (row.owner.is_none() || row.declaration.is_none()) {
            return Ok(None);
        }
        Ok(Some(VerifiedFieldSelection { row }))
    }
}
#[cfg(test)]
#[path = "../original_field_selection_tests.rs"]
mod tests;

// Retained FIELD observations select original declarations and qualifiers.
// They do not grant current-body identity, initialization or executable ABI.
#[derive(Clone, Debug)]
pub(crate) struct PreparedOriginalFieldSelection {
    row: OwnedFieldSelection,
    role: OriginalTypeUnitRole,
}
impl PreparedOriginalFieldSelection {
    pub(crate) fn context(&self) -> &OriginalExecutableContext {
        self.row.context.as_ref().unwrap()
    }
    pub(crate) fn original_site(&self) -> &OriginalFieldSiteId {
        self.row.site.as_ref().unwrap()
    }
    pub(crate) fn name(&self) -> &str {
        &self.row.name
    }
    pub(crate) fn target_binary_owner(&self) -> &str {
        &self.row.binary_owner
    }
    pub(crate) fn target_canonical_owner(&self) -> &str {
        &self.row.canonical_owner
    }
    pub(crate) fn target_module(&self) -> &str {
        &self.row.module
    }
    pub(crate) fn target_origin(&self) -> &str {
        &self.row.origin
    }
    pub(crate) fn target_source_owner(&self) -> Option<&OriginalDeclarationId> {
        self.row.owner.as_ref()
    }
    pub(crate) fn target_source_declaration(&self) -> Option<&OriginalDeclarationId> {
        self.row.declaration.as_ref()
    }
    pub(crate) fn declared_erasure_descriptor(&self) -> &str {
        &self.row.descriptor
    }
    pub(crate) fn use_erasure_descriptor(&self) -> &str {
        &self.row.use_descriptor
    }
    /// Genuine javac assignability plus exact erasure identity establishes only
    /// a conservative declared STORAGE view. It is not expression-TYPE equality
    /// and grants no consumer assignment, call, checkcast or method capability.
    pub(crate) fn can_view_as_declared_storage(&self) -> bool {
        self.row.can_view_as_declared_storage
    }
    pub(crate) fn declared_type(&self) -> &OriginalJavaTypeSelection {
        &self.row.declared_type
    }
    pub(crate) fn use_type(&self) -> &OriginalJavaTypeSelection {
        &self.row.use_type
    }
    pub(crate) fn receiver_role(&self) -> FieldReceiverRole {
        self.row.receiver_role
    }
    pub(crate) fn receiver_span(&self) -> Option<Span> {
        self.row.receiver_span
    }
    pub(crate) fn receiver_type(&self) -> Option<&OriginalJavaTypeSelection> {
        self.row.receiver_type.as_ref()
    }
    pub(crate) fn constant_value(&self) -> Option<&FieldConstantValue> {
        self.row.constant.as_ref()
    }
    pub(crate) fn is_static(&self) -> bool {
        self.row.modifiers.iter().any(|flag| flag == "STATIC")
    }
    pub(crate) fn is_final(&self) -> bool {
        self.row.modifiers.iter().any(|flag| flag == "FINAL")
    }
    pub(crate) fn is_volatile(&self) -> bool {
        self.row.modifiers.iter().any(|flag| flag == "VOLATILE")
    }
    pub(crate) fn is_enum_constant(&self) -> bool {
        self.row.enum_constant
    }
    pub(crate) fn caller_binary_owner(&self) -> &str {
        &self.row.caller_binary
    }

    pub(crate) fn path(&self) -> &Path { &self.row.source }
    pub(crate) fn role(&self) -> OriginalTypeUnitRole { self.role }
    pub(crate) fn modifiers(&self) -> &[String] { &self.row.modifiers }
}

#[derive(Debug)]
pub(crate) struct PreparedOriginalFieldSelections {
    environment: Arc<VerifiedOriginalEnvironment>,
    rows: Vec<PreparedOriginalFieldSelection>,
}
impl PreparedOriginalFieldSelections {
    pub(crate) fn validate_environment(&self) -> Result<(), String> {
        self.environment.validate_unchanged()
    }
    pub(crate) fn selection_for_field(
        &self, path: &Path, role: OriginalTypeUnitRole, site: &OriginalFieldSiteId,
    ) -> Result<Option<&PreparedOriginalFieldSelection>, String> {
        self.validate_environment()?;
        let path = path.canonicalize().map_err(|error| error.to_string())?;
        Ok(self.selection_for_field_snapshot(site)?
            .filter(|row| row.path() == path && row.role() == role))
    }
    /// A compiler-owned current-body scope supplies freshness bookends.
    pub(crate) fn selection_for_field_snapshot(
        &self, site: &OriginalFieldSiteId,
    ) -> Result<Option<&PreparedOriginalFieldSelection>, String> {
        let mut rows = self.rows.iter().filter(|row| row.original_site() == site);
        let selected = rows.next();
        if rows.next().is_some() { return Err("ambiguous original FIELD site across captured units".into()); }
        Ok(selected)
    }
}
impl OriginalTypeSelectionCensus<'_> {
    pub(crate) fn field_selections(&self) -> Result<PreparedOriginalFieldSelections, String> {
        let environment = &self.context.environment;
        environment.validate_unchanged()?;
        let mut rows = Vec::new();
        for index in &self.association {
            let unit = &self.context.units[*index];
            let parsed = crate::parser::parse_exact_original(&unit.source, &unit.program)
                .ok_or("FIELD selection requires the exact original parser image")?;
            for site in parsed.original_syntax.field_sites() {
                let Some(selected) = environment.field_selection_snapshot(
                    &unit.path, site.executable_context(), site, &parsed,
                )? else { continue; };
                if rows.iter().any(|row: &PreparedOriginalFieldSelection| row.original_site() == site) {
                    return Err("duplicate original FIELD site in captured unit census".into());
                }
                rows.push(PreparedOriginalFieldSelection { row: selected.row.clone(), role: unit.role });
            }
        }
        environment.validate_unchanged()?;
        Ok(PreparedOriginalFieldSelections { environment: environment.clone(), rows })
    }
}

#[cfg(test)]
#[path = "../original_prepared_field_selection_tests.rs"]
mod prepared_tests;
