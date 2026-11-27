//! Genuine original catch selectors, distinct from current binding/storage plans.
use super::*;
use executable_selection::{descriptor, path, span};
use std::collections::BTreeSet;
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct OwnedCatchSelection {
    source: PathBuf,
    context: Option<OriginalExecutableContext>,
    site: Option<OriginalCatchSiteId>,
    parameter_name: String,
    parameter_type: Option<OriginalJavaTypeSelection>,
    parameter_descriptor: String,
    alternatives: Vec<ReferenceTypeTarget>,
    supported: bool,
    frontier: String,
}
#[derive(Clone, Copy, Debug)]
pub(crate) struct VerifiedCatchSelection<'a> {
    row: &'a OwnedCatchSelection,
}
impl VerifiedCatchSelection<'_> {
    pub(crate) fn original_site(&self) -> &OriginalCatchSiteId {
        self.row.site.as_ref().unwrap()
    }
    pub(crate) fn context(&self) -> &OriginalExecutableContext {
        self.row.context.as_ref().unwrap()
    }
    pub(crate) fn parameter_name(&self) -> &str {
        &self.row.parameter_name
    }
    pub(crate) fn parameter_type(&self) -> &OriginalJavaTypeSelection {
        self.row.parameter_type.as_ref().unwrap()
    }
    pub(crate) fn parameter_descriptor(&self) -> &str {
        &self.row.parameter_descriptor
    }
    pub(crate) fn alternatives(&self) -> &[ReferenceTypeTarget] {
        &self.row.alternatives
    }
    pub(crate) fn declaration_kind(&self) -> &str {
        "EXCEPTION_PARAMETER"
    }
}
fn parse_row(
    f: &[String],
    sources: &BTreeMap<PathBuf, String>,
    parsed: &mut BTreeMap<PathBuf, crate::parser::ParsedProgram>,
) -> Result<OwnedCatchSelection, String> {
    if f.len() != 30 || f[28] != "PUBLIC_JAVAC_CATCH_THROWABLE_V1" {
        return Err("invalid catch selection schema/proof".into());
    }
    let source = path(&f[0], sources)?;
    let text = &sources[&source];
    let cs = span(text, f, 2)?;
    let os = span(text, f, 6)?;
    let whole = span(text, f, 10)?;
    let parameter = span(text, f, 13)?;
    let body = span(text, f, 16)?;
    if !(os.start() <= cs.start()
        && cs.end() <= os.end()
        && cs.start() <= whole.start()
        && whole.end() <= cs.end()
        && whole.start() <= parameter.start()
        && parameter.end() <= body.start()
        && body.end() <= whole.end())
    {
        return Err("catch spans outside original context".into());
    }
    let unit = parsed
        .entry(source.clone())
        .or_insert_with(|| crate::parser::parse_java_source(text));
    let owner = executable_types::original_owner(unit, os, &f[9])?;
    let context = unit
        .original_syntax
        .executable_context_at(&f[1], cs, &f[5])
        .cloned()
        .filter(|context| {
            f[26] == "UNSUPPORTED"
                || owner.as_ref().is_some_and(|owner| match context {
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
    let mut sites = unit.original_syntax.catch_sites.iter().filter(|site| {
        Some(site.executable_context()) == context.as_ref()
            && site.whole_span() == whole
            && site.parameter_span() == parameter
            && site.body_span() == body
    });
    let site = sites.next().cloned();
    if sites.next().is_some() {
        return Err("ambiguous catch syntax".into());
    }
    let supported = match f[26].as_str() {
        "POSITIVE" => true,
        "UNSUPPORTED" => false,
        _ => return Err("unknown catch selection status".into()),
    };
    if supported != f[27].is_empty() {
        return Err("catch status/frontier mismatch".into());
    }
    if !matches!(f[25].as_str(), "true" | "false") {
        return Err("invalid catch Throwable proof".into());
    }
    let parameter_type = decode_original_type_selection(&f[21]);
    let mut alternatives = vec![];
    if supported {
        let site = site
            .as_ref()
            .ok_or("positive catch lacks exact original site/context")?;
        if f[20] != "EXCEPTION_PARAMETER"
            || f[19] != site.parameter_name()
            || f[19].is_empty()
            || f[25] != "true"
            || !descriptor(&f[22], false, false)
            || !f[22].starts_with('L')
        {
            return Err("invalid positive catch parameter/proof".into());
        }
        let Some(OriginalJavaTypeSelection::Declared { binary_name, .. }) = parameter_type.as_ref()
        else {
            return Err("catch parameter erasure not a declared reference".into());
        };
        if format!("L{};", binary_name.replace('.', "/")) != f[22] {
            return Err("catch parameter graph/descriptor mismatch".into());
        }
        let target_rows = f[23].lines().collect::<Vec<_>>();
        let written = f[24].lines().collect::<Vec<_>>();
        if target_rows.is_empty()
            || target_rows.len() != written.len()
            || written.len() != site.alternative_spans().len()
        {
            return Err("catch alternative census mismatch".into());
        }
        let mut seen = BTreeSet::new();
        for ((target, written), expected) in target_rows
            .into_iter()
            .zip(written)
            .zip(site.alternative_spans())
        {
            let fields = written
                .split('\t')
                .map(decode64)
                .collect::<Result<Vec<_>, _>>()?;
            if fields.len() != 3 || span(text, &fields, 0)? != *expected {
                return Err("catch alternative span mismatch".into());
            }
            let selected = result_use::parse_target(target, sources, parsed)?;
            if !selected.descriptor().starts_with('L')
                || !seen.insert(selected.descriptor().to_owned())
            {
                return Err("invalid/duplicate catch alternative".into());
            }
            alternatives.push(selected);
        }
    }
    Ok(OwnedCatchSelection {
        source,
        context,
        site,
        parameter_name: f[19].clone(),
        parameter_type,
        parameter_descriptor: f[22].clone(),
        alternatives,
        supported,
        frontier: f[27].clone(),
    })
}
pub(super) fn parse_epoch(
    tail: &str,
    sources: &BTreeMap<PathBuf, String>,
    parsed: &mut BTreeMap<PathBuf, crate::parser::ParsedProgram>,
) -> Result<(String, Vec<OwnedCatchSelection>), String> {
    let mut rest = String::new();
    let mut rows = vec![];
    let mut seen = BTreeSet::new();
    let mut summary = false;
    let mut final_summary = false;
    for line in tail.split_inclusive('\n') {
        let mut columns = line.trim_end_matches('\n').split('\t');
        let kind = columns.next().unwrap_or("");
        if kind.starts_with("CATCH_") {
            if final_summary {
                return Err("catch observations after final generation summary".into());
            }
            let f = columns.map(decode64).collect::<Result<Vec<_>, _>>()?;
            match kind {
                "CATCH_SELECTION_V1" => {
                    if summary {
                        return Err("catch row after catch epoch".into());
                    }
                    let row = parse_row(&f, sources, parsed)?;
                    if !seen.insert((row.source.clone(), f[10].clone(), f[11].clone())) {
                        return Err("duplicate catch selection".into());
                    }
                    rows.push(row);
                }
                "CATCH_EPOCH_V1" => {
                    if summary
                        || f.len() != 3
                        || f[0].parse::<usize>().ok() != Some(rows.len())
                        || f[1] != "0"
                        || f[2] != "PUBLIC_JAVAC_CATCH_EPOCH_V1"
                    {
                        return Err("invalid catch epoch".into());
                    }
                    summary = true;
                }
                _ => return Err("unknown catch epoch record".into()),
            }
        } else {
            if kind == "RESULT_USE_EPOCH_V1" {
                final_summary = true;
            }
            rest.push_str(line);
        }
    }
    if !summary || !final_summary {
        return Err("missing catch/final generation epoch".into());
    }
    for (path, text) in sources {
        let unit = parsed
            .entry(path.clone())
            .or_insert_with(|| crate::parser::parse_java_source(text));
        for site in &unit.original_syntax.catch_sites {
            if rows
                .iter()
                .filter(|row| row.source == *path && row.site.as_ref() == Some(site))
                .count()
                != 1
            {
                return Err("incomplete represented original catch census".into());
            }
        }
    }
    Ok((rest, rows))
}
impl VerifiedOriginalEnvironment {
    pub(crate) fn has_catch_epoch(&self) -> bool {
        self.catch_selections.is_some()
    }
    pub(crate) fn catch_selection(
        &self,
        path_: &Path,
        context: &OriginalExecutableContext,
        site: &OriginalCatchSiteId,
    ) -> Result<Option<VerifiedCatchSelection<'_>>, String> {
        self.validate_unchanged()?;
        let source = path_.canonicalize().map_err(|e| e.to_string())?;
        let Some(text) = self.sources.get(&source) else {
            return Ok(None);
        };
        let parsed = crate::parser::parse_java_source(text);
        self.catch_selection_snapshot(&source, context, site, &parsed)
    }
    pub(super) fn catch_selection_snapshot(
        &self,
        source: &Path,
        context: &OriginalExecutableContext,
        site: &OriginalCatchSiteId,
        parsed: &crate::parser::ParsedProgram,
    ) -> Result<Option<VerifiedCatchSelection<'_>>, String> {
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
                .catch_sites
                .iter()
                .filter(|s| *s == site)
                .count()
                != 1
        {
            return Ok(None);
        }
        let mut rows = self.catch_selections.iter().flatten().filter(|row| {
            row.source == source
                && row.context.as_ref() == Some(context)
                && row.site.as_ref() == Some(site)
        });
        let Some(row) = rows.next() else {
            return Ok(None);
        };
        if rows.next().is_some() {
            return Err("ambiguous owned catch selection".into());
        }
        if !row.supported {
            return Err(format!("original catch frontier: {}", row.frontier));
        }
        Ok(Some(VerifiedCatchSelection { row }))
    }
}
#[cfg(test)]
#[path = "../original_catch_selection_tests.rs"]
mod tests;
