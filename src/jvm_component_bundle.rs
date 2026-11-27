//! Owned production orchestration for the existing JVM callback compiler.
//! Public selection data requests work; it never constructs compiler authority.
use crate::{
    jvm_component::{Request, compile_selected_callbacks},
    jvm_source_scaffold::{self as scaffold, CallbackSite, SourceUnit},
    original_java_authority::VerifiedOriginalEnvironment,
    source_input::LoadedSourcePlan,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::Write,
    ops::Range,
    path::{Component, Path, PathBuf},
    sync::Arc,
};

/// Schema-versioned syntax demand. All fields are compared with the manifest
/// produced by a fresh owned analysis; none is an executable receipt.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct CallbackIdentity {
    pub source: PathBuf,
    pub raw_sha256: String,
    pub encoding: String,
    pub kind: String,
    pub original_owner_identity: String,
    pub original_declaration_identity: Option<String>,
    pub original_range: Range<usize>,
    pub action_index: Option<usize>,
    pub argument_index: Option<usize>,
    pub chain_kind: Option<String>,
    pub constructor_descriptor: Option<String>,
    /// Optional current-manifest consistency check; never a selector by itself.
    pub id: Option<u32>,
}
impl CallbackIdentity {
    fn same_site(&self, actual: &Self) -> bool {
        let mut expected = self.clone();
        expected.id = actual.id;
        expected == *actual && self.id.is_none_or(|id| Some(id) == actual.id)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CallbackSelectionManifest {
    pub schema: u32,
    pub callbacks: Vec<CallbackIdentity>,
}
impl CallbackSelectionManifest {
    pub fn validate(&self) -> Result<(), String> {
        if self.schema != 1 {
            return Err("unsupported callback selection schema".into());
        }
        validate_requests(&self.callbacks)
    }
}
#[derive(Debug, Clone)]
pub enum CallbackSelection {
    All,
    /// Requested bodies must all compile. Every omitted callback stays an
    /// explicit runtime error, and the bundle remains diagnostic in scope.
    SelectedDiagnostic(Vec<CallbackIdentity>),
}
#[derive(Debug, Clone)]
pub struct CallbackComponentRequest {
    pub source_inputs: Arc<LoadedSourcePlan>,
    pub source_files: Vec<PathBuf>,
    pub jdk_home: PathBuf,
    pub workspace: PathBuf,
    pub selection: CallbackSelection,
}

/// Discover exact original callback requests without compiling headers or bodies.
/// The returned identities are request data, never executable authority.
#[derive(Debug, Clone)]
pub struct CallbackManifestRequest {
    pub source_inputs: Arc<LoadedSourcePlan>,
    pub source_files: Vec<PathBuf>,
    pub jdk_home: PathBuf,
    pub workspace: PathBuf,
}

/// Immutable generated transport, not a Rust-compilation or parity verdict.
/// Class assets are the compiler's authenticated expected definitions only.
pub struct CallbackBundle {
    rust: String,
    assets: BTreeMap<PathBuf, Arc<[u8]>>,
    manifest: serde_json::Value,
    protected_roots: Vec<PathBuf>,
}
impl CallbackBundle {
    pub fn rust(&self) -> &str {
        &self.rust
    }
    pub fn manifest(&self) -> &serde_json::Value {
        &self.manifest
    }
    pub fn assets(&self) -> &BTreeMap<PathBuf, Arc<[u8]>> {
        &self.assets
    }

    /// Create a fresh output directory. The ready manifest is published LAST;
    /// any failed write leaves an incomplete directory without a ready manifest.
    pub fn write_to(&self, output: impl AsRef<Path>) -> Result<(), String> {
        let output = fresh_location(output.as_ref(), &self.protected_roots)?;
        for path in self.assets.keys() {
            validate_asset_path(path)?;
        }
        create_private_directory(&output)?;
        write_new(&output.join("component.rs"), self.rust.as_bytes())?;
        for (relative, bytes) in &self.assets {
            let path = output.join(relative);
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            write_new(&path, bytes)?;
        }
        // Authenticate materialized output before the ready marker. The writer
        // never accepts externally supplied class or Rust bytes.
        if digest(&fs::read(output.join("component.rs")).map_err(|e| e.to_string())?)
            != digest(self.rust.as_bytes())
        {
            return Err("materialized component Rust differs".into());
        }
        for (relative, bytes) in &self.assets {
            if digest(&fs::read(output.join(relative)).map_err(|e| e.to_string())?) != digest(bytes)
            {
                return Err("materialized class asset differs".into());
            }
        }
        let mut manifest = serde_json::to_vec_pretty(&self.manifest).map_err(|e| e.to_string())?;
        manifest.push(b'\n');
        // A failed manifest write must not leave a ready-looking partial file.
        let temporary = output.join(".component-manifest.pending");
        write_new(&temporary, &manifest)?;
        fs::rename(&temporary, output.join("component-manifest.json"))
            .map_err(|e| e.to_string())?;
        Ok(())
    }
}

fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
fn write_new(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let mut file = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(path)
        .map_err(|e| format!("write {}: {e}", path.display()))?;
    file.write_all(bytes)
        .and_then(|()| file.sync_all())
        .map_err(|e| format!("write {}: {e}", path.display()))
}
fn create_private_directory(path: &Path) -> Result<(), String> {
    let mut builder = fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder
        .create(path)
        .map_err(|e| format!("fresh directory {}: {e}", path.display()))
}
fn fresh_location(path: &Path, protected: &[PathBuf]) -> Result<PathBuf, String> {
    if fs::symlink_metadata(path).is_ok() {
        return Err(format!("directory must be fresh: {}", path.display()));
    }
    let name = path
        .file_name()
        .ok_or("fresh directory needs a file name")?;
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let destination = parent
        .canonicalize()
        .map_err(|e| format!("fresh directory parent: {e}"))?
        .join(name);
    if protected
        .iter()
        .any(|root| destination.starts_with(root) || root.starts_with(&destination))
    {
        return Err("component workspace/output overlaps original input or JDK directory".into());
    }
    Ok(destination)
}
fn validate_asset_path(path: &Path) -> Result<(), String> {
    if path.as_os_str().is_empty()
        || !path.components().all(|c| matches!(c, Component::Normal(_)))
        || !path.starts_with("jvm-classes")
        || path.extension().is_none_or(|e| e != "class")
    {
        return Err(format!(
            "invalid component class asset path: {}",
            path.display()
        ));
    }
    Ok(())
}
fn validate_requests(requests: &[CallbackIdentity]) -> Result<(), String> {
    if requests.is_empty() {
        return Err("selected diagnostic component needs at least one exact callback".into());
    }
    for (i, request) in requests.iter().enumerate() {
        if requests[..i].iter().any(|other| {
            let mut a = other.clone();
            let mut b = request.clone();
            a.id = None;
            b.id = None;
            a == b
        }) {
            return Err("duplicate callback selection request".into());
        }
    }
    Ok(())
}
fn identity(site: &CallbackSite, units: &[SourceUnit]) -> Result<CallbackIdentity, String> {
    let unit = units
        .iter()
        .find(|u| u.path() == site.source())
        .ok_or("callback source absent from original census")?;
    Ok(CallbackIdentity {
        source: site.source().to_owned(),
        raw_sha256: unit.raw_sha256(),
        encoding: unit.encoding().name().into(),
        kind: format!("{:?}", site.kind()),
        original_owner_identity: format!("{:?}", site.owner()),
        original_declaration_identity: site.declaration().map(|d| format!("{d:?}")),
        original_range: site.original_range(),
        action_index: site.action_index(),
        argument_index: site.argument_index(),
        chain_kind: site.chain_kind().map(|k| format!("{k:?}")),
        constructor_descriptor: site.constructor_descriptor().map(str::to_owned),
        id: Some(site.id()),
    })
}
fn choose(
    selection: &CallbackSelection,
    callbacks: &[CallbackIdentity],
) -> Result<Vec<u32>, String> {
    match selection {
        CallbackSelection::All => callbacks
            .iter()
            .map(|c| {
                c.id.ok_or_else(|| "compiler manifest callback missing ID".into())
            })
            .collect(),
        CallbackSelection::SelectedDiagnostic(requests) => {
            validate_requests(requests)?;
            let mut ids = BTreeSet::new();
            let mut ordered = Vec::new();
            for request in requests {
                let matches = callbacks
                    .iter()
                    .filter(|actual| request.same_site(actual))
                    .collect::<Vec<_>>();
                if matches.len() != 1 {
                    return Err(format!(
                        "callback demand does not match exactly one original site: {} {:?}",
                        request.source.display(),
                        request.original_range
                    ));
                }
                let id = matches[0]
                    .id
                    .ok_or("compiler manifest callback missing ID")?;
                if !ids.insert(id) {
                    return Err("callback selected more than once".into());
                }
                ordered.push(id);
            }
            Ok(ordered)
        }
    }
}

struct CallbackManifestFrame<'a> {
    original: &'a Arc<VerifiedOriginalEnvironment>,
    plan: &'a scaffold::ForwardingHeaderPlan,
    units: &'a [SourceUnit],
    callbacks: &'a [CallbackIdentity],
    protected: &'a [PathBuf],
    workspace: &'a Path,
}

fn validate_census(callbacks: &[CallbackIdentity]) -> Result<(), String> {
    let mut unique = BTreeSet::new();
    for callback in callbacks {
        let id = callback
            .id
            .ok_or("compiler callback manifest is missing ID")?;
        if !unique.insert(id) {
            return Err("duplicate compiler callback manifest ID".into());
        }
    }
    Ok(())
}

fn with_callback_manifest<T>(
    request: &CallbackManifestRequest,
    run: impl FnOnce(CallbackManifestFrame<'_>) -> Result<T, String>,
) -> Result<T, String> {
    let mut original_guard = None;
    let outcome = (|| {
        request
            .source_inputs
            .validate_unchanged()
            .map_err(|e| e.to_string())?;
        let selected_units = request
            .source_inputs
            .select(&request.source_files)
            .map_err(|e| e.to_string())?;
        if selected_units.is_empty() {
            return Err("callback manifest requires a nonempty original source census".into());
        }
        let mut protected = vec![request.jdk_home.canonicalize().map_err(|e| e.to_string())?];
        for unit in request.source_inputs.units() {
            protected.push(
                unit.canonical_path()
                    .parent()
                    .ok_or("original source has no parent")?
                    .to_owned(),
            );
        }
        protected.sort();
        protected.dedup();
        let workspace = fresh_location(&request.workspace, &protected)?;
        create_private_directory(&workspace)?;
        let original = Arc::new(VerifiedOriginalEnvironment::analyze_jvm_inputs(
            &request.jdk_home,
            &request.source_inputs,
            &request.source_files,
            &workspace.join("owned-original"),
        )?);
        original_guard = Some(Arc::clone(&original));
        let units = selected_units
            .iter()
            .map(|unit| SourceUnit::read(unit.canonical_path(), unit.encoding()))
            .collect::<Result<Vec<_>, _>>()?;
        original.validate_input_plan(&request.source_inputs, &request.source_files)?;
        let plan = scaffold::plan(Arc::clone(&original), &units)?;
        let callbacks = plan
            .callbacks()
            .iter()
            .map(|site| identity(site, &units))
            .collect::<Result<Vec<_>, _>>()?;
        validate_census(&callbacks)?;
        run(CallbackManifestFrame {
            original: &original,
            plan: &plan,
            units: &units,
            callbacks: &callbacks,
            protected: &protected,
            workspace: &workspace,
        })
    })();
    let mut failures = Vec::new();
    if let Err(e) = request.source_inputs.validate_unchanged() {
        failures.push(e.to_string());
    }
    if let Some(original) = original_guard {
        if let Err(e) = original.validate_unchanged() {
            failures.push(e);
        }
    }
    finish_bookends(outcome, failures)
}

fn finish_bookends<T>(outcome: Result<T, String>, failures: Vec<String>) -> Result<T, String> {
    if failures.is_empty() {
        outcome
    } else {
        Err(match outcome {
            Ok(_) => failures.join("\n"),
            Err(e) => format!("{e}\n{}", failures.join("\n")),
        })
    }
}

/// Return the complete genuine callback census, even when some bodies or native
/// declarations are unsupported. No headers, body plans or Rust are compiled.
/// An empty census is valid discovery data; selecting an empty component is not.
pub fn discover_callbacks(
    request: &CallbackManifestRequest,
) -> Result<CallbackSelectionManifest, String> {
    with_callback_manifest(request, |frame| {
        Ok(CallbackSelectionManifest {
            schema: 1,
            callbacks: frame.callbacks.to_vec(),
        })
    })
}

/// Compile through the existing selected SOURCE callback emitter exactly once.
/// Selection requests never construct or replace an original compiler receipt.
pub fn compile_callbacks(request: &CallbackComponentRequest) -> Result<CallbackBundle, String> {
    let manifest_request = CallbackManifestRequest {
        source_inputs: Arc::clone(&request.source_inputs),
        source_files: request.source_files.clone(),
        jdk_home: request.jdk_home.clone(),
        workspace: request.workspace.clone(),
    };
    let mut expected_guard = None;
    let outcome = with_callback_manifest(&manifest_request, |frame| {
        let CallbackManifestFrame {
            original,
            plan,
            units,
            callbacks,
            protected,
            workspace,
        } = frame;
        if callbacks.is_empty() {
            return Err("callback component has no original callbacks".into());
        }
        let non_callback_frontiers = plan
            .frontiers()
            .iter()
            .filter(|f| matches!(f, scaffold::Frontier::OriginalNativeMethod { .. }))
            .map(|f| format!("{f:?}"))
            .collect::<Vec<_>>();
        let all = matches!(&request.selection, CallbackSelection::All);
        if all && !non_callback_frontiers.is_empty() {
            return Err(format!(
                "all-callback component has non-callback frontiers: {non_callback_frontiers:?}"
            ));
        }
        let ids = choose(&request.selection, callbacks)?;
        let original_observations_sha256 = digest(original.observations().as_bytes());
        let header_sources = plan
            .sources()
            .iter()
            .map(|source| {
                (
                    source.relative_path().to_owned(),
                    digest(source.text().as_bytes()),
                )
            })
            .collect::<BTreeMap<_, _>>();
        let expected = Arc::new(scaffold::compile_headers(
            plan,
            &scaffold::JavacRequest {
                jdk_home: request.jdk_home.clone(),
                workspace: workspace.join("headers"),
                classpath: vec![],
            },
        )?);
        expected_guard = Some(Arc::clone(&expected));
        let compiled = compile_selected_callbacks(
            &Request {
                source_files: request.source_files.clone(),
                jdk_home: request.jdk_home.clone(),
                workspace: workspace.join("compiler"),
                canonical_owner: String::new(),
                methods: vec![],
            },
            Arc::clone(original),
            Arc::clone(&expected),
            &ids,
        )?;
        let selected_ids = ids.iter().copied().collect::<BTreeSet<_>>();
        let unbound = callbacks
            .iter()
            .filter(|c| !selected_ids.contains(&c.id.unwrap()))
            .cloned()
            .collect::<Vec<_>>();
        let expected_unbound = unbound
            .iter()
            .map(|c| c.id.unwrap())
            .collect::<BTreeSet<_>>();
        let actual_unbound = compiled
            .unbound_callbacks
            .iter()
            .copied()
            .collect::<BTreeSet<_>>();
        if expected_unbound != actual_unbound
            || actual_unbound.len() != compiled.unbound_callbacks.len()
        {
            return Err("emitted unbound callbacks differ from exact manifest complement".into());
        }
        if all && !unbound.is_empty() {
            return Err("all-callback component retained unbound callbacks".into());
        }
        for path in compiled.assets.keys() {
            validate_asset_path(path)?;
        }
        let asset_hashes = compiled
            .assets
            .iter()
            .map(|(path, bytes)| (path.clone(), digest(bytes)))
            .collect::<BTreeMap<_, _>>();
        let definitions = expected
            .classes()
            .iter()
            .map(|(name, bytes)| (name.clone(), digest(bytes)))
            .collect::<BTreeMap<_, _>>();
        let sources = units.iter().map(|unit| serde_json::json!({"path":unit.path(),"raw_sha256":unit.raw_sha256(),"encoding":unit.encoding().name()})).collect::<Vec<_>>();
        let selected_callbacks = callbacks
            .iter()
            .filter(|c| selected_ids.contains(&c.id.unwrap()))
            .cloned()
            .collect::<Vec<_>>();
        let manifest = serde_json::json!({
            "schema":1,"scope":if all {"all_callbacks"} else {"selected_diagnostic"},
            "status":if all {"generated_all_callbacks_not_execution_acceptance"} else {"generated_selected_diagnostic"},
            "whole_cli_accepted":false,"rust_compilation":"not_attempted","behavioral_parity":"not_attempted",
            "sources":sources,"original_observations_sha256":original_observations_sha256,"owned_helper_source_sha256":digest(include_bytes!("original_java_authority/OwnedBindingAnalysis.java")),"header_sources":header_sources,"callbacks":callbacks,"selected_callbacks":selected_callbacks,"unbound_callbacks":unbound,
            "non_callback_frontiers":non_callback_frontiers,"definitions":definitions,
            "functional_bodies":compiled.functional_bodies,
            "tools":expected.tool_sha256(),"metadata_dependencies":expected.dependency_sha256(),
            "header_javac_arguments":expected.javac_arguments().iter().map(|a|a.to_string_lossy().into_owned()).collect::<Vec<_>>(),
            "assets":asset_hashes,"component_sha256":digest(compiled.rust.as_bytes()),
            "runtime_contract":"java2rust-jvm scoped authenticated callbacks; runtime bytes require external build provenance",
            "final_inputs_unchanged":true
        });
        Ok(CallbackBundle {
            rust: compiled.rust,
            assets: compiled.assets,
            manifest,
            protected_roots: protected.to_vec(),
        })
    });
    // Header tool/dependency bookends also run after compilation errors. Shared
    // discovery has already performed every available source/original bookend.
    let mut failures = Vec::new();
    if let Some(expected) = expected_guard {
        if let Err(e) = expected.plan().validate_unchanged() {
            failures.push(e);
        }
        for (path, expected_digest) in expected
            .tool_sha256()
            .iter()
            .chain(expected.dependency_sha256())
        {
            match fs::read(path) {
                Ok(bytes) if digest(&bytes) == *expected_digest => {}
                _ => failures.push(format!(
                    "component header tool/dependency changed: {}",
                    path.display()
                )),
            }
        }
    }
    finish_bookends(outcome, failures)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn site() -> CallbackIdentity {
        CallbackIdentity {
            source: "/original/Probe.java".into(),
            raw_sha256: "a".repeat(64),
            encoding: "UTF-8".into(),
            kind: "MethodBody".into(),
            original_owner_identity: "exact-owner".into(),
            original_declaration_identity: Some("exact-declaration".into()),
            original_range: 10..30,
            action_index: None,
            argument_index: None,
            chain_kind: None,
            constructor_descriptor: None,
            id: Some(7),
        }
    }
    #[test]
    fn demands_require_exact_site_and_optional_id_cannot_replace_it() {
        let actual = site();
        let mut no_id = actual.clone();
        no_id.id = None;
        assert_eq!(
            choose(
                &CallbackSelection::SelectedDiagnostic(vec![no_id]),
                &[actual.clone()]
            )
            .unwrap(),
            vec![7]
        );
        for bad in [
            {
                let mut x = actual.clone();
                x.raw_sha256 = "b".repeat(64);
                x
            },
            {
                let mut x = actual.clone();
                x.original_range = 11..30;
                x
            },
            {
                let mut x = actual.clone();
                x.original_declaration_identity = None;
                x
            },
            {
                let mut x = actual.clone();
                x.id = Some(8);
                x
            },
        ] {
            assert!(
                choose(
                    &CallbackSelection::SelectedDiagnostic(vec![bad]),
                    &[actual.clone()]
                )
                .is_err()
            );
        }
        assert!(
            choose(
                &CallbackSelection::SelectedDiagnostic(vec![actual.clone(), actual.clone()]),
                &[actual]
            )
            .is_err()
        );
    }
    #[test]
    fn selection_schema_and_asset_paths_fail_closed() {
        assert!(
            CallbackSelectionManifest {
                schema: 2,
                callbacks: vec![site()]
            }
            .validate()
            .is_err()
        );
        assert!(
            serde_json::from_value::<CallbackSelectionManifest>(
                serde_json::json!({"schema":1,"callbacks":[],"unexpected":true})
            )
            .is_err()
        );
        for path in [
            "../x.class",
            "/x.class",
            "jvm-classes/../x.class",
            "component.rs",
            "jvm-classes/x.txt",
            "",
        ] {
            assert!(validate_asset_path(Path::new(path)).is_err(), "{path}");
        }
        assert!(validate_asset_path(Path::new("jvm-classes/pkg/Probe.class")).is_ok());
    }
    #[test]
    fn failed_asset_write_never_publishes_a_ready_manifest() {
        let parent = std::env::temp_dir().join(format!(
            "jvm-bundle-writer-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&parent).unwrap();
        let mut assets = BTreeMap::new();
        assets.insert(
            PathBuf::from("jvm-classes/A.class"),
            Arc::<[u8]>::from(&b"class bytes"[..]),
        );
        // Both paths pass lexical checks, but a file cannot also be a parent.
        assets.insert(
            PathBuf::from("jvm-classes/A.class/B.class"),
            Arc::<[u8]>::from(&b"more bytes"[..]),
        );
        let bundle = CallbackBundle {
            rust: "// writer transport test".into(),
            assets,
            manifest: serde_json::json!({"schema":1}),
            protected_roots: vec![],
        };
        let output = parent.join("partial");
        assert!(bundle.write_to(&output).is_err());
        assert!(output.join("component.rs").is_file());
        assert!(!output.join("component-manifest.json").exists());
        let mut good = bundle;
        good.assets.remove(Path::new("jvm-classes/A.class/B.class"));
        let output = parent.join("complete");
        good.write_to(&output).unwrap();
        assert!(output.join("component-manifest.json").is_file());
        assert!(
            good.write_to(&output).is_err(),
            "existing output must not be overwritten"
        );
        fs::remove_dir_all(parent).unwrap();
    }
    #[test]
    fn discovery_empty_census_is_valid_but_selected_component_still_requires_work() {
        assert!(validate_census(&[]).is_ok());
        assert!(
            CallbackSelectionManifest {
                schema: 1,
                callbacks: vec![]
            }
            .validate()
            .is_err()
        );
        let first = site();
        let mut other = first.clone();
        other.original_range = 40..50;
        assert!(
            validate_census(&[first.clone(), other]).is_err(),
            "distinct sites must not share a compiler ID"
        );
        let mut missing = first;
        missing.id = None;
        assert!(validate_census(&[missing]).is_err());
        let error = finish_bookends::<()>(Err("stage failed".into()), vec!["post drift".into()])
            .unwrap_err();
        assert!(error.contains("stage failed") && error.contains("post drift"));
    }
}
