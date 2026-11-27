//! Original javac applicability/conversion receipts. These are not execution,
//! native storage, result-cast or class-initialization grants.
use super::*;
use crate::diagnostics::Span;
use executable_selection::{descriptor, path, span};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum InvocationArity {
    Fixed,
    Expanded,
    Unsupported,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ArgumentConversionKind {
    Identity,
    NullReference,
    ReferenceWiden,
    ReferenceReifiableView,
    PrimitiveWiden,
    Box,
    Unbox,
    UnboxWiden,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ConversionBridge {
    owner: String,
    module: String,
    name: String,
    descriptor: String,
    boxed_descriptor: String,
}
impl ConversionBridge {
    pub(crate) fn binary_owner(&self) -> &str {
        &self.owner
    }
    pub(crate) fn module(&self) -> &str {
        &self.module
    }
    pub(crate) fn name(&self) -> &str {
        &self.name
    }
    pub(crate) fn descriptor(&self) -> &str {
        &self.descriptor
    }
    pub(crate) fn boxed_descriptor(&self) -> &str {
        &self.boxed_descriptor
    }
    pub(crate) fn is_static(&self) -> bool {
        self.name == "valueOf"
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ArgumentConversion {
    index: usize,
    kind: ArgumentConversionKind,
    source: String,
    target: String,
    bridge: Option<ConversionBridge>,
    reifiable_view: Option<ReferenceReifiableView>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ReferenceReifiableView {
    actual: OriginalJavaTypeSelection,
    formal: OriginalJavaTypeSelection,
}
impl ReferenceReifiableView {
    pub(crate) fn actual_graph(&self) -> &OriginalJavaTypeSelection {
        &self.actual
    }
    pub(crate) fn formal_graph(&self) -> &OriginalJavaTypeSelection {
        &self.formal
    }
}
fn plain_declared_reference(graph: &OriginalJavaTypeSelection) -> bool {
    matches!(graph,OriginalJavaTypeSelection::Declared{enclosing,arguments,..}
        if enclosing.as_deref().is_none_or(plain_declared_reference)&&arguments.iter().all(plain_declared_reference))
}
fn reifiable_declared_reference(graph: &OriginalJavaTypeSelection) -> bool {
    let OriginalJavaTypeSelection::Declared {
        enclosing,
        arguments,
        ..
    } = graph
    else {
        return false;
    };
    if !enclosing
        .as_deref()
        .is_none_or(reifiable_declared_reference)
    {
        return false;
    }
    arguments.iter().all(|arg|matches!(arg,OriginalJavaTypeSelection::Wildcard{upper,lower:None}if upper.as_deref().is_none_or(|upper|matches!(upper,OriginalJavaTypeSelection::Declared{binary_name,module,origin:OriginalSelectedTypeOrigin::Class,enclosing:None,arguments}if binary_name=="java.lang.Object"&&module=="java.base"&&arguments.is_empty()))))
}
impl ArgumentConversion {
    pub(crate) fn argument_index(&self) -> usize {
        self.index
    }
    pub(crate) fn kind(&self) -> ArgumentConversionKind {
        self.kind
    }
    pub(crate) fn source_descriptor(&self) -> &str {
        &self.source
    }
    pub(crate) fn target_descriptor(&self) -> &str {
        &self.target
    }
    pub(crate) fn reifiable_view(&self) -> Option<&ReferenceReifiableView> {
        self.reifiable_view.as_ref()
    }
    pub(crate) fn bridge(&self) -> Option<&ConversionBridge> {
        self.bridge.as_ref()
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct OwnedInvocationAdaptation {
    source: PathBuf,
    context: Option<OriginalExecutableContext>,
    site: Span,
    edge: String,
    name: String,
    owner: String,
    module: String,
    declared: String,
    instantiated: String,
    instantiation_provenance: Option<String>,
    result: String,
    mode: InvocationArity,
    fixed: usize,
    array: String,
    component: String,
    argument_count: usize,
    frontier: String,
    conversions: Vec<ArgumentConversion>,
}
#[derive(Clone, Copy, Debug)]
pub(crate) struct VerifiedInvocationAdaptation<'a> {
    row: &'a OwnedInvocationAdaptation,
}
impl VerifiedInvocationAdaptation<'_> {
    pub(crate) fn arity(&self) -> InvocationArity {
        self.row.mode
    }
    pub(crate) fn fixed_argument_count(&self) -> usize {
        self.row.fixed
    }
    pub(crate) fn vararg_array_descriptor(&self) -> Option<&str> {
        (!self.row.array.is_empty()).then_some(self.row.array.as_str())
    }
    pub(crate) fn vararg_component_descriptor(&self) -> Option<&str> {
        (!self.row.component.is_empty()).then_some(self.row.component.as_str())
    }
    pub(crate) fn conversions(&self) -> &[ArgumentConversion] {
        &self.row.conversions
    }
    pub(crate) fn frontier(&self) -> Option<&str> {
        (!self.row.frontier.is_empty()).then_some(self.row.frontier.as_str())
    }
    pub(crate) fn original_site(&self) -> Span {
        self.row.site
    }
}
fn reference(s: &str) -> bool {
    s.starts_with('L') || s.starts_with('[')
}
fn widening(a: &str, b: &str) -> bool {
    a == b
        || match a {
            "B" => matches!(b, "S" | "I" | "J" | "F" | "D"),
            "S" | "C" => matches!(b, "I" | "J" | "F" | "D"),
            "I" => matches!(b, "J" | "F" | "D"),
            "J" => matches!(b, "F" | "D"),
            "F" => b == "D",
            _ => false,
        }
}
fn boxed(s: &str) -> Option<(&'static str, &'static str)> {
    Some(match s {
        "Z" => ("java.lang.Boolean", "booleanValue"),
        "B" => ("java.lang.Byte", "byteValue"),
        "S" => ("java.lang.Short", "shortValue"),
        "C" => ("java.lang.Character", "charValue"),
        "I" => ("java.lang.Integer", "intValue"),
        "J" => ("java.lang.Long", "longValue"),
        "F" => ("java.lang.Float", "floatValue"),
        "D" => ("java.lang.Double", "doubleValue"),
        _ => return None,
    })
}
pub(super) fn parse_conversion(value: &str, index: usize) -> Result<ArgumentConversion, String> {
    let f = value.split('\t').collect::<Vec<_>>();
    if !matches!(f.len(), 9 | 12)
        || f[0].parse::<usize>().ok() != Some(index)
        || f[2] != "NULL" && !descriptor(f[2], false, false)
        || !descriptor(f[3], false, false)
    {
        return Err("invalid invocation conversion columns/index/descriptors".into());
    }
    let kind = match f[1] {
        "IDENTITY" => ArgumentConversionKind::Identity,
        "NULL_REFERENCE" => ArgumentConversionKind::NullReference,
        "REFERENCE_WIDEN" => ArgumentConversionKind::ReferenceWiden,
        "REFERENCE_REIFIABLE_VIEW" => ArgumentConversionKind::ReferenceReifiableView,
        "PRIMITIVE_WIDEN" => ArgumentConversionKind::PrimitiveWiden,
        "BOX" => ArgumentConversionKind::Box,
        "UNBOX" => ArgumentConversionKind::Unbox,
        "UNBOX_WIDEN" => ArgumentConversionKind::UnboxWiden,
        _ => return Err("invalid invocation conversion kind".into()),
    };
    let reifiable_view = if kind == ArgumentConversionKind::ReferenceReifiableView {
        if f.len() != 12 || f[11] != "JLS_ASSIGNABLE_REIFIABLE_ERASED_VIEW_V1" {
            return Err("reifiable reference view lacks exact graph proof".into());
        }
        let actual =
            decode_original_type_selection(f[9]).ok_or("invalid reifiable view actual graph")?;
        let formal =
            decode_original_type_selection(f[10]).ok_or("invalid reifiable view formal graph")?;
        if !plain_declared_reference(&actual)
            || !reifiable_declared_reference(&formal)
            || executable_types::graph_descriptor(&actual).as_deref() != Some(f[2])
            || executable_types::graph_descriptor(&formal).as_deref() != Some(f[3])
        {
            return Err("reifiable reference view graph/profile/descriptor mismatch".into());
        }
        Some(ReferenceReifiableView { actual, formal })
    } else {
        if f.len() != 9 {
            return Err("unexpected extended invocation conversion proof".into());
        }
        None
    };
    let bridge = if matches!(
        kind,
        ArgumentConversionKind::Box
            | ArgumentConversionKind::Unbox
            | ArgumentConversionKind::UnboxWiden
    ) {
        if f[5] != "java.base" || !descriptor(f[7], true, true) || !reference(f[8]) {
            return Err("invalid conversion bridge owner/module/descriptor".into());
        }
        let (primitive, is_box) = if kind == ArgumentConversionKind::Box {
            (f[2], true)
        } else {
            (
                f[7].strip_prefix("()")
                    .ok_or("invalid unboxing descriptor")?,
                false,
            )
        };
        let (owner, unbox_name) = boxed(primitive).ok_or("invalid boxing primitive")?;
        let boxed_descriptor = format!("L{};", owner.replace('.', "/"));
        if f[4] != owner
            || f[8] != boxed_descriptor
            || f[6] != (if is_box { "valueOf" } else { unbox_name })
        {
            return Err("conversion bridge is not exact primitive wrapper recipe".into());
        }
        if is_box {
            if f[7] != format!("({primitive}){boxed_descriptor}") || !reference(f[3]) {
                return Err("invalid boxing method descriptor".into());
            }
        } else if f[2] != boxed_descriptor
            || !widening(primitive, f[3])
            || (kind == ArgumentConversionKind::Unbox) != (primitive == f[3])
        {
            return Err("invalid unboxing source/target".into());
        }
        Some(ConversionBridge {
            owner: f[4].into(),
            module: f[5].into(),
            name: f[6].into(),
            descriptor: f[7].into(),
            boxed_descriptor: f[8].into(),
        })
    } else {
        if f[4..9].iter().any(|s| !s.is_empty()) {
            return Err("nonboxing conversion has fabricated bridge".into());
        }
        None
    };
    let valid = match kind {
        ArgumentConversionKind::Identity => f[2] == f[3],
        ArgumentConversionKind::NullReference => f[2] == "NULL" && reference(f[3]),
        ArgumentConversionKind::ReferenceWiden | ArgumentConversionKind::ReferenceReifiableView => {
            reference(f[2]) && reference(f[3])
        }
        ArgumentConversionKind::PrimitiveWiden => {
            boxed(f[2]).is_some() && boxed(f[3]).is_some() && f[2] != f[3] && widening(f[2], f[3])
        }
        _ => true,
    };
    if !valid {
        return Err("inconsistent invocation conversion shape".into());
    }
    Ok(ArgumentConversion {
        index,
        kind,
        source: f[2].into(),
        target: f[3].into(),
        bridge,
        reifiable_view,
    })
}
pub(super) fn parameters(desc: &str) -> Option<Vec<String>> {
    if !descriptor(desc, true, true) {
        return None;
    }
    let b = desc.as_bytes();
    let mut at = 1;
    let mut out = vec![];
    while b[at] != b')' {
        let start = at;
        while b[at] == b'[' {
            at += 1;
        }
        if b[at] == b'L' {
            while b[at] != b';' {
                at += 1;
            }
        }
        at += 1;
        out.push(desc[start..at].into());
    }
    Some(out)
}
fn owner_identity(
    unit: &crate::parser::ParsedProgram,
    s: Span,
    binary: &str,
) -> Result<Option<OriginalDeclarationId>, String> {
    fn visit<'a>(
        t: &'a crate::java_ir::TypeDecl,
        s: Span,
        out: &mut Vec<&'a crate::java_ir::TypeDecl>,
    ) {
        if t.span == s {
            out.push(t);
        }
        for m in &t.members {
            if let crate::java_ir::Member::Type(t) = m {
                visit(t, s, out);
            }
        }
    }
    let mut out = vec![];
    for t in &unit.program.types {
        visit(t, s, &mut out);
    }
    let [owner] = out.as_slice() else {
        return Ok(None);
    };
    if owner.source_names.as_ref().map(|n| n.binary.as_str()) != Some(binary) {
        return Err("invocation adaptation caller binary mismatch".into());
    }
    Ok(unit.original_syntax.named_type_declaration_at(s).cloned())
}
pub(super) fn parse_observation(
    f: &[String],
    sources: &BTreeMap<PathBuf, String>,
    parsed: &mut BTreeMap<PathBuf, crate::parser::ParsedProgram>,
) -> Result<OwnedInvocationAdaptation, String> {
    if !matches!(f.len(), 28 | 29)
        || !matches!(
            f[1].as_str(),
            "METHOD"
                | "CONSTRUCTOR"
                | "FIELD_INITIALIZER"
                | "INSTANCE_INITIALIZER"
                | "STATIC_INITIALIZER"
        )
        || f[25] != "JLS_ATTRIBUTED_APPLICABILITY_V1"
        || !matches!(f[10].as_str(), "METHOD" | "NEW")
        || f[14].is_empty()
        || f[15].is_empty()
    {
        return Err("invalid invocation adaptation schema/edge/target".into());
    }
    if f[10] == "NEW" && (f[14] != "<init>" || !f[17].ends_with(")V"))
        || f[10] == "METHOD" && f[14] == "<init>"
    {
        return Err("invalid invocation adaptation executable name/kind".into());
    }
    if f.len() == 29
        && (!matches!(
            f[28].as_str(),
            "DECLARED_ONLY" | "SELECT_EXECUTABLE" | "OWNER_MEMBER_EXECUTABLE_V1"
        ) || f[28] == "OWNER_MEMBER_EXECUTABLE_V1" && f[10] != "NEW"
            || f[28] == "SELECT_EXECUTABLE" && f[10] == "NEW")
    {
        return Err("invalid invocation instantiation provenance".into());
    }
    let source = path(&f[0], sources)?;
    let text = &sources[&source];
    let cs = span(text, f, 2)?;
    let os = span(text, f, 6)?;
    let site = span(text, f, 11)?;
    if cs.start() < os.start()
        || cs.end() > os.end()
        || site.start() < cs.start()
        || site.end() > cs.end()
    {
        return Err("invocation adaptation outside original context".into());
    }
    let Some(formals) = parameters(&f[18]) else {
        return Err("invalid instantiated invocation descriptor".into());
    };
    if !descriptor(&f[17], true, true) || !descriptor(&f[19], false, true) {
        return Err("invalid invocation adaptation descriptor".into());
    }
    let mode = match f[20].as_str() {
        "FIXED" => InvocationArity::Fixed,
        "EXPANDED" => InvocationArity::Expanded,
        "UNSUPPORTED" => InvocationArity::Unsupported,
        _ => return Err("invalid invocation arity mode".into()),
    };
    let fixed = f[21]
        .parse::<usize>()
        .map_err(|_| "invalid fixed argument count")?;
    if fixed > formals.len() {
        return Err("fixed argument count exceeds attributed formals".into());
    }
    let argument_count = f[24]
        .parse::<usize>()
        .map_err(|_| "invalid invocation argument count")?;
    let conversions = if f[27].is_empty() {
        vec![]
    } else {
        f[27]
            .split('\n')
            .enumerate()
            .map(|(i, s)| parse_conversion(s, i))
            .collect::<Result<Vec<_>, _>>()?
    };
    if (mode == InvocationArity::Unsupported) != !f[26].is_empty() {
        return Err("invocation adaptation frontier/mode mismatch".into());
    }
    if mode != InvocationArity::Unsupported {
        if conversions.len() != argument_count {
            return Err("incomplete invocation conversion receipt".into());
        }
        match mode {
            InvocationArity::Fixed => {
                if fixed != formals.len()
                    || argument_count != fixed
                    || !f[22].is_empty()
                    || !f[23].is_empty()
                {
                    return Err("invalid fixed invocation shape".into());
                }
            }
            InvocationArity::Expanded => {
                if formals.len() != fixed + 1
                    || argument_count < fixed
                    || !descriptor(&f[22], false, false)
                    || !descriptor(&f[23], false, false)
                    || f[22] != format!("[{}", f[23])
                    || formals.last() != Some(&f[22])
                {
                    return Err("invalid expanded varargs shape".into());
                }
            }
            _ => unreachable!(),
        }
        for c in &conversions {
            let expected = if c.index < fixed {
                formals.get(c.index).map(String::as_str)
            } else {
                Some(f[23].as_str())
            };
            if expected != Some(c.target.as_str()) {
                return Err("invocation conversion effective formal mismatch".into());
            }
        }
    } else if conversions.len() > argument_count {
        return Err("unsupported invocation has excessive conversion rows".into());
    }
    parsed
        .entry(source.clone())
        .or_insert_with(|| crate::parser::parse_java_source(text));
    let unit = &parsed[&source];
    let owner = owner_identity(unit, os, &f[9])?;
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
    if let Some(context) = &context {
        let valid = if f[10] == "METHOD" {
            unit.original_syntax
                .call_site_at(site)
                .is_some_and(|s| s.executable_context() == context && s.original_name() == f[14])
        } else {
            f[14] == "<init>"
                && unit
                    .original_syntax
                    .executable_new_sites
                    .iter()
                    .any(|(c, s)| c == context && *s == site)
        };
        if !valid {
            return Err("invocation adaptation lacks exact original call/new site".into());
        }
    }
    Ok(OwnedInvocationAdaptation {
        source,
        context,
        site,
        edge: f[10].clone(),
        name: f[14].clone(),
        owner: f[15].clone(),
        module: f[16].clone(),
        declared: f[17].clone(),
        instantiated: f[18].clone(),
        instantiation_provenance: f.get(28).cloned(),
        result: f[19].clone(),
        mode,
        fixed,
        array: f[22].clone(),
        component: f[23].clone(),
        argument_count,
        frontier: f[26].clone(),
        conversions,
    })
}
impl VerifiedOriginalEnvironment {
    fn selected_invocation_adaptation<'a>(
        &'a self,
        path_: &Path,
        selected: VerifiedExecutableSelection<'_>,
        edge: &str,
    ) -> Result<Option<VerifiedInvocationAdaptation<'a>>, String> {
        self.validate_unchanged()?;
        let source = path_.canonicalize().map_err(|e| e.to_string())?;
        self.selected_invocation_adaptation_snapshot(&source, selected, edge)
    }
    pub(super) fn selected_invocation_adaptation_snapshot<'a>(
        &'a self,
        source: &Path,
        selected: VerifiedExecutableSelection<'_>,
        edge: &str,
    ) -> Result<Option<VerifiedInvocationAdaptation<'a>>, String> {
        let mut rows = self.invocation_adaptations.iter().filter(|r| {
            r.source.as_path() == source
                && r.context.as_ref() == Some(selected.context())
                && r.site == selected.original_site()
                && r.edge == edge
        });
        let Some(row) = rows.next() else {
            return Ok(None);
        };
        if rows.next().is_some() {
            return Err("ambiguous original invocation adaptation".into());
        }
        if row.name != selected.name()
            || row.owner != selected.target_binary_owner()
            || row.module != selected.target_module()
            || row.declared != selected.declared_erasure_descriptor()
            || row.instantiated != selected.instantiated_descriptor()
            || row.result != selected.invocation_result_descriptor()
            || row.argument_count != selected.argument_descriptors().len()
            || row
                .instantiation_provenance
                .as_deref()
                .is_some_and(|tag| tag != selected.instantiation_provenance())
            || selected.instantiation_provenance() == "OWNER_MEMBER_EXECUTABLE_V1"
                && row.instantiation_provenance.as_deref() != Some("OWNER_MEMBER_EXECUTABLE_V1")
        {
            return Err("invocation adaptation selected target/signature mismatch".into());
        }
        if row
            .conversions
            .iter()
            .zip(selected.argument_descriptors())
            .any(|(c, s)| c.source != *s)
        {
            return Err("invocation adaptation actual argument mismatch".into());
        }
        if row.mode == InvocationArity::Expanded && !selected.declared_varargs() {
            return Err("expanded adaptation of non-varargs target".into());
        }
        Ok(Some(VerifiedInvocationAdaptation { row }))
    }
    pub(crate) fn method_invocation_adaptation(
        &self,
        path: &Path,
        context: &OriginalExecutableContext,
        site: &OriginalCallSiteId,
    ) -> Result<Option<VerifiedInvocationAdaptation<'_>>, String> {
        let Some(selected) = self.method_selection(path, context, site)? else {
            return Ok(None);
        };
        self.selected_invocation_adaptation(path, selected, "METHOD")
    }
    pub(crate) fn constructor_invocation_adaptation(
        &self,
        path: &Path,
        context: &OriginalExecutableContext,
        site: Span,
    ) -> Result<Option<VerifiedInvocationAdaptation<'_>>, String> {
        let Some(selected) = self.constructor_new_selection_in_context(path, context, site)? else {
            return Ok(None);
        };
        self.selected_invocation_adaptation(path, selected, "NEW")
    }
}
#[cfg(test)]
#[path = "../original_executable_adaptation_tests.rs"]
mod tests;

#[cfg(test)]
mod parameterized_argument_contracts {
    use super::*;

    #[test]
    fn genuine_captured_class_and_null_transport_keep_parameterized_refusals() {
        let root = std::env::temp_dir().join(format!(
            "owned-parameterized-arguments-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&root).unwrap();
        let source = root.join("CapturePass.java");
        let text = r#"import java.util.List;
import java.util.Collection;
class CapturePass {
 Class<?> stored;
 static Class<?> pass(Class<?> value){return value;}
 void put(Class<?> value){stored=pass(value);}
 Class<?> nil(){return pass(null);}
 static void strings(List<String> value){}
 static void collection(Collection<String> value){}
 static void unchecked(List raw){strings(raw);}
 static void differentErasure(List<String> typed){collection(typed);}
}"#;
        std::fs::write(&source, text).unwrap();
        let environment = VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest {
            jdk_home: std::env::var_os("JAVA_HOME")
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from("/usr/lib/jvm/java-19-openjdk-amd64")),
            source_files: vec![source.clone()],
            encoding: OriginalEncoding::Utf8,
            workspace: root.join("analysis"),
        })
        .unwrap();
        let parsed = crate::parser::parse_java_source(text);
        assert!(!parsed.diagnostics.has_errors());
        let selected = |method: &str, call: &str| {
            let sites = parsed.original_syntax.call_sites().iter().filter(|site|
                site.original_name() == call && matches!(site.executable_context(), OriginalExecutableContext::NamedCallable(id) if id.original_name() == method)
            ).collect::<Vec<_>>();
            let [site] = sites.as_slice() else {
                panic!("missing unique {method}::{call}")
            };
            environment
                .method_invocation_adaptation(&source, site.executable_context(), site)
                .unwrap()
                .unwrap_or_else(|| panic!("missing genuine invocation receipt {method}::{call}"))
        };
        for (method, expected, source_descriptor) in [
            (
                "put",
                ArgumentConversionKind::ReferenceWiden,
                "Ljava/lang/Class;",
            ),
            ("nil", ArgumentConversionKind::NullReference, "NULL"),
        ] {
            let receipt = selected(method, "pass");
            assert_eq!(receipt.arity(), InvocationArity::Fixed);
            assert!(receipt.frontier().is_none());
            let [conversion] = receipt.conversions() else {
                panic!("one actual argument")
            };
            assert_eq!(conversion.kind(), expected);
            assert_eq!(conversion.source_descriptor(), source_descriptor);
            assert_eq!(conversion.target_descriptor(), "Ljava/lang/Class;");
            assert!(
                conversion.bridge().is_none(),
                "header transport grants no boxing/unboxing/result cast"
            );
        }
        for (method, call) in [("unchecked", "strings"), ("differentErasure", "collection")] {
            let receipt = selected(method, call);
            assert_eq!(receipt.arity(), InvocationArity::Unsupported);
            assert_eq!(
                receipt.frontier(),
                Some("unsupported invocation conversion at argument 0")
            );
            assert!(receipt.conversions().is_empty());
        }
        environment.validate_unchanged().unwrap();
        std::fs::remove_dir_all(root).unwrap();
    }
}

#[cfg(test)]
#[path = "../original_generic_invocation_tests.rs"]
mod generic_invocation_contracts;

#[cfg(test)]
#[path = "../original_reifiable_reference_view_tests.rs"]
mod reifiable_reference_view_contracts;
