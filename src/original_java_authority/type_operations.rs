//! Sealed pre-GENERATE original explicit operator typing. It does not certify a
//! current body or grant an enclosing conversion or helper implementation.
use super::*;
use crate::diagnostics::Span;
use executable_selection::{path, span};
use std::collections::BTreeSet;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TypeOperationCompletion {
    ReferenceCast,
    InstanceOf,
    ObjectIdentity,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct OwnedTypeOperation {
    source: PathBuf,
    context: Option<OriginalExecutableContext>,
    site: Option<OriginalTypeOperationSiteId>,
    kind: TypeOperationKind,
    target: Option<OriginalJavaTypeSelection>,
    target_descriptor: String,
    operand_kind: String,
    operand_descriptor: String,
    operand_graph: Option<OriginalJavaTypeSelection>,
    reference: Option<ReferenceTypeTarget>,
    completion: Option<TypeOperationCompletion>,
    frontier: String,
    binder: Option<OriginalDeclarationId>,
}
#[derive(Clone, Copy, Debug)]
pub(crate) struct VerifiedTypeOperation<'a> {
    row: &'a OwnedTypeOperation,
}
impl VerifiedTypeOperation<'_> {
    pub(crate) fn completion(&self) -> TypeOperationCompletion {
        self.row.completion.unwrap()
    }
    pub(crate) fn kind(&self) -> TypeOperationKind {
        self.row.kind
    }
    pub(crate) fn original_site(&self) -> &OriginalTypeOperationSiteId {
        self.row.site.as_ref().unwrap()
    }
    pub(crate) fn context(&self) -> &OriginalExecutableContext {
        self.row.context.as_ref().unwrap()
    }
    pub(crate) fn target_graph(&self) -> &OriginalJavaTypeSelection {
        self.row.target.as_ref().unwrap()
    }
    pub(crate) fn target_erasure_descriptor(&self) -> &str {
        &self.row.target_descriptor
    }
    pub(crate) fn operand_kind(&self) -> &str {
        &self.row.operand_kind
    }
    pub(crate) fn operand_descriptor(&self) -> &str {
        &self.row.operand_descriptor
    }
    pub(crate) fn reference_target(&self) -> Option<&ReferenceTypeTarget> {
        self.row.reference.as_ref()
    }
}
fn object(graph: &OriginalJavaTypeSelection) -> bool {
    matches!(graph,OriginalJavaTypeSelection::Declared{binary_name,module,origin:OriginalSelectedTypeOrigin::Class,enclosing:None,arguments}
        if binary_name=="java.lang.Object"&&module=="java.base"&&arguments.is_empty())
}
fn target_matches(graph: &OriginalJavaTypeSelection, target: &ReferenceTypeTarget) -> bool {
    let mut graph = graph;
    let mut depth = 0;
    while let OriginalJavaTypeSelection::Array(inner) = graph {
        depth += 1;
        graph = inner;
    }
    if depth != target.array_depth() {
        return false;
    }
    match graph {
        OriginalJavaTypeSelection::Declared {
            binary_name,
            module,
            origin,
            ..
        } => {
            binary_name == target.component_binary()
                && module == target.component_module()
                && match origin {
                    OriginalSelectedTypeOrigin::Class => {
                        target.origin() == "CLASS" && target.source_declaration().is_none()
                    }
                    OriginalSelectedTypeOrigin::Source => {
                        target.origin() == "SOURCE" && target.source_declaration().is_some()
                    }
                }
        }
        OriginalJavaTypeSelection::Primitive(_) => depth > 0 && target.origin() == "PRIMITIVE",
        _ => false,
    }
}
fn binder_parameters<'a>(
    types: &'a [crate::java_ir::TypeDecl],
    id: &OriginalDeclarationId,
) -> Option<&'a [String]> {
    use crate::java_ir::Member;
    fn visit<'a>(
        ty: &'a crate::java_ir::TypeDecl,
        id: &OriginalDeclarationId,
        out: &mut Vec<&'a [String]>,
    ) {
        if id.matches_declaration_span(ty.span) {
            out.push(&ty.type_params);
        }
        for member in &ty.members {
            match member {
                Member::Method(m)
                    if id.kind == "method_declaration" && id.matches_declaration_span(m.span) =>
                {
                    out.push(&m.type_params)
                }
                Member::Constructor(c)
                    if id.kind == "constructor_declaration"
                        && id.matches_declaration_span(c.span) =>
                {
                    out.push(&c.type_params)
                }
                Member::Type(t) => visit(t, id, out),
                _ => {}
            }
        }
    }
    let mut out = vec![];
    for ty in types {
        visit(ty, id, &mut out);
    }
    match out.as_slice() {
        [one] => Some(*one),
        _ => None,
    }
}
fn parse_row(
    f: &[String],
    sources: &BTreeMap<PathBuf, String>,
    parsed: &mut BTreeMap<PathBuf, crate::parser::ParsedProgram>,
) -> Result<OwnedTypeOperation, String> {
    if f.len() != 43 || f[39] != "PUBLIC_JAVAC_EXPLICIT_TYPE_OPERATION_V1" {
        return Err("invalid explicit type-operation schema/proof".into());
    }
    let kind = match f[10].as_str() {
        "CAST" => TypeOperationKind::Cast,
        "INSTANCEOF" => TypeOperationKind::InstanceOf,
        _ => return Err("invalid type-operation kind".into()),
    };
    let source = path(&f[0], sources)?;
    let text = &sources[&source];
    let cs = span(text, f, 2)?;
    let os = span(text, f, 6)?;
    let whole = span(text, f, 11)?;
    let operand = span(text, f, 14)?;
    let written = span(text, f, 17)?;
    if os.start() > cs.start()
        || cs.end() > os.end()
        || cs.start() > whole.start()
        || whole.end() > cs.end()
        || whole.start() > operand.start()
        || operand.end() > whole.end()
        || whole.start() > written.start()
        || written.end() > whole.end()
        || (kind == TypeOperationKind::Cast && written.end() > operand.start())
        || (kind == TypeOperationKind::InstanceOf && operand.end() > written.start())
    {
        return Err("explicit type-operation outside original context/operand/type".into());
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
        .type_operation_sites
        .iter()
        .filter(|site| {
            Some(site.executable_context()) == context.as_ref()
                && site.kind() == kind
                && site.whole_span() == whole
                && site.operand_span() == operand
                && site.written_type_span() == written
        });
    let site = sites.next().cloned();
    if sites.next().is_some() {
        return Err("ambiguous explicit type-operation syntax".into());
    }
    let target = decode_original_type_selection(&f[21]);
    let operand_graph = decode_original_type_selection(&f[24]);
    let completion = match f[37].as_str() {
        "REFERENCE_CAST" => Some(TypeOperationCompletion::ReferenceCast),
        "INSTANCEOF" => Some(TypeOperationCompletion::InstanceOf),
        "OBJECT_IDENTITY" => Some(TypeOperationCompletion::ObjectIdentity),
        "UNSUPPORTED" => None,
        _ => return Err("invalid explicit type-operation completion".into()),
    };
    if completion.is_some() != f[38].is_empty() {
        return Err("type-operation frontier/completion mismatch".into());
    }
    // Unsupported local/anonymous caller metadata has no represented body
    // context. Positive rows must still join a genuine named original scope.
    if completion.is_some() && context.is_none() {
        return Err("positive operator lacks a represented original caller".into());
    }
    let pattern = match f[40].as_str() {
        "true" => true,
        "false" => false,
        _ => return Err("invalid type-operation pattern flag".into()),
    };
    let reference = if f[28].is_empty() {
        None
    } else {
        Some(result_use::parse_target(&f[28], sources, parsed)?)
    };
    // Reborrow after the target parser may populate its immutable SOURCE cache.
    let unit = &parsed[&source];
    let mut binder = None;
    if !f[29].is_empty() {
        let bs = span(text, f, 30)?;
        if bs.start() > cs.start() || bs.end() < cs.end() {
            return Err("type-operation binder is not lexical".into());
        }
        let id = match f[29].as_str() {
            "CLASS" => unit.original_syntax.named_type_declaration_at(bs),
            "METHOD" => unit
                .original_syntax
                .named_declaration_at(bs, "method_declaration"),
            "CONSTRUCTOR" => unit
                .original_syntax
                .named_declaration_at(bs, "constructor_declaration"),
            _ => return Err("invalid explicit target binder owner kind".into()),
        }
        .cloned()
        .ok_or("missing original target binder owner")?;
        let ordinal = f[34]
            .parse::<usize>()
            .map_err(|_| "invalid target binder ordinal")?;
        let params = binder_parameters(&unit.program.types, &id)
            .ok_or("missing original target binder parameters")?;
        if f[41].is_empty() || params.get(ordinal) != Some(&f[33]) {
            return Err("explicit target binder ordinal/name mismatch".into());
        }
        if !matches!(&target,Some(OriginalJavaTypeSelection::TypeVariable{identity})if identity==&format!("{}:{}",f[41],f[33]))
            || f[27] != "TYPE_PARAMETER"
            || f[26] != format!("{}#TYPE_PARAMETER:{}", f[41], f[33])
        {
            return Err("explicit target graph/binder identity mismatch".into());
        }
        binder = Some(id);
    } else if f[30..37].iter().any(|value| !value.is_empty()) || !f[41].is_empty() {
        return Err("partial explicit target binder metadata".into());
    }
    if let Some(completed) = completion {
        if context.is_some() && site.is_none() {
            return Err("positive operator lacks exact original syntax site".into());
        }
        let graph = target
            .as_ref()
            .ok_or("positive operator lacks target graph")?;
        if !matches!(f[23].as_str(), "DECLARED" | "ARRAY" | "TYPEVAR" | "NULL") || pattern {
            return Err("primitive operand or pattern cannot receive reference operation".into());
        }
        if f[23] == "NULL" {
            if f[25] != "NULL" {
                return Err("null operand descriptor mismatch".into());
            }
        } else if !executable_selection::descriptor(&f[25], false, false)
            || !matches!(f[25].as_bytes().first(), Some(b'L' | b'['))
        {
            return Err("reference operand erasure mismatch".into());
        }
        if f[23] != "NULL" {
            let actual = operand_graph
                .as_ref()
                .ok_or("missing positive operand graph")?;
            let shape = matches!(
                (f[23].as_str(), actual),
                ("DECLARED", OriginalJavaTypeSelection::Declared { .. })
                    | ("ARRAY", OriginalJavaTypeSelection::Array(_))
                    | ("TYPEVAR", OriginalJavaTypeSelection::TypeVariable { .. })
            );
            if !shape || executable_types::graph_descriptor(actual).is_some_and(|d| d != f[25]) {
                return Err("operand graph/erasure/kind mismatch".into());
            }
        }
        match completed {
            TypeOperationCompletion::ObjectIdentity => {
                if kind != TypeOperationKind::Cast
                    || f[22] != "Ljava/lang/Object;"
                    || reference.is_some()
                {
                    return Err("invalid Object identity operation".into());
                }
                let valid = if matches!(graph, OriginalJavaTypeSelection::TypeVariable { .. }) {
                    let bounds = f[35]
                        .lines()
                        .map(decode_original_type_selection)
                        .collect::<Option<Vec<_>>>();
                    binder.is_some()
                        && f[20] == "TYPEVAR"
                        && f[42] == "SINGLE_JAVA_BASE_OBJECT_BOUND_V1"
                        && f[36] == "Ljava/lang/Object;"
                        && matches!(bounds.as_deref(),Some([bound])if object(bound))
                } else {
                    binder.is_none()
                        && object(graph)
                        && f[20] == "DECLARED"
                        && f[42] == "JAVA_BASE_OBJECT_TARGET_V1"
                };
                if !valid {
                    return Err("unproved genuine Object identity cast".into());
                }
            }
            TypeOperationCompletion::ReferenceCast | TypeOperationCompletion::InstanceOf => {
                if (completed == TypeOperationCompletion::ReferenceCast)
                    != (kind == TypeOperationKind::Cast)
                    || !matches!(f[20].as_str(), "DECLARED" | "ARRAY")
                    || binder.is_some()
                    || !f[42].is_empty()
                    || executable_types::graph_descriptor(graph).as_deref() != Some(f[22].as_str())
                    || reference.as_ref().map(|target| target.descriptor()) != Some(f[22].as_str())
                    || !reference
                        .as_ref()
                        .is_some_and(|target| target_matches(graph, target))
                {
                    return Err("explicit reference target/graph/operation mismatch".into());
                }
            }
        }
    }
    Ok(OwnedTypeOperation {
        source,
        context,
        site,
        kind,
        target,
        target_descriptor: f[22].clone(),
        operand_kind: f[23].clone(),
        operand_descriptor: f[25].clone(),
        operand_graph,
        reference,
        completion,
        frontier: f[38].clone(),
        binder,
    })
}
pub(super) fn parse_epoch(
    tail: &str,
    sources: &BTreeMap<PathBuf, String>,
    parsed: &mut BTreeMap<PathBuf, crate::parser::ParsedProgram>,
) -> Result<(String, Vec<OwnedTypeOperation>), String> {
    let mut rest = String::new();
    let mut rows = vec![];
    let mut seen = BTreeSet::new();
    let mut summary = false;
    let mut result_summary = false;
    for line in tail.split_inclusive('\n') {
        let mut cols = line.trim_end_matches('\n').split('\t');
        let kind = cols.next().unwrap_or("");
        if kind.starts_with("TYPE_OPERATION") || kind.starts_with("EXECUTABLE_TYPE_OPERATION") {
            if result_summary {
                return Err("type operations after final generation summary".into());
            }
            let f = cols.map(decode64).collect::<Result<Vec<_>, _>>()?;
            match kind {
                "EXECUTABLE_TYPE_OPERATION_V1" => {
                    if summary {
                        return Err("type operation after its epoch summary".into());
                    }
                    let row = parse_row(&f, sources, parsed)?;
                    let key = (
                        row.source.clone(),
                        f[11].clone(),
                        f[12].clone(),
                        f[10].clone(),
                    );
                    if !seen.insert(key) {
                        return Err("duplicate explicit type-operation row".into());
                    }
                    rows.push(row);
                }
                "TYPE_OPERATION_EPOCH_V1" => {
                    if summary
                        || f.len() != 3
                        || f[0].parse::<usize>().ok() != Some(rows.len())
                        || f[1] != "0"
                        || f[2] != "PUBLIC_JAVAC_EXPLICIT_TYPE_OPERATION_V1"
                    {
                        return Err("invalid/incomplete explicit type-operation epoch".into());
                    }
                    summary = true;
                }
                _ => return Err("unknown explicit type-operation epoch record".into()),
            }
        } else {
            if kind == "RESULT_USE_EPOCH_V1" {
                result_summary = true;
            }
            rest.push_str(line);
        }
    }
    if !summary || !result_summary {
        return Err("missing explicit operation/final generation epoch".into());
    }
    Ok((rest, rows))
}
impl VerifiedOriginalEnvironment {
    pub(crate) fn has_type_operation_epoch(&self) -> bool {
        self.type_operations.is_some()
    }
    pub(crate) fn type_operation_inventory(
        &self,
    ) -> Result<Vec<VerifiedTypeOperation<'_>>, String> {
        Ok(self
            .type_operations
            .iter()
            .flatten()
            .filter(|row| {
                row.completion.is_some()
                    && row.target.is_some()
                    && row.site.is_some()
                    && row.context.is_some()
            })
            .map(|row| VerifiedTypeOperation { row })
            .collect())
    }
    pub(crate) fn type_operation_selection(
        &self,
        path_: &Path,
        context: &OriginalExecutableContext,
        site: &OriginalTypeOperationSiteId,
    ) -> Result<Option<VerifiedTypeOperation<'_>>, String> {
        self.validate_unchanged()?;
        let source = path_.canonicalize().map_err(|e| e.to_string())?;
        let Some(text) = self.sources.get(&source) else {
            return Ok(None);
        };
        let parsed = crate::parser::parse_java_source(text);
        self.type_operation_selection_snapshot(&source, context, site, &parsed)
    }
    pub(super) fn type_operation_selection_snapshot(
        &self,
        source: &Path,
        context: &OriginalExecutableContext,
        site: &OriginalTypeOperationSiteId,
        parsed: &crate::parser::ParsedProgram,
    ) -> Result<Option<VerifiedTypeOperation<'_>>, String> {
        let Some(text) = self.sources.get(source) else {
            return Ok(None);
        };
        if text.as_str() != site.original_source()
            || text.as_str() != context.original_source()
            || site.executable_context() != context
            || !parsed.original_syntax.valid_syntax
            || parsed.original_syntax.unit.as_ref() != text.as_str()
            || parsed
                .original_syntax
                .type_operation_sites
                .iter()
                .filter(|candidate| *candidate == site)
                .count()
                != 1
        {
            return Ok(None);
        }
        let mut rows = self.type_operations.iter().flatten().filter(|row| {
            row.source.as_path() == source
                && row.context.as_ref() == Some(context)
                && row.site.as_ref() == Some(site)
        });
        let Some(row) = rows.next() else {
            return Ok(None);
        };
        if rows.next().is_some() {
            return Err("ambiguous explicit type-operation selection".into());
        }
        if row.completion.is_none() {
            return Err(format!(
                "unsupported original type operation: {}",
                row.frontier
            ));
        }
        Ok(Some(VerifiedTypeOperation { row }))
    }
}
#[cfg(test)]
#[path = "../original_type_operation_tests.rs"]
mod tests;
