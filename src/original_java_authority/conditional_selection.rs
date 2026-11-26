//! Exact original javac conditional typing. Observations are not execution,
//! boxing, result-checkcast, reference-assignment or Rust storage authority.
use super::*;
use crate::diagnostics::Span;
use executable_selection::{descriptor, path, span};

#[derive(Clone, PartialEq, Eq)]
pub struct OriginalConditionalSiteId {
    unit: Arc<str>,
    context: OriginalExecutableContext,
    span: Span,
    condition: Span,
    yes: Span,
    no: Span,
}
impl std::fmt::Debug for OriginalConditionalSiteId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OriginalConditionalSiteId")
            .field("context", &self.context)
            .field("span", &self.span)
            .field("condition", &self.condition)
            .field("then", &self.yes)
            .field("else", &self.no)
            .finish()
    }
}
impl OriginalConditionalSiteId {
    pub fn original_source(&self) -> &str {
        &self.unit
    }
    pub fn executable_context(&self) -> &OriginalExecutableContext {
        &self.context
    }
    pub fn source_span(&self) -> Span {
        self.span
    }
    pub fn condition_span(&self) -> Span {
        self.condition
    }
    pub fn then_span(&self) -> Span {
        self.yes
    }
    pub fn else_span(&self) -> Span {
        self.no
    }
}
#[derive(Clone, Default, Debug, PartialEq, Eq)]
pub struct ConditionalExprOrigin {
    source_span: Option<Span>,
    site: Option<OriginalConditionalSiteId>,
    attached: bool,
}
impl ConditionalExprOrigin {
    pub(crate) fn parsed(span: Span) -> Self {
        Self {
            source_span: Some(span),
            ..Self::default()
        }
    }
    pub fn source_span(&self) -> Option<Span> {
        self.source_span
    }
    pub fn original_site(&self) -> Option<&OriginalConditionalSiteId> {
        self.site
            .as_ref()
            .filter(|site| Some(site.span) == self.source_span)
    }
    pub(crate) fn attach(&mut self, index: &OriginalSyntaxIndex) {
        let Some(span) = self.source_span else {
            return;
        };
        let mut rows = index
            .conditional_sites
            .iter()
            .filter(|site| site.span == span);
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
) -> Vec<OriginalConditionalSiteId> {
    fn walk(
        node: tree_sitter::Node<'_>,
        index: &OriginalSyntaxIndex,
        current: Option<&OriginalExecutableContext>,
        out: &mut Vec<OriginalConditionalSiteId>,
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
        if node.kind() == "ternary_expression" {
            if let (Some(context), Some(condition), Some(yes), Some(no)) = (
                current,
                node.child_by_field_name("condition"),
                node.child_by_field_name("consequence"),
                node.child_by_field_name("alternative"),
            ) {
                out.push(OriginalConditionalSiteId {
                    unit: index.unit.clone(),
                    context: context.clone(),
                    span: here,
                    condition: Span::new(condition.start_byte(), condition.end_byte()),
                    yes: Span::new(yes.start_byte(), yes.end_byte()),
                    no: Span::new(no.start_byte(), no.end_byte()),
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
    pub fn conditional_sites(&self) -> &[OriginalConditionalSiteId] {
        &self.conditional_sites
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ConditionalType {
    Null,
    Primitive {
        selected: OriginalJavaTypeSelection,
        descriptor: String,
    },
    Reference {
        selected: OriginalJavaTypeSelection,
        descriptor: String,
    },
    Unsupported {
        kind: String,
        graph: String,
        descriptor: String,
    },
}
impl ConditionalType {
    pub(crate) fn selected(&self) -> Option<&OriginalJavaTypeSelection> {
        match self {
            Self::Primitive { selected, .. } | Self::Reference { selected, .. } => Some(selected),
            _ => None,
        }
    }
    pub(crate) fn erasure_descriptor(&self) -> &str {
        match self {
            Self::Null => "NULL",
            Self::Primitive { descriptor, .. }
            | Self::Reference { descriptor, .. }
            | Self::Unsupported { descriptor, .. } => descriptor,
        }
    }
    pub(crate) fn is_reference_or_null(&self) -> bool {
        matches!(self, Self::Null | Self::Reference { .. })
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ConditionalConditionAdaptation {
    BooleanIdentity,
    BooleanUnbox,
    Unsupported,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct OwnedConditionalSelection {
    source: PathBuf,
    context: Option<OriginalExecutableContext>,
    site: Option<OriginalConditionalSiteId>,
    span: Span,
    condition: ConditionalType,
    result: ConditionalType,
    yes: ConditionalType,
    no: ConditionalType,
    condition_assignable: bool,
    yes_assignable: bool,
    no_assignable: bool,
    condition_adaptation: ConditionalConditionAdaptation,
    frontier: String,
}
#[derive(Clone, Copy, Debug)]
pub(crate) struct VerifiedConditionalSelection<'a> {
    row: &'a OwnedConditionalSelection,
}
impl VerifiedConditionalSelection<'_> {
    pub(crate) fn original_site(&self) -> &OriginalConditionalSiteId {
        self.row.site.as_ref().unwrap()
    }
    pub(crate) fn condition_type(&self) -> &ConditionalType {
        &self.row.condition
    }
    pub(crate) fn result_type(&self) -> &ConditionalType {
        &self.row.result
    }
    pub(crate) fn then_type(&self) -> &ConditionalType {
        &self.row.yes
    }
    pub(crate) fn else_type(&self) -> &ConditionalType {
        &self.row.no
    }
    pub(crate) fn condition_assignable_to_boolean(&self) -> bool {
        self.row.condition_assignable
    }
    pub(crate) fn then_assignable_to_result(&self) -> bool {
        self.row.yes_assignable
    }
    pub(crate) fn else_assignable_to_result(&self) -> bool {
        self.row.no_assignable
    }
    pub(crate) fn condition_adaptation(&self) -> &ConditionalConditionAdaptation {
        &self.row.condition_adaptation
    }
    pub(crate) fn frontier(&self) -> Option<&str> {
        (!self.row.frontier.is_empty()).then_some(self.row.frontier.as_str())
    }
}
fn graph_descriptor(graph: &OriginalJavaTypeSelection) -> Option<String> {
    Some(match graph {
        OriginalJavaTypeSelection::Declared { binary_name, .. } => {
            format!("L{};", binary_name.replace('.', "/"))
        }
        OriginalJavaTypeSelection::Array(element) => format!("[{}", graph_descriptor(element)?),
        OriginalJavaTypeSelection::Primitive(name) => match name.as_str() {
            "boolean" => "Z",
            "byte" => "B",
            "char" => "C",
            "short" => "S",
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
fn conditional_type(kind: &str, graph: &str, erased: &str) -> Result<ConditionalType, String> {
    if kind == "NULL" {
        return if graph == "NULL" && erased == "NULL" {
            Ok(ConditionalType::Null)
        } else {
            Err("conditional NULL graph/descriptor mismatch".into())
        };
    }
    if matches!(kind, "INTERSECTION" | "UNION" | "OTHER") {
        if graph.is_empty() || (!erased.is_empty() && !descriptor(erased, false, false)) {
            return Err("invalid unsupported conditional TYPE".into());
        }
        return Ok(ConditionalType::Unsupported {
            kind: kind.into(),
            graph: graph.into(),
            descriptor: erased.into(),
        });
    }
    let selected = decode_original_type_selection(graph).ok_or("invalid conditional TYPE graph")?;
    let compatible = match (&selected, kind) {
        (OriginalJavaTypeSelection::Declared { .. }, "DECLARED")
        | (OriginalJavaTypeSelection::Array(_), "ARRAY")
        | (OriginalJavaTypeSelection::TypeVariable { .. }, "TYPEVAR") => true,
        (OriginalJavaTypeSelection::Primitive(name), _) => name.to_ascii_uppercase() == kind,
        _ => false,
    };
    if !compatible
        || !descriptor(erased, false, false)
        || graph_descriptor(&selected).is_some_and(|value| value != erased)
    {
        return Err("conditional TYPE kind/graph/descriptor mismatch".into());
    }
    if matches!(&selected, OriginalJavaTypeSelection::Array(_)) && !erased.starts_with('[')
        || matches!(
            &selected,
            OriginalJavaTypeSelection::Declared { .. }
                | OriginalJavaTypeSelection::TypeVariable { .. }
        ) && !erased.starts_with('L')
    {
        return Err("conditional reference graph/erasure category mismatch".into());
    }
    if matches!(selected, OriginalJavaTypeSelection::Primitive(_)) {
        Ok(ConditionalType::Primitive {
            selected,
            descriptor: erased.into(),
        })
    } else if erased.starts_with('L') || erased.starts_with('[') {
        Ok(ConditionalType::Reference {
            selected,
            descriptor: erased.into(),
        })
    } else {
        Err("conditional reference has primitive descriptor".into())
    }
}
fn bool_field(value: &str) -> Result<bool, String> {
    match value {
        "true" => Ok(true),
        "false" => Ok(false),
        _ => Err("invalid conditional boolean evidence".into()),
    }
}
fn original_owner(
    unit: &crate::parser::ParsedProgram,
    owner_span: Span,
    binary: &str,
) -> Result<Option<OriginalDeclarationId>, String> {
    fn visit<'a>(
        types: &'a [crate::java_ir::TypeDecl],
        span: Span,
        out: &mut Vec<&'a crate::java_ir::TypeDecl>,
    ) {
        for ty in types {
            if ty.span == span {
                out.push(ty);
            }
            for member in &ty.members {
                if let crate::java_ir::Member::Type(child) = member {
                    visit(std::slice::from_ref(child), span, out);
                }
            }
        }
    }
    let mut owners = vec![];
    visit(&unit.program.types, owner_span, &mut owners);
    let [owner] = owners.as_slice() else {
        return Ok(None);
    };
    if owner.source_names.as_ref().map(|name| name.binary.as_str()) != Some(binary) {
        return Err("conditional owner binary mismatch".into());
    }
    Ok(unit
        .original_syntax
        .named_type_declaration_at(owner_span)
        .cloned())
}
pub(super) fn parse_observation(
    f: &[String],
    sources: &BTreeMap<PathBuf, String>,
    parsed: &mut BTreeMap<PathBuf, crate::parser::ParsedProgram>,
) -> Result<OwnedConditionalSelection, String> {
    if f.len() != 45 || f[43] != "JAVAC_ATTRIBUTED_CONDITIONAL_TYPES_V1" {
        return Err("invalid conditional observation schema/provenance".into());
    }
    let source = path(&f[0], sources)?;
    let text = &sources[&source];
    let cs = span(text, f, 2)?;
    let os = span(text, f, 6)?;
    let whole = span(text, f, 10)?;
    let condition_span = span(text, f, 13)?;
    let yes_span = span(text, f, 16)?;
    let no_span = span(text, f, 19)?;
    if !(os.start() <= cs.start()
        && cs.end() <= os.end()
        && cs.start() <= whole.start()
        && whole.end() <= cs.end()
        && whole.start() <= condition_span.start()
        && condition_span.end() <= yes_span.start()
        && yes_span.end() <= no_span.start()
        && no_span.end() <= whole.end())
    {
        return Err("conditional original context/arm ranges overlap or escape".into());
    }
    if !matches!(
        f[1].as_str(),
        "METHOD"
            | "CONSTRUCTOR"
            | "FIELD_INITIALIZER"
            | "INSTANCE_INITIALIZER"
            | "STATIC_INITIALIZER"
    ) {
        return Err("invalid conditional executable context kind".into());
    }
    let condition = conditional_type(&f[22], &f[23], &f[24])?;
    let result = conditional_type(&f[25], &f[26], &f[27])?;
    let yes = conditional_type(&f[28], &f[29], &f[30])?;
    let no = conditional_type(&f[31], &f[32], &f[33])?;
    let condition_assignable = bool_field(&f[34])?;
    let yes_assignable = bool_field(&f[35])?;
    let no_assignable = bool_field(&f[36])?;
    if !condition_assignable {
        return Err("conditional condition is not assignable to boolean".into());
    }
    if matches!(
        &condition,
        ConditionalType::Null | ConditionalType::Primitive { .. }
    ) && !matches!(&condition,ConditionalType::Primitive {selected:OriginalJavaTypeSelection::Primitive(name),..} if name=="boolean")
    {
        return Err("conditional has a nonboolean primitive/null condition".into());
    }
    let condition_adaptation = match f[37].as_str() {
        "BOOLEAN_IDENTITY"
            if matches!(&condition,ConditionalType::Primitive{selected:OriginalJavaTypeSelection::Primitive(name),descriptor}if name=="boolean"&&descriptor=="Z")
                && f[38..43].iter().all(String::is_empty)
                && f[44].is_empty() =>
        {
            ConditionalConditionAdaptation::BooleanIdentity
        }
        "BOOLEAN_UNBOX"
            if matches!(&condition,ConditionalType::Reference{descriptor,..}if descriptor=="Ljava/lang/Boolean;")
                && f[38..43]
                    == [
                        "java.lang.Boolean",
                        "java.base",
                        "booleanValue",
                        "()Z",
                        "JDK_LANGUAGE_UNBOX_V1",
                    ]
                && f[44].is_empty() =>
        {
            if let Some(OriginalJavaTypeSelection::Declared {
                binary_name,
                module,
                origin,
                ..
            }) = condition.selected()
            {
                if binary_name != "java.lang.Boolean"
                    || module != "java.base"
                    || *origin != OriginalSelectedTypeOrigin::Class
                {
                    return Err(
                        "conditional unbox bridge does not belong to genuine Boolean".into(),
                    );
                }
            }
            ConditionalConditionAdaptation::BooleanUnbox
        }
        "UNSUPPORTED" if f[38..43].iter().all(String::is_empty) && !f[44].is_empty() => {
            ConditionalConditionAdaptation::Unsupported
        }
        _ => return Err("invalid conditional boolean adaptation evidence".into()),
    };
    parsed
        .entry(source.clone())
        .or_insert_with(|| crate::parser::parse_java_source(text));
    let unit = &parsed[&source];
    let owner = original_owner(unit, os, &f[9])?;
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
    let mut sites = unit
        .original_syntax
        .conditional_sites
        .iter()
        .filter(|site| {
            Some(&site.context) == context.as_ref()
                && site.span == whole
                && site.condition == condition_span
                && site.yes == yes_span
                && site.no == no_span
        });
    let site = sites.next().filter(|_| sites.next().is_none()).cloned();
    if context.is_some() && site.is_none() {
        return Err("conditional observation does not match exact original syntax arms".into());
    }
    Ok(OwnedConditionalSelection {
        source,
        context,
        site,
        span: whole,
        condition,
        result,
        yes,
        no,
        condition_assignable,
        yes_assignable,
        no_assignable,
        condition_adaptation,
        frontier: f[44].clone(),
    })
}
pub(super) fn validate_unique(rows: &[OwnedConditionalSelection]) -> Result<(), String> {
    let mut seen = std::collections::BTreeSet::new();
    for row in rows {
        if !seen.insert((&row.source, row.span.start(), row.span.end())) {
            return Err("duplicate owned conditional observation".into());
        }
    }
    Ok(())
}
impl VerifiedOriginalEnvironment {
    pub(crate) fn conditional_selection(
        &self,
        unit: &Path,
        context: &OriginalExecutableContext,
        site: &OriginalConditionalSiteId,
    ) -> Result<Option<VerifiedConditionalSelection<'_>>, String> {
        self.validate_unchanged()?;
        let source = unit.canonicalize().map_err(|e| e.to_string())?;
        self.conditional_selection_snapshot(&source, context, site)
    }
    pub(super) fn conditional_selection_snapshot(
        &self,
        source: &Path,
        context: &OriginalExecutableContext,
        site: &OriginalConditionalSiteId,
    ) -> Result<Option<VerifiedConditionalSelection<'_>>, String> {
        if site.executable_context() != context
            || self.sources.get(source).map(String::as_str) != Some(site.original_source())
        {
            return Ok(None);
        }
        let mut rows = self.conditional_selections.iter().filter(|row| {
            row.source.as_path() == source
                && row.context.as_ref() == Some(context)
                && row.site.as_ref() == Some(site)
        });
        let Some(row) = rows.next() else {
            return Ok(None);
        };
        if rows.next().is_some() {
            return Err("ambiguous original conditional selection".into());
        }
        Ok(Some(VerifiedConditionalSelection { row }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn declared(name: &str) -> String {
        format!("DECLARED[{name};module=java.base;origin=CLASS;enclosing=<none>;args=[]]")
    }
    struct Fixture {
        root: PathBuf,
        sources: BTreeMap<PathBuf, String>,
        fields: Vec<String>,
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.root);
        }
    }
    fn fixture(source: &str) -> Fixture {
        let root = std::env::temp_dir().join(format!(
            "conditional-observation-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&root).unwrap();
        let file = root.join("C.java");
        std::fs::write(&file, source).unwrap();
        let file = file.canonicalize().unwrap();
        let parsed = crate::parser::parse_java_source(source);
        assert!(!parsed.diagnostics.has_errors());
        let site = &parsed.original_syntax.conditional_sites[0];
        let context = &site.context;
        let owner = parsed
            .original_syntax
            .named_declarations
            .iter()
            .find(|id| id.kind == "class_declaration" && id.raw_name == "C")
            .unwrap();
        let mut f = vec![String::new(); 45];
        f[0] = format!("file://{}", file.display());
        f[1] = context.kind().into();
        f[5] = match context {
            OriginalExecutableContext::FieldInitializer { field, .. } => field.raw_name.clone(),
            _ => String::new(),
        };
        fn put(f: &mut [String], at: usize, s: Span, text: &str) {
            f[at] = text[..s.start()].encode_utf16().count().to_string();
            f[at + 1] = text[..s.end()].encode_utf16().count().to_string();
            f[at + 2] = text[s.start()..s.end()].into();
        }
        put(&mut f, 2, context.source_span(), source);
        put(&mut f, 6, Span::new(owner.start, owner.end), source);
        f[9] = "C".into();
        put(&mut f, 10, site.span, source);
        put(&mut f, 13, site.condition, source);
        put(&mut f, 16, site.yes, source);
        put(&mut f, 19, site.no, source);
        f[22] = "BOOLEAN".into();
        f[23] = "BOOLEAN[boolean]".into();
        f[24] = "Z".into();
        for at in [25, 28, 31] {
            f[at] = "DECLARED".into();
            f[at + 1] = declared("java.lang.Object");
            f[at + 2] = "Ljava/lang/Object;".into();
        }
        for at in [34, 35, 36] {
            f[at] = "true".into();
        }
        f[37] = "BOOLEAN_IDENTITY".into();
        f[43] = "JAVAC_ATTRIBUTED_CONDITIONAL_TYPES_V1".into();
        Fixture {
            root,
            sources: [(file, source.into())].into_iter().collect(),
            fields: f,
        }
    }
    #[test]
    fn syntax_origin_is_opt_in_exact_and_foreign_rebind_stays_revoked() {
        let source = "class C {Object f(boolean c,Object a,Object b){return c?a:b;}}";
        let native = crate::parser::parse_java_source(source);
        let jvm = crate::parser::parse_java_source_for_jvm(source);
        assert_eq!(
            native.original_syntax.conditional_sites(),
            jvm.original_syntax.conditional_sites()
        );
        let site = &jvm.original_syntax.conditional_sites()[0];
        let mut origin = ConditionalExprOrigin::parsed(site.span);
        origin.attach(&jvm.original_syntax);
        assert_eq!(origin.original_site(), Some(site));
        let foreign =
            crate::parser::parse_java_source_for_jvm(&source.replacen("class C", "class D", 1));
        origin.attach(&foreign.original_syntax);
        assert!(origin.original_site().is_none());
        origin.attach(&jvm.original_syntax);
        assert!(
            origin.original_site().is_none(),
            "revoked origin must never heal from later matching text"
        );
        let mut synthetic = ConditionalExprOrigin::default();
        synthetic.attach(&jvm.original_syntax);
        assert!(synthetic.original_site().is_none());
    }
    #[test]
    fn observation_rejects_wrong_arms_context_descriptor_and_duplicate_rows() {
        let fixture =
            fixture("// 😀\nclass C {Object f(boolean c,Object a,Object b){return c?a:b;}}");
        let row =
            parse_observation(&fixture.fields, &fixture.sources, &mut BTreeMap::new()).unwrap();
        assert!(row.site.is_some());
        assert!(validate_unique(&[row.clone(), row]).is_err());
        for mutation in 0..7 {
            let mut f = fixture.fields.clone();
            match mutation {
                0 => f[43] = "CLAIMED".into(),
                1 => f[13] = f[16].clone(),
                2 => f[9] = "WrongOwner".into(),
                3 => f[27] = "Ljava/lang/String;".into(),
                4 => f[29] = "NULL".into(),
                5 => f[35] = "yes".into(),
                _ => {
                    f.pop();
                }
            }
            assert!(
                parse_observation(&f, &fixture.sources, &mut BTreeMap::new()).is_err(),
                "mutation {mutation}"
            );
        }
    }
    #[test]
    fn numeric_result_and_null_are_preserved_without_reference_join_grant() {
        let fixture = fixture("class C {Object f(boolean c,Integer a,Long b){return c?a:b;}}");
        let mut f = fixture.fields.clone();
        f[25] = "LONG".into();
        f[26] = "LONG[long]".into();
        f[27] = "J".into();
        for (at, name) in [(28, "java.lang.Integer"), (31, "java.lang.Long")] {
            f[at] = "DECLARED".into();
            f[at + 1] = declared(name);
            f[at + 2] = format!("L{};", name.replace('.', "/"));
        }
        let row = parse_observation(&f, &fixture.sources, &mut BTreeMap::new()).unwrap();
        assert!(row.yes.is_reference_or_null() && row.no.is_reference_or_null());
        assert!(matches!(row.result,ConditionalType::Primitive{descriptor,..}if descriptor=="J"));
        assert_eq!(
            conditional_type("NULL", "NULL", "NULL").unwrap(),
            ConditionalType::Null
        );
        assert!(
            conditional_type("NULL", &declared("java.lang.Object"), "Ljava/lang/Object;").is_err()
        );
        assert!(conditional_type("ARRAY", "ARRAY[TYPEVAR[T]]", "Ljava/lang/Object;").is_err());
    }
    #[test]
    fn poly_class_graphs_and_boolean_unbox_are_observations_not_execution() {
        let fixture =
            fixture("class C {Class<?> f(Boolean c,Class<?> a,Class<String> b){return c?a:b;}}");
        let mut f = fixture.fields.clone();
        f[22] = "DECLARED".into();
        f[23] = declared("java.lang.Boolean");
        f[24] = "Ljava/lang/Boolean;".into();
        f[37] = "BOOLEAN_UNBOX".into();
        for (at, value) in [
            (38, "java.lang.Boolean"),
            (39, "java.base"),
            (40, "booleanValue"),
            (41, "()Z"),
            (42, "JDK_LANGUAGE_UNBOX_V1"),
        ] {
            f[at] = value.into();
        }
        let class = "DECLARED[java.lang.Class;module=java.base;origin=CLASS;enclosing=<none>;args=[WILDCARD[extends=<none>,super=<none>]]]";
        for at in [25, 28] {
            f[at] = "DECLARED".into();
            f[at + 1] = class.into();
            f[at + 2] = "Ljava/lang/Class;".into();
        }
        f[31] = "DECLARED".into();
        f[32] = format!(
            "DECLARED[java.lang.Class;module=java.base;origin=CLASS;enclosing=<none>;args=[{}]]",
            declared("java.lang.String")
        );
        f[33] = "Ljava/lang/Class;".into();
        let row = parse_observation(&f, &fixture.sources, &mut BTreeMap::new()).unwrap();
        assert!(
            matches!(row.result.selected(),Some(OriginalJavaTypeSelection::Declared{arguments,..})if arguments.len()==1)
        );
        assert_eq!(
            row.condition_adaptation,
            ConditionalConditionAdaptation::BooleanUnbox
        );
        f[23] = f[23].replace("origin=CLASS", "origin=SOURCE");
        assert!(parse_observation(&f, &fixture.sources, &mut BTreeMap::new()).is_err());
    }
}
