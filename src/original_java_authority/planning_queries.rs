//! Snapshot queries for one structured callback-planning scope. This is not a
//! persistent freshness cache: accepted results cross both file bookends.
use super::*;
use crate::{diagnostics::Span, java_ir::FieldDecl, parser::ParsedProgram};

struct RawUnit {
    parsed: Arc<ParsedProgram>,
    bindings: Result<Vec<VerifiedTypeUse>, String>,
    declared_fields: Result<declared_field_types::DeclaredFields, String>,
    callable_bodies: Vec<callable_types::CallableBodySelection>,
    declared_callables: Result<declared_callable_types::DeclaredCallables, String>,
}

/// Only with_planning_queries constructs this immutable query view. Row
/// lifetimes are tied to its borrow, not to the longer-lived environment.
pub(crate) struct PlanningQueries<'env> {
    environment: &'env VerifiedOriginalEnvironment,
    raw: BTreeMap<PathBuf, RawUnit>,
}

impl VerifiedOriginalEnvironment {
    /// The callback cannot return a borrowed query/row. Owned output is only
    /// returned after the postcheck, including when the callback returns Err.
    /// Host panics propagate; they never publish a successful Java artifact.
    pub(crate) fn with_planning_queries<'env, T>(
        &'env self,
        run: impl for<'query> FnOnce(&'query PlanningQueries<'env>) -> Result<T, String>,
    ) -> Result<T, String> {
        self.validate_unchanged()?;
        let queries = PlanningQueries::capture(self);
        let outcome = run(&queries);
        let bookend = self.validate_unchanged();
        match (outcome, bookend) {
            (Ok(value), Ok(())) => Ok(value),
            (Err(error), Ok(())) => Err(error),
            (Ok(_), Err(stale)) => Err(format!("planning query postbookend: {stale}")),
            (Err(error), Err(stale)) => {
                Err(format!("{error}\nplanning query postbookend: {stale}"))
            }
        }
    }
}

impl<'env> PlanningQueries<'env> {
    fn capture(environment: &'env VerifiedOriginalEnvironment) -> Self {
        let raw = environment
            .sources
            .iter()
            .map(|(path, source)| {
                // EXACT existing validators' legacy parser policy. JVM-origin
                // parser products are a different policy and are not substituted.
                let parsed = Arc::new(crate::parser::parse_java_source(source));
                let bindings =
                    environment.bind_index_canonical_snapshot(path, &parsed.original_syntax);
                let declared_fields = environment.declared_field_types_snapshot(path, &parsed);
                let callable_bodies=callable_types::collect(environment,path,&parsed.original_syntax,&parsed.program);
                let declared_callables =
                    environment.declared_callable_types_snapshot(path, &parsed);
                (
                    path.clone(),
                    RawUnit {
                        parsed,
                        bindings,
                        declared_fields,
                        callable_bodies,
                        declared_callables,
                    },
                )
            })
            .collect();
        Self { environment, raw }
    }
    pub(crate) fn validate_environment(
        &self,
        environment: &VerifiedOriginalEnvironment,
    ) -> Result<(), String> {
        if !std::ptr::eq(self.environment, environment) {
            return Err("planning query belongs to another original environment".into());
        }
        Ok(())
    }
    /// Paths are the canonical immutable SOURCE keys already selected by the
    /// callback frame. No per-expression filesystem re-resolution occurs.
    fn unit(&self, path: &Path) -> Result<&RawUnit, String> {
        self.raw
            .get(path)
            .ok_or_else(|| "planning query requires an exact canonical owned source path".into())
    }
    pub(crate) fn raw_unit(&self, path: &Path) -> Result<Arc<ParsedProgram>, String> {
        Ok(Arc::clone(&self.unit(path)?.parsed))
    }
    pub(crate) fn catch_selection(
        &self,
        path: &Path,
        context: &OriginalExecutableContext,
        site: &OriginalCatchSiteId,
    ) -> Result<Option<VerifiedCatchSelection<'_>>, String> {
        let unit = self.unit(path)?;
        self.environment
            .catch_selection_snapshot(path, context, site, &unit.parsed)
    }
    pub(crate) fn functional_selection(
        &self,
        path: &Path,
        context: &OriginalExecutableContext,
        site: &OriginalFunctionalSiteId,
    ) -> Result<Option<VerifiedFunctionalSelection<'_>>, String> {
        let unit = self.unit(path)?;
        self.environment
            .functional_selection_snapshot(path, context, site, &unit.parsed)
    }
    /// Exact raw named callable declaration; no current body/use grant.
    fn declared_callable(
        &self,
        path: &Path,
        declaration: &OriginalDeclarationId,
    ) -> Result<Option<&declared_callable_types::DeclaredCallable>, String> {
        let unit = self.unit(path)?;
        let records = unit.declared_callables.as_ref().map_err(Clone::clone)?;
        let mut matches = records
            .iter()
            .filter(|record| &record.declaration == declaration);
        let selected = matches.next();
        if matches.next().is_some() {
            return Err("ambiguous original declared callable TYPE".into());
        }
        Ok(selected)
    }
    pub(crate) fn declared_callable_local_type(
        &self, path:&Path, declaration:&OriginalDeclarationId, span:Span, source_name:&str,
    ) -> Result<Option<OriginalJavaTypeSelection>,String> {
        let values=self.unit(path)?.callable_bodies.iter().filter_map(|body|
            body.local_type(declaration,span,source_name)).collect::<Vec<_>>();
        if values.len()>1 {return Err("ambiguous original local TYPE".into());}
        Ok(values.into_iter().next())
    }
    pub(crate) fn declared_callable_parameter(
        &self,
        path: &Path,
        declaration: &OriginalDeclarationId,
        index: usize,
    ) -> Result<Option<VerifiedDeclaredTypeSelection>, String> {
        Ok(self
            .declared_callable(path, declaration)?
            .and_then(|record| record.parameters.get(index))
            .and_then(Clone::clone))
    }
    pub(crate) fn declared_method_return(
        &self,
        path: &Path,
        declaration: &OriginalDeclarationId,
    ) -> Result<Option<VerifiedDeclaredTypeSelection>, String> {
        Ok(self
            .declared_callable(path, declaration)?
            .filter(|record| record.method)
            .and_then(|record| record.result.clone()))
    }
    pub(crate) fn declared_method_return_for_declaration(
        &self,
        declaration: &OriginalDeclarationId,
    ) -> Result<Option<VerifiedDeclaredTypeSelection>, String> {
        let mut records = Vec::new();
        for unit in self.raw.values() {
            // Exact source image is part of the sealed syntax identity, not a
            // binary-name/path guess. Other units' unsupported states are local.
            if unit.parsed.original_syntax.original_source_text()
                != declaration.original_source_arc().as_ref()
            {
                continue;
            }
            records.extend(
                unit.declared_callables
                    .as_ref()
                    .map_err(Clone::clone)?
                    .iter(),
            );
        }
        declared_callable_types::select_method_return(records, declaration)
    }
    /// Logical FIELD TYPE only. The current body/allocation consumer must join
    /// its own original declaration and controlled preparation independently.
    pub(crate) fn declared_field_type(
        &self,
        path: &Path,
        original: &FieldDecl,
    ) -> Result<Option<VerifiedDeclaredTypeSelection>, String> {
        let unit = self.unit(path)?;
        let fields = unit.declared_fields.as_ref().map_err(Clone::clone)?;
        let mut matches = fields.iter().filter(|(field, _)| field == original);
        let Some((_, selected)) = matches.next() else {
            return Ok(None);
        };
        if matches.next().is_some() {
            return Err("ambiguous original declared field TYPE".into());
        }
        Ok(selected.clone())
    }
    pub(crate) fn iteration_selection(
        &self,
        path: &Path,
        context: &OriginalExecutableContext,
        site: &OriginalEnhancedForSiteId,
    ) -> Result<Option<VerifiedIteration<'_>>, String> {
        let unit = self.unit(path)?;
        self.environment
            .iteration_selection_snapshot(path, context, site, &unit.parsed)
    }
    pub(crate) fn bind_index(
        &self,
        path: &Path,
        index: &OriginalSyntaxIndex,
    ) -> Result<Vec<VerifiedTypeUse>, String> {
        let unit = self.unit(path)?;
        if index != &unit.parsed.original_syntax {
            return Err(
                "planning query original syntax/policy differs from its cached unit".into(),
            );
        }
        unit.bindings.clone()
    }
    pub(crate) fn method_selection_and_adaptation(
        &self,
        path: &Path,
        context: &OriginalExecutableContext,
        site: &OriginalCallSiteId,
    ) -> Result<
        Option<(
            VerifiedExecutableSelection<'_>,
            Option<VerifiedInvocationAdaptation<'_>>,
        )>,
        String,
    > {
        self.unit(path)?;
        let Some(selected) = self
            .environment
            .method_selection_snapshot(path, context, site)?
        else {
            return Ok(None);
        };
        let adaptation = self
            .environment
            .selected_invocation_adaptation_snapshot(path, selected, "METHOD")?;
        Ok(Some((selected, adaptation)))
    }
    pub(crate) fn constructor_chain_argument(
        &self,
        path: &Path,
        caller: &OriginalDeclarationId,
        kind: ConstructorEdgeKind,
        index: usize,
    ) -> Result<Option<VerifiedConstructorArgumentAdaptation<'_>>, String> {
        self.unit(path)?;
        self.environment
            .constructor_chain_argument_snapshot(path, caller, kind, index)
    }
    pub(crate) fn result_use_for_selected(
        &self,
        path: &Path,
        context: &OriginalExecutableContext,
        site: &OriginalCallSiteId,
        selected: VerifiedExecutableSelection<'_>,
    ) -> Result<Option<VerifiedResultUse<'_>>, String> {
        self.unit(path)?;
        self.environment
            .result_use_for_selected_snapshot(path, context, site, selected)
    }
    pub(crate) fn constructor_new_selection_and_adaptation_in_context(
        &self,
        path: &Path,
        context: &OriginalExecutableContext,
        site: Span,
    ) -> Result<
        Option<(
            VerifiedExecutableSelection<'_>,
            Option<VerifiedInvocationAdaptation<'_>>,
        )>,
        String,
    > {
        self.unit(path)?;
        let Some(selected) = self
            .environment
            .executable_selection_snapshot(path, context, site, "NEW")?
        else {
            return Ok(None);
        };
        let adaptation = self
            .environment
            .selected_invocation_adaptation_snapshot(path, selected, "NEW")?;
        Ok(Some((selected, adaptation)))
    }
    pub(crate) fn field_selection(
        &self,
        path: &Path,
        context: &OriginalExecutableContext,
        site: &OriginalFieldSiteId,
    ) -> Result<Option<VerifiedFieldSelection<'_>>, String> {
        let unit = self.unit(path)?;
        self.environment
            .field_selection_snapshot(path, context, site, &unit.parsed)
    }
    pub(crate) fn conditional_selection(
        &self,
        path: &Path,
        context: &OriginalExecutableContext,
        site: &OriginalConditionalSiteId,
    ) -> Result<Option<VerifiedConditionalSelection<'_>>, String> {
        self.unit(path)?;
        self.environment
            .conditional_selection_snapshot(path, context, site)
    }
    pub(crate) fn type_operation_selection(
        &self,
        path: &Path,
        context: &OriginalExecutableContext,
        site: &OriginalTypeOperationSiteId,
    ) -> Result<Option<VerifiedTypeOperation<'_>>, String> {
        let unit = self.unit(path)?;
        self.environment
            .type_operation_selection_snapshot(path, context, site, &unit.parsed)
    }
    pub(crate) fn class_literal_selection(
        &self,
        path: &Path,
        context: &OriginalExecutableContext,
        site: &OriginalExecutableTypeSiteId,
    ) -> Result<Option<VerifiedExecutableTypeSelection<'_>>, String> {
        let unit = self.unit(path)?;
        self.environment
            .class_literal_selection_snapshot(path, context, site, &unit.parsed)
    }
    pub(crate) fn field_rhs_class_literal_selection(
        &self,
        path: &Path,
        context: &OriginalExecutableContext,
        current: &FieldDecl,
    ) -> Result<Option<VerifiedExecutableTypeSelection<'_>>, String> {
        let unit = self.unit(path)?;
        self.environment.field_rhs_class_literal_selection_snapshot(
            path,
            context,
            current,
            &unit.parsed,
        )
    }
}

#[cfg(test)]
#[path = "../original_planning_queries_tests.rs"]
mod tests;
