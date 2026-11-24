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
    let (built, _) = prepare_context(
        request,
        &original,
        &texts,
        crate::execution_world::ExecutionWorld::Native,
    )?;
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

/// Shared original-source preparation; the physical world is selected before
/// normalizations, and the existing owned TYPE/binder receipt is retained.
fn prepare_context(
    request: &Request,
    original: &Arc<VerifiedOriginalEnvironment>,
    texts: &[String],
    world_mode: crate::execution_world::ExecutionWorld,
) -> Result<
    (
        crate::BatchTranslationContextBuild,
        crate::execution_world::WorldPlan,
    ),
    String,
> {
    let mut parsed = texts
        .iter()
        .map(|text| crate::parser::parse_java_source(text))
        .collect::<Vec<_>>();
    if parsed.iter().any(|unit| unit.diagnostics.has_errors()) {
        return Err("component input parse failure".into());
    }
    let world = crate::execution_world::WorldPlan::for_raw_units(
        world_mode,
        &parsed
            .iter()
            .zip(texts)
            .map(|(unit, text)| (&unit.program, text.as_str()))
            .collect::<Vec<_>>(),
    )?;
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
            .zip(texts)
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
    for (unit, text) in parsed.iter_mut().zip(texts) {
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
        world.normalize_units(&mut units);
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
    let mut built = crate::build_batch_translation_context(
        source,
        Program::default(),
        true,
        &facts,
        &emission,
        None,
        std::time::Instant::now(),
        Some(prepared),
    );
    if std::env::var_os("JAVA2RUST_JVM_COMPONENT_PROFILE").is_some() {
        eprintln!("JVM_COMPONENT native_context_timings {:?}", built.timings);
    }
    if built.diagnostics.has_errors() {
        return Err(format!("component context: {:?}", built.diagnostics));
    }
    if world.is_jvm() {
        built.context.representations =
            built.context.representations.with_world_plan(world.clone());
        built
            .context
            .signatures
            .project_world_slots(&built.context.representations);
    }
    Ok((built, world))
}

/// Selected callback transport component. Unselected scaffold callbacks remain
/// explicit errors; this is not a whole-SOURCE execution/access certificate.
pub(crate) struct SelectedCallbacks {
    pub(crate) rust: String,
    pub(crate) assets: std::collections::BTreeMap<PathBuf, Arc<[u8]>>,
    pub(crate) unbound_callbacks: Vec<u32>,
}

pub(crate) fn compile_selected_callbacks(
    request: &Request,
    original: Arc<VerifiedOriginalEnvironment>,
    expected: Arc<crate::jvm_source_scaffold::ExpectedDefinitionClosure>,
    callback_ids: &[u32],
) -> Result<SelectedCallbacks, String> {
    use crate::jvm_operation_plan::{
        BodyInput, BodyPlan, BoundBodyPlan, CurrentBodyProvenance, MetadataCensus, MetadataPlan,
    };
    let started = std::time::Instant::now();
    let mut previous = started;
    let mut mark = |phase: &str| {
        let now = std::time::Instant::now();
        if std::env::var_os("JAVA2RUST_JVM_COMPONENT_PROFILE").is_some() {
            eprintln!(
                "JVM_COMPONENT {phase} elapsed_ms={} total_ms={}",
                now.duration_since(previous).as_millis(),
                now.duration_since(started).as_millis()
            );
        }
        previous = now;
    };
    expected.plan().validate_unchanged()?;
    original.validate_unchanged()?;
    if !expected.plan().matches_environment(&original) {
        return Err(
            "callback metadata and bodies require the same owned original analysis execution"
                .into(),
        );
    }
    let requested = request
        .source_files
        .iter()
        .map(|p| p.canonicalize().map_err(|e| e.to_string()))
        .collect::<Result<std::collections::BTreeSet<_>, _>>()?;
    let expected_paths = expected
        .plan()
        .original_units()
        .iter()
        .map(|u| u.path().to_owned())
        .collect::<std::collections::BTreeSet<_>>();
    if requested.len() != request.source_files.len() || requested != expected_paths {
        return Err("selected callback source census differs from metadata closure".into());
    }
    let texts = request
        .source_files
        .iter()
        .map(std::fs::read_to_string)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    mark("inputs");
    let (built, world) = prepare_context(
        request,
        &original,
        &texts,
        crate::execution_world::ExecutionWorld::Jvm,
    )?;
    mark("prepare_context");
    let context = &built.context;
    let census = MetadataCensus::from_expected_closure(&expected)
        .map_err(|e| format!("{}: {}", e.code(), e.detail()))?;
    mark("metadata_census");
    let provenance = CurrentBodyProvenance::for_prepared_program(
        &context.support_program,
        &original,
        &world,
        &census,
        context
            .callable_context
            .prepared_original_types()
            .ok_or("selected JVM callback needs sealed original preparation")?,
        &context.external_facts,
    )
    .map_err(|e| format!("{}: {}", e.code(), e.detail()))?;
    mark("provenance_replay");
    let selected =
        crate::jvm_callback_selection::select(&context.support_program, &expected, callback_ids)?;
    mark("callback_selection");
    let bodies = selected
        .iter()
        .map(|selected| {
            BodyPlan::build(BodyInput {
                unit: selected.unit,
                environment: &original,
                program: &context.support_program,
                owner: selected.owner,
                fragment: selected.fragment,
                context: &selected.context,
                world: &world,
                census: &census,
                provenance: Some(&provenance),
            })
            .map_err(|e| format!("{}: {}", e.code(), e.detail()))
        })
        .collect::<Result<Vec<_>, _>>()?;
    mark("body_plans");
    let metadata = MetadataPlan::for_bodies(&census, &bodies.iter().collect::<Vec<_>>())
        .map_err(|e| format!("{}: {}", e.code(), e.detail()))?;
    let bound = bodies
        .iter()
        .map(|body| {
            BoundBodyPlan::bind(body, &metadata)
                .map_err(|e| format!("{}: {}", e.code(), e.detail()))
        })
        .collect::<Result<Vec<_>, _>>()?;
    mark("metadata_bind");
    let lowered = crate::lower::lower_jvm_operation_component(
        &context.support_program,
        crate::diagnostics::DiagnosticBag::new(),
        &context.semantic.facts,
        &context.semantic.usage,
        &context.representations,
        &context.signatures,
        &context.semantic.control_flow_plans,
        &context.callable_context,
        &bound,
    );
    mark("shared_body_lowering");
    if lowered.diagnostics().has_errors() {
        return Err(format!(
            "selected callback lowering: {:?}",
            lowered.diagnostics()
        ));
    }
    let definitions =
        crate::jvm_definition_plan::DefinitionPlan::from_expected(Arc::clone(&expected))?;
    let mut rust = crate::jvm_binding_emit::emit(&definitions, &metadata)
        .map_err(|e| format!("{}: {}", e.code(), e.detail()))?;
    rust.push_str(&crate::emit::emit_file(lowered.file()));
    mark("definition_binding_emission");
    rust.push_str(
        &crate::jvm_callback_emit::emit(
            &metadata,
            &selected
                .iter()
                .zip(&bodies)
                .map(|(selected, body)| (selected.site.id(), body))
                .collect::<Vec<_>>(),
            &expected,
        )
        .map_err(|e| format!("{}: {}", e.code(), e.detail()))?,
    );
    expected.plan().validate_unchanged()?;
    original.validate_unchanged()?;
    mark("caller_permits_and_dispatch_emission");
    Ok(SelectedCallbacks {
        rust,
        assets: definitions.assets().clone(),
        unbound_callbacks: expected
            .plan()
            .callbacks()
            .iter()
            .filter(|site| !callback_ids.contains(&site.id()))
            .map(|site| site.id())
            .collect(),
    })
}
