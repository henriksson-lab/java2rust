//! Whole-manifest diagnostic audit. A clean inspection is not Rust compilation
//! or callback execution authority; original algorithm admission stays strict.
use crate::{
    jvm_operation_plan::{BodyInput, BodyPlan, BoundBodyPlan, MetadataPlan},
    jvm_source_scaffold::{self as scaffold, ExpectedDefinitionClosure, SourceUnit},
    original_java_authority::VerifiedOriginalEnvironment,
    source_input::LoadedSourcePlan,
};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, path::PathBuf, sync::Arc, time::Instant};

#[derive(Debug, Clone)]
pub struct JvmAuditRequest {
    pub source_inputs: Arc<LoadedSourcePlan>,
    pub source_files: Vec<PathBuf>,
    pub jdk_home: PathBuf,
    /// Must not exist. Progress and original/header tool evidence are retained.
    pub workspace: PathBuf,
}
#[derive(Debug, Clone, Serialize)]
pub struct AuditDiagnostic {
    pub code: String,
    pub detail: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ir_path: Option<Vec<usize>>,
}
#[derive(Debug, Clone, Serialize)]
pub struct AuditStage {
    pub status: String,
    pub diagnostics: Vec<AuditDiagnostic>,
    pub not_attempted_reason: Option<String>,
}
impl AuditStage {
    fn pending(reason: &str) -> Self {
        Self {
            status: "not_attempted".into(),
            diagnostics: vec![],
            not_attempted_reason: Some(reason.into()),
        }
    }
    fn ok() -> Self {
        Self {
            status: "ok".into(),
            diagnostics: vec![],
            not_attempted_reason: None,
        }
    }
    fn failed(code: &str, detail: impl Into<String>) -> Self {
        Self {
            status: "frontier".into(),
            diagnostics: vec![diagnostic(code, detail)],
            not_attempted_reason: None,
        }
    }
}
fn diagnostic(code: &str, detail: impl Into<String>) -> AuditDiagnostic {
    AuditDiagnostic {
        code: code.into(),
        detail: detail.into(),
        ir_path: None,
    }
}
#[derive(Debug, Clone, Serialize)]
pub struct AuditCaller {
    pub binary_name: String,
    pub method_name: String,
    pub method_descriptor: String,
    pub bci: u32,
}
#[derive(Debug, Clone, Serialize)]
pub struct AuditRow {
    pub id: u32,
    pub kind: String,
    pub source: PathBuf,
    pub raw_sha256: String,
    pub encoding: String,
    pub original_owner_identity: String,
    pub original_declaration_identity: Option<String>,
    pub original_range: std::ops::Range<usize>,
    pub action_index: Option<usize>,
    pub stages: BTreeMap<String, AuditStage>,
    pub callers: Vec<AuditCaller>,
}
#[derive(Debug, Clone, Serialize)]
pub struct AuditSource {
    pub path: PathBuf,
    pub raw_sha256: String,
    pub encoding: String,
}
#[derive(Debug, Clone, Serialize)]
pub struct JvmAuditReport {
    pub schema: u32,
    pub tier: String,
    pub status: String,
    pub whole_cli_accepted: bool,
    pub rust_compilation: String,
    pub behavioral_parity: String,
    pub sources: Vec<AuditSource>,
    pub definitions: BTreeMap<String, String>,
    /// Authenticated compiler definitions, distinct from original Source/bridge.
    pub mechanical_definitions: BTreeMap<String, String>,
    pub tools: BTreeMap<PathBuf, String>,
    pub metadata_dependencies: BTreeMap<PathBuf, String>,
    pub non_callback_frontiers: Vec<String>,
    pub global_diagnostics: Vec<AuditDiagnostic>,
    pub rows: Vec<AuditRow>,
    pub timings_ms: BTreeMap<String, u128>,
    pub final_inputs_unchanged: bool,
}
impl JvmAuditReport {
    pub fn has_frontiers(&self) -> bool {
        self.status != "complete_without_detected_frontiers"
    }
    fn progress(&self, request: &JvmAuditRequest) -> Result<(), String> {
        let temporary = request.workspace.join("audit-progress.json.new");
        let bytes = serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?;
        std::fs::write(&temporary, bytes).map_err(|e| e.to_string())?;
        std::fs::rename(temporary, request.workspace.join("audit-progress.json"))
            .map_err(|e| e.to_string())
    }
}

/// Analyze all original callbacks in one owned universe and one prepared context.
/// Unsupported bodies retain explicit per-stage results; no placeholder plans or
/// replacement algorithms are manufactured. Panics are not caught as frontiers.
pub fn audit(request: &JvmAuditRequest) -> JvmAuditReport {
    let mut report = JvmAuditReport {
        schema: 1,
        tier: "jvm_callback_lowering_inspection".into(),
        status: "running".into(),
        whole_cli_accepted: false,
        rust_compilation: "not_attempted".into(),
        behavioral_parity: "not_attempted".into(),
        sources: vec![],
        definitions: BTreeMap::new(),
        mechanical_definitions: BTreeMap::new(),
        tools: BTreeMap::new(),
        metadata_dependencies: BTreeMap::new(),
        non_callback_frontiers: vec![],
        global_diagnostics: vec![],
        rows: vec![],
        timings_ms: BTreeMap::new(),
        final_inputs_unchanged: false,
    };
    let started = Instant::now();
    let outcome = audit_inner(request, &mut report);
    if let Err(error) = outcome {
        report
            .global_diagnostics
            .push(diagnostic("jvm_audit_global", error));
    }
    if let Err(error) = request.source_inputs.validate_unchanged() {
        report.final_inputs_unchanged = false;
        report
            .global_diagnostics
            .push(diagnostic("jvm_audit_input_bookend", error.to_string()));
    }
    report.status = if !report.global_diagnostics.is_empty() || !report.final_inputs_unchanged {
        "global_failure"
    } else if !report.non_callback_frontiers.is_empty()
        || report
            .rows
            .iter()
            .any(|row| row.stages.values().any(|stage| stage.status != "ok"))
    {
        "complete_with_frontiers"
    } else {
        "complete_without_detected_frontiers"
    }
    .into();
    report
        .timings_ms
        .insert("total".into(), started.elapsed().as_millis());
    // A failed initial mkdir must never overwrite an existing workspace.
    if outcome_workspace_owned(request, &report) {
        if let Err(error) = report.progress(request) {
            report
                .global_diagnostics
                .push(diagnostic("jvm_audit_report", error));
            report.status = "global_failure".into();
        }
    }
    report
}
fn outcome_workspace_owned(request: &JvmAuditRequest, report: &JvmAuditReport) -> bool {
    // The marker is established only after exclusive workspace creation.
    report.timings_ms.contains_key("workspace_created") && request.workspace.is_dir()
}
fn audit_inner(request: &JvmAuditRequest, report: &mut JvmAuditReport) -> Result<(), String> {
    std::fs::create_dir(&request.workspace).map_err(|e| format!("fresh audit workspace: {e}"))?;
    report.timings_ms.insert("workspace_created".into(), 0);
    request
        .source_inputs
        .validate_unchanged()
        .map_err(|e| e.to_string())?;
    let selected = request
        .source_inputs
        .select(&request.source_files)
        .map_err(|e| e.to_string())?;
    if selected.is_empty() {
        return Err("audit needs a complete nonempty original source census".into());
    }
    report.sources = selected
        .iter()
        .map(|u| AuditSource {
            path: u.canonical_path().to_owned(),
            raw_sha256: u.raw_sha256().into(),
            encoding: u.encoding().name().into(),
        })
        .collect();
    report.progress(request)?;
    let start = Instant::now();
    let original = Arc::new(VerifiedOriginalEnvironment::analyze_jvm_inputs(
        &request.jdk_home,
        &request.source_inputs,
        &request.source_files,
        &request.workspace.join("owned-original"),
    )?);
    report
        .timings_ms
        .insert("owned_original_javac".into(), start.elapsed().as_millis());
    let units = selected
        .iter()
        .map(|u| SourceUnit::read(u.canonical_path(), u.encoding()))
        .collect::<Result<Vec<_>, _>>()?;
    original.validate_input_plan(&request.source_inputs, &request.source_files)?;
    let plan = scaffold::plan(Arc::clone(&original), &units)?;
    report.non_callback_frontiers = plan
        .frontiers()
        .iter()
        .filter(|f| matches!(f, scaffold::Frontier::OriginalNativeMethod { .. }))
        .map(|f| format!("{f:?}"))
        .collect();
    report.rows = plan
        .callbacks()
        .iter()
        .map(|site| {
            let unit = units
                .iter()
                .find(|unit| unit.path() == site.source())
                .expect("scaffold retained exact original unit");
            AuditRow {
                id: site.id(),
                kind: format!("{:?}", site.kind()),
                source: site.source().to_owned(),
                raw_sha256: unit.raw_sha256(),
                encoding: unit.encoding().name().into(),
                original_owner_identity: format!("{:?}", site.owner()),
                original_declaration_identity: site.declaration().map(|d| format!("{d:?}")),
                original_range: site.original_range(),
                action_index: site.action_index(),
                callers: vec![],
                stages: [
                    "caller_metadata",
                    "selection",
                    "planning",
                    "metadata",
                    "binding",
                    "lowering",
                ]
                .into_iter()
                .map(|s| {
                    (
                        s.into(),
                        AuditStage::pending("shared preparation has not completed"),
                    )
                })
                .collect(),
            }
        })
        .collect();
    report.progress(request)?;
    let start = Instant::now();
    let expected = Arc::new(scaffold::compile_headers(
        &plan,
        &scaffold::JavacRequest {
            jdk_home: request.jdk_home.clone(),
            workspace: request.workspace.join("headers"),
            classpath: vec![],
        },
    )?);
    report
        .timings_ms
        .insert("header_javac".into(), start.elapsed().as_millis());
    report.definitions = expected
        .classes()
        .iter()
        .map(|(binary, bytes)| (binary.clone(), format!("{:x}", Sha256::digest(bytes))))
        .collect();
    if let Some(helper) = expected.cast_helpers().class_key() {
        helper.validate_in(&expected)?;
        let hash = report.definitions.get(helper.binary_name())
            .ok_or("authenticated helper is absent from the definition census")?;
        report.mechanical_definitions.insert(helper.binary_name().to_owned(), hash.clone());
    }
    report.tools = expected.tool_sha256().clone();
    report.metadata_dependencies = expected.dependency_sha256().clone();
    let outcome = inspect_expected(request, &original, &expected, report);
    // Run both bookends even after a diagnostic-stage failure.
    let first = original.validate_input_plan(&request.source_inputs, &request.source_files);
    let second = expected.plan().validate_unchanged();
    let failures = [first.err(), second.err()]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>();
    if !failures.is_empty() {
        return Err(format!("audit input bookends: {}", failures.join("; ")));
    }
    report.final_inputs_unchanged = true;
    outcome
}
fn inspect_expected(
    request: &JvmAuditRequest,
    original: &Arc<VerifiedOriginalEnvironment>,
    expected: &Arc<ExpectedDefinitionClosure>,
    report: &mut JvmAuditReport,
) -> Result<(), String> {
    let start = Instant::now();
    let callers = crate::jvm_callback_emit::CallerSiteCensus::build(expected)
        .map_err(|e| format!("{}: {}", e.code(), e.detail()))?;
    for (row, site) in report.rows.iter_mut().zip(expected.plan().callbacks()) {
        if let Ok(observed) = callers.observed_for_site(site) {
            row.callers = observed
                .iter()
                .map(|c| AuditCaller {
                    binary_name: c.caller_binary().into(),
                    method_name: c.method_name().into(),
                    method_descriptor: c.method_descriptor().into(),
                    bci: c.bci(),
                })
                .collect();
        }
        match callers.for_site(site) {
            Ok(calls) => {
                row.callers = calls
                    .iter()
                    .map(|c| AuditCaller {
                        binary_name: c.caller_binary().into(),
                        method_name: c.method_name().into(),
                        method_descriptor: c.method_descriptor().into(),
                        bci: c.bci(),
                    })
                    .collect();
                row.stages
                    .insert("caller_metadata".into(), AuditStage::ok());
            }
            Err(e) => {
                row.stages.insert(
                    "caller_metadata".into(),
                    AuditStage::failed(e.code(), e.detail()),
                );
            }
        }
    }
    report
        .timings_ms
        .insert("caller_census".into(), start.elapsed().as_millis());
    report.progress(request)?;
    let legacy_request = crate::jvm_component::Request {
        source_files: request.source_files.clone(),
        jdk_home: request.jdk_home.clone(),
        workspace: request.workspace.clone(),
        canonical_owner: String::new(),
        methods: vec![],
    };
    let start = Instant::now();
    crate::jvm_component::with_prepared_callbacks(&legacy_request, original, expected, |frame| {
        report.timings_ms.insert(
            "shared_preparation_and_proof".into(),
            start.elapsed().as_millis(),
        );
        for (phase, elapsed) in &frame.prepare_timings_ms {
            report
                .timings_ms
                .insert(format!("prepare_{phase}"), *elapsed);
        }
        let start = Instant::now();
        let session = crate::jvm_callback_selection::SelectorSession::new(
            &frame.context.support_program,
            expected,
        )
        .map_err(|e| format!("{}: {}", e.code(), e.detail()))?;
        let selected = session.select_each();
        if selected.len() != report.rows.len()
            || selected
                .iter()
                .zip(&report.rows)
                .any(|(s, r)| s.site.id() != r.id)
        {
            return Err("all-manifest selection census mismatch".into());
        }
        report
            .timings_ms
            .insert("selection".into(), start.elapsed().as_millis());
        let start = Instant::now();
        let mut bodies = Vec::with_capacity(selected.len());
        for (ordinal, selected) in selected.iter().enumerate() {
            let row = &mut report.rows[ordinal];
            let body = match &selected.result {
                Err(e) => {
                    row.stages
                        .insert("selection".into(), AuditStage::failed(e.code(), e.detail()));
                    None
                }
                Ok(s) => {
                    row.stages.insert("selection".into(), AuditStage::ok());
                    match BodyPlan::build(BodyInput {
                        unit: s.unit,
                        environment: original,
                        queries: Some(frame.queries),
                        program: &frame.context.support_program,
                        owner: s.owner,
                        fragment: s.fragment,
                        context: &s.context,
                        world: frame.world,
                        census: frame.census,
                        provenance: Some(frame.provenance),
                    }) {
                        Ok(body) => {
                            let mut stage = AuditStage::ok();
                            for f in body.frontiers() {
                                stage.status = "frontier".into();
                                stage.diagnostics.push(diagnostic(f.code(), f.detail()));
                            }
                            row.stages.insert("planning".into(), stage);
                            Some(body)
                        }
                        Err(e) => {
                            row.stages.insert(
                                "planning".into(),
                                AuditStage::failed(e.code(), e.detail()),
                            );
                            None
                        }
                    }
                }
            };
            bodies.push(body);
            if ordinal % 10 == 0 {
                report.progress(request)?;
            }
        }
        report
            .timings_ms
            .insert("body_planning".into(), start.elapsed().as_millis());
        report.progress(request)?;
        let start = Instant::now();
        let metadata = bodies
            .iter()
            .zip(&mut report.rows)
            .map(|(body, row)| {
                body.as_ref().and_then(|body| {
                    match MetadataPlan::for_bodies(frame.census, &[body]) {
                        Ok(metadata) => {
                            row.stages.insert("metadata".into(), AuditStage::ok());
                            Some(metadata)
                        }
                        Err(e) => {
                            row.stages.insert(
                                "metadata".into(),
                                AuditStage::failed(e.code(), e.detail()),
                            );
                            None
                        }
                    }
                })
            })
            .collect::<Vec<_>>();
        let mut bound = Vec::new();
        for ((body, metadata), row) in bodies.iter().zip(&metadata).zip(&mut report.rows) {
            if let (Some(body), Some(metadata)) = (body, metadata) {
                if !body.frontiers().is_empty() {
                    continue;
                }
                match BoundBodyPlan::bind(body, metadata) {
                    Ok(plan) => {
                        row.stages.insert("binding".into(), AuditStage::ok());
                        bound.push((row.id, plan));
                    }
                    Err(e) => {
                        row.stages
                            .insert("binding".into(), AuditStage::failed(e.code(), e.detail()));
                    }
                }
            }
        }
        report
            .timings_ms
            .insert("metadata_and_binding".into(), start.elapsed().as_millis());
        report.progress(request)?;
        let start = Instant::now();
        if !bound.is_empty() {
            let context = frame.context;
            let lowered = crate::lower::audit_jvm_operation_bodies(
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
            if lowered.global.diagnostics().has_errors() {
                report.global_diagnostics.push(diagnostic(
                    "jvm_audit_lowering_global",
                    format!("{:?}", lowered.global.diagnostics()),
                ));
            }
            let mut seen = std::collections::BTreeSet::new();
            for result in lowered.bodies {
                if !seen.insert(result.id) {
                    return Err("duplicate per-body lowering result".into());
                }
                let row = report
                    .rows
                    .iter_mut()
                    .find(|r| r.id == result.id)
                    .ok_or("unknown per-body lowering result")?;
                let mut stage = match &result.lowered {
                    Ok(_) => AuditStage::ok(),
                    Err(e) => AuditStage::failed(e.code, e.detail.clone()),
                };
                for issue in result.issues {
                    stage.status = "frontier".into();
                    stage.diagnostics.push(AuditDiagnostic {
                        code: issue.code.into(),
                        detail: format!("{:?}", issue.evidence),
                        ir_path: Some(issue.path),
                    });
                }
                row.stages.insert("lowering".into(), stage);
            }
            if lowered.global.diagnostics().has_errors() == false && seen.len() != bound.len() {
                return Err("missing per-body lowering result without global blocker".into());
            }
        }
        report
            .timings_ms
            .insert("body_lowering".into(), start.elapsed().as_millis());
        for row in &mut report.rows {
            let failed = row
                .stages
                .iter()
                .filter(|(_, s)| s.status == "frontier")
                .map(|(k, _)| k.as_str())
                .collect::<Vec<_>>()
                .join(", ");
            for stage in row
                .stages
                .values_mut()
                .filter(|s| s.status == "not_attempted")
            {
                stage.not_attempted_reason = Some(if failed.is_empty() {
                    "global preparation or lowering blocker".into()
                } else {
                    format!("blocked by {failed}")
                });
            }
        }
        report.progress(request)?;
        Ok(())
    })
}
