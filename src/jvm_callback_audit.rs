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
    pub functional_operations: Vec<u32>,
}
#[derive(Debug, Clone, Serialize)]
pub struct AuditSource {
    pub path: PathBuf,
    pub raw_sha256: String,
    pub encoding: String,
}
#[derive(Debug, Clone, Serialize)]
pub struct AuditFunctionalDefinition {
    pub source: PathBuf,
    pub raw_sha256: String,
    pub original_range: std::ops::Range<usize>,
    pub site_identity: String,
    pub body_operation: u32,
    pub callers: Vec<AuditCaller>,
}
#[derive(Debug, Clone, Serialize)]
pub struct AuditFunctionalBody {
    pub root_callback: u32,
    pub body_operation: u32,
    pub definition_binary: String,
    pub source: PathBuf,
    pub raw_sha256: String,
    pub original_range: std::ops::Range<usize>,
    pub stages: BTreeMap<String, AuditStage>,
}
fn merge_stage(target: &mut AuditStage, child: AuditStage) {
    if child.status != "ok" {
        target.status = "frontier".into();
        target.not_attempted_reason = None;
        target.diagnostics.extend(child.diagnostics);
    }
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
    pub functional_definitions: BTreeMap<String, Vec<AuditFunctionalDefinition>>,
    pub functional_bodies: Vec<AuditFunctionalBody>,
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

fn functional_cycle(edges: &BTreeMap<u32, Vec<u32>>) -> bool {
    fn visit(node: u32, edges: &BTreeMap<u32, Vec<u32>>, state: &mut BTreeMap<u32, u8>) -> bool {
        match state.get(&node) {
            Some(1) => return true,
            Some(2) => return false,
            _ => {}
        }
        state.insert(node, 1);
        if edges
            .get(&node)
            .is_some_and(|children| children.iter().any(|child| visit(*child, edges, state)))
        {
            return true;
        }
        state.insert(node, 2);
        false
    }
    let mut state = BTreeMap::new();
    edges.keys().any(|node| visit(*node, edges, &mut state))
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
        functional_definitions: BTreeMap::new(),
        functional_bodies: vec![],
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
        || report
            .functional_bodies
            .iter()
            .any(|body| body.stages.values().any(|stage| stage.status != "ok"))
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
fn reference_root_closure(
    root:usize,bodies:&[Option<BodyPlan<'_>>],children:&[Vec<BodyPlan<'_>>],report:&JvmAuditReport,
)->Result<Vec<usize>,crate::jvm_operation_plan::Frontier> {
    use crate::jvm_operation_plan::Frontier;
    let mut roots=vec![root];let mut at=0;
    while at<roots.len() {
        let index=roots[at];at+=1;
        let body=bodies[index].as_ref().ok_or_else(||Frontier::new("jvm_reference_dependency","original root body unavailable"))?;
        for body in std::iter::once(body).chain(children[index].iter()) {
            for target in body.reference_source_targets()? {
                let candidates=bodies.iter().enumerate().filter(|(i,b)|report.rows[*i].stages["planning"].status=="ok"
                    && b.as_ref().is_some_and(|b|b.complete_method_for(target))).map(|(i,_)|i).collect::<Vec<_>>();
                let [dependency]=candidates.as_slice() else{return Err(Frontier::new("jvm_reference_dependency",
                    format!("original Source target {} lacks one complete planned Rust body",target.original_name())))};
                // Source call graphs may be recursive: registration needs a
                // finite set of actual bodies, not repeated expansion.
                if !roots.contains(dependency){roots.push(*dependency);}
            }
        }
    }
    Ok(roots)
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
                functional_operations: vec![],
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
        let hash = report
            .definitions
            .get(helper.binary_name())
            .ok_or("authenticated helper is absent from the definition census")?;
        report
            .mechanical_definitions
            .insert(helper.binary_name().to_owned(), hash.clone());
    }
    let mut functional_operations = std::collections::BTreeSet::new();
    for key in expected.functional_helpers().methods() {
        if !functional_operations.insert(key.body_operation()) {
            return Err("duplicate authenticated functional operation".into());
        }
        key.owner().validate_in(&expected)?;
        let unit = units
            .iter()
            .find(|unit| unit.path() == key.source())
            .ok_or("functional catalog has a foreign source")?;
        if key.body_operation()
            < u32::try_from(report.rows.len()).map_err(|_| "callback count overflow")?
        {
            return Err("functional body operation overlaps original callbacks".into());
        }
        let binary = key.owner().binary_name().to_owned();
        let hash = report
            .definitions
            .get(&binary)
            .ok_or("functional helper absent from expected definitions")?
            .clone();
        report.mechanical_definitions.insert(binary.clone(), hash);
        report
            .functional_definitions
            .entry(binary)
            .or_default()
            .push(AuditFunctionalDefinition {
                source: key.source().to_owned(),
                raw_sha256: unit.raw_sha256(),
                original_range: key.original_site().source_span().start()
                    ..key.original_site().source_span().end(),
                site_identity: format!("{:?}", key.original_site()),
                body_operation: key.body_operation(),
                callers: key
                    .callers()
                    .iter()
                    .map(|caller| AuditCaller {
                        binary_name: caller.caller_binary().into(),
                        method_name: caller.method_name().into(),
                        method_descriptor: caller.method_descriptor().into(),
                        bci: caller.bci(),
                    })
                    .collect(),
            });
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
        // Every root owns a metadata closure. Child plans borrow the unchanged
        // original program and the root's stable lexical context, never a
        // fabricated callable. All closures share ONE lowering session below.
        let functional_planning_started = Instant::now();
        let mut children = Vec::with_capacity(bodies.len());
        let mut child_report_indices = Vec::with_capacity(bodies.len());
        for (ordinal, body) in bodies.iter().enumerate() {
            let mut plans = Vec::new();
            let mut indices = Vec::new();
            let Some(root) = body.as_ref() else {
                children.push(plans);
                child_report_indices.push(indices);
                continue;
            };
            if !root.frontiers().is_empty() {
                children.push(plans);
                child_report_indices.push(indices);
                continue;
            }
            let mut queue = root
                .functional_creations().map_err(|e| format!("{}: {}", e.code(), e.detail()))?
                .into_iter()
                .map(|creation| {
                    (
                        creation.expression(),
                        creation.site().clone(),
                        creation.body_operation(),
                        Vec::<u32>::new(),
                    )
                })
                .collect::<Vec<_>>();
            let mut seen = std::collections::BTreeMap::new();
            let mut dependency_edges: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
            let mut position = 0;
            while position < queue.len() {
                let (lambda, site, operation, ancestors) = queue[position].clone();
                position += 1;
                if ancestors.contains(&operation) {
                    merge_stage(
                        report.rows[ordinal].stages.get_mut("planning").unwrap(),
                        AuditStage::failed(
                            "jvm_functional_cycle",
                            "functional creation closure contains a cycle",
                        ),
                    );
                    continue;
                }
                if let Some(previous) = seen.insert(operation, site.clone()) {
                    if previous != site {
                        return Err("functional operation aliases distinct original sites".into());
                    }
                    continue; // A repeated dependency uses the SAME body, not an omitted algorithm.
                }
                report.rows[ordinal].functional_operations.push(operation);
                let (binary, definition) = report
                    .functional_definitions
                    .iter()
                    .find_map(|(binary, entries)| {
                        entries
                            .iter()
                            .find(|entry| entry.body_operation == operation)
                            .map(|entry| (binary.clone(), entry.clone()))
                    })
                    .ok_or("creation body operation is absent from the authenticated catalog")?;
                if definition.original_range
                    != (site.source_span().start()..site.source_span().end())
                {
                    return Err("functional creation site differs from catalog evidence".into());
                }
                let index = report.functional_bodies.len();
                report.functional_bodies.push(AuditFunctionalBody {
                    root_callback: report.rows[ordinal].id,
                    body_operation: operation,
                    definition_binary: binary,
                    source: definition.source,
                    raw_sha256: definition.raw_sha256,
                    original_range: definition.original_range,
                    stages: ["planning", "metadata", "binding", "lowering"]
                        .into_iter()
                        .map(|phase| {
                            (
                                phase.into(),
                                AuditStage::pending("functional body has not been planned"),
                            )
                        })
                        .collect(),
                });
                let planned = BodyPlan::build(BodyInput {
                    unit: root.unit(),
                    environment: original,
                    queries: Some(frame.queries),
                    program: &frame.context.support_program,
                    owner: root.owner(),
                    fragment: crate::jvm_operation_plan::BodyFragment::LambdaBody { lambda },
                    context: root.context(),
                    world: frame.world,
                    census: frame.census,
                    provenance: Some(frame.provenance),
                });
                match planned {
                    Ok(child) => {
                        let mut stage = AuditStage::ok();
                        for frontier in child.frontiers() {
                            merge_stage(
                                &mut stage,
                                AuditStage::failed(frontier.code(), frontier.detail()),
                            );
                        }
                        if stage.status == "ok" {
                            let mut path = ancestors;
                            path.push(operation);
                            for creation in child.functional_creations().map_err(|e| format!("{}: {}", e.code(), e.detail()))? {
                                dependency_edges
                                    .entry(operation)
                                    .or_default()
                                    .push(creation.body_operation());
                                queue.push((
                                    creation.expression(),
                                    creation.site().clone(),
                                    creation.body_operation(),
                                    path.clone(),
                                ));
                            }
                        }
                        report.functional_bodies[index]
                            .stages
                            .insert("planning".into(), stage.clone());
                        merge_stage(
                            report.rows[ordinal].stages.get_mut("planning").unwrap(),
                            stage,
                        );
                        plans.push(child);
                        indices.push(index);
                    }
                    Err(frontier) => {
                        let stage = AuditStage::failed(frontier.code(), frontier.detail());
                        report.functional_bodies[index]
                            .stages
                            .insert("planning".into(), stage.clone());
                        merge_stage(
                            report.rows[ordinal].stages.get_mut("planning").unwrap(),
                            stage,
                        );
                    }
                }
            }
            if functional_cycle(&dependency_edges) {
                merge_stage(
                    report.rows[ordinal].stages.get_mut("planning").unwrap(),
                    AuditStage::failed(
                        "jvm_functional_cycle",
                        "functional creation dependency graph is cyclic",
                    ),
                );
                for &index in &indices {
                    merge_stage(
                        report.functional_bodies[index]
                            .stages
                            .get_mut("planning")
                            .unwrap(),
                        AuditStage::failed(
                            "jvm_functional_cycle",
                            "functional body belongs to an unsupported cyclic closure",
                        ),
                    );
                }
            }
            children.push(plans);
            child_report_indices.push(indices);
        }
        report.timings_ms.insert(
            "functional_body_planning".into(),
            functional_planning_started.elapsed().as_millis(),
        );
        let source_closures=bodies.iter().enumerate().map(|(i,b)|b.as_ref().map(|_|reference_root_closure(i,&bodies,&children,report))).collect::<Vec<_>>();
        let start = Instant::now();
        let metadata = bodies
            .iter()
            .enumerate()
            .map(|(ordinal, body)| {
                body.as_ref().and_then(|body| {
                    if !report.rows[ordinal].functional_operations.is_empty()
                        && report.rows[ordinal].stages["planning"].status != "ok"
                    {
                        report.rows[ordinal].stages.insert(
                            "metadata".into(),
                            AuditStage::pending("functional body planning failed"),
                        );
                        return None;
                    }
                    let roots=match source_closures[ordinal].as_ref().unwrap() {
                        Ok(roots)=>roots,
                        Err(error)=>{
                            report.rows[ordinal].stages.insert("metadata".into(),AuditStage::failed(error.code(),error.detail()));
                            return None;
                        }
                    };
                    let closure=roots.iter().flat_map(|&i|std::iter::once(bodies[i].as_ref().unwrap()).chain(children[i].iter())).collect::<Vec<_>>();
                    let stage;
                    let value = match MetadataPlan::for_bodies(frame.census, &closure) {
                        Ok(metadata) => {
                            stage = AuditStage::ok();
                            Some(metadata)
                        }
                        Err(error) => {
                            stage = AuditStage::failed(error.code(), error.detail());
                            None
                        }
                    };
                    report.rows[ordinal]
                        .stages
                        .insert("metadata".into(), stage.clone());
                    for &index in &child_report_indices[ordinal] {
                        report.functional_bodies[index]
                            .stages
                            .insert("metadata".into(), stage.clone());
                    }
                    value
                })
            })
            .collect::<Vec<_>>();
        let mut bound = Vec::new();
        let mut lowering_destinations = Vec::new();
        for (ordinal, (body, metadata)) in bodies.iter().zip(&metadata).enumerate() {
            let (Some(body), Some(metadata)) = (body, metadata) else {
                continue;
            };
            if report.rows[ordinal].stages["planning"].status != "ok" {
                continue;
            }
            let roots=source_closures[ordinal].as_ref().unwrap().as_ref().map_err(|e|format!("{}: {}",e.code(),e.detail()))?;
            let closure=roots.iter().flat_map(|&i|std::iter::once((bodies[i].as_ref().unwrap(),None)).chain(
                children[i].iter().zip(&child_report_indices[i]).map(|(child,index)|(child,Some(*index)))));
            let mut pending = Vec::new();
            let mut stage = AuditStage::ok();
            for (body, destination) in closure {
                match BoundBodyPlan::bind(body, metadata) {
                    Ok(plan) => pending.push((plan, destination)),
                    Err(error) => {
                        merge_stage(&mut stage, AuditStage::failed(error.code(), error.detail()))
                    }
                }
            }
            report.rows[ordinal]
                .stages
                .insert("binding".into(), stage.clone());
            for &index in &child_report_indices[ordinal] {
                report.functional_bodies[index]
                    .stages
                    .insert("binding".into(), stage.clone());
            }
            if stage.status == "ok" {
                for (plan, destination) in pending {
                    // Transport ordinals are diagnostics only; executable child
                    // IDs remain the opaque catalog body_operation above.
                    let diagnostic_id = u32::try_from(bound.len())
                        .map_err(|_| "audit diagnostic ordinal overflow")?;
                    bound.push((diagnostic_id, plan));
                    lowering_destinations.push((ordinal, destination));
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
                let (root, destination) = *lowering_destinations
                    .get(result.id as usize)
                    .ok_or("unknown per-body lowering diagnostic ordinal")?;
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
                if let Some(index) = destination {
                    let child=report.functional_bodies[index].stages.entry("lowering".into()).or_insert_with(AuditStage::ok);
                    if child.status=="not_attempted"{*child=AuditStage::ok();}
                    merge_stage(child,stage.clone());
                }
                let root_stage = report.rows[root]
                    .stages
                    .entry("lowering".into())
                    .or_insert_with(AuditStage::ok);
                if root_stage.status == "not_attempted" {
                    *root_stage = AuditStage::ok();
                }
                merge_stage(root_stage, stage);
            }
            if lowered.global.diagnostics().has_errors() == false && seen.len() != bound.len() {
                return Err("missing per-body lowering result without global blocker".into());
            }
        }
        report
            .timings_ms
            .insert("body_lowering".into(), start.elapsed().as_millis());
        for stages in report.rows.iter_mut().map(|row| &mut row.stages).chain(
            report
                .functional_bodies
                .iter_mut()
                .map(|row| &mut row.stages),
        ) {
            let failed = stages
                .iter()
                .filter(|(_, s)| s.status == "frontier")
                .map(|(k, _)| k.as_str())
                .collect::<Vec<_>>()
                .join(", ");
            for stage in stages.values_mut().filter(|s| s.status == "not_attempted") {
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

#[cfg(test)]
mod functional_closure_contracts {
    use super::*;
    #[test]
    fn shared_child_is_not_a_cycle_but_backedge_through_shared_child_is() {
        let mut edges = BTreeMap::from([(420, vec![421, 422]), (421, vec![423]), (422, vec![423])]);
        assert!(!functional_cycle(&edges));
        edges.insert(423, vec![422]);
        assert!(functional_cycle(&edges));
    }
    #[test]
    fn child_frontier_cannot_be_overwritten_by_later_clean_body() {
        let mut stage = AuditStage::ok();
        merge_stage(
            &mut stage,
            AuditStage::failed("actual_child", "unproved original operation"),
        );
        merge_stage(&mut stage, AuditStage::ok());
        assert_eq!(stage.status, "frontier");
        assert_eq!(stage.diagnostics.len(), 1);
    }
}
