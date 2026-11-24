//! Explicit primitive field-body compilation on existing JVM storage.
//!
//! This entry emits selected original algorithms with checked JVM field access.
//! Its binding is mechanical: a successfully defined Class supplies field
//! storage, not proof of SOURCE class identity, Java caller access, constructors
//! or virtual dispatch. No whole-program JVM representation is selected here.

use crate::{
    java_ir::Program,
    original_java_authority::{
        OriginalEncoding, OriginalTypeUnitRole as Role, OwnedOriginalAnalysisRequest,
        VerifiedOriginalEnvironment,
    },
};
use std::{path::PathBuf, sync::Arc};

#[derive(Debug, Clone)]
pub struct Method {
    pub name: String,
    /// Exact primitive JVM parameter descriptors (I/Z/C), in declaration order.
    pub parameters: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct Request {
    pub source_files: Vec<PathBuf>,
    pub jdk_home: PathBuf,
    /// Fresh private work directory; original input files are never written.
    pub workspace: PathBuf,
    pub canonical_owner: String,
    pub methods: Vec<Method>,
}

/// Return a standalone Rust component. Callers add the opt-in java2rust-jvm
/// dependency and explicitly bind submitted-definition field storage. Unsupported
/// selected syntax rejects the component; it never falls back to Java bodies.
pub fn compile(request: &Request) -> Result<String, String> {
    std::fs::create_dir(&request.workspace)
        .map_err(|error| format!("fresh component workspace: {error}"))?;
    let original = Arc::new(VerifiedOriginalEnvironment::analyze(
        &OwnedOriginalAnalysisRequest {
            jdk_home: request.jdk_home.clone(),
            source_files: request.source_files.clone(),
            encoding: OriginalEncoding::Utf8,
            workspace: request.workspace.join("owned-original"),
        },
    )?);
    let texts = request
        .source_files
        .iter()
        .map(std::fs::read_to_string)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| error.to_string())?;
    original.validate_unchanged()?;
    let mut parsed = texts
        .iter()
        .map(|text| crate::parser::parse_java_source(text))
        .collect::<Vec<_>>();
    if parsed.iter().any(|unit| unit.diagnostics.has_errors()) {
        return Err("component input parse failure".into());
    }
    let type_context = original.type_selection_context(
        &request
            .source_files
            .iter()
            .zip(&parsed)
            .map(|(path, unit)| (path.clone(), Role::Primary, unit))
            .collect::<Vec<_>>(),
    )?;
    let identities = request
        .source_files
        .iter()
        .map(|path| (Some(path.as_path()), Role::Primary))
        .collect::<Vec<_>>();
    let receipt = {
        let mut units = parsed
            .iter_mut()
            .zip(&texts)
            .map(|(unit, text)| (&mut unit.program, text.as_str()))
            .collect::<Vec<_>>();
        crate::original_string_type_binding::bind_raw_units_with_receipt_and_original_type_context(
            &mut units,
            Some(
                crate::original_string_type_binding::OriginalTypeContextBinding {
                    context: &type_context,
                    units: &identities,
                },
            ),
        )
        .map_err(|pending| pending.join("\n"))?
    };
    let scopes = crate::scoped_type_parameters::original_scopes_for_programs(
        &parsed.iter().map(|unit| &unit.program).collect::<Vec<_>>(),
    );
    let mut names = std::collections::BTreeSet::new();
    scopes
        .as_ref()
        .map_err(|error| format!("original binder scopes: {error:?}"))?
        .reserve_identifiers(&mut names);
    for (unit, text) in parsed.iter_mut().zip(&texts) {
        let pending = crate::prepare_program_after_parse_with_scopes(
            &mut unit.program,
            text,
            &scopes,
            &mut names,
        );
        if !pending.is_empty() {
            return Err(pending.join("\n"));
        }
    }
    {
        let mut units = parsed
            .iter_mut()
            .map(|unit| &mut unit.program)
            .collect::<Vec<_>>();
        crate::qualify_duplicate_program_type_names(&mut units);
        let binders = crate::scoped_type_parameters::BinderCatalog::collect_many(&mut units);
        for unit in &mut units {
            let pending = binders.normalize(unit);
            if !pending.is_empty() {
                return Err(pending.join("\n"));
            }
        }
        crate::resolve::normalize_native_optional_units(&mut units);
    }
    let mut source = Program::default();
    let mut emission = crate::source_emission::SourceEmissionPlan::default();
    for unit in &parsed {
        emission.add_program(&unit.program);
        crate::merge_program_context(&mut source, unit.program.clone());
    }
    let prepared = receipt.seal_prepared(
        &source,
        &parsed.iter().map(|unit| &unit.program).collect::<Vec<_>>(),
        crate::original_string_type_binding::PreparedNamespaceMerge::Empty,
    )?;
    let facts =
        crate::effective_external_facts_with_stdlib(&crate::facts::FactSet::default(), None);
    let built = crate::build_batch_translation_context(
        source,
        Program::default(),
        true,
        &facts,
        &emission,
        None,
        std::time::Instant::now(),
        Some(prepared),
    );
    if built.diagnostics.has_errors() {
        return Err(format!("component context: {:?}", built.diagnostics));
    }
    let context = &built.context;
    let selected = crate::lower::JvmBodySelection {
        owner: request.canonical_owner.clone(),
        methods: request
            .methods
            .iter()
            .map(|method| (method.name.clone(), method.parameters.clone()))
            .collect(),
    };
    let lowered = crate::lower::lower_jvm_existing_receiver_component(
        &context.support_program,
        crate::diagnostics::DiagnosticBag::new(),
        &context.semantic.facts,
        &context.semantic.usage,
        &context.representations,
        &context.signatures,
        &context.semantic.control_flow_plans,
        &context.callable_context,
        &selected,
    );
    original.validate_unchanged()?;
    if lowered.diagnostics().has_errors() {
        return Err(format!("component lowering: {:?}", lowered.diagnostics()));
    }
    Ok(crate::emit::emit_file(lowered.file()))
}
