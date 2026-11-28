//! CLASS_LITERAL observations in exact original executable contexts.
//! No expression rewrite, class initialization or execution capability is minted.
use super::*;
use crate::{
    diagnostics::Span,
    java_ir::{Expr, FieldDecl, Member, TypeDecl},
};
use executable_selection::{descriptor, path, span};
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct OwnedExecutableType {
    source: PathBuf,
    context: Option<OriginalExecutableContext>,
    site: Option<OriginalExecutableTypeSiteId>,
    anchor: Span,
    written: Span,
    selected: OriginalJavaTypeSelection,
    descriptor: String,
    declaration: String,
    binder_kind: String,
}
#[derive(Clone, Copy, Debug)]
pub(crate) struct VerifiedExecutableTypeSelection<'a> {
    row: &'a OwnedExecutableType,
}
impl VerifiedExecutableTypeSelection<'_> {
    pub(crate) fn original_site(&self) -> &OriginalExecutableTypeSiteId {
        self.row.site.as_ref().unwrap()
    }
    pub(crate) fn selected(&self) -> &OriginalJavaTypeSelection {
        &self.row.selected
    }
    pub(crate) fn erasure_descriptor(&self) -> &str {
        &self.row.descriptor
    }
    pub(crate) fn java_declaration(&self) -> &str {
        &self.row.declaration
    }
    pub(crate) fn binder_kind(&self) -> &str {
        &self.row.binder_kind
    }
}

impl OriginalTypeSelectionUnit<'_> {
    /// Capture only TYPE observations from this validated raw unit. A missing
    /// observation remains an explicit decline; it is never a name-resolution
    /// fallback or permission to execute the selected class.
    fn class_literal_identity_rows(
        &self,
        queries: &PlanningQueries<'_>,
    ) -> Result<Vec<(OriginalExecutableTypeSiteId, Option<(OriginalJavaTypeSelection, String)>)>, String> {
        self.environment.ok_or("original class literal unit has no owned TYPE environment")?;
        let parsed = crate::parser::parse_java_source(&self.snapshot.source);
        if parsed.diagnostics.has_errors() {
            return Err("original class literal unit no longer parses".into());
        }
        parsed.original_syntax.executable_type_sites().iter().map(|site| {
            let row = queries.class_literal_selection(
                &self.snapshot.path, site.executable_context(), site,
            )?;
            Ok((site.clone(), row.map(|row| (row.selected().clone(), row.erasure_descriptor().to_owned()))))
        }).collect()
    }
}
impl OriginalTypeSelectionCensus<'_> {
    /// One bookended planning scope for the complete validated census, rather
    /// than rebuilding the original compilation snapshot for every unit/site.
    pub(crate) fn class_literal_identity_rows(
        &self,
    ) -> Result<Vec<(OriginalExecutableTypeSiteId, Option<(OriginalJavaTypeSelection, String)>)>, String> {
        self.context.environment.with_planning_queries(|queries| {
            let mut rows = Vec::new();
            for index in 0..self.association.len() {
                let unit = self.unit(index).ok_or("class literal TYPE unit omitted from raw census")?;
                rows.extend(unit.class_literal_identity_rows(queries)?);
            }
            Ok(rows)
        })
    }
}
pub(super) fn original_owner(
    unit: &crate::parser::ParsedProgram,
    s: Span,
    binary: &str,
) -> Result<Option<OriginalDeclarationId>, String> {
    fn visit<'a>(t: &'a TypeDecl, s: Span, out: &mut Vec<&'a TypeDecl>) {
        if t.span == s {
            out.push(t);
        }
        for m in &t.members {
            if let Member::Type(t) = m {
                visit(t, s, out);
            }
        }
    }
    let mut out = Vec::new();
    for t in &unit.program.types {
        visit(t, s, &mut out);
    }
    let [owner] = out.as_slice() else {
        return Ok(None);
    };
    if owner.source_names.as_ref().map(|n| n.binary.as_str()) != Some(binary) {
        return Err("executable TYPE owner binary mismatch".into());
    }
    Ok(unit.original_syntax.named_type_declaration_at(s).cloned())
}
// All legal class-literal types have a concrete erasure. No TYPEVAR bound is
// guessed; genuine binary names already include nested-class '$' separators.
pub(crate) fn graph_descriptor(graph: &OriginalJavaTypeSelection) -> Option<String> {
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
        OriginalJavaTypeSelection::Void => "V".into(),
        _ => return None,
    })
}
pub(super) fn parse_observation(
    f: &[String],
    sources: &BTreeMap<PathBuf, String>,
    parsed: &mut BTreeMap<PathBuf, crate::parser::ParsedProgram>,
) -> Result<OwnedExecutableType, String> {
    if f.len() != 22 || f[10] != "CLASS_LITERAL" || f[20] != "WRITTEN" {
        return Err("invalid executable TYPE schema/role/provenance".into());
    }
    let source = path(&f[0], sources)?;
    let text = &sources[&source];
    let cs = span(text, f, 2)?;
    let os = span(text, f, 6)?;
    let anchor = span(text, f, 11)?;
    let written = span(text, f, 14)?;
    if os.start() > cs.start()
        || cs.end() > os.end()
        || cs.start() > anchor.start()
        || anchor.end() > cs.end()
        || anchor.start() > written.start()
        || written.end() > anchor.end()
    {
        return Err("executable TYPE outside original context/anchor".into());
    }
    let selected =
        decode_original_type_selection(&f[17]).ok_or("invalid executable selected TYPE graph")?;
    if !descriptor(&f[21], false, true)
        || graph_descriptor(&selected).as_deref() != Some(f[21].as_str())
    {
        return Err("executable TYPE graph/descriptor mismatch".into());
    }
    parsed
        .entry(source.clone())
        .or_insert_with(|| crate::parser::parse_java_source(text));
    let unit = &parsed[&source];
    let owner = original_owner(unit, os, &f[9])?;
    if !matches!(
        f[1].as_str(),
        "METHOD"
            | "CONSTRUCTOR"
            | "FIELD_INITIALIZER"
            | "INSTANCE_INITIALIZER"
            | "STATIC_INITIALIZER"
    ) {
        return Err("invalid executable TYPE context kind".into());
    }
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
    let mut sites = unit
        .original_syntax
        .executable_type_sites
        .iter()
        .filter(|s| {
            Some(s.executable_context()) == context.as_ref()
                && s.anchor_span() == anchor
                && s.written_type_span() == written
        });
    let site = sites.next().filter(|_| sites.next().is_none()).cloned();
    // Unsupported local/anonymous owners do not invalidate the complete owned
    // analysis, but a known context cannot borrow another syntax role/site.
    if context.is_some() && site.is_none() {
        return Err("executable TYPE is not exact original class-literal syntax".into());
    }
    Ok(OwnedExecutableType {
        source,
        context,
        site,
        anchor,
        written,
        selected,
        descriptor: f[21].clone(),
        declaration: f[18].clone(),
        binder_kind: f[19].clone(),
    })
}
fn original_field<'a>(types: &'a [TypeDecl], id: &OriginalDeclarationId) -> Option<&'a FieldDecl> {
    fn visit<'a>(ty: &'a TypeDecl, id: &OriginalDeclarationId, out: &mut Vec<&'a FieldDecl>) {
        for m in &ty.members {
            match m {
                Member::Field(f)
                    if f.original_type_use
                        .as_ref()
                        .is_some_and(|u| &u.declaration == id) =>
                {
                    out.push(f)
                }
                Member::Type(t) => visit(t, id, out),
                _ => {}
            }
        }
    }
    let mut out = Vec::new();
    for ty in types {
        visit(ty, id, &mut out);
    }
    let [field] = out.as_slice() else {
        return None;
    };
    Some(field)
}
impl VerifiedOriginalEnvironment {
    /// Select only the genuine original literal site. Current/prepared expression
    /// correspondence is separately required by the consuming body certificate.
    pub(crate) fn class_literal_selection(
        &self,
        path_: &Path,
        context: &OriginalExecutableContext,
        site: &OriginalExecutableTypeSiteId,
    ) -> Result<Option<VerifiedExecutableTypeSelection<'_>>, String> {
        self.validate_unchanged()?;
        let source = path_.canonicalize().map_err(|e| e.to_string())?;
        let Some(text) = self.sources.get(&source).filter(|text| {
            text.as_str() == context.original_source() && text.as_str() == site.original_source()
        }) else {
            return Ok(None);
        };
        let parsed = crate::parser::parse_java_source(text);
        self.class_literal_selection_snapshot(&source, context, site, &parsed)
    }
    pub(super) fn class_literal_selection_snapshot(
        &self,
        source: &Path,
        context: &OriginalExecutableContext,
        site: &OriginalExecutableTypeSiteId,
        parsed: &crate::parser::ParsedProgram,
    ) -> Result<Option<VerifiedExecutableTypeSelection<'_>>, String> {
        let Some(text) = self.sources.get(source) else {
            return Ok(None);
        };
        if text.as_str() != context.original_source()
            || text.as_str() != site.original_source()
            || site.executable_context() != context
            || !parsed.original_syntax.valid_syntax
            || parsed.original_syntax.unit.as_ref() != text.as_str()
            || parsed
                .original_syntax
                .executable_type_sites
                .iter()
                .filter(|candidate| *candidate == site)
                .count()
                != 1
        {
            return Ok(None);
        }
        let mut rows = self.executable_type_rows.iter().filter(|row| {
            row.source.as_path() == source
                && row.context.as_ref() == Some(context)
                && row.site.as_ref() == Some(site)
                && row.anchor == site.anchor_span()
                && row.written == site.written_type_span()
        });
        let Some(row) = rows.next() else {
            return Ok(None);
        };
        if rows.next().is_some() {
            return Err("ambiguous original class literal site".into());
        }
        Ok(Some(VerifiedExecutableTypeSelection { row }))
    }

    /// First bounded consumer: exact ORIGINAL field declaration and direct RHS
    /// class literal. Copied/transformed fields must prove their own producer
    /// correspondence; a sole matching observation never supplies that proof.
    pub(crate) fn field_rhs_class_literal_selection(
        &self,
        path_: &Path,
        context: &OriginalExecutableContext,
        current: &FieldDecl,
    ) -> Result<Option<VerifiedExecutableTypeSelection<'_>>, String> {
        self.validate_unchanged()?;
        let source = path_.canonicalize().map_err(|e| e.to_string())?;
        let Some(text) = self
            .sources
            .get(&source)
            .filter(|s| s.as_str() == context.original_source())
        else {
            return Ok(None);
        };
        if !matches!(context, OriginalExecutableContext::FieldInitializer { .. }) {
            return Ok(None);
        }
        let parsed = crate::parser::parse_java_source(text);
        self.field_rhs_class_literal_selection_snapshot(&source, context, current, &parsed)
    }
    pub(super) fn field_rhs_class_literal_selection_snapshot(
        &self,
        source: &Path,
        context: &OriginalExecutableContext,
        current: &FieldDecl,
        parsed: &crate::parser::ParsedProgram,
    ) -> Result<Option<VerifiedExecutableTypeSelection<'_>>, String> {
        let Some(_text) = self
            .sources
            .get(source)
            .filter(|s| s.as_str() == context.original_source())
        else {
            return Ok(None);
        };
        let OriginalExecutableContext::FieldInitializer { field, span } = context else {
            return Ok(None);
        };
        let Some(original) = original_field(&parsed.program.types, field) else {
            return Ok(None);
        };
        if original != current || !matches!(&current.initializer, Some(Expr::ClassLiteral(_, _))) {
            return Ok(None);
        }
        let mut rows = self.executable_type_rows.iter().filter(|row| {
            row.source.as_path() == source
                && row.context.as_ref() == Some(context)
                && row.anchor == *span
                && row.site.is_some()
        });
        let Some(row) = rows.next() else {
            return Ok(None);
        };
        if rows.next().is_some() {
            return Err("ambiguous original field RHS class literal".into());
        }
        let Some(Expr::ClassLiteral(ty, _)) = &current.initializer else {
            return Ok(None);
        };
        if !selected_type_matches_declared_shape(ty, &row.selected) {
            return Ok(None);
        }
        Ok(Some(VerifiedExecutableTypeSelection { row }))
    }
}
#[cfg(test)]
#[path = "../original_executable_type_tests.rs"]
mod tests;
