//! Retained original METHOD observations. These select declarations and access
//! contexts, never native bodies, physical ABIs, effects or current ASTs.
use super::*;

#[derive(Debug, Clone)]
pub(crate) struct PreparedOriginalMethodSelection {
    path: PathBuf,
    role: OriginalTypeUnitRole,
    site: OriginalCallSiteId,
    target_binary: String,
    target_module: String,
    target_origin: String,
    target_declaration: Option<OriginalDeclarationId>,
    target_owner: Option<OriginalDeclarationId>,
    java_name: String,
    descriptor: String,
    instantiated_descriptor: String,
    result_descriptor: String,
    argument_descriptors: Vec<String>,
    mode: InvocationMode,
    receiver_role: ReceiverRole,
    receiver_span: Option<crate::diagnostics::Span>,
    modifiers: Vec<String>,
    owner_modifiers: Vec<String>,
    caller_binary: String,
    caller_package: String,
    caller_module: String,
    caller_nest: String,
    target_nest: String,
    target_nesting: String,
    varargs: bool,
    instantiation_provenance: String,
    empty_reflection_varargs: Option<PreparedEmptyReflectionVarargs>,
}

/// A checked original expanded invocation with zero elements in its varargs
/// tail. Its ordinary fixed operand still needs the selected physical ABI.
#[derive(Debug, Clone)]
pub(crate) struct PreparedEmptyReflectionVarargs {
    pub(crate) fixed_operand: ArgumentConversion,
    pub(crate) array_descriptor: String,
    pub(crate) component_descriptor: String,
}

impl PreparedOriginalMethodSelection {
    pub(crate) fn path(&self) -> &Path { &self.path }
    pub(crate) fn role(&self) -> OriginalTypeUnitRole { self.role }
    pub(crate) fn original_site(&self) -> &OriginalCallSiteId { &self.site }
    pub(crate) fn context(&self) -> &OriginalExecutableContext { self.site.executable_context() }
    pub(crate) fn target_binary_owner(&self) -> &str { &self.target_binary }
    pub(crate) fn target_module(&self) -> &str { &self.target_module }
    pub(crate) fn target_origin(&self) -> &str { &self.target_origin }
    pub(crate) fn target_source_declaration(&self) -> Option<&OriginalDeclarationId> { self.target_declaration.as_ref() }
    pub(crate) fn target_source_owner(&self) -> Option<&OriginalDeclarationId> { self.target_owner.as_ref() }
    pub(crate) fn java_name(&self) -> &str { &self.java_name }
    pub(crate) fn declared_erasure_descriptor(&self) -> &str { &self.descriptor }
    pub(crate) fn instantiated_descriptor(&self) -> &str { &self.instantiated_descriptor }
    pub(crate) fn invocation_result_descriptor(&self) -> &str { &self.result_descriptor }
    pub(crate) fn argument_descriptors(&self) -> &[String] { &self.argument_descriptors }
    pub(crate) fn invocation_mode(&self) -> InvocationMode { self.mode }
    pub(crate) fn receiver_role(&self) -> ReceiverRole { self.receiver_role }
    pub(crate) fn receiver_span(&self) -> Option<crate::diagnostics::Span> { self.receiver_span }
    pub(crate) fn modifiers(&self) -> &[String] { &self.modifiers }
    pub(crate) fn owner_modifiers(&self) -> &[String] { &self.owner_modifiers }
    pub(crate) fn caller_binary_owner(&self) -> &str { &self.caller_binary }
    pub(crate) fn caller_package(&self) -> &str { &self.caller_package }
    pub(crate) fn caller_module(&self) -> &str { &self.caller_module }
    pub(crate) fn caller_nest_host(&self) -> &str { &self.caller_nest }
    pub(crate) fn target_nest_host(&self) -> &str { &self.target_nest }
    pub(crate) fn target_nesting(&self) -> &str { &self.target_nesting }
    pub(crate) fn declared_varargs(&self) -> bool { self.varargs }
    pub(crate) fn instantiation_provenance(&self) -> &str { &self.instantiation_provenance }
    pub(crate) fn empty_reflection_varargs(&self) -> Option<&PreparedEmptyReflectionVarargs> {
        self.empty_reflection_varargs.as_ref()
    }
}

#[derive(Debug)]
pub(crate) struct PreparedOriginalMethodSelections {
    environment: Arc<VerifiedOriginalEnvironment>,
    rows: Vec<PreparedOriginalMethodSelection>,
}
impl PreparedOriginalMethodSelections {
    pub(crate) fn environment(&self) -> &VerifiedOriginalEnvironment { &self.environment }

    pub(crate) fn contains(&self, predicate: impl FnMut(&PreparedOriginalMethodSelection) -> bool) -> bool {
        self.rows.iter().any(predicate)
    }

    pub(crate) fn validate_environment(&self) -> Result<(), String> { self.environment.validate_unchanged() }
    /// Full original path/role/site query. Current-body and execution authority
    /// must still be established by the actual consumer.
    pub(crate) fn selection_for_call(&self, path: &Path, role: OriginalTypeUnitRole,
        site: &OriginalCallSiteId,
    ) -> Result<Option<&PreparedOriginalMethodSelection>, String> {
        self.validate_environment()?;
        let path = path.canonicalize().map_err(|error| error.to_string())?;
        Ok(self.selection_for_call_snapshot(site)?.filter(|row| row.path == path && row.role == role))
    }
    /// A compiler-owned current-body scope supplies freshness bookends. No
    /// repeated JDK-module hashing is performed for individual site queries.
    pub(crate) fn selection_for_call_snapshot(&self, site: &OriginalCallSiteId)
        -> Result<Option<&PreparedOriginalMethodSelection>, String> {
        // Exact equality begins with the entire original source text. Reject
        // unrelated sites cheaply before that comparison; these keys never
        // replace the complete source/context/site authority or duplicate scan.
        let mut rows = self.rows.iter().filter(|row| {
            row.site.source_span() == site.source_span()
                && row.site.original_name() == site.original_name()
                && &row.site == site
        });
        let selected = rows.next();
        if rows.next().is_some() { return Err("ambiguous original METHOD call across captured units".into()); }
        Ok(selected)
    }
}
impl OriginalTypeSelectionCensus<'_> {
    pub(crate) fn method_selections(&self) -> Result<PreparedOriginalMethodSelections, String> {
        let environment = &self.context.environment;
        environment.validate_unchanged()?;
        let mut rows = Vec::new();
        for index in &self.association {
            let unit = &self.context.units[*index];
            let parsed = crate::parser::parse_exact_original(&unit.source, &unit.program)
                .ok_or("METHOD selection requires the exact original parser image")?;
            for site in &parsed.original_syntax.call_sites {
                let Some(selected) = environment.method_selection_snapshot(&unit.path, site.executable_context(), site)? else { continue; };
                if rows.iter().any(|row: &PreparedOriginalMethodSelection| row.site == *site) {
                    return Err("duplicate original METHOD call in captured unit census".into());
                }
                rows.push(PreparedOriginalMethodSelection {
                    path: unit.path.clone(), role: unit.role, site: site.clone(),
                    target_binary: selected.target_binary_owner().to_owned(), target_module: selected.target_module().to_owned(),
                    target_origin: selected.target_origin().to_owned(), target_declaration: selected.target_source_declaration().cloned(),
                    target_owner: selected.target_source_owner().cloned(), java_name: selected.name().to_owned(),
                    descriptor: selected.declared_erasure_descriptor().to_owned(), instantiated_descriptor: selected.instantiated_descriptor().to_owned(),
                    result_descriptor: selected.invocation_result_descriptor().to_owned(), argument_descriptors: selected.argument_descriptors().to_vec(),
                    mode: selected.invocation_mode(), receiver_role: selected.receiver_role(), receiver_span: selected.receiver_span(),
                    modifiers: selected.modifiers().to_vec(), owner_modifiers: selected.owner_modifiers().to_vec(),
                    caller_binary: selected.caller_binary_owner().to_owned(), caller_package: selected.caller_package().to_owned(),
                    caller_module: selected.caller_module().to_owned(), caller_nest: selected.caller_nest_host().to_owned(),
                    target_nest: selected.target_nest_host().to_owned(), target_nesting: selected.target_nesting().to_owned(),
                    varargs: selected.declared_varargs(), instantiation_provenance: selected.instantiation_provenance().to_owned(),
                    empty_reflection_varargs: empty_reflection_varargs(environment, &unit.path, selected)?,
                });
            }
        }
        environment.validate_unchanged()?;
        Ok(PreparedOriginalMethodSelections { environment: environment.clone(), rows })
    }
}

fn empty_reflection_varargs(
    environment: &VerifiedOriginalEnvironment,
    path: &Path,
    selected: VerifiedExecutableSelection<'_>,
) -> Result<Option<PreparedEmptyReflectionVarargs>, String> {
    if selected.target_module() != "java.base" || selected.target_origin() != "CLASS"
        || !selected.declared_varargs() || selected.argument_descriptors().len() != 1
        || !matches!((selected.target_binary_owner(), selected.name()),
            ("java.lang.Class", "getMethod") | ("java.lang.reflect.Method", "invoke"))
    {
        return Ok(None);
    }
    let Some(adaptation) = environment.selected_invocation_adaptation_snapshot(path, selected, "METHOD")?
    else { return Ok(None); };
    if adaptation.arity() != InvocationArity::Expanded
        || adaptation.fixed_argument_count() != 1 || adaptation.frontier().is_some()
    {
        return Ok(None);
    }
    let [fixed_operand] = adaptation.conversions() else { return Ok(None); };
    let (Some(array_descriptor), Some(component_descriptor)) =
        (adaptation.vararg_array_descriptor(), adaptation.vararg_component_descriptor())
    else { return Ok(None); };
    Ok(Some(PreparedEmptyReflectionVarargs {
        fixed_operand: fixed_operand.clone(),
        array_descriptor: array_descriptor.to_owned(),
        component_descriptor: component_descriptor.to_owned(),
    }))
}

#[cfg(test)]
#[path = "../original_prepared_method_selection_tests.rs"]
mod tests;
