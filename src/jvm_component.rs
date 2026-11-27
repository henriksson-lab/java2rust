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
use sha2::Digest;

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
pub(crate) fn prepare_context(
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
        .map(|text| if world_mode == crate::execution_world::ExecutionWorld::Jvm { crate::parser::parse_java_source_for_jvm(text) } else { crate::parser::parse_java_source(text) })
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
    let built = crate::build_batch_translation_context_with_world(
        source,
        Program::default(),
        true,
        &facts,
        &emission,
        None,
        std::time::Instant::now(),
        Some(prepared),
        world.clone(),
    );
    if std::env::var_os("JAVA2RUST_JVM_COMPONENT_PROFILE").is_some() {
        eprintln!("JVM_COMPONENT native_context_timings {:?}", built.timings);
    }
    if built.diagnostics.has_errors() {
        return Err(format!("component context: {:?}", built.diagnostics));
    }
    Ok((built, world))
}

/// Selected callback transport component. Unselected scaffold callbacks remain
/// explicit errors; this is not a whole-SOURCE execution/access certificate.
pub(crate) struct SelectedCallbacks {
    pub(crate) rust: String,
    pub(crate) assets: std::collections::BTreeMap<PathBuf, Arc<[u8]>>,
    pub(crate) unbound_callbacks: Vec<u32>,
    /// Separate from original scaffold IDs: algorithms of genuine functional sites.
    pub(crate) functional_bodies: Vec<serde_json::Value>,
}

pub use crate::jvm_callback_audit::{JvmAuditReport, JvmAuditRequest, audit};

#[path = "jvm_component_bundle.rs"]
mod bundle;
pub use bundle::{
    CallbackBundle, CallbackComponentRequest, CallbackIdentity, CallbackSelection,
    CallbackSelectionManifest, CallbackManifestRequest, compile_callbacks, discover_callbacks,
};

/// Shared callback preparation is borrowed only for one closure invocation.
/// It is neither a self-referential owner nor a new SOURCE execution receipt.
pub(crate) struct PreparedCallbackFrame<'a> {
    pub(crate) context: &'a crate::BatchTranslationContext,
    pub(crate) world: &'a crate::execution_world::WorldPlan,
    pub(crate) census: &'a crate::jvm_operation_plan::MetadataCensus,
    pub(crate) provenance: &'a crate::jvm_operation_plan::CurrentBodyProvenance,
    pub(crate) original: &'a Arc<VerifiedOriginalEnvironment>,
    pub(crate) queries: &'a crate::original_java_authority::PlanningQueries<'a>,
    pub(crate) expected: &'a Arc<crate::jvm_source_scaffold::ExpectedDefinitionClosure>,
    pub(crate) prepare_timings_ms: std::collections::BTreeMap<String, u128>,
    profile: &'a mut CallbackProfile,
}
impl PreparedCallbackFrame<'_> {
    pub(crate) fn mark(&mut self, phase: &str) {
        self.profile.mark(phase);
    }
}
struct CallbackProfile {
    started: std::time::Instant,
    previous: std::time::Instant,
    timings_ms: std::collections::BTreeMap<String, u128>,
}
impl CallbackProfile {
    fn new() -> Self {
        let now = std::time::Instant::now();
        Self {
            started: now,
            previous: now,
            timings_ms: Default::default(),
        }
    }
    fn mark(&mut self, phase: &str) {
        let now = std::time::Instant::now();
        let elapsed_ms = now.duration_since(self.previous).as_millis();
        self.timings_ms.insert(phase.into(), elapsed_ms);
        if std::env::var_os("JAVA2RUST_JVM_COMPONENT_PROFILE").is_some() {
            eprintln!(
                "JVM_COMPONENT {phase} elapsed_ms={} total_ms={}",
                elapsed_ms,
                now.duration_since(self.started).as_millis()
            );
        }
        self.previous = now;
    }
}

/// Prepare exactly one same-environment callback world. Both input bookends
/// run after the closure or any ordinary preparation failure, preserving the
/// original failure together with any later drift. Panics remain internal
/// failures for the outer owner; they are never converted into body frontiers.
pub(crate) fn with_prepared_callbacks<T>(
    request: &Request,
    original: &Arc<VerifiedOriginalEnvironment>,
    expected: &Arc<crate::jvm_source_scaffold::ExpectedDefinitionClosure>,
    run: impl FnOnce(PreparedCallbackFrame<'_>) -> Result<T, String>,
) -> Result<T, String> {
    use crate::jvm_operation_plan::{CurrentBodyProvenance, MetadataCensus};
    let mut profile = CallbackProfile::new();
    let outcome = (|| {
        expected.plan().validate_unchanged()?;
        original.validate_unchanged()?;
        if !expected.plan().matches_environment(original) {
            return Err(
                "callback metadata and bodies require the same owned original analysis execution"
                    .into(),
            );
        }
        let requested_order = request
            .source_files
            .iter()
            .map(|path| path.canonicalize().map_err(|error| error.to_string()))
            .collect::<Result<Vec<_>, _>>()?;
        let requested = requested_order
            .iter()
            .cloned()
            .collect::<std::collections::BTreeSet<_>>();
        let units = expected.plan().original_units();
        let expected_paths = units
            .iter()
            .map(|unit| unit.path().to_owned())
            .collect::<std::collections::BTreeSet<_>>();
        if requested.len() != request.source_files.len()
            || expected_paths.len() != units.len()
            || requested != expected_paths
        {
            return Err("selected callback source census differs from metadata closure".into());
        }
        if !original.has_result_use_epoch() {
            return Err("jvm_result_use_epoch_required: JVM callback bodies require owned compiler result-use observations".into());
        }
        if !original.has_type_operation_epoch() {
            return Err("jvm_type_operation_epoch_required: JVM callback bodies require owned explicit type-operation observations".into());
        }
        if !original.has_iteration_epoch() {
            return Err("jvm_iteration_epoch_required: JVM callback bodies require owned derived iteration observations".into());
        }
        if !original.has_constructor_argument_epoch() {
            return Err("jvm_constructor_argument_epoch_required: JVM callback bodies require owned constructor argument observations".into());
        }
        if !original.has_functional_epoch() {
            return Err("jvm_functional_epoch_required: JVM callback bodies require owned functional-site observations".into());
        }
        if !original.has_catch_epoch() {
            return Err("jvm_catch_epoch_required: JVM callback bodies require owned catch-selector observations".into());
        }
        // These decoded strings belong to the SAME immutable source/codec
        // plan already guarded by expected. Re-reading as UTF8 would change
        // the input for a genuine non-UTF8 loaded original source universe.
        let by_path = units
            .iter()
            .map(|unit| (unit.path(), unit.source()))
            .collect::<std::collections::BTreeMap<_, _>>();
        let texts = requested_order
            .iter()
            .map(|path| {
                by_path
                    .get(path.as_path())
                    .map(|text| (*text).to_owned())
                    .ok_or_else(|| "requested source absent from metadata closure".to_string())
            })
            .collect::<Result<Vec<_>, _>>()?;
        profile.mark("inputs");
        let (built, world) = prepare_context(
            request,
            original,
            &texts,
            crate::execution_world::ExecutionWorld::Jvm,
        )?;
        profile.mark("prepare_context");
        let context = &built.context;
        let census = MetadataCensus::from_expected_closure(expected)
            .map_err(|error| format!("{}: {}", error.code(), error.detail()))?;
        profile.mark("metadata_census");
        let provenance = CurrentBodyProvenance::for_prepared_program(
            &context.support_program,
            original,
            &world,
            &census,
            context
                .callable_context
                .prepared_original_types()
                .ok_or("selected JVM callback needs sealed original preparation")?,
            &context.external_facts,
        )
        .map_err(|error| format!("{}: {}", error.code(), error.detail()))?;
        profile.mark("provenance_replay");
        let prepare_timings_ms = profile.timings_ms.clone();
        original.with_planning_queries(|queries| {
            run(PreparedCallbackFrame {
                context,
                world: &world,
                census: &census,
                provenance: &provenance,
                original,
                queries,
                expected,
                prepare_timings_ms,
                profile: &mut profile,
            })
        })
    })();
    // Evaluate BOTH independently even if preparation or run returned Err.
    let expected_bookend = expected.plan().validate_unchanged();
    let original_bookend = original.validate_unchanged();
    profile.mark("final_bookends");
    let errors = [
        expected_bookend
            .err()
            .map(|error| format!("callback metadata postbookend: {error}")),
        original_bookend
            .err()
            .map(|error| format!("original analysis postbookend: {error}")),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>();
    if errors.is_empty() {
        outcome
    } else {
        Err(match outcome {
            Ok(_) => errors.join("\n"),
            Err(error) => format!("{error}\n{}", errors.join("\n")),
        })
    }
}

pub(crate) fn compile_selected_callbacks(
    request: &Request,
    original: Arc<VerifiedOriginalEnvironment>,
    expected: Arc<crate::jvm_source_scaffold::ExpectedDefinitionClosure>,
    callback_ids: &[u32],
) -> Result<SelectedCallbacks, String> {
    use crate::jvm_operation_plan::{BodyInput, BodyPlan, BoundBodyPlan, MetadataPlan};
    with_prepared_callbacks(request, &original, &expected, |mut frame| {
        let context = frame.context;
        let world = frame.world;
        let census = frame.census;
        let provenance = frame.provenance;
        let original = frame.original;
        let expected = frame.expected;
        let selected = crate::jvm_callback_selection::select(
            &context.support_program,
            expected,
            callback_ids,
        )?;
        frame.mark("callback_selection");
        let bodies = selected
            .iter()
            .map(|selected| {
                BodyPlan::build(BodyInput {
                    unit: selected.unit,
                    environment: original,
                    queries: Some(frame.queries),
                    program: &context.support_program,
                    owner: selected.owner,
                    fragment: selected.fragment,
                    context: &selected.context,
                    world,
                    census,
                    provenance: Some(provenance),
                })
                .map_err(|e| format!("{}: {}", e.code(), e.detail()))
            })
            .collect::<Result<Vec<_>, _>>()?;
        let mut functional_inputs = Vec::new();
        let mut functional_ids = std::collections::BTreeSet::new();
        for body in &bodies {
            for creation in body.functional_creations().map_err(|e| format!("{}: {}", e.code(), e.detail()))? {
                if functional_ids.insert(creation.body_operation()) {
                    functional_inputs.push((body.unit().to_owned(), body.owner(), body.context().clone(),
                        creation.expression(), creation.body_operation()));
                }
            }
        }
        let functional_bodies = functional_inputs.iter().map(|(unit, owner, scope, lambda, _)| {
            let body = BodyPlan::build(BodyInput {
                unit, environment: original, queries: Some(frame.queries),
                program: &context.support_program, owner,
                fragment: crate::jvm_operation_plan::BodyFragment::LambdaBody { lambda },
                context: scope, world, census, provenance: Some(provenance),
            }).map_err(|e| format!("{}: {}", e.code(), e.detail()))?;
            if !body.functional_creations().map_err(|e| format!("{}: {}", e.code(), e.detail()))?.is_empty() {
                return Err("nested functional creation needs a complete nested body closure".into());
            }
            Ok(body)
        }).collect::<Result<Vec<_>, String>>()?;
        let all_bodies = bodies.iter().chain(&functional_bodies).collect::<Vec<_>>();
        frame.mark("body_plans");
        let metadata = MetadataPlan::for_bodies(census, &all_bodies)
            .map_err(|e| format!("{}: {}", e.code(), e.detail()))?;
        let bound = all_bodies
            .iter()
            .map(|body| {
                BoundBodyPlan::bind(body, &metadata)
                    .map_err(|e| format!("{}: {}", e.code(), e.detail()))
            })
            .collect::<Result<Vec<_>, _>>()?;
        frame.mark("metadata_bind");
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
        frame.mark("shared_body_lowering");
        if lowered.diagnostics().has_errors() {
            return Err(format!(
                "selected callback lowering: {:?}",
                lowered.diagnostics()
            ));
        }
        let definitions =
            crate::jvm_definition_plan::DefinitionPlan::from_expected(Arc::clone(expected))?;
        let mut rust = crate::jvm_binding_emit::emit(&definitions, &metadata)
            .map_err(|e| format!("{}: {}", e.code(), e.detail()))?;
        rust.push_str(&crate::emit::emit_file(lowered.file()));
        frame.mark("definition_binding_emission");
        let callback_bodies = selected.iter().zip(&bodies)
            .map(|(selected, body)| (selected.site.id(), body))
            .chain(functional_inputs.iter().zip(&functional_bodies)
                .map(|(input, body)| (input.4, body))).collect::<Vec<_>>();
        rust.push_str(
            &crate::jvm_callback_emit::emit(
                &metadata,
                &callback_bodies,
                expected,
            )
            .map_err(|e| format!("{}: {}", e.code(), e.detail()))?,
        );
        frame.mark("caller_permits_and_dispatch_emission");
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
            functional_bodies: expected.functional_helpers().methods().iter().map(|method| {
                let span = method.original_site().source_span();
                serde_json::json!({"source":method.source(),"source_sha256":format!("{:x}",sha2::Sha256::digest(method.original_site().original_source().as_bytes())),
                    "original_range":{"start":span.start(),"end":span.end()},
                    "body_operation":method.body_operation(),"selected":functional_ids.contains(&method.body_operation()),
                    "factory_class":method.owner().binary_name(),"factory_method":method.name(),"factory_descriptor":method.descriptor()})
            }).collect(),
        })
    })
}
