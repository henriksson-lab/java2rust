use std::collections::HashMap;
use std::env;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use new_java2rust::output_markers;
use new_java2rust::source_input::{LoadedSourcePlan, SourceEncoding};
use new_java2rust::original_java_authority::OriginalTypeUnitRole;

fn main() -> ExitCode {
    let Some((args, source_policy)) = parse_args_with_source_inputs(env::args().skip(1)) else {
        eprintln!(
            "usage: new-java2rust [--context-dir dir] [--context-dir-emitted] [--context-source-summary-dir dir] [--context-dir-package dir:package.prefix] [--facts facts.txt] [--external-pack-manifest pack.txt] <file.java>\n       new-java2rust translate-batch --primary dir [--primary-file relative/or/absolute.java ...] [--emit-primary-file relative/or/absolute.java ...] [--diagnostic-output-primary-file relative/or/absolute.java ...] --out-dir dir [--generated-dir dir] [--jobs n, default 10] [--phase-events path] [--worker-events path] [--context-dir dir] [--context-dir-emitted] [--context-source-summary-dir dir] [--context-dir-package dir:package.prefix] [--facts facts.txt] [--external-pack-manifest pack.txt]\n       new-java2rust resolver-bench [--source-root mode:path] [--source-root-package mode:path:package.prefix] [--no-builtin-external-packs] [--builtin-external-pack name] [--facts facts.txt] [--external-pack-manifest pack.txt] <dir>\n       new-java2rust count-invalid-patterns <file.rs>"
        );
        eprintln!(
            "       new-java2rust emit-runtime-support <floating-point-display|lossless-java-text|checked-iterator|checked-enumeration|checked-properties|native-string-list-equals|java-path-argument|native-file|native-file-reference|native-path|native-print-writer-core|native-gzip-output|native-process|native-url|native-reflection|native-date-environment|native-date|class-initialization>"
        );
        eprintln!("       new-java2rust emit-runtime-assets <java-charset|java-text-case|java-date|java-net-url> <fresh-directory>");
        eprintln!("       Optional owned TYPE authority: JAVA2RUST_ORIGINAL_TYPE_ANALYSIS_JDK and JAVA2RUST_ORIGINAL_TYPE_ANALYSIS_WORKSPACE (no JVM analysis by default)");
        eprintln!(
            "       new-java2rust representation-cost <rust-file|src-directory|-> [--baseline path] [--weights file] [--sites]"
        );
        eprintln!("       new-java2rust jvm-audit --primary dir --jdk-home JDK19 --workspace fresh-directory --report report.json");
        eprintln!("       new-java2rust jvm-component --primary dir --jdk-home JDK19 --workspace fresh-directory --out-dir fresh-directory [--selection selection.json]");
        eprintln!("       new-java2rust jvm-callbacks --primary dir --jdk-home JDK19 --workspace fresh-directory --out manifest.json");
        eprintln!("Java source options: --source-encoding <UTF-8|ISO-8859-1> (default UTF-8), or --source-encodings-manifest <file> (complete discovery codec map)");
        return ExitCode::from(2);
    };

    let source_encoding = match &source_policy { CliSourceInputPolicy::Uniform(value) => *value, CliSourceInputPolicy::Manifest(_) => SourceEncoding::default() };

    if let Args::JvmAudit { primary_path, jdk_home, workspace, report_path } = args {
        return match run_jvm_audit(&primary_path, jdk_home, workspace, &report_path, &source_policy) {
            Ok(false) => ExitCode::SUCCESS,
            Ok(true) => ExitCode::from(1),
            Err(error) => { eprintln!("jvm-audit: {error}"); ExitCode::from(1) }
        };
    }

    if let Args::JvmComponent { primary_path, jdk_home, workspace, out_dir, selection } = args {
        return match run_jvm_component(&primary_path, jdk_home, workspace, &out_dir, selection.as_deref(), &source_policy) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => { eprintln!("jvm-component: {error}"); ExitCode::from(1) }
        };
    }

    if let Args::JvmCallbacks { primary_path, jdk_home, workspace, out } = args {
        return match run_jvm_callbacks(&primary_path, jdk_home, workspace, &out, &source_policy) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => { eprintln!("jvm-callbacks: {error}"); ExitCode::from(1) }
        };
    }

    if let Args::RepresentationCost {
        path,
        baseline,
        weights,
        sites,
    } = args
    {
        let run = || -> Result<String, String> {
            let weights = if let Some(path) = weights {
                new_java2rust::representation_cost::CostWeights::default().with_overrides(
                    &fs::read_to_string(&path).map_err(|e| format!("{path}: {e}"))?,
                )?
            } else {
                new_java2rust::representation_cost::CostWeights::default()
            };
            let report = new_java2rust::representation_cost::analyze_path(Path::new(&path))?;
            let previous = baseline
                .as_deref()
                .map(|path| new_java2rust::representation_cost::analyze_path(Path::new(path)))
                .transpose()?;
            Ok(report.render(&weights, previous.as_ref(), sites))
        };
        return match run() {
            Ok(report) => {
                print!("{report}");
                ExitCode::SUCCESS
            }
            Err(error) => {
                eprintln!("representation-cost: {error}");
                ExitCode::from(1)
            }
        };
    }

    if let Args::EmitRuntimeSupport { kind } = args {
        print!("{}", kind.emit_rust());
        return ExitCode::SUCCESS;
    }
    if let Args::EmitRuntimeAssets {
        bundle,
        destination,
    } = args
    {
        return match bundle.write_to(Path::new(&destination)) {
            Ok(()) => {
                println!(
                    "cargo-package\t{}\t{}",
                    bundle.cargo_package_name(),
                    bundle.cargo_relative_path()
                );
                for asset in bundle.files() {
                    println!("asset\t{}\t{}", asset.relative_path(), asset.bytes().len());
                }
                ExitCode::SUCCESS
            }
            Err(error) => {
                eprintln!("runtime asset export to {destination}: {error}");
                ExitCode::from(1)
            }
        };
    }
    if let Args::CountInvalidPatterns { rust_path } = args {
        return match fs::read_to_string(&rust_path) {
            Ok(rust) => {
                println!("{}", output_markers::count_invalid_patterns(&rust));
                ExitCode::SUCCESS
            }
            Err(err) => {
                eprintln!("failed to read {rust_path}: {err}");
                ExitCode::from(1)
            }
        };
    }

    if let Args::ResolverBench {
        root_path,
        external_inputs,
        source_roots,
    } = args
    {
        let mut config =
            new_java2rust::dependency_mode::DependencyModeConfig::for_primary_source_root(
                &root_path,
            );
        for source_root in source_roots {
            if source_root.package_prefixes.is_empty() {
                config.add_source_root(source_root.path, source_root.mode);
            } else {
                config.add_source_root_with_package_prefixes(
                    source_root.path,
                    source_root.mode,
                    source_root.package_prefixes,
                );
            }
        }
        config.set_source_encoding(source_encoding);
        if let CliSourceInputPolicy::Manifest(path) = &source_policy { config.set_source_encodings_manifest(path.clone()); }
        config.set_builtin_external_packs_enabled(external_inputs.enable_builtin_external_packs);
        let fact_diagnostics = match load_external_fact_providers(&external_inputs, &mut config) {
            Ok(diagnostics) => diagnostics,
            Err(err) => {
                eprintln!("{err}");
                return ExitCode::from(1);
            }
        };
        print_diagnostics(&fact_diagnostics);
        return match new_java2rust::resolver_benchmark::benchmark_java_resolver_config(&config) {
            Ok(report) => {
                println!(
                    "{}",
                    new_java2rust::resolver_benchmark::render_resolver_benchmark_report(&report)
                );
                ExitCode::SUCCESS
            }
            Err(err) => {
                eprintln!("failed to benchmark {root_path}: {err}");
                ExitCode::from(1)
            }
        };
    }

    if let Args::TranslateBatch {
        primary_path,
        primary_files,
        emit_primary_files,
        diagnostic_output_primary_files,
        out_dir,
        generated_dir,
        external_inputs,
        context_dirs,
        context_summary_dirs,
        context_dir_packages,
        context_dirs_are_emitted,
        jobs,
        phase_events_path,
        worker_events_path,
    } = args
    {
        return match run_translate_batch(
            &primary_path,
            &primary_files,
            &emit_primary_files,
            &diagnostic_output_primary_files,
            &out_dir,
            generated_dir.as_deref(),
            &external_inputs,
            &context_dirs,
            &context_summary_dirs,
            &context_dir_packages,
            context_dirs_are_emitted,
            jobs,
            phase_events_path.as_deref(),
            worker_events_path.as_deref(),
            &source_policy,
        ) {
            Ok(()) => ExitCode::SUCCESS,
            Err(err) => {
                eprintln!("{err}");
                ExitCode::from(1)
            }
        };
    }

    let Args::Translate {
        source_path,
        external_inputs,
        context_dirs,
        context_summary_dirs,
        context_dir_packages,
        context_dirs_are_emitted,
    } = args
    else {
        unreachable!();
    };

    let inputs = match load_translation_source_inputs(&[source_path.clone()], &context_dirs, &context_summary_dirs, &context_dir_packages, &source_policy) {
        Ok(inputs) => inputs, Err(error) => { eprintln!("{error}"); return ExitCode::from(1); }
    };
    let source = inputs.primary[0].source().to_owned();
    let (mut external_facts, fact_diagnostics) = match load_external_inputs(&external_inputs) {
        Ok(inputs) => inputs,
        Err(err) => {
            eprintln!("{err}");
            return ExitCode::from(1);
        }
    };

    let context_units = inputs.context;
    let summary_units = inputs.summaries;
    let input_plan = inputs.plan;
    let context_sources = context_units.iter().map(|(_, text)| text.clone()).collect::<Vec<_>>();
    let context_summary_sources = summary_units.iter().map(|(_, text)| text.clone()).collect::<Vec<_>>();
    let shared_environment = match install_owned_original_analysis(&mut external_facts, &inputs.compiled_paths, &input_plan, &source_policy, !context_summary_dirs.is_empty() || !context_dir_packages.is_empty()) {
        Ok(environment) => environment,
        Err(error) => { eprintln!("{error}"); return ExitCode::from(1); }
    };
    let original_types = match load_owned_original_type_selection(
        &[(PathBuf::from(&source_path), source.as_str())], &context_units, &summary_units,
        &input_plan, &source_policy, &external_facts, shared_environment.as_ref(),
    ) {
        Ok(context) => context,
        Err(error) => { eprintln!("{error}"); return ExitCode::from(1); }
    };
    let type_identities = original_types.as_ref().map(|owned| owned.units.iter()
        .map(|(path, role)| (Some(path.as_path()), *role)).collect::<Vec<_>>());
    let type_binding = original_types.as_ref().zip(type_identities.as_ref()).map(|(owned, units)|
        new_java2rust::OriginalTypeSelectionBinding { context: &owned.context, units });
    let translation = if context_sources.is_empty() && context_summary_sources.is_empty() {
        if let Some(binding) = type_binding {
            new_java2rust::translate_source_with_facts_and_original_type_context(&source, &external_facts, binding)
        } else {
            new_java2rust::translate_source_with_facts(&source, &external_facts)
        }
    } else if let Some(binding) = type_binding {
        new_java2rust::translate_source_with_context_sources_and_summary_sources_and_original_type_context(
            &source, &context_sources, &context_summary_sources, context_dirs_are_emitted, &external_facts, binding,
        )
    } else {
        new_java2rust::translate_source_with_context_sources_and_summary_sources(
            &source, &context_sources, &context_summary_sources, context_dirs_are_emitted, &external_facts,
        )
    };
    if let Err(error) = input_plan.validate_unchanged() { eprintln!("source input changed: {error}"); return ExitCode::from(1); }
    print_diagnostics(&fact_diagnostics);
    print_diagnostics(&translation.diagnostics);
    println!("{}", translation.rust);
    if fact_diagnostics.has_errors() || translation.diagnostics.has_errors() {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Args {
    JvmCallbacks {
        primary_path: String,
        jdk_home: PathBuf,
        workspace: PathBuf,
        out: PathBuf,
    },
    JvmComponent {
        primary_path: String,
        jdk_home: PathBuf,
        workspace: PathBuf,
        out_dir: PathBuf,
        selection: Option<PathBuf>,
    },
    JvmAudit {
        primary_path: String,
        jdk_home: PathBuf,
        workspace: PathBuf,
        report_path: PathBuf,
    },
    RepresentationCost {
        path: String,
        baseline: Option<String>,
        weights: Option<String>,
        sites: bool,
    },
    EmitRuntimeSupport {
        kind: new_java2rust::RuntimeSupport,
    },
    EmitRuntimeAssets {
        bundle: new_java2rust::runtime_assets::RuntimeBundle,
        destination: String,
    },
    Translate {
        source_path: String,
        external_inputs: ExternalInputPaths,
        context_dirs: Vec<String>,
        context_summary_dirs: Vec<String>,
        context_dir_packages: Vec<ContextDirPackage>,
        context_dirs_are_emitted: bool,
    },
    TranslateBatch {
        primary_path: String,
        primary_files: Vec<String>,
        emit_primary_files: Vec<String>,
        diagnostic_output_primary_files: Vec<String>,
        out_dir: String,
        generated_dir: Option<String>,
        external_inputs: ExternalInputPaths,
        context_dirs: Vec<String>,
        context_summary_dirs: Vec<String>,
        context_dir_packages: Vec<ContextDirPackage>,
        context_dirs_are_emitted: bool,
        jobs: usize,
        phase_events_path: Option<String>,
        worker_events_path: Option<String>,
    },
    ResolverBench {
        root_path: String,
        external_inputs: ExternalInputPaths,
        source_roots: Vec<CliSourceRoot>,
    },
    CountInvalidPatterns {
        rust_path: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct CliSourceRoot {
    mode: new_java2rust::dependency_mode::DependencyMode,
    path: String,
    package_prefixes: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ContextDirPackage {
    path: String,
    package_prefix: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ExternalInputPaths {
    facts_paths: Vec<String>,
    pack_manifest_paths: Vec<String>,
    builtin_pack_names: Vec<String>,
    enable_builtin_external_packs: bool,
}

impl Default for ExternalInputPaths {
    fn default() -> Self {
        Self {
            facts_paths: Vec::new(),
            pack_manifest_paths: Vec::new(),
            builtin_pack_names: Vec::new(),
            enable_builtin_external_packs: true,
        }
    }
}

#[cfg(test)]
fn parse_args(args: impl Iterator<Item = String>) -> Option<Args> {
    parse_args_with_encoding(args).map(|(args, _)| args)
}

fn parse_args_with_encoding(args: impl Iterator<Item = String>) -> Option<(Args, SourceEncoding)> {
    let (command, policy) = parse_args_with_source_inputs(args)?;
    match policy { CliSourceInputPolicy::Uniform(encoding) => Some((command, encoding)), CliSourceInputPolicy::Manifest(_) => None }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum CliSourceInputPolicy {
    Uniform(SourceEncoding),
    Manifest(PathBuf),
}

fn parse_args_with_source_inputs(args: impl Iterator<Item = String>) -> Option<(Args, CliSourceInputPolicy)> {
    let (mut encoding, mut manifest) = (None, None);
    let command = parse_args_inner(args, &mut encoding, &mut manifest)?;
    if encoding.is_some() && manifest.is_some() { return None; }
    let policy = manifest.map(CliSourceInputPolicy::Manifest)
        .unwrap_or_else(|| CliSourceInputPolicy::Uniform(encoding.unwrap_or_default()));
    Some((command, policy))
}

struct TranslationSourceInputs {
    plan: Arc<LoadedSourcePlan>,
    primary: Vec<new_java2rust::BatchSource>,
    context: Vec<(PathBuf, String)>,
    summaries: Vec<(PathBuf, String)>,
    compiled_paths: Vec<PathBuf>,
}

fn selected_primary_paths(root: &str, selected: &[String]) -> Result<Vec<String>, String> {
    let mut paths = Vec::new();
    if selected.is_empty() { collect_java_paths(root, &mut paths)?; }
    else {
        for path in selected {
            let path = Path::new(path);
            let path = if path.is_absolute() { path.to_path_buf() } else { Path::new(root).join(path) };
            if path.extension().and_then(|s| s.to_str()) != Some("java") {
                return Err(format!("selected primary is not a Java source file: {}", path.display()));
            }
            paths.push(path.to_str().ok_or("non-UTF8 selected source path")?.to_owned());
        }
    }
    paths.sort(); paths.dedup(); Ok(paths)
}

fn package_discovery_candidates(spec: &ContextDirPackage) -> Result<Vec<String>, String> {
    let package_dir = spec.package_prefix.split('.').fold(Path::new(&spec.path).to_path_buf(), |mut dir, part| { dir.push(part); dir });
    let root = if package_dir.is_dir() { package_dir.to_str().ok_or("non-UTF8 package path")? } else { &spec.path };
    let mut paths = Vec::new(); collect_java_paths(root, &mut paths)?; Ok(paths)
}

fn load_translation_source_inputs(
    primary_paths: &[String], context_dirs: &[String], summary_dirs: &[String],
    packages: &[ContextDirPackage], policy: &CliSourceInputPolicy,
) -> Result<TranslationSourceInputs, String> {
    load_translation_source_inputs_with_discovery(primary_paths, &[], context_dirs, summary_dirs, packages, policy)
}

fn load_translation_source_inputs_with_discovery(
    primary_paths: &[String], primary_discovery: &[String], context_dirs: &[String], summary_dirs: &[String],
    packages: &[ContextDirPackage], policy: &CliSourceInputPolicy,
) -> Result<TranslationSourceInputs, String> {
    let mut context = Vec::new(); let mut summaries = Vec::new();
    for root in context_dirs { collect_java_paths(root, &mut context)?; }
    for root in summary_dirs { collect_java_paths(root, &mut summaries)?; }
    let package_candidates = packages.iter().map(package_discovery_candidates).collect::<Result<Vec<_>,_>>()?;
    let mut manifest_discovery = Vec::new();
    if matches!(policy, CliSourceInputPolicy::Manifest(_)) {
        // Preserve the existing path/package selector for compiler inputs,
        // while the explicit manifest covers every declared discovery root.
        for package in packages { collect_java_paths(&package.path, &mut manifest_discovery)?; }
    }
    // The discovery census is independent of the encoding manifest. Decode
    // every candidate before package selection, including excluded candidates.
    let mut candidates = std::collections::BTreeSet::new();
    for path in primary_paths.iter().chain(primary_discovery).chain(&context).chain(&summaries).chain(package_candidates.iter().flatten()).chain(&manifest_discovery) {
        candidates.insert(Path::new(path).canonicalize().map_err(|e| format!("source {path}: {e}"))?);
    }
    let candidates = candidates.into_iter().collect::<Vec<_>>();
    let plan = Arc::new(match policy {
        CliSourceInputPolicy::Uniform(encoding) => LoadedSourcePlan::load_uniform(&candidates, *encoding),
        CliSourceInputPolicy::Manifest(path) => LoadedSourcePlan::load_manifest(path, &candidates),
    }.map_err(|e| format!("source encoding input plan: {e}"))?);
    for (spec, paths) in packages.iter().zip(&package_candidates) {
        for path in paths {
            if java_source_package_matches(plan.unit(path).map_err(|e|e.to_string())?.text(), &spec.package_prefix) { summaries.push(path.clone()); }
        }
    }
    context.sort(); context.dedup(); summaries.sort(); summaries.dedup();
    let mut compiled_paths = Vec::new(); let mut seen = std::collections::BTreeSet::new();
    for path in primary_paths.iter().chain(&context).chain(&summaries) {
        let unit = plan.unit(path).map_err(|e|e.to_string())?;
        if !seen.insert(unit.canonical_path().to_path_buf()) { return Err(format!("duplicate canonical original input across roles: {}", unit.canonical_path().display())); }
        compiled_paths.push(unit.canonical_path().to_path_buf());
    }
    plan.validate_subset(&compiled_paths).map_err(|e|e.to_string())?;
    let primary = primary_paths.iter().map(|path| plan.unit(path).map(|u|new_java2rust::BatchSource::new(path.clone(),u.text())).map_err(|e|e.to_string())).collect::<Result<Vec<_>,_>>()?;
    let decode = |paths: Vec<String>| paths.into_iter().map(|path|plan.unit(&path).map(|u|(PathBuf::from(&path),u.text().to_owned())).map_err(|e|e.to_string())).collect::<Result<Vec<_>,_>>();
    let context = decode(context)?; let summaries = decode(summaries)?;
    plan.validate_unchanged().map_err(|e|e.to_string())?;
    Ok(TranslationSourceInputs { plan, primary, context, summaries, compiled_paths })
}

fn load_jvm_audit_inputs(primary: &str, policy: &CliSourceInputPolicy) -> Result<TranslationSourceInputs, String> {
    if !Path::new(primary).is_dir() { return Err(format!("primary is not a directory: {primary}")); }
    let paths = selected_primary_paths(primary, &[])?;
    if paths.is_empty() { return Err(format!("no Java sources under primary: {primary}")); }
    load_translation_source_inputs(&paths, &[], &[], &[], policy)
}

fn write_jvm_audit_report(path: &Path, report: &impl serde::Serialize) -> Result<(), String> {
    let parent = path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent).map_err(|e| format!("report directory {}: {e}", parent.display()))?;
    let nonce = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)
        .map_err(|e| format!("report clock: {e}"))?.as_nanos();
    let temporary = parent.join(format!(".jvm-audit-report-{}-{nonce}.tmp", std::process::id()));
    let result = (|| -> Result<(), String> {
        let mut bytes = serde_json::to_vec_pretty(report).map_err(|e| format!("serialize audit report: {e}"))?;
        bytes.push(b'\n');
        let mut file = fs::OpenOptions::new().write(true).create_new(true).open(&temporary)
            .map_err(|e| format!("report temporary {}: {e}", temporary.display()))?;
        file.write_all(&bytes).and_then(|()| file.sync_all())
            .map_err(|e| format!("write report {}: {e}", temporary.display()))?;
        fs::rename(&temporary, path).map_err(|e| format!("publish report {}: {e}", path.display()))
    })();
    if result.is_err() { let _ = fs::remove_file(&temporary); }
    result
}

fn run_jvm_audit(
    primary: &str, jdk_home: PathBuf, workspace: PathBuf, report_path: &Path,
    policy: &CliSourceInputPolicy,
) -> Result<bool, String> {
    let inputs = load_jvm_audit_inputs(primary, policy)?;
    let request = new_java2rust::jvm_component::JvmAuditRequest {
        source_inputs: inputs.plan,
        source_files: inputs.compiled_paths,
        jdk_home,
        workspace,
    };
    let report = new_java2rust::jvm_component::audit(&request);
    write_jvm_audit_report(report_path, &report)?;
    Ok(report.has_frontiers())
}

fn run_jvm_component(
    primary: &str, jdk_home: PathBuf, workspace: PathBuf, out_dir: &Path,
    selection_path: Option<&Path>, policy: &CliSourceInputPolicy,
) -> Result<(), String> {
    use new_java2rust::jvm_component::{CallbackComponentRequest, CallbackSelection, CallbackSelectionManifest};
    let selection = match selection_path {
        None => CallbackSelection::All,
        Some(path) => {
            let manifest: CallbackSelectionManifest = serde_json::from_slice(
                &fs::read(path).map_err(|error| format!("selection {}: {error}", path.display()))?,
            ).map_err(|error| format!("selection {}: {error}", path.display()))?;
            manifest.validate()?;
            CallbackSelection::SelectedDiagnostic(manifest.callbacks)
        }
    };
    let inputs = load_jvm_audit_inputs(primary, policy)?;
    if out_dir.exists() { return Err("component output directory must be fresh".into()); }
    let request = CallbackComponentRequest {
        source_inputs: inputs.plan, source_files: inputs.compiled_paths,
        jdk_home, workspace, selection,
    };
    let bundle = new_java2rust::jvm_component::compile_callbacks(&request)?;
    bundle.write_to(out_dir)
}

fn run_jvm_callbacks(
    primary: &str, jdk_home: PathBuf, workspace: PathBuf, out: &Path,
    policy: &CliSourceInputPolicy,
) -> Result<(), String> {
    if fs::symlink_metadata(out).is_ok() { return Err("callback manifest output must be fresh".into()); }
    let inputs = load_jvm_audit_inputs(primary, policy)?;
    let request = new_java2rust::jvm_component::CallbackManifestRequest {
        source_inputs: inputs.plan, source_files: inputs.compiled_paths, jdk_home, workspace,
    };
    let manifest = new_java2rust::jvm_component::discover_callbacks(&request)?;
    write_jvm_audit_report(out, &manifest)
}

fn cached_emission_paths(primary_root: &str, selected: &[String], primary: &[new_java2rust::BatchSource]) -> Result<Vec<String>,String> {
    let mut paths = Vec::new();
    for selected in selected {
        let selected = Path::new(selected);
        let path = if selected.is_absolute() { selected.to_path_buf() } else { Path::new(primary_root).join(selected) };
        let canonical = path.canonicalize().map_err(|e|e.to_string())?;
        let mut found = primary.iter().filter(|unit|Path::new(unit.path()).canonicalize().ok().as_ref()==Some(&canonical));
        let unit = found.next().ok_or_else(||format!("selected emission file is not in the analyzed primary set: {}",path.display()))?;
        if found.next().is_some() { return Err("ambiguous cached primary emission identity".into()); }
        paths.push(unit.path().to_owned());
    }
    paths.sort(); paths.dedup(); Ok(paths)
}


fn parse_args_inner(
    args: impl Iterator<Item = String>,
    source_encoding: &mut Option<SourceEncoding>,
    source_manifest: &mut Option<PathBuf>,
) -> Option<Args> {
    let mut source_path = None;
    let mut external_inputs = ExternalInputPaths::default();
    let mut context_dirs = Vec::new();
    let mut context_summary_dirs = Vec::new();
    let mut context_dir_packages = Vec::new();
    let mut context_dirs_are_emitted = false;
    let mut args = args.peekable();
    if args.peek().is_some_and(|arg| arg == "jvm-callbacks") {
        args.next();
        let (mut primary, mut jdk, mut workspace, mut out) = (None, None, None, None);
        while let Some(flag) = args.next() {
            let value = args.next()?;
            if value.starts_with('-') { return None; }
            match flag.as_str() {
                "--primary" if primary.is_none() => primary = Some(value),
                "--jdk-home" if jdk.is_none() => jdk = Some(PathBuf::from(value)),
                "--workspace" if workspace.is_none() => workspace = Some(PathBuf::from(value)),
                "--out" if out.is_none() => out = Some(PathBuf::from(value)),
                "--source-encoding" if source_encoding.is_none() => *source_encoding = Some(SourceEncoding::from_name(&value)?),
                "--source-encodings-manifest" if source_manifest.is_none() => *source_manifest = Some(PathBuf::from(value)),
                _ => return None,
            }
        }
        return Some(Args::JvmCallbacks { primary_path: primary?, jdk_home: jdk?, workspace: workspace?, out: out? });
    }
    if args.peek().is_some_and(|arg| arg == "jvm-component") {
        args.next();
        let (mut primary, mut jdk, mut workspace, mut out_dir, mut selection) = (None, None, None, None, None);
        while let Some(flag) = args.next() {
            let value = args.next()?;
            if value.starts_with('-') { return None; }
            match flag.as_str() {
                "--primary" if primary.is_none() => primary = Some(value),
                "--jdk-home" if jdk.is_none() => jdk = Some(PathBuf::from(value)),
                "--workspace" if workspace.is_none() => workspace = Some(PathBuf::from(value)),
                "--out-dir" if out_dir.is_none() => out_dir = Some(PathBuf::from(value)),
                "--selection" if selection.is_none() => selection = Some(PathBuf::from(value)),
                "--source-encoding" if source_encoding.is_none() => *source_encoding = Some(SourceEncoding::from_name(&value)?),
                "--source-encodings-manifest" if source_manifest.is_none() => *source_manifest = Some(PathBuf::from(value)),
                _ => return None,
            }
        }
        return Some(Args::JvmComponent {
            primary_path: primary?, jdk_home: jdk?, workspace: workspace?, out_dir: out_dir?, selection,
        });
    }
    if args.peek().is_some_and(|arg| arg == "jvm-audit") {
        args.next();
        let (mut primary, mut jdk, mut workspace, mut report) = (None, None, None, None);
        while let Some(flag) = args.next() {
            let value = args.next()?;
            if value.starts_with('-') { return None; }
            match flag.as_str() {
                "--primary" if primary.is_none() => primary = Some(value),
                "--jdk-home" if jdk.is_none() => jdk = Some(PathBuf::from(value)),
                "--workspace" if workspace.is_none() => workspace = Some(PathBuf::from(value)),
                "--report" if report.is_none() => report = Some(PathBuf::from(value)),
                "--source-encoding" if source_encoding.is_none() => *source_encoding = Some(SourceEncoding::from_name(&value)?),
                "--source-encodings-manifest" if source_manifest.is_none() => *source_manifest = Some(PathBuf::from(value)),
                _ => return None,
            }
        }
        return Some(Args::JvmAudit { primary_path: primary?, jdk_home: jdk?, workspace: workspace?, report_path: report? });
    }
    if args.peek().is_some_and(|arg| arg == "emit-runtime-assets") {
        args.next();
        let bundle = new_java2rust::runtime_assets::RuntimeBundle::from_name(&args.next()?)?;
        let destination = args.next()?;
        if destination.starts_with('-') || args.next().is_some() {
            return None;
        }
        return Some(Args::EmitRuntimeAssets {
            bundle,
            destination,
        });
    }
    if args.peek().is_some_and(|arg| arg == "representation-cost") {
        args.next();
        let path = args.next()?;
        if path.starts_with('-') && path != "-" {
            return None;
        }
        let mut baseline = None;
        let mut weights = None;
        let mut sites = false;
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--baseline" if baseline.is_none() => baseline = Some(args.next()?),
                "--weights" if weights.is_none() => weights = Some(args.next()?),
                "--sites" if !sites => sites = true,
                _ => return None,
            }
        }
        if path == "-" && baseline.as_deref() == Some("-") {
            return None;
        }
        return Some(Args::RepresentationCost {
            path,
            baseline,
            weights,
            sites,
        });
    }
    if args.peek().is_some_and(|arg| arg == "emit-runtime-support") {
        args.next();
        let kind = new_java2rust::RuntimeSupport::from_name(&args.next()?)?;
        if args.next().is_some() {
            return None;
        }
        return Some(Args::EmitRuntimeSupport { kind });
    }
    if args
        .peek()
        .is_some_and(|arg| arg == "count-invalid-patterns")
    {
        args.next();
        let rust_path = args.next()?;
        if args.next().is_some() {
            return None;
        }
        return Some(Args::CountInvalidPatterns { rust_path });
    }
    if args.peek().is_some_and(|arg| arg == "translate-batch") {
        args.next();
        let mut primary_path = None;
        let mut primary_files = Vec::new();
        let mut emit_primary_files = Vec::new();
        let mut diagnostic_output_primary_files = Vec::new();
        let mut out_dir = None;
        let mut generated_dir = None;
        let mut jobs = 10usize;
        let mut phase_events_path = None;
        let mut worker_events_path = None;
        while let Some(arg) = args.next() {
            if arg == "--source-encoding" {
                if source_encoding.is_some() { return None; }
                *source_encoding = Some(SourceEncoding::from_name(&args.next()?)?);
            } else if arg == "--source-encodings-manifest" {
                if source_manifest.is_some() { return None; }
                *source_manifest = Some(PathBuf::from(args.next()?));
            } else if arg == "--primary" {
                primary_path = Some(args.next()?);
            } else if arg == "--primary-file" {
                primary_files.push(args.next()?);
            } else if arg == "--emit-primary-file" {
                emit_primary_files.push(args.next()?);
            } else if arg == "--diagnostic-output-primary-file" {
                diagnostic_output_primary_files.push(args.next()?);
            } else if arg == "--out-dir" {
                out_dir = Some(args.next()?);
            } else if arg == "--generated-dir" {
                generated_dir = Some(args.next()?);
            } else if arg == "--jobs" {
                jobs = parse_positive_usize(&args.next()?)?;
            } else if arg == "--phase-events" {
                phase_events_path = Some(args.next()?);
            } else if arg == "--worker-events" {
                worker_events_path = Some(args.next()?);
            } else if arg == "--facts" {
                external_inputs.facts_paths.push(args.next()?);
            } else if arg == "--external-pack-manifest" {
                external_inputs.pack_manifest_paths.push(args.next()?);
            } else if arg == "--builtin-external-pack" {
                external_inputs.builtin_pack_names.push(args.next()?);
            } else if arg == "--context-dir" {
                context_dirs.push(args.next()?);
            } else if arg == "--context-dir-emitted" {
                context_dirs_are_emitted = true;
            } else if arg == "--context-source-summary-dir" {
                context_summary_dirs.push(args.next()?);
            } else if arg == "--context-dir-package" {
                context_dir_packages.push(parse_context_dir_package_spec(&args.next()?)?);
            } else if arg == "--no-builtin-external-packs" {
                external_inputs.enable_builtin_external_packs = false;
            } else {
                return None;
            }
        }
        if !emit_primary_files.is_empty() && !diagnostic_output_primary_files.is_empty() { return None; }
        return Some(Args::TranslateBatch {
            primary_path: primary_path?,
            primary_files,
            emit_primary_files,
            diagnostic_output_primary_files,
            out_dir: out_dir?,
            generated_dir,
            external_inputs,
            context_dirs,
            context_summary_dirs,
            context_dir_packages,
            context_dirs_are_emitted,
            jobs,
            phase_events_path,
            worker_events_path,
        });
    }
    if args.peek().is_some_and(|arg| arg == "resolver-bench") {
        args.next();
        let mut root_path = None;
        let mut source_roots = Vec::new();
        while let Some(arg) = args.next() {
            if arg == "--source-encoding" {
                if source_encoding.is_some() { return None; }
                *source_encoding = Some(SourceEncoding::from_name(&args.next()?)?);
            } else if arg == "--source-encodings-manifest" {
                if source_manifest.is_some() { return None; }
                *source_manifest = Some(PathBuf::from(args.next()?));
            } else if arg == "--facts" {
                external_inputs.facts_paths.push(args.next()?);
            } else if arg == "--external-pack-manifest" {
                external_inputs.pack_manifest_paths.push(args.next()?);
            } else if arg == "--builtin-external-pack" {
                external_inputs.builtin_pack_names.push(args.next()?);
            } else if arg == "--no-builtin-external-packs" {
                external_inputs.enable_builtin_external_packs = false;
            } else if arg == "--source-root" {
                source_roots.push(parse_source_root_spec(&args.next()?)?);
            } else if arg == "--source-root-package" {
                source_roots.push(parse_source_root_package_spec(&args.next()?)?);
            } else if root_path.is_none() {
                root_path = Some(arg);
            } else {
                return None;
            }
        }
        return Some(Args::ResolverBench {
            root_path: root_path?,
            external_inputs,
            source_roots,
        });
    }
    while let Some(arg) = args.next() {
        if arg == "--source-encoding" {
            if source_encoding.is_some() { return None; }
            *source_encoding = Some(SourceEncoding::from_name(&args.next()?)?);
        } else if arg == "--source-encodings-manifest" {
            if source_manifest.is_some() { return None; }
            *source_manifest = Some(PathBuf::from(args.next()?));
        } else if arg == "--facts" {
            external_inputs.facts_paths.push(args.next()?);
        } else if arg == "--external-pack-manifest" {
            external_inputs.pack_manifest_paths.push(args.next()?);
        } else if arg == "--builtin-external-pack" {
            external_inputs.builtin_pack_names.push(args.next()?);
        } else if arg == "--context-dir" {
            context_dirs.push(args.next()?);
        } else if arg == "--context-dir-emitted" {
            context_dirs_are_emitted = true;
        } else if arg == "--context-source-summary-dir" {
            context_summary_dirs.push(args.next()?);
        } else if arg == "--context-dir-package" {
            context_dir_packages.push(parse_context_dir_package_spec(&args.next()?)?);
        } else if arg == "--no-builtin-external-packs" {
            external_inputs.enable_builtin_external_packs = false;
        } else if source_path.is_none() {
            source_path = Some(arg);
        } else {
            return None;
        }
    }
    Some(Args::Translate {
        source_path: source_path?,
        external_inputs,
        context_dirs,
        context_summary_dirs,
        context_dir_packages,
        context_dirs_are_emitted,
    })
}

fn parse_source_root_spec(spec: &str) -> Option<CliSourceRoot> {
    let (mode, path) = spec.split_once(':')?;
    if path.is_empty() {
        return None;
    }
    Some(CliSourceRoot {
        mode: parse_dependency_mode(mode)?,
        path: path.to_string(),
        package_prefixes: Vec::new(),
    })
}

fn parse_source_root_package_spec(spec: &str) -> Option<CliSourceRoot> {
    let (mode, rest) = spec.split_once(':')?;
    let (path, package_prefix) = rest.rsplit_once(':')?;
    if path.is_empty() || package_prefix.is_empty() {
        return None;
    }
    Some(CliSourceRoot {
        mode: parse_dependency_mode(mode)?,
        path: path.to_string(),
        package_prefixes: vec![package_prefix.to_string()],
    })
}

fn parse_context_dir_package_spec(spec: &str) -> Option<ContextDirPackage> {
    let (path, package_prefix) = spec.rsplit_once(':')?;
    if path.is_empty() || package_prefix.is_empty() {
        return None;
    }
    Some(ContextDirPackage {
        path: path.to_string(),
        package_prefix: package_prefix.to_string(),
    })
}

fn parse_dependency_mode(mode: &str) -> Option<new_java2rust::dependency_mode::DependencyMode> {
    use new_java2rust::dependency_mode::DependencyMode;
    match mode {
        "primary" | "primary-source" | "primary_source" => Some(DependencyMode::PrimarySource),
        "co-translate" | "co_translate" | "co-translate-source" | "co_translate_source" => {
            Some(DependencyMode::CoTranslateSource)
        }
        "source-summary" | "source_summary" | "summary" => Some(DependencyMode::SourceSummary),
        _ => None,
    }
}

fn parse_positive_usize(value: &str) -> Option<usize> {
    let value = value.parse::<usize>().ok()?;
    (value > 0).then_some(value)
}

fn load_context_sources(
    context_dirs: &[String],
    context_dir_packages: &[ContextDirPackage],
    source_encoding: SourceEncoding,
) -> Result<Vec<String>, String> {
    load_context_source_units(context_dirs, context_dir_packages, source_encoding)
        .map(|units| units.into_iter().map(|(_, text)| text).collect())
}

fn load_context_source_units(
    context_dirs: &[String],
    context_dir_packages: &[ContextDirPackage],
    source_encoding: SourceEncoding,
) -> Result<Vec<(PathBuf, String)>, String> {
    let mut paths = Vec::new();
    for context_dir in context_dirs {
        collect_java_paths(context_dir, &mut paths)?;
    }
    for context_dir_package in context_dir_packages {
        collect_java_paths_for_package(
            &context_dir_package.path,
            &context_dir_package.package_prefix,
            &mut paths,
            source_encoding,
        )?;
    }
    paths.sort();
    paths.dedup();
    paths
        .into_iter()
        .map(|path| {
            source_encoding.read(&path).map(|source| (PathBuf::from(&path), source))
                .map_err(|err| format!("failed to read {path}: {err}"))
        })
        .collect()
}

fn load_batch_sources(path: &str, source_encoding: SourceEncoding) -> Result<Vec<new_java2rust::BatchSource>, String> {
    let mut paths = Vec::new();
    collect_java_paths(path, &mut paths)?;
    paths.sort();
    paths.dedup();
    paths
        .into_iter()
        .map(|path| {
            source_encoding.read(&path)
                .map(|source| new_java2rust::BatchSource::new(path.clone(), source))
                .map_err(|err| format!("failed to read {path}: {err}"))
        })
        .collect()
}

fn load_selected_batch_sources(
    primary_path: &str,
    primary_files: &[String],
    source_encoding: SourceEncoding,
) -> Result<Vec<new_java2rust::BatchSource>, String> {
    if primary_files.is_empty() {
        return load_batch_sources(primary_path, source_encoding);
    }
    let primary_root = Path::new(primary_path);
    let mut paths = primary_files
        .iter()
        .map(|path| {
            let path = Path::new(path);
            if path.is_absolute() {
                path.to_path_buf()
            } else {
                primary_root.join(path)
            }
        })
        .collect::<Vec<_>>();
    paths.sort();
    paths.dedup();
    paths
        .into_iter()
        .map(|path| {
            if path.extension().and_then(|value| value.to_str()) != Some("java") {
                return Err(format!(
                    "selected primary is not a Java source file: {}",
                    path.display()
                ));
            }
            source_encoding.read(&path)
                .map(|source| {
                    new_java2rust::BatchSource::new(path.to_string_lossy().into_owned(), source)
                })
                .map_err(|err| format!("failed to read {}: {err}", path.display()))
        })
        .collect()
}

fn run_translate_batch(
    primary_path: &str,
    primary_files: &[String],
    emit_primary_files: &[String],
    diagnostic_output_primary_files: &[String],
    out_dir: &str,
    generated_dir_override: Option<&str>,
    external_inputs: &ExternalInputPaths,
    context_dirs: &[String],
    context_summary_dirs: &[String],
    context_dir_packages: &[ContextDirPackage],
    context_dirs_are_emitted: bool,
    jobs: usize,
    phase_events_path: Option<&str>,
    worker_events_path: Option<&str>,
    source_policy: &CliSourceInputPolicy,
) -> Result<(), String> {
    if !emit_primary_files.is_empty() && !diagnostic_output_primary_files.is_empty() {
        return Err("diagnostic output selector cannot be combined with --emit-primary-file".into());
    }
    let command_start = Instant::now();
    fs::create_dir_all(out_dir).map_err(|err| format!("failed to create {out_dir}: {err}"))?;
    append_batch_phase_event(
        phase_events_path,
        "batch_command_start",
        "running",
        0,
        primary_path,
    )?;

    if diagnostic_output_primary_files.is_empty() && Path::new(out_dir).join("diagnostic-output-selection.json").exists() {
        return Err("output directory contains a diagnostic-only marker; choose a fresh directory".into());
    }
    let input_start = Instant::now();
    let primary_paths = selected_primary_paths(primary_path, primary_files)?;
    let mut primary_discovery = Vec::new();
    if matches!(source_policy, CliSourceInputPolicy::Manifest(_)) && Path::new(primary_path).exists() {
        collect_java_paths(primary_path, &mut primary_discovery)?;
    }
    let inputs = load_translation_source_inputs_with_discovery(&primary_paths, &primary_discovery,
        context_dirs, context_summary_dirs, context_dir_packages, source_policy)?;
    let primary_sources = inputs.primary;
    if primary_sources.is_empty() {
        return Err(format!("no Java files found under: {primary_path}"));
    }
    append_batch_phase_event(
        phase_events_path,
        "batch_input_collection",
        "ok",
        input_start.elapsed().as_millis(),
        &format!("{} primary files", primary_sources.len()),
    )?;

    let fact_start = Instant::now();
    let (mut external_facts, fact_diagnostics) = load_external_inputs(external_inputs)?;
    append_batch_phase_event(
        phase_events_path,
        "batch_external_facts",
        "ok",
        fact_start.elapsed().as_millis(),
        "loaded",
    )?;

    let context_load_start = Instant::now();
    let context_units = inputs.context;
    let summary_units = inputs.summaries;
    let input_plan = inputs.plan;
    let context_sources = context_units.iter().map(|(_, text)| text.clone()).collect::<Vec<_>>();
    let context_summary_sources = summary_units.iter().map(|(_, text)| text.clone()).collect::<Vec<_>>();
    let shared_environment = install_owned_original_analysis(&mut external_facts, &inputs.compiled_paths, &input_plan, source_policy, !context_summary_dirs.is_empty() || !context_dir_packages.is_empty())?;
    let original_types = load_owned_original_type_selection(
        &primary_sources.iter().map(|source| (PathBuf::from(source.path()), source.source())).collect::<Vec<_>>(),
        &context_units, &summary_units, &input_plan, source_policy, &external_facts, shared_environment.as_ref(),
    )?;
    let type_identities = original_types.as_ref().map(|owned| owned.units.iter()
        .map(|(path, role)| (Some(path.as_path()), *role)).collect::<Vec<_>>());
    let type_binding = original_types.as_ref().zip(type_identities.as_ref()).map(|(owned, units)|
        new_java2rust::OriginalTypeSelectionBinding { context: &owned.context, units });
    append_batch_phase_event(
        phase_events_path,
        "batch_context_load",
        "ok",
        context_load_start.elapsed().as_millis(),
        &format!(
            "{} context files, {} summary files",
            context_sources.len(),
            context_summary_sources.len()
        ),
    )?;

    let generated_dir = generated_dir_override
        .map(PathBuf::from)
        .unwrap_or_else(|| Path::new(out_dir).join("generated"));
    fs::create_dir_all(&generated_dir)
        .map_err(|err| format!("failed to create {}: {err}", generated_dir.display()))?;
    if !diagnostic_output_primary_files.is_empty() && fs::read_dir(&generated_dir)
        .map_err(|error|error.to_string())?.next().is_some() {
        return Err("diagnostic output requires an empty fresh generated directory".into());
    }
    if diagnostic_output_primary_files.is_empty() && generated_dir.join("diagnostic-output-selection.json").exists() {
        return Err("generated directory is diagnostic-only; choose a fresh directory".into());
    }

    append_batch_phase_event(
        phase_events_path,
        "batch_parse_global_emit_start",
        "running",
        command_start.elapsed().as_millis(),
        &format!("jobs={jobs}"),
    )?;
    let event_sink = worker_events_path.map(|event_path| {
        let event_path = event_path.to_string();
        let generated_dir = generated_dir.clone();
        let event_write_lock = Arc::new(Mutex::new(()));
        Arc::new(move |event: new_java2rust::BatchTranslationEvent| {
            let _guard = event_write_lock
                .lock()
                .expect("batch event write lock poisoned");
            let rust_path = generated_dir.join(batch_stem(event.index(), event.path()) + ".rs");
            if let Err(err) = append_batch_worker_event(
                Some(&event_path),
                event.phase(),
                event.index(),
                event.path(),
                event.elapsed_ms(),
                event.status(),
                &rust_path,
            ) {
                eprintln!("{err}");
            }
        }) as Arc<dyn Fn(new_java2rust::BatchTranslationEvent) + Send + Sync>
    });
    let checkpoint_error = Arc::new(Mutex::new(None::<String>));
    let completion_sink = {
        let generated_dir = generated_dir.clone();
        let checkpoint_error = Arc::clone(&checkpoint_error);
        Arc::new(
            move |index: usize, translation: &new_java2rust::BatchTranslation| {
                let rust_path = generated_dir.join(batch_stem(index, translation.path()) + ".rs");
                let temporary_path = rust_path.with_extension("rs.part");
                let result = fs::write(&temporary_path, translation.rust())
                    .and_then(|()| fs::rename(&temporary_path, &rust_path));
                if let Err(err) = result {
                    let message = format!(
                        "failed to checkpoint completed translation {}: {err}",
                        rust_path.display()
                    );
                    eprintln!("{message}");
                    *checkpoint_error
                        .lock()
                        .expect("batch checkpoint error lock poisoned") = Some(message);
                }
            },
        ) as Arc<new_java2rust::BatchTranslationCompletionSink>
    };
    let emission_paths = if emit_primary_files.is_empty() {
        None
    } else {
        let paths = cached_emission_paths(primary_path, emit_primary_files, &primary_sources)?;
        let primary_paths = primary_sources
            .iter()
            .map(new_java2rust::BatchSource::path)
            .collect::<std::collections::BTreeSet<_>>();
        if let Some(path) = paths
            .iter()
            .find(|path| !primary_paths.contains(path.as_str()))
        {
            return Err(format!(
                "selected emission file is not in the analyzed primary set: {path}"
            ));
        }
        Some(paths)
    };
    let diagnostic_paths = if diagnostic_output_primary_files.is_empty() { None } else {
        let paths=cached_emission_paths(primary_path,diagnostic_output_primary_files,&primary_sources)?;
        if paths.is_empty() { return Err("diagnostic output selection is empty".into()); }
        if let Some(path)=paths.iter().find(|path|!primary_sources.iter().any(|source|source.path()==path.as_str())) {
            return Err(format!("diagnostic output is not an analyzed primary: {path}"));
        }
        Some(paths.into_iter().collect::<std::collections::BTreeSet<_>>())
    };
    let diagnostic_marker_path=Path::new(out_dir).join("diagnostic-output-selection.json");
    if let Some(paths)=&diagnostic_paths {
        let marker=diagnostic_output_marker(&primary_sources,&context_units,&summary_units,context_dirs_are_emitted,paths,external_inputs,"PREPARING",None)?;
        write_diagnostic_output_marker(&diagnostic_marker_path,&marker)?;
        write_diagnostic_output_marker(&generated_dir.join("diagnostic-output-selection.json"),&marker)?;
    }
    let mut translation_options = new_java2rust::BatchTranslationOptions::new(jobs, event_sink)
        .with_completion_sink(completion_sink);
    if let Some(emission_paths) = emission_paths {
        translation_options = translation_options.with_emission_paths(emission_paths);
    }
    if let Some(paths)=&diagnostic_paths {
        translation_options=translation_options.with_diagnostic_output_paths(paths.iter().cloned());
    }
    let report = if let Some(binding) = type_binding {
        new_java2rust::translate_batch_sources_with_context_sources_summary_sources_and_options_and_original_type_context(
            &primary_sources, &context_sources, &context_summary_sources, context_dirs_are_emitted,
            &external_facts, &translation_options, binding,
        )
    } else {
        new_java2rust::translate_batch_sources_with_context_sources_summary_sources_and_options(
            &primary_sources, &context_sources, &context_summary_sources, context_dirs_are_emitted,
            &external_facts, &translation_options,
        )
    };
    if let Some(paths)=&diagnostic_paths {
        assert!(report.output_scope().diagnostic_only());
        let marker=diagnostic_output_marker(&primary_sources,&context_units,&summary_units,context_dirs_are_emitted,paths,external_inputs,"DIAGNOSTIC_PARTIAL_OUTPUT",Some(&report))?;
        write_diagnostic_output_marker(&diagnostic_marker_path,&marker)?;
        write_diagnostic_output_marker(&generated_dir.join("diagnostic-output-selection.json"),&marker)?;
    }
    if let Some(err) = checkpoint_error
        .lock()
        .expect("batch checkpoint error lock poisoned")
        .take()
    {
        return Err(err);
    }
    append_batch_phase_event(
        phase_events_path,
        "batch_primary_parse",
        "ok",
        report.timings().primary_parse_ms(),
        &format!("{} primary files", primary_sources.len()),
    )?;
    append_batch_phase_event(
        phase_events_path,
        "batch_context_parse",
        "ok",
        report.timings().context_parse_ms(),
        &format!("{} context files", context_sources.len()),
    )?;
    append_batch_phase_event(
        phase_events_path,
        "batch_summary_parse",
        "ok",
        report.timings().summary_parse_ms(),
        &format!("{} summary files", context_summary_sources.len()),
    )?;
    append_batch_phase_event(
        phase_events_path,
        "batch_global_analysis",
        "ok",
        report.timings().global_analysis_ms(),
        "resolver/semantic/representation/signature",
    )?;
    append_batch_phase_event(
        phase_events_path,
        "batch_global_resolve_context",
        "ok",
        report.timings().global_resolve_ms(),
        "resolve_program_with_source_program_and_facts",
    )?;
    append_batch_phase_event(
        phase_events_path,
        "batch_global_semantic",
        "ok",
        report.timings().global_semantic_ms(),
        "semantic_analysis::analyze_program",
    )?;
    append_batch_phase_event(
        phase_events_path,
        "batch_global_representation",
        "ok",
        report.timings().global_representation_ms(),
        "representation::plan_representations",
    )?;
    append_batch_phase_event(
        phase_events_path,
        "batch_global_signature",
        "ok",
        report.timings().global_signature_ms(),
        "signature::solve_signatures",
    )?;
    append_signature_profile_phase_events(phase_events_path, &report.analysis_profile().signature)?;
    append_batch_phase_event(
        phase_events_path,
        "batch_emission",
        "ok",
        report.timings().emission_ms(),
        &format!("jobs={jobs}"),
    )?;

    let status_path = Path::new(out_dir).join("status.tsv");
    let manifest_path = Path::new(out_dir).join("batch-manifest.tsv");
    let analysis_profile_path = Path::new(out_dir).join("analysis-profile.tsv");
    write_analysis_profile(
        &analysis_profile_path,
        report.analysis_profile(),
        report.timings(),
        report.translations(),
    )?;
    let mut status = String::from(
        "source\trust_path\ttranslate_status\tdiagnostics\tinvalid_patterns\tunsupported_members\tstubbed_constants\n",
    );
    let mut manifest = String::from(
        "index\tsource\trust_path\trust_hash\tdiagnostics\tinvalid_patterns\tstubbed_constants\n",
    );
    let write_start = Instant::now();
    for translation in report.translations() {
        let index = primary_sources
            .iter()
            .position(|source| source.path() == translation.path())
            .ok_or_else(|| {
                format!(
                    "emitted translation is not in the analyzed primary set: {}",
                    translation.path()
                )
            })?
            + 1;
        let rust_path = generated_dir.join(batch_stem(index, translation.path()) + ".rs");
        fs::write(&rust_path, translation.rust())
            .map_err(|err| format!("failed to write {}: {err}", rust_path.display()))?;
        for diagnostic in translation.diagnostics().iter() {
            eprintln!(
                "{:?} {}: {}",
                diagnostic.severity(),
                diagnostic.code(),
                diagnostic.message()
            );
        }
        let invalid_patterns = output_markers::count_invalid_patterns(translation.rust());
        let stubbed_constants = output_markers::count_stubbed_constants(translation.rust());
        let unsupported_members = translation
            .diagnostics()
            .iter()
            .filter(|diagnostic| diagnostic.code() == "unsupported_member")
            .count();
        let translate_status = translate_status_for_diagnostics(translation.diagnostics());
        status.push_str(&format!(
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
            translation.path(),
            rust_path.display(),
            translate_status,
            translation.diagnostics().len(),
            invalid_patterns,
            unsupported_members,
            stubbed_constants
        ));
        manifest.push_str(&format!(
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
            index,
            translation.path(),
            rust_path.display(),
            stable_hash_hex(translation.rust()),
            translation.diagnostics().len(),
            invalid_patterns,
            stubbed_constants
        ));
    }
    if worker_events_path.is_none() {
        for event in report.events() {
            append_batch_worker_event(
                worker_events_path,
                event.phase(),
                event.index(),
                event.path(),
                event.elapsed_ms(),
                event.status(),
                &generated_dir.join(batch_stem(event.index(), event.path()) + ".rs"),
            )?;
        }
    }
    fs::write(&status_path, status)
        .map_err(|err| format!("failed to write {}: {err}", status_path.display()))?;
    fs::write(&manifest_path, manifest)
        .map_err(|err| format!("failed to write {}: {err}", manifest_path.display()))?;
    append_batch_phase_event(
        phase_events_path,
        "batch_status_write",
        "ok",
        write_start.elapsed().as_millis(),
        &status_path.display().to_string(),
    )?;
    append_batch_phase_event(
        phase_events_path,
        "batch_command_end",
        if report.output_scope().diagnostic_only() { "diagnostic_partial_output" } else { "ok" },
        command_start.elapsed().as_millis(),
        primary_path,
    )?;
    print_diagnostics(&fact_diagnostics);
    input_plan.validate_unchanged().map_err(|e| format!("source input changed: {e}"))?;
    Ok(())
}

fn diagnostic_output_marker(
    sources:&[new_java2rust::BatchSource], context:&[(PathBuf,String)], summaries:&[(PathBuf,String)], contexts_are_emitted:bool, requested:&std::collections::BTreeSet<String>,
    external:&ExternalInputPaths,status:&str,report:Option<&new_java2rust::BatchTranslationReport>,
)->Result<serde_json::Value,String> {
    use sha2::{Digest,Sha256};
    let fingerprint=|path:&str|->Result<serde_json::Value,String>{
        let bytes=fs::read(path).map_err(|error|format!("diagnostic input {path}: {error}"))?;
        Ok(serde_json::json!({"path":path,"current_file_sha256":format!("{:x}",Sha256::digest(&bytes)),"provenance":"current file observation; not a retained loaded-provider snapshot"}))
    };
    let retained_text=|path:&str,source:&str|serde_json::json!({"path":path,"retained_decoded_utf8_sha256":format!("{:x}",Sha256::digest(source.as_bytes())),"provenance":"retained source text actually supplied to preparation; not original encoded bytes"});
    let primary=sources.iter().map(|source|retained_text(source.path(),source.source())).collect::<Vec<_>>();
    let facts=external.facts_paths.iter().map(|path|fingerprint(path)).collect::<Result<Vec<_>,_>>()?;
    let manifests=external.pack_manifest_paths.iter().map(|path|fingerprint(path)).collect::<Result<Vec<_>,_>>()?;
    let context_inputs=context.iter().map(|(path,source)|Ok(retained_text(path.to_str().ok_or_else(||"non UTF8 context path".to_owned())?,source))).collect::<Result<Vec<_>,String>>()?;
    let summary_inputs=summaries.iter().map(|(path,source)|Ok(retained_text(path.to_str().ok_or_else(||"non UTF8 summary path".to_owned())?,source))).collect::<Result<Vec<_>,String>>()?;
    let omitted=sources.iter().filter(|source|!requested.contains(source.path())).map(|source|source.path()).collect::<Vec<_>>();
    Ok(serde_json::json!({
        "schema":"java2rust.diagnostic-output-selection.v1", "status":status,
        "purpose":"partial-output-original-context-diagnostic", "acceptance_eligible":false,
        "whole_cli_accepted":false,"native_translation_accepted":false,
        "analyzed_primary_inputs":primary,"declared_deployment_primary_paths":sources.iter().map(|source|source.path()).collect::<Vec<_>>(),
        "requested_body_paths":requested,"not_lowered_in_diagnostic":omitted,
        "output_selection_error":report.and_then(|report|report.output_selection_error()),
        "actual_translation_record_paths":report.map(|report|report.translations().iter().map(|translation|translation.path()).collect::<Vec<_>>()),
        "context_source_inputs":context_inputs,"summary_source_inputs":summary_inputs,"context_sources_declared_emitted":contexts_are_emitted,
        "provider_fact_current_file_observations":facts,"external_pack_manifest_current_file_observations":manifests,
        "builtin_pack_names":external.builtin_pack_names,"builtin_packs_enabled":external.enable_builtin_external_packs,
        "provider_implementation_and_resource_census":"authenticated deployment recipe must bookend loaded-provider inputs, raw encoded source snapshots, implementation and resources; current file observations are not analyzed-byte authority",
        "omitted_body_admission":"unproved; no delivered program is claimed",
        "omitted_body_runtime_needs":"unproved; per-body lowering was not run"
    }))
}
fn write_diagnostic_output_marker(path:&Path,marker:&serde_json::Value)->Result<(),String> {
    let part=path.with_extension("json.part");
    let bytes=serde_json::to_vec_pretty(marker).map_err(|error|error.to_string())?;
    fs::write(&part,bytes).and_then(|()|fs::rename(&part,path)).map_err(|error|format!("diagnostic marker {}: {error}",path.display()))
}

fn stable_hash_hex(value: &str) -> String {
    let mut hash = 0xcbf29ce484222325u64;
    for byte in value.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!("{hash:016x}")
}

fn append_signature_profile_phase_events(
    path: Option<&str>,
    profile: &new_java2rust::signature::SignatureSolverProfile,
) -> Result<(), String> {
    append_batch_phase_event(
        path,
        "batch_global_signature_collect_constraints",
        "ok",
        profile.collect_constraints_ms(),
        "signature::collect_signature_constraints",
    )?;
    append_batch_phase_event(
        path,
        "batch_global_signature_dependency_graph",
        "ok",
        profile.dependency_graph_ms(),
        "signature::build_signature_dependency_graph",
    )?;
    append_batch_phase_event(
        path,
        "batch_global_signature_scc",
        "ok",
        profile.scc_analysis_ms(),
        "signature::analyze_signature_dependency_sccs",
    )?;
    append_batch_phase_event(
        path,
        "batch_global_signature_pass_plan",
        "ok",
        profile.pass_plan_ms(),
        "signature::plan_signature_solver_passes",
    )?;
    append_batch_phase_event(
        path,
        "batch_global_signature_fixpoint",
        "ok",
        profile.fixpoint_ms(),
        "signature constraint saturation",
    )?;
    append_batch_phase_event(
        path,
        "batch_global_signature_plan_build",
        "ok",
        profile.plan_build_ms(),
        "signature plan build",
    )
}

fn write_analysis_profile(
    path: &Path,
    profile: &new_java2rust::BatchAnalysisProfile,
    timings: &new_java2rust::BatchTranslationTimings,
    translations: &[new_java2rust::BatchTranslation],
) -> Result<(), String> {
    let mut out = String::from("metric\tvalue\n");
    push_profile_metric(&mut out, "primary_files", profile.primary_files());
    push_profile_metric(&mut out, "context_files", profile.context_files());
    push_profile_metric(&mut out, "summary_files", profile.summary_files());
    push_profile_metric(&mut out, "program_types", profile.program_types());
    push_profile_metric(&mut out, "program_methods", profile.program_methods());
    push_profile_metric(
        &mut out,
        "program_constructors",
        profile.program_constructors(),
    );
    push_profile_metric(&mut out, "program_fields", profile.program_fields());
    push_profile_metric(
        &mut out,
        "external_fact_count",
        profile.external_fact_count(),
    );
    push_profile_metric(&mut out, "global_analysis_ms", timings.global_analysis_ms());
    push_profile_metric(&mut out, "global_resolve_ms", timings.global_resolve_ms());
    push_profile_metric(&mut out, "global_semantic_ms", timings.global_semantic_ms());
    push_profile_metric(
        &mut out,
        "global_representation_ms",
        timings.global_representation_ms(),
    );
    push_profile_metric(
        &mut out,
        "global_signature_ms",
        timings.global_signature_ms(),
    );
    let signature = &profile.signature;
    push_profile_metric(
        &mut out,
        "signature_collect_constraints_ms",
        signature.collect_constraints_ms(),
    );
    push_profile_metric(
        &mut out,
        "signature_dependency_graph_ms",
        signature.dependency_graph_ms(),
    );
    push_profile_metric(
        &mut out,
        "signature_scc_analysis_ms",
        signature.scc_analysis_ms(),
    );
    push_profile_metric(&mut out, "signature_pass_plan_ms", signature.pass_plan_ms());
    push_profile_metric(&mut out, "signature_fixpoint_ms", signature.fixpoint_ms());
    push_profile_metric(
        &mut out,
        "signature_plan_build_ms",
        signature.plan_build_ms(),
    );
    push_profile_metric(&mut out, "signature_slot_count", signature.slot_count());
    push_profile_metric(
        &mut out,
        "signature_unique_constraint_count",
        signature.unique_constraint_count(),
    );
    push_profile_metric(
        &mut out,
        "signature_iteration_budget",
        signature.iteration_budget(),
    );
    push_profile_metric(
        &mut out,
        "signature_graph_node_count",
        signature.graph_node_count(),
    );
    push_profile_metric(
        &mut out,
        "signature_graph_edge_count",
        signature.graph_edge_count(),
    );
    push_profile_metric(
        &mut out,
        "signature_component_count",
        signature.component_count(),
    );
    push_profile_metric(
        &mut out,
        "signature_cyclic_component_count",
        signature.cyclic_component_count(),
    );
    push_profile_metric(
        &mut out,
        "signature_max_component_size",
        signature.max_component_size(),
    );
    push_profile_metric(
        &mut out,
        "signature_planned_components",
        signature.planned_components(),
    );
    push_profile_metric(
        &mut out,
        "signature_planned_mutable_components",
        signature.planned_mutable_components(),
    );
    push_profile_metric(
        &mut out,
        "signature_fixpoint_iterations",
        signature.fixpoint_iterations(),
    );
    push_profile_metric(&mut out, "signature_diagnostics", signature.diagnostics());
    push_profile_metric(
        &mut out,
        "signature_component_sweeps",
        signature.component_sweeps(),
    );
    push_profile_metric(
        &mut out,
        "signature_changed_component_sweeps",
        signature.changed_component_sweeps(),
    );
    push_profile_metric(&mut out, "signature_state_clones", signature.state_clones());
    push_profile_metric(
        &mut out,
        "signature_state_clone_ms",
        signature.state_clone_ms(),
    );
    push_profile_metric(
        &mut out,
        "signature_propagation_sweep_ms",
        signature.propagation_sweep_ms(),
    );
    push_profile_metric(
        &mut out,
        "signature_component_rollback_ms",
        signature.component_rollback_ms(),
    );
    push_profile_metric(
        &mut out,
        "signature_component_change_check_ms",
        signature.component_change_check_ms(),
    );
    for (label, arm) in signature.propagation_arms() {
        push_profile_metric(
            &mut out,
            &format!("signature_propagation_arm_{label}_sweeps"),
            arm.sweeps(),
        );
        push_profile_metric(
            &mut out,
            &format!("signature_propagation_arm_{label}_changed_sweeps"),
            arm.changed_sweeps(),
        );
        push_profile_metric(
            &mut out,
            &format!("signature_propagation_arm_{label}_ms"),
            arm.elapsed_ns() / 1_000_000,
        );
        push_profile_metric(
            &mut out,
            &format!("signature_propagation_arm_{label}_us"),
            arm.elapsed_ns() / 1_000,
        );
    }
    // A compile-error count cannot see silent failures: a no-op facade, an
    // `unimplemented!` body and an erased construct all lower cleanly while the
    // behaviour they stood for is gone, so erasing is scored as an improvement.
    // These counters put that cost back into the batch summary.
    let mut noop_facade_methods = 0;
    // The *cost* of a no-op facade, as distinct from its surface: one facade
    // constructor may be called from a hundred places
    // ([0018](../claude_audits/0018-the-compile-error-metric-cannot-see-silent-failures.md)).
    let mut noop_facade_call_sites = 0;
    let mut unimplemented_facade_methods = 0;
    let mut compile_error_markers = 0;
    for translation in translations {
        noop_facade_methods += output_markers::count_noop_facade_methods(translation.rust());
        noop_facade_call_sites += output_markers::count_noop_facade_call_sites(translation.rust());
        unimplemented_facade_methods +=
            output_markers::count_unimplemented_facade_methods(translation.rust());
        compile_error_markers += output_markers::count_compile_error_markers(translation.rust());
    }
    push_profile_metric(&mut out, "noop_facade_methods", noop_facade_methods);
    push_profile_metric(&mut out, "noop_facade_call_sites", noop_facade_call_sites);
    push_profile_metric(
        &mut out,
        "unimplemented_facade_methods",
        unimplemented_facade_methods,
    );
    push_profile_metric(&mut out, "compile_error_markers", compile_error_markers);
    fs::write(path, out).map_err(|err| format!("failed to write {}: {err}", path.display()))
}

fn push_profile_metric(out: &mut String, name: &str, value: impl std::fmt::Display) {
    out.push_str(name);
    out.push('\t');
    out.push_str(&value.to_string());
    out.push('\n');
}

fn append_batch_phase_event(
    path: Option<&str>,
    phase: &str,
    status: &str,
    elapsed_ms: u128,
    detail: &str,
) -> Result<(), String> {
    let Some(path) = path else {
        return Ok(());
    };
    let mut file = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .map_err(|err| format!("failed to append {path}: {err}"))?;
    writeln!(file, "{phase}\t{status}\t{elapsed_ms}\t{detail}")
        .map_err(|err| format!("failed to write {path}: {err}"))
}

fn translate_status_for_diagnostics(
    diagnostics: &new_java2rust::diagnostics::DiagnosticBag,
) -> &'static str {
    if diagnostics.has_errors() {
        "errors"
    } else if diagnostics.is_empty() {
        "ok"
    } else {
        "diagnostics"
    }
}

fn append_batch_worker_event(
    path: Option<&str>,
    event: &str,
    index: usize,
    source: &str,
    elapsed_ms: u128,
    status: &str,
    rust_path: &Path,
) -> Result<(), String> {
    let Some(path) = path else {
        return Ok(());
    };
    let mut file = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .map_err(|err| format!("failed to append {path}: {err}"))?;
    writeln!(
        file,
        "{event}\t{}\t{index}\t{source}\t{elapsed_ms}\t{status}\t{}",
        std::process::id(),
        rust_path.display()
    )
    .map_err(|err| format!("failed to write {path}: {err}"))
}

fn batch_stem(index: usize, java_file: &str) -> String {
    let base = Path::new(java_file)
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or("Source");
    sanitize_rust_file_stem(&format!("{index:05}_{base}"))
}

fn sanitize_rust_file_stem(value: &str) -> String {
    value
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() || ch == '_' {
                ch
            } else {
                '_'
            }
        })
        .collect()
}

fn collect_java_paths(path: &str, out: &mut Vec<String>) -> Result<(), String> {
    let metadata = fs::metadata(path).map_err(|err| format!("failed to stat {path}: {err}"))?;
    if metadata.is_file() {
        if path.ends_with(".java") {
            out.push(path.to_string());
        }
        return Ok(());
    }
    if !metadata.is_dir() {
        return Ok(());
    }
    let entries = fs::read_dir(path).map_err(|err| format!("failed to read dir {path}: {err}"))?;
    for entry in entries {
        let entry = entry.map_err(|err| format!("failed to read dir entry under {path}: {err}"))?;
        collect_java_paths(&entry.path().to_string_lossy(), out)?;
    }
    Ok(())
}

fn collect_java_paths_for_package(
    path: &str,
    package_prefix: &str,
    out: &mut Vec<String>,
    source_encoding: SourceEncoding,
) -> Result<(), String> {
    let mut candidates = Vec::new();
    let package_dir =
        package_prefix
            .split('.')
            .fold(Path::new(path).to_path_buf(), |mut dir, segment| {
                dir.push(segment);
                dir
            });
    if package_dir.is_dir() {
        collect_java_paths(&package_dir.to_string_lossy(), &mut candidates)?;
    } else {
        collect_java_paths(path, &mut candidates)?;
    }
    for candidate in candidates {
        let source = source_encoding.read(&candidate)
            .map_err(|err| format!("failed to read {candidate}: {err}"))?;
        if java_source_package_matches(&source, package_prefix) {
            out.push(candidate);
        }
    }
    Ok(())
}

fn java_source_package_matches(source: &str, package_prefix: &str) -> bool {
    let Some(package_name) = java_source_package_name(source) else {
        return false;
    };
    package_name == package_prefix
        || package_name
            .strip_prefix(package_prefix)
            .is_some_and(|suffix| suffix.starts_with('.'))
}

fn java_source_package_name(source: &str) -> Option<&str> {
    for line in source.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with("//") {
            continue;
        }
        if let Some(rest) = line.strip_prefix("package ") {
            return rest.strip_suffix(';').map(str::trim);
        }
    }
    None
}

fn load_external_inputs(
    external_inputs: &ExternalInputPaths,
) -> Result<
    (
        new_java2rust::facts::FactSet,
        new_java2rust::diagnostics::DiagnosticBag,
    ),
    String,
> {
    let mut facts = new_java2rust::facts::FactSet::default();
    facts.disable_builtin_external_packs = !external_inputs.enable_builtin_external_packs;
    let mut diagnostics = new_java2rust::diagnostics::DiagnosticBag::default();

    for facts_path in &external_inputs.facts_paths {
        let fact_source = fs::read_to_string(facts_path)
            .map_err(|err| format!("failed to read {facts_path}: {err}"))?;
        let parsed_facts = new_java2rust::external_facts::parse_external_facts(&fact_source);
        let (parsed_fact_set, parsed_diagnostics) = parsed_facts.into_parts();
        diagnostics.extend(parsed_diagnostics);
        facts.extend_from(parsed_fact_set);
    }

    for manifest_path in &external_inputs.pack_manifest_paths {
        let manifest_source = fs::read_to_string(manifest_path)
            .map_err(|err| format!("failed to read {manifest_path}: {err}"))?;
        let parsed_manifest =
            new_java2rust::external_packs::parse_external_pack_manifest(&manifest_source);
        let (mut manifest_facts, manifest_diagnostics) = parsed_manifest.into_parts();
        diagnostics.extend(manifest_diagnostics);
        enrich_external_pack_facade_abi(manifest_path, &manifest_source, &mut manifest_facts);
        facts.extend_from(manifest_facts);
    }

    for pack_name in &external_inputs.builtin_pack_names {
        let pack_facts = new_java2rust::external_packs::builtin_external_pack_facts(pack_name)
            .ok_or_else(|| format!("unknown built-in external pack: {pack_name}"))?;
        facts.extend_from(pack_facts);
    }

    Ok((facts, diagnostics))
}

fn load_external_fact_providers(
    external_inputs: &ExternalInputPaths,
    config: &mut new_java2rust::dependency_mode::DependencyModeConfig,
) -> Result<new_java2rust::diagnostics::DiagnosticBag, String> {
    let mut diagnostics = new_java2rust::diagnostics::DiagnosticBag::default();

    for facts_path in &external_inputs.facts_paths {
        let fact_source = fs::read_to_string(facts_path)
            .map_err(|err| format!("failed to read {facts_path}: {err}"))?;
        let parsed_facts = new_java2rust::external_facts::parse_external_facts(&fact_source);
        let (parsed_fact_set, parsed_diagnostics) = parsed_facts.into_parts();
        diagnostics.extend(parsed_diagnostics);
        config.add_fact_provider(
            format!("facts:{facts_path}"),
            new_java2rust::dependency_mode::DependencyMode::ExternalFactModel,
            parsed_fact_set,
        );
    }

    for manifest_path in &external_inputs.pack_manifest_paths {
        let manifest_source = fs::read_to_string(manifest_path)
            .map_err(|err| format!("failed to read {manifest_path}: {err}"))?;
        let parsed_manifest =
            new_java2rust::external_packs::parse_external_pack_manifest(&manifest_source);
        let (mut manifest_facts, manifest_diagnostics) = parsed_manifest.into_parts();
        diagnostics.extend(manifest_diagnostics);
        enrich_external_pack_facade_abi(manifest_path, &manifest_source, &mut manifest_facts);
        config
            .add_external_pack_provider(format!("manifest:{manifest_path}"), manifest_facts)
            .map_err(|err| {
                format!("failed to register external pack manifest {manifest_path}: {err}")
            })?;
    }

    for pack_name in &external_inputs.builtin_pack_names {
        let facts = new_java2rust::external_packs::builtin_external_pack_facts(pack_name)
            .ok_or_else(|| format!("unknown built-in external pack: {pack_name}"))?;
        config
            .add_external_pack_provider(format!("builtin-pack:{pack_name}"), facts)
            .map_err(|err| {
                format!("failed to register built-in external pack {pack_name}: {err}")
            })?;
    }

    Ok(diagnostics)
}

#[derive(Debug, Clone)]
struct FacadeFnAbi {
    return_type: Option<String>,
    params: Vec<String>,
    receiver: FacadeFnReceiver,
    generic_params: Vec<String>,
    generic_bounds: HashMap<String, String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FacadeFnReceiver {
    None,
    BorrowedSelf,
    MutBorrowedSelf,
    OwnedSelf,
}

#[derive(Debug, Clone)]
struct FacadeAbi {
    fns: HashMap<(String, String), FacadeFnAbi>,
    free_fns: HashMap<String, FacadeFnAbi>,
    aliases: HashMap<String, String>,
    from_conversions: Vec<(String, String)>,
}

fn enrich_external_pack_facade_abi(
    manifest_path: &str,
    manifest_source: &str,
    facts: &mut new_java2rust::facts::FactSet,
) {
    let manifest_path = Path::new(manifest_path);
    let crate_roots = manifest_crate_roots(manifest_path, manifest_source);
    if crate_roots.is_empty() {
        return;
    }
    let mut parsed_crates = HashMap::<String, FacadeAbi>::new();

    append_facade_conversion_facts(facts, &crate_roots, &mut parsed_crates);

    let api_facts = facts.external_api_effect_facts.clone();
    for effect in api_facts {
        let Some(receiver_type) = effect.receiver_type.as_deref() else {
            continue;
        };
        let Some((crate_name, abi_map)) =
            facade_abi_map_for_type(facts, receiver_type, &crate_roots, &mut parsed_crates)
        else {
            continue;
        };
        let arg_count = effect.arg_count.unwrap_or(0);
        let mapping = facts.external_crate_api_mapping_for_receiver(
            receiver_type,
            &effect.method_name,
            effect.arg_count,
        );
        // Mapping rows currently identify owner/name/arity, not the Java
        // declaration descriptor. Distinct recipes at the selected provider
        // level cannot certify a typed overload even if legacy lookup picks
        // one. Retain the legacy arity ABI but grant no new widening proof.
        let descriptor_is_unique = mapping.is_none_or(|selected| {
            facts
                .external_crate_api_mapping_facts
                .iter()
                .filter(|candidate| {
                    candidate.receiver_type == selected.receiver_type
                        && candidate.method_name == selected.method_name
                        && candidate.arg_count == selected.arg_count
                        && candidate.provenance == selected.provenance
                })
                .all(|candidate| candidate.rust_name == selected.rust_name)
        });
        let rust_name = mapping
            .map(|mapping| mapping.rust_name.clone())
            .unwrap_or_else(|| {
                new_java2rust::call_plan::external_facade_method_rust_name_for_abi(
                    receiver_type,
                    &effect.method_name,
                    arg_count,
                    facts,
                )
            });
        if mapping.is_some()
            && abi_map.free_fns.get(&rust_name).is_some_and(|abi| {
                effect
                    .arg_count
                    .is_some_and(|arity| abi.params.len() == arity + 1)
            })
        {
            // The declared crate::function(receiver, args...) exists. Do not
            // replace its explicit pack contract with a same-named inherent
            // method discovered on the payload type (which may have a wider
            // generic parameter ABI). Constructors are enriched separately.
            continue;
        }
        let owner = facade_owner_name(
            abi_map,
            receiver_type.rsplit('.').next().unwrap_or(receiver_type),
        );
        let Some(abi) = abi_map.fns.get(&(owner.clone(), rust_name.clone())) else {
            continue;
        };
        if effect
            .arg_count
            .is_some_and(|arity| arity != abi.params.len())
        {
            // An inherent method's self parameter is not a Java argument.
            // Reject incompatible observations rather than publishing an ABI
            // which silently drops or invents operands.
            continue;
        }
        let abi = resolve_facade_self_type(abi, &format!("{crate_name}::{owner}"));
        append_facade_structured_method_abi_fact(
            facts,
            &effect,
            crate_name.as_str(),
            &abi,
            &owner,
            &rust_name,
            descriptor_is_unique,
        );
        append_facade_method_abi_facts(facts, &effect, &abi);
        append_facade_argument_abi_facts(
            facts,
            &effect,
            &effect.method_name,
            &effect.method_name,
            &abi,
        );
        if rust_name != effect.method_name {
            append_facade_argument_abi_facts(facts, &effect, &effect.method_name, &rust_name, &abi);
        }
    }

    let constructors = facts.external_constructor_facts.clone();
    for constructor in constructors {
        let arg_count = constructor.arg_types.len();
        let Some((_crate_name, abi_map)) = facade_abi_map_for_type(
            facts,
            &constructor.type_name,
            &crate_roots,
            &mut parsed_crates,
        ) else {
            continue;
        };
        let owner = facade_owner_name(
            abi_map,
            constructor
                .type_name
                .rsplit('.')
                .next()
                .unwrap_or(&constructor.type_name),
        );
        let rust_name = facts
            .external_crate_constructor_mapping_for(&constructor.type_name, arg_count)
            .map(|mapping| mapping.rust_name.clone())
            .unwrap_or_else(|| {
                new_java2rust::call_plan::external_facade_constructor_rust_name_for_abi(
                    &constructor.type_name,
                    arg_count,
                    facts,
                )
            });
        let Some(abi) = abi_map.fns.get(&(owner, rust_name)) else {
            continue;
        };
        if let Some(return_type) = abi.return_type.as_deref() {
            facts.external_constructor_rust_result_facts.push(
                new_java2rust::facts::ExternalConstructorRustResultFact {
                    type_name: constructor.type_name.clone(),
                    arg_count,
                    returns_result: rust_type_is_result(return_type),
                    provenance: new_java2rust::facts::FactProvenance::ExternalLibraryPack,
                },
            );
        }
        append_facade_constructor_argument_abi_facts(facts, &constructor, arg_count, abi, abi_map);
    }
}

fn append_facade_conversion_facts(
    facts: &mut new_java2rust::facts::FactSet,
    crate_roots: &HashMap<String, PathBuf>,
    parsed_crates: &mut HashMap<String, FacadeAbi>,
) {
    let type_mappings = facade_type_mappings(facts, crate_roots, parsed_crates);
    for (crate_name, mappings) in type_mappings {
        let Some(abi) = parsed_crates.get(&crate_name) else {
            continue;
        };
        for (from_rust, to_rust) in &abi.from_conversions {
            for from_java in java_types_for_facade_owner(&mappings, from_rust) {
                for to_java in java_types_for_facade_owner(&mappings, to_rust) {
                    if facts
                        .external_conversion_adapter_for(&from_java, &to_java)
                        .is_some()
                    {
                        continue;
                    }
                    facts.external_conversion_adapter_facts.push(
                        new_java2rust::facts::ExternalConversionAdapterFact {
                            from_type: from_java.clone(),
                            to_type: to_java,
                            kind: new_java2rust::facts::ExternalConversionAdapterKind::Into,
                            provenance: new_java2rust::facts::FactProvenance::ExternalLibraryPack,
                        },
                    );
                }
            }
        }
    }
}

fn append_facade_method_abi_facts(
    facts: &mut new_java2rust::facts::FactSet,
    effect: &new_java2rust::facts::ExternalApiEffectFact,
    abi: &FacadeFnAbi,
) {
    let Some(return_type) = abi.return_type.as_deref() else {
        return;
    };
    facts
        .external_rust_result_facts
        .push(new_java2rust::facts::ExternalRustResultFact {
            receiver_type: effect.receiver_type.clone(),
            method_name: effect.method_name.clone(),
            arg_count: effect.arg_count,
            returns_result: rust_type_is_result(return_type),
            provenance: new_java2rust::facts::FactProvenance::ExternalLibraryPack,
        });
    let unwrapped = rust_return_payload_type(return_type);
    if unwrapped != "()" {
        facts.external_rust_return_type_facts.push(
            new_java2rust::facts::ExternalRustReturnTypeFact {
                receiver_type: effect.receiver_type.clone(),
                method_name: effect.method_name.clone(),
                arg_count: effect.arg_count,
                rust_type_name: unwrapped,
                return_slot: facade_return_slot_for_rust_type(return_type),
                borrowed_return_recovery: None,
                provenance: new_java2rust::facts::FactProvenance::ExternalLibraryPack,
            },
        );
    }
    if !rust_return_payload_is_optional(return_type)
        && !matches!(
            effect.return_nullability,
            new_java2rust::facts::NullabilityState::DefinitelyNonNull
        )
    {
        let mut adjusted = effect.clone();
        adjusted.return_nullability = new_java2rust::facts::NullabilityState::DefinitelyNonNull;
        adjusted.provenance = new_java2rust::facts::FactProvenance::ExternalLibraryPack;
        facts.external_api_effect_facts.push(adjusted);
    }
}

fn append_facade_structured_method_abi_fact(
    facts: &mut new_java2rust::facts::FactSet,
    effect: &new_java2rust::facts::ExternalApiEffectFact,
    crate_name: &str,
    abi: &FacadeFnAbi,
    owner: &str,
    rust_name: &str,
    descriptor_is_unique: bool,
) {
    let Some(receiver_type) = effect.receiver_type.as_deref() else {
        return;
    };
    let arg_count = effect.arg_count.unwrap_or(abi.params.len());
    if arg_count != abi.params.len() {
        return;
    }
    // Preserve the Java declaration descriptor supplied by this SAME effect.
    // The observed Rust parameter spelling describes the physical carrier,
    // not the Java overload's logical parameter type.
    let params = match &effect.parameter_patterns {
        Some(params) if params.len() == arg_count => {
            if descriptor_is_unique {
                params.clone()
            } else {
                vec![new_java2rust::facts::TypePattern::Any; arg_count]
            }
        }
        Some(_) => return, // malformed declaration is not arity-only evidence
        None => vec![new_java2rust::facts::TypePattern::Any; arg_count],
    };
    let key = new_java2rust::facts::CallableKey::method_with_params(
        receiver_type.to_string(),
        effect.method_name.clone(),
        new_java2rust::facts::Staticness::Unknown,
        params,
    );

    let Some(return_type) = abi.return_type.as_deref() else {
        return;
    };
    let return_slot = facade_return_slot_for_rust_type(return_type);
    let borrow_source = return_slot
        .contains_shared_borrow()
        .then_some(new_java2rust::facts::BorrowSource::Receiver);
    let candidate = new_java2rust::facts::FacadeAbiFact {
        key,
        rust_path: format!("{crate_name}::{owner}::{rust_name}"),
        receiver: facade_receiver_abi(abi.receiver),
        args: abi
            .params
            .iter()
            .map(|param| new_java2rust::facts::facade_slot_for_rust_type(param))
            .collect(),
        return_slot,
        result: facade_result_abi(return_type),
        borrow_source,
        borrowed_return_recovery: None,
        provenance: new_java2rust::facts::FactProvenance::ExternalLibraryPack,
    };
    // Deduplicate this exact declaration and recipe, never all overloads with
    // the same arity. Preserve explicit higher-authority declarations. Keep
    // conflicting pack recipes observable so the selected logical/physical
    // join refuses them instead of silently adopting the first observation.
    if facts.facade_abi_facts.iter().any(|existing| {
        existing.key == candidate.key
            && (existing == &candidate
                || matches!(
                    existing.provenance,
                    new_java2rust::facts::FactProvenance::UserOverride
                        | new_java2rust::facts::FactProvenance::ParsedSource
                ))
    }) {
        return;
    }
    facts.facade_abi_facts.push(candidate);
}

fn facade_receiver_abi(receiver: FacadeFnReceiver) -> new_java2rust::facts::ReceiverAbi {
    match receiver {
        FacadeFnReceiver::None => new_java2rust::facts::ReceiverAbi::AssociatedFunction,
        FacadeFnReceiver::BorrowedSelf => new_java2rust::facts::ReceiverAbi::BorrowedSelf,
        FacadeFnReceiver::MutBorrowedSelf => new_java2rust::facts::ReceiverAbi::MutBorrowedSelf,
        FacadeFnReceiver::OwnedSelf => new_java2rust::facts::ReceiverAbi::OwnedSelf,
    }
}

fn resolve_facade_self_type(abi: &FacadeFnAbi, owner: &str) -> FacadeFnAbi {
    let mut resolved = abi.clone();
    let replace = |ty: &str| new_java2rust::types::replace_rust_identifier(ty, "Self", owner);
    resolved.return_type = resolved.return_type.as_deref().map(replace);
    resolved.params = resolved.params.iter().map(|ty| replace(ty)).collect();
    resolved.generic_bounds = resolved
        .generic_bounds
        .iter()
        .map(|(name, bound)| (name.clone(), replace(bound)))
        .collect();
    resolved
}

fn facade_result_abi(return_type: &str) -> new_java2rust::facts::ResultAbi {
    if rust_type_is_result(return_type) {
        new_java2rust::facts::ResultAbi::ResultWrapped
    } else if rust_return_payload_is_optional(return_type) {
        new_java2rust::facts::ResultAbi::OptionWrapped
    } else {
        new_java2rust::facts::ResultAbi::Plain
    }
}

fn facade_return_slot_for_rust_type(return_type: &str) -> new_java2rust::facts::FacadeSlot {
    new_java2rust::facts::facade_slot_for_rust_type(&rust_return_payload_type(return_type))
}

fn append_facade_argument_abi_facts(
    facts: &mut new_java2rust::facts::FactSet,
    effect: &new_java2rust::facts::ExternalApiEffectFact,
    lookup_method_name: &str,
    published_method_name: &str,
    abi: &FacadeFnAbi,
) {
    let Some(receiver_type) = effect.receiver_type.as_deref() else {
        return;
    };
    for (index, param) in abi.params.iter().enumerate() {
        let Some(existing) = facts.external_api_argument_effect_for_receiver(
            Some(receiver_type),
            lookup_method_name,
            index,
        ) else {
            continue;
        };
        if rust_type_accepts_none(param, abi) {
            if published_method_name != lookup_method_name {
                let mut bridged = existing.clone();
                bridged.method_name = published_method_name.to_string();
                bridged.provenance = new_java2rust::facts::FactProvenance::ExternalLibraryPack;
                facts.external_api_argument_effect_facts.push(bridged);
            }
            continue;
        }
        if matches!(
            existing.parameter_nullability,
            new_java2rust::facts::NullabilityState::DefinitelyNonNull
        ) {
            if published_method_name != lookup_method_name {
                let mut bridged = existing.clone();
                bridged.method_name = published_method_name.to_string();
                bridged.provenance = new_java2rust::facts::FactProvenance::ExternalLibraryPack;
                facts.external_api_argument_effect_facts.push(bridged);
            }
            continue;
        }
        let mut adjusted = existing.clone();
        adjusted.method_name = published_method_name.to_string();
        adjusted.parameter_nullability = new_java2rust::facts::NullabilityState::DefinitelyNonNull;
        adjusted.provenance = new_java2rust::facts::FactProvenance::ExternalLibraryPack;
        facts.external_api_argument_effect_facts.push(adjusted);
    }
}

fn append_facade_constructor_argument_abi_facts(
    facts: &mut new_java2rust::facts::FactSet,
    constructor: &new_java2rust::facts::ExternalConstructorFact,
    arg_count: usize,
    fn_abi: &FacadeFnAbi,
    facade_abi: &FacadeAbi,
) {
    let type_mappings = facade_type_mappings_for_crate(facts, &constructor.type_name, facade_abi);
    for (index, param) in fn_abi.params.iter().enumerate() {
        if facts
            .external_constructor_argument_effect_for(&constructor.type_name, arg_count, index)
            .is_some()
        {
            continue;
        }
        facts.external_constructor_argument_effect_facts.push(
            new_java2rust::facts::ExternalConstructorArgumentEffectFact {
                type_name: constructor.type_name.clone(),
                arg_count,
                parameter_index: index,
                parameter_type: java_type_for_rust_param(param, &type_mappings, fn_abi),
                parameter_nullability: if rust_type_accepts_none(param, fn_abi) {
                    new_java2rust::facts::NullabilityState::MaybeNull
                } else {
                    new_java2rust::facts::NullabilityState::DefinitelyNonNull
                },
                argument_mutability: if new_java2rust::facts::facade_slot_for_rust_type(param)
                    .contains_mut_borrow()
                {
                    new_java2rust::facts::ReceiverMutabilityFact::MutatesReceiver
                } else {
                    new_java2rust::facts::ReceiverMutabilityFact::ReadOnly
                },
                alias_policy: if rust_param_is_borrowed_or_borrowable(param, fn_abi) {
                    new_java2rust::facts::ExternalArgumentAliasPolicy::Borrowed
                } else {
                    new_java2rust::facts::ExternalArgumentAliasPolicy::NoAlias
                },
                provenance: new_java2rust::facts::FactProvenance::ExternalLibraryPack,
            },
        );
    }
}

fn facade_abi_map_for_type<'a>(
    facts: &new_java2rust::facts::FactSet,
    type_name: &str,
    crate_roots: &HashMap<String, PathBuf>,
    parsed_crates: &'a mut HashMap<String, FacadeAbi>,
) -> Option<(String, &'a FacadeAbi)> {
    let pack = facts.external_library_pack_for_type(type_name)?;
    let crate_name = pack.rust_target.as_ref()?.clone();
    let crate_root = crate_roots.get(&crate_name)?;
    if !parsed_crates.contains_key(&crate_name) {
        let source = fs::read_to_string(crate_root.join("src/lib.rs")).ok()?;
        parsed_crates.insert(crate_name.clone(), parse_facade_abi(&source));
    }
    let map = parsed_crates.get(&crate_name)?;
    Some((crate_name, map))
}

fn facade_type_mappings(
    facts: &new_java2rust::facts::FactSet,
    crate_roots: &HashMap<String, PathBuf>,
    parsed_crates: &mut HashMap<String, FacadeAbi>,
) -> HashMap<String, Vec<(String, String)>> {
    let mut by_crate = HashMap::<String, Vec<(String, String)>>::new();
    for pack in &facts.external_library_packs {
        let Some(crate_name) = pack.rust_target.as_ref() else {
            continue;
        };
        if !crate_roots.contains_key(crate_name) {
            continue;
        }
        let Some((_, abi)) =
            facade_abi_map_for_type(facts, &pack.package_prefix, crate_roots, parsed_crates)
        else {
            continue;
        };
        let simple = pack
            .package_prefix
            .rsplit('.')
            .next()
            .unwrap_or(&pack.package_prefix);
        by_crate
            .entry(crate_name.clone())
            .or_default()
            .push((facade_owner_name(abi, simple), pack.package_prefix.clone()));
    }
    by_crate
}

fn facade_type_mappings_for_crate(
    facts: &new_java2rust::facts::FactSet,
    type_name: &str,
    facade_abi: &FacadeAbi,
) -> Vec<(String, String)> {
    let Some(pack) = facts.external_library_pack_for_type(type_name) else {
        return Vec::new();
    };
    let Some(crate_name) = pack.rust_target.as_ref() else {
        return Vec::new();
    };
    facts
        .external_library_packs
        .iter()
        .filter(|candidate| candidate.rust_target.as_ref() == Some(crate_name))
        .map(|candidate| {
            let simple = candidate
                .package_prefix
                .rsplit('.')
                .next()
                .unwrap_or(&candidate.package_prefix);
            (
                facade_owner_name(facade_abi, simple),
                candidate.package_prefix.clone(),
            )
        })
        .collect()
}

fn java_types_for_facade_owner(mappings: &[(String, String)], rust_type: &str) -> Vec<String> {
    mappings
        .iter()
        .filter(|(owner, _)| owner == rust_type)
        .map(|(_, java_type)| java_type.clone())
        .collect()
}

fn facade_owner_name(abi: &FacadeAbi, java_simple_name: &str) -> String {
    let owner = java_simple_name.to_string();
    abi.aliases.get(&owner).cloned().unwrap_or(owner)
}

fn manifest_crate_roots(manifest_path: &Path, manifest_source: &str) -> HashMap<String, PathBuf> {
    let mut roots = HashMap::new();
    for line in manifest_source.lines() {
        let line = line.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let tokens = line.split_whitespace().collect::<Vec<_>>();
        if tokens.len() < 5 || tokens[0] != "external-pack" {
            continue;
        }
        if !matches!(tokens[3], "rust-crate-mapping" | "rust_crate_mapping") {
            continue;
        }
        let attrs = tokens[5..]
            .iter()
            .filter_map(|token| token.split_once('='))
            .collect::<HashMap<_, _>>();
        let Some(target) = attrs.get("target").copied() else {
            continue;
        };
        if roots.contains_key(target) {
            continue;
        }
        if let Some(path) = attrs.get("path") {
            roots.insert(
                target.to_string(),
                manifest_path.parent().unwrap_or(Path::new(".")).join(path),
            );
            continue;
        }
        if manifest_path
            .parent()
            .and_then(Path::file_name)
            .and_then(|name| name.to_str())
            == Some("manifests")
            && let Some(root) = manifest_path.parent().and_then(Path::parent)
        {
            let package = attrs
                .get("package")
                .copied()
                .map(str::to_string)
                .unwrap_or_else(|| target.replace('_', "-"));
            let candidate = root.join("crates").join(package);
            if candidate.exists() {
                roots.insert(target.to_string(), candidate);
            }
        }
    }
    roots
}

fn parse_facade_abi(source: &str) -> FacadeAbi {
    let mut out = HashMap::new();
    let mut free_fns = HashMap::new();
    let mut aliases = HashMap::new();
    let mut from_conversions = Vec::new();
    let mut owner: Option<String> = None;
    let mut owner_depth = None;
    let mut depth = 0usize;
    let mut pending = String::new();
    let code = rust_code_mask(source);
    for (raw_line, code_line) in source.lines().zip(code.lines()) {
        let line = raw_line.trim();
        let code_line = code_line.trim();
        if let Some((alias, target)) = parse_facade_type_alias(code_line) {
            aliases.insert(alias, target);
        }
        if let Some(conversion) = parse_facade_from_conversion(code_line) {
            from_conversions.push(conversion);
        }
        if let Some(rest) = code_line.strip_prefix("impl ") {
            owner = None;
            owner_depth = None;
            if let Some(name) = rest.split_whitespace().next() {
                if name.chars().next().is_some_and(char::is_uppercase) {
                    owner = Some(
                        name.trim_matches('{')
                            .split('<')
                            .next()
                            .unwrap_or(name)
                            .to_string(),
                    );
                }
            }
        }
        if owner.is_some() && owner_depth.is_none() && code_line.contains('{') {
            owner_depth = Some(depth + 1);
        }
        if (code_line.starts_with("pub fn ")
            && ((owner.is_some() && owner_depth == Some(depth)) || (owner.is_none() && depth == 0)))
            || !pending.is_empty()
        {
            if !pending.is_empty() {
                pending.push(' ');
            }
            pending.push_str(line);
            if code_line.contains('{') || code_line.ends_with(';') {
                if let Some((name, abi)) = parse_facade_fn_signature(&pending) {
                    if let Some(owner) = owner.clone() {
                        out.insert((owner, name), abi);
                    } else {
                        free_fns.insert(name, abi);
                    }
                }
                pending.clear();
            }
        }
        for byte in code_line.bytes() {
            match byte {
                b'{' => depth += 1,
                b'}' => depth = depth.saturating_sub(1),
                _ => {}
            }
        }
        if owner_depth.is_some_and(|body_depth| depth < body_depth) {
            owner = None;
            owner_depth = None;
            pending.clear();
        }
    }
    FacadeAbi {
        fns: out,
        free_fns,
        aliases,
        from_conversions,
    }
}

/// Preserve byte positions/newlines while hiding Rust comments and literals.
/// Scope discovery must not count braces in messages, raw strings or chars.
fn rust_code_mask(source: &str) -> String {
    let bytes = source.as_bytes();
    let mut masked = bytes.to_vec();
    let mut index = 0;
    while index < bytes.len() {
        let start = index;
        let mut end = None;
        if bytes[index..].starts_with(b"//") {
            end = Some(
                index
                    + bytes[index..]
                        .iter()
                        .position(|byte| *byte == b'\n')
                        .unwrap_or(bytes.len() - index),
            );
        } else if bytes[index..].starts_with(b"/*") {
            index += 2;
            let mut nesting = 1;
            while index < bytes.len() && nesting != 0 {
                if bytes[index..].starts_with(b"/*") {
                    nesting += 1;
                    index += 2;
                } else if bytes[index..].starts_with(b"*/") {
                    nesting -= 1;
                    index += 2;
                } else {
                    index += 1;
                }
            }
            end = Some(index);
        } else if bytes[index] == b'r' {
            let mut quote = index + 1;
            while bytes.get(quote) == Some(&b'#') {
                quote += 1;
            }
            if bytes.get(quote) == Some(&b'"') {
                let hashes = quote - index - 1;
                let mut cursor = quote + 1;
                while cursor < bytes.len() {
                    if bytes[cursor] == b'"'
                        && bytes
                            .get(cursor + 1..cursor + 1 + hashes)
                            .is_some_and(|suffix| suffix.iter().all(|byte| *byte == b'#'))
                    {
                        cursor += 1 + hashes;
                        break;
                    }
                    cursor += 1;
                }
                end = Some(cursor);
            }
        }
        if end.is_none() && bytes[start] == b'"' {
            let mut cursor = start + 1;
            while cursor < bytes.len() {
                if bytes[cursor] == b'\\' {
                    cursor = (cursor + 2).min(bytes.len());
                } else if bytes[cursor] == b'"' {
                    cursor += 1;
                    break;
                } else {
                    cursor += 1;
                }
            }
            end = Some(cursor);
        }
        if end.is_none() && bytes[start] == b'\'' {
            if let Some(character) = source[start + 1..].chars().next() {
                let close = start + 1 + character.len_utf8();
                if character != '\\' && bytes.get(close) == Some(&b'\'') {
                    end = Some(close + 1);
                } else if character == '\\' {
                    let close = match bytes.get(start + 2) {
                        Some(b'u') if bytes.get(start + 3) == Some(&b'{') => bytes[start + 4..]
                            .iter()
                            .position(|byte| *byte == b'}')
                            .map(|offset| start + 5 + offset),
                        Some(b'x') => Some(start + 5),
                        Some(_) => Some(start + 3),
                        None => None,
                    };
                    if let Some(close) = close
                        && bytes.get(close) == Some(&b'\'')
                    {
                        end = Some(close + 1);
                    }
                }
            }
        }
        if let Some(end) = end {
            for byte in &mut masked[start..end] {
                if *byte != b'\n' {
                    *byte = b' ';
                }
            }
            index = end;
        } else {
            index = start + 1;
        }
    }
    String::from_utf8(masked).expect("mask preserves Rust source UTF-8")
}

fn parse_facade_type_alias(line: &str) -> Option<(String, String)> {
    let rest = line.strip_prefix("pub type ")?;
    let (alias, target) = rest.split_once('=')?;
    Some((
        alias.trim().to_string(),
        target.trim().trim_end_matches(';').trim().to_string(),
    ))
}

fn parse_facade_from_conversion(line: &str) -> Option<(String, String)> {
    let rest = line.strip_prefix("impl From<")?;
    let (from, rest) = rest.split_once("> for ")?;
    let to = rest.split_whitespace().next()?.trim_matches('{');
    Some((from.trim().to_string(), to.trim().to_string()))
}

fn parse_facade_fn_signature(signature: &str) -> Option<(String, FacadeFnAbi)> {
    let rest = signature.trim().strip_prefix("pub fn ")?;
    let name_end = rest.find(['(', '<'])?;
    let name = rest[..name_end].trim().to_string();
    let generic_params = parse_facade_generic_params(rest);
    let generic_bounds = parse_facade_generic_bounds(rest);
    let params_start = rest.find('(')?;
    let params_end = matching_paren(rest, params_start)?;
    let mut receiver = FacadeFnReceiver::None;
    let params = split_top_level(&rest[params_start + 1..params_end], ',')
        .into_iter()
        .filter_map(|param| {
            let param = param.trim();
            receiver = match param {
                "self" => FacadeFnReceiver::OwnedSelf,
                "&self" => FacadeFnReceiver::BorrowedSelf,
                "&mut self" => FacadeFnReceiver::MutBorrowedSelf,
                _ => receiver,
            };
            if param == "self" || param == "&self" || param == "&mut self" || param.is_empty() {
                return None;
            }
            param.split_once(':').map(|(_, ty)| ty.trim().to_string())
        })
        .collect::<Vec<_>>();
    let after_params = &rest[params_end + 1..];
    let return_type = after_params
        .split_once("->")
        .map(|(_, ty)| ty.split('{').next().unwrap_or(ty).trim().to_string());
    Some((
        name,
        FacadeFnAbi {
            return_type,
            params,
            receiver,
            generic_params,
            generic_bounds,
        },
    ))
}

fn parse_facade_generic_params(rest: &str) -> Vec<String> {
    parse_facade_generic_entries(rest)
        .into_iter()
        .map(|generic| {
            generic
                .split_once(':')
                .map(|(name, _)| name)
                .unwrap_or(generic)
                .trim()
                .to_string()
        })
        .filter(|name| !name.is_empty())
        .collect()
}

fn parse_facade_generic_bounds(rest: &str) -> HashMap<String, String> {
    parse_facade_generic_entries(rest)
        .into_iter()
        .filter_map(|generic| {
            let (name, bound) = generic.split_once(':')?;
            Some((name.trim().to_string(), bound.trim().to_string()))
        })
        .collect()
}

fn parse_facade_generic_entries(rest: &str) -> Vec<&str> {
    let Some(generic_start) = rest.find('<') else {
        return Vec::new();
    };
    let Some(params_start) = rest.find('(') else {
        return Vec::new();
    };
    if generic_start > params_start {
        return Vec::new();
    }
    let Some(generic_end) = matching_angle(rest, generic_start) else {
        return Vec::new();
    };
    split_top_level(&rest[generic_start + 1..generic_end], ',')
}

fn matching_angle(s: &str, open: usize) -> Option<usize> {
    let mut depth = 0usize;
    for (idx, ch) in s.char_indices().skip_while(|(idx, _)| *idx < open) {
        match ch {
            '<' => depth += 1,
            '>' => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    return Some(idx);
                }
            }
            _ => {}
        }
    }
    None
}

fn matching_paren(s: &str, open: usize) -> Option<usize> {
    let mut depth = 0usize;
    for (idx, ch) in s.char_indices().skip_while(|(idx, _)| *idx < open) {
        match ch {
            '(' => depth += 1,
            ')' => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    return Some(idx);
                }
            }
            _ => {}
        }
    }
    None
}

fn split_top_level(s: &str, sep: char) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0usize;
    let mut angle_depth = 0i32;
    let mut paren_depth = 0i32;
    for (idx, ch) in s.char_indices() {
        match ch {
            '<' => angle_depth += 1,
            '>' => angle_depth -= 1,
            '(' => paren_depth += 1,
            ')' => paren_depth -= 1,
            ch if ch == sep && angle_depth == 0 && paren_depth == 0 => {
                out.push(&s[start..idx]);
                start = idx + ch.len_utf8();
            }
            _ => {}
        }
    }
    out.push(&s[start..]);
    out
}

fn rust_type_is_result(ty: &str) -> bool {
    new_java2rust::types::rendered_rust_type_is_result(ty)
}

fn rust_return_payload_is_optional(ty: &str) -> bool {
    new_java2rust::types::rendered_rust_option_inner(&rust_return_payload_type(ty)).is_some()
}

fn rust_return_payload_type(ty: &str) -> String {
    let ty = ty.trim().trim_end_matches(';').trim();
    if let Some(args) = new_java2rust::types::rendered_rust_result_args(ty) {
        return args
            .first()
            .map(|payload| (*payload).to_string())
            .unwrap_or_else(|| ty.to_string());
    }
    ty.to_string()
}

fn rust_type_accepts_none(ty: &str, abi: &FacadeFnAbi) -> bool {
    let ty = ty.trim();
    new_java2rust::types::rendered_rust_type_is_option(ty)
        || (abi.generic_params.iter().any(|param| param == ty)
            && !abi.generic_bounds.contains_key(ty))
}

fn rust_param_is_borrowed_or_borrowable(ty: &str, abi: &FacadeFnAbi) -> bool {
    let ty = ty.trim();
    ty.starts_with('&')
        || ty.contains("Into<String>")
        || ty.contains("AsRef<str>")
        || abi
            .generic_bounds
            .get(ty)
            .is_some_and(|bound| bound.contains("Into<String>") || bound.contains("AsRef<str>"))
}

fn java_type_for_rust_param(
    ty: &str,
    type_mappings: &[(String, String)],
    abi: &FacadeFnAbi,
) -> Option<new_java2rust::java_ir::JavaType> {
    let ty = rust_param_payload_type(ty);
    let bound = abi
        .generic_bounds
        .get(&ty)
        .map(String::as_str)
        .unwrap_or("");
    if ty == "String"
        || ty == "str"
        || ty.contains("Into<String>")
        || ty.contains("AsRef<str>")
        || bound.contains("Into<String>")
        || bound.contains("AsRef<str>")
    {
        return Some(new_java2rust::java_ir::JavaType::String);
    }
    match ty.as_str() {
        "bool" => Some(new_java2rust::java_ir::JavaType::Primitive(
            new_java2rust::java_ir::PrimitiveType::Boolean,
        )),
        "i8" => Some(new_java2rust::java_ir::JavaType::Primitive(
            new_java2rust::java_ir::PrimitiveType::Byte,
        )),
        "i16" => Some(new_java2rust::java_ir::JavaType::Primitive(
            new_java2rust::java_ir::PrimitiveType::Short,
        )),
        "i32" | "usize" => Some(new_java2rust::java_ir::JavaType::Primitive(
            new_java2rust::java_ir::PrimitiveType::Int,
        )),
        "i64" => Some(new_java2rust::java_ir::JavaType::Primitive(
            new_java2rust::java_ir::PrimitiveType::Long,
        )),
        "f32" => Some(new_java2rust::java_ir::JavaType::Primitive(
            new_java2rust::java_ir::PrimitiveType::Float,
        )),
        "f64" => Some(new_java2rust::java_ir::JavaType::Primitive(
            new_java2rust::java_ir::PrimitiveType::Double,
        )),
        _ => type_mappings
            .iter()
            .find(|(rust_type, _)| rust_type == &ty)
            .map(|(_, java_type)| new_java2rust::java_ir::JavaType::Named {
                name: java_type.clone(),
                args: Vec::new(),
            }),
    }
}

fn rust_param_payload_type(ty: &str) -> String {
    let mut ty = ty.trim();
    if let Some(inner) = new_java2rust::types::rendered_rust_option_inner(ty) {
        ty = inner.trim();
    }
    ty.trim_start_matches("&mut ")
        .trim_start_matches('&')
        .trim()
        .to_string()
}

fn print_diagnostics(diagnostics: &new_java2rust::diagnostics::DiagnosticBag) {
    for diagnostic in diagnostics.iter() {
        eprintln!(
            "{:?} {}: {}",
            diagnostic.severity(),
            diagnostic.code(),
            diagnostic.message()
        );
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn facade_self_type_is_bound_before_leaving_its_impl() {
        let (_, abi) = super::parse_facade_fn_signature(
            "pub fn copy(&self, other: &Self) -> Result<Self, SelfError> {",
        )
        .unwrap();
        let resolved = super::resolve_facade_self_type(&abi, "dep_runtime::Value");
        assert_eq!(resolved.params, ["&dep_runtime::Value"]);
        assert_eq!(
            resolved.return_type.as_deref(),
            Some("Result<dep_runtime::Value, SelfError>")
        );
        assert_eq!(resolved.receiver, super::FacadeFnReceiver::BorrowedSelf);
    }

    #[test]
    fn facade_abi_scope_does_not_capture_free_functions_or_literal_braces() {
        let source = r####"
impl Value {
    pub fn combine(&self, other: &Value) -> Value {
        let _ = "} impl Wrong { pub fn fake() {";
        let _ = r###"} impl Wrong {"###;
        let _ = '}';
        let _ = '\\';
        let _ = '\u{7d}';
        // } impl Wrong {
        /* } /* nested } */ impl Wrong { */
        other.clone()
    }
    pub fn identity(&self) -> i32 { 1 }
}
pub fn combine(value: &Value, other: &Value) -> Value { value.combine(other) }
pub fn outside() -> i32 { 7 }
impl Other {
    pub fn identity(&mut self) -> i32 { 2 }
}
"####;
        let abi = super::parse_facade_abi(source);
        let combine = &abi.fns[&("Value".into(), "combine".into())];
        assert_eq!(combine.receiver, super::FacadeFnReceiver::BorrowedSelf);
        assert_eq!(combine.params, ["&Value"]);
        assert_eq!(abi.fns.len(), 3, "{:?}", abi.fns);
        assert_eq!(abi.free_fns.len(), 2);
        assert_eq!(abi.free_fns["combine"].params, ["&Value", "&Value"]);
        assert_eq!(
            abi.free_fns["combine"].receiver,
            super::FacadeFnReceiver::None
        );
        assert_eq!(
            abi.fns[&("Value".into(), "identity".into())].receiver,
            super::FacadeFnReceiver::BorrowedSelf
        );
        assert_eq!(
            abi.fns[&("Other".into(), "identity".into())].receiver,
            super::FacadeFnReceiver::MutBorrowedSelf
        );
    }

    use super::*;
    use new_java2rust::facts::{FactProvenance, NullabilityState};

    #[test]
    fn runtime_assets_cli_requires_a_known_bundle_and_one_destination() {
        let parse = |args: &[&str]| parse_args(args.iter().map(|arg| arg.to_string()));
        assert_eq!(
            parse(&["emit-runtime-assets", "java-charset", "out/vendor"]),
            Some(Args::EmitRuntimeAssets {
                bundle: new_java2rust::runtime_assets::RuntimeBundle::JavaCharset,
                destination: "out/vendor".into(),
            })
        );
        assert_eq!(
            parse(&["emit-runtime-assets", "java-date", "out/vendor"]),
            Some(Args::EmitRuntimeAssets {
                bundle: new_java2rust::runtime_assets::RuntimeBundle::JavaDate,
                destination: "out/vendor".into(),
            })
        );
        for args in [
            vec!["emit-runtime-assets"],
            vec!["emit-runtime-assets", "java-charset"],
            vec!["emit-runtime-assets", "unknown", "out"],
            vec!["emit-runtime-assets", "java-charset", "--out"],
            vec!["emit-runtime-assets", "java-charset", "out", "extra"],
        ] {
            assert_eq!(parse(&args), None);
        }
    }

    #[test]
    fn runtime_support_cli_validates_named_producer_owned_snippets() {
        let parse = |args: &[&str]| parse_args(args.iter().map(|arg| arg.to_string()));
        assert_eq!(
            parse(&["emit-runtime-support", "floating-point-display"]),
            Some(Args::EmitRuntimeSupport {
                kind: new_java2rust::RuntimeSupport::FloatingPointDisplay
            })
        );
        assert_eq!(
            parse(&["emit-runtime-support", "checked-iterator"]),
            Some(Args::EmitRuntimeSupport {
                kind: new_java2rust::RuntimeSupport::CheckedIterator
            })
        );
        assert_eq!(parse(&["emit-runtime-support"]), None);
        assert_eq!(parse(&["emit-runtime-support", "unknown"]), None);
        assert_eq!(
            parse(&["emit-runtime-support", "floating-point-display", "extra"]),
            None
        );
    }

    #[test]
    fn parse_args_accepts_facts_and_external_pack_manifest_inputs() {
        let args = parse_args(
            [
                "--facts",
                "overrides.facts",
                "--external-pack-manifest",
                "dep.pack",
                "--external-pack-manifest",
                "native.pack",
                "Example.java",
            ]
            .into_iter()
            .map(str::to_string),
        );

        assert_eq!(
            args,
            Some(Args::Translate {
                source_path: "Example.java".to_string(),
                external_inputs: ExternalInputPaths {
                    facts_paths: vec!["overrides.facts".to_string()],
                    pack_manifest_paths: vec!["dep.pack".to_string(), "native.pack".to_string()],
                    builtin_pack_names: Vec::new(),
                    enable_builtin_external_packs: true,
                },
                context_dirs: Vec::new(),
                context_summary_dirs: Vec::new(),
                context_dir_packages: Vec::new(),
                context_dirs_are_emitted: false,
            })
        );
    }

    #[test]
    fn parse_args_rejects_missing_external_pack_manifest_path() {
        assert!(parse_args(["--external-pack-manifest"].into_iter().map(str::to_string)).is_none());
    }

    #[test]
    fn parse_args_accepts_resolver_bench_external_inputs() {
        let args = parse_args(
            [
                "resolver-bench",
                "--facts",
                "overrides.facts",
                "--external-pack-manifest",
                "dep.pack",
                "--builtin-external-pack",
                "hdf5",
                "src/main/java",
            ]
            .into_iter()
            .map(str::to_string),
        );

        assert_eq!(
            args,
            Some(Args::ResolverBench {
                root_path: "src/main/java".to_string(),
                external_inputs: ExternalInputPaths {
                    facts_paths: vec!["overrides.facts".to_string()],
                    pack_manifest_paths: vec!["dep.pack".to_string()],
                    builtin_pack_names: vec!["hdf5".to_string()],
                    enable_builtin_external_packs: true,
                },
                source_roots: Vec::new(),
            })
        );
    }

    #[test]
    fn parse_args_accepts_resolver_bench_dependency_source_roots() {
        let args = parse_args(
            [
                "resolver-bench",
                "--source-root",
                "co-translate:deps/picard/src/main/java",
                "--source-root",
                "source-summary:deps/barclay-summary",
                "src/main/java",
            ]
            .into_iter()
            .map(str::to_string),
        );

        assert_eq!(
            args,
            Some(Args::ResolverBench {
                root_path: "src/main/java".to_string(),
                external_inputs: ExternalInputPaths::default(),
                source_roots: vec![
                    CliSourceRoot {
                        mode: new_java2rust::dependency_mode::DependencyMode::CoTranslateSource,
                        path: "deps/picard/src/main/java".to_string(),
                        package_prefixes: Vec::new(),
                    },
                    CliSourceRoot {
                        mode: new_java2rust::dependency_mode::DependencyMode::SourceSummary,
                        path: "deps/barclay-summary".to_string(),
                        package_prefixes: Vec::new(),
                    },
                ],
            })
        );
    }

    #[test]
    fn parse_args_accepts_resolver_bench_dependency_source_root_package_prefixes() {
        let args = parse_args(
            [
                "resolver-bench",
                "--source-root-package",
                "source-summary:deps/htsjdk/src/main/java:htsjdk.variant.variantcontext",
                "src/main/java",
            ]
            .into_iter()
            .map(str::to_string),
        );

        assert_eq!(
            args,
            Some(Args::ResolverBench {
                root_path: "src/main/java".to_string(),
                external_inputs: ExternalInputPaths::default(),
                source_roots: vec![CliSourceRoot {
                    mode: new_java2rust::dependency_mode::DependencyMode::SourceSummary,
                    path: "deps/htsjdk/src/main/java".to_string(),
                    package_prefixes: vec!["htsjdk.variant.variantcontext".to_string()],
                }],
            })
        );
    }

    #[test]
    fn parse_args_rejects_invalid_resolver_bench_source_root_specs() {
        assert!(
            parse_args(
                [
                    "resolver-bench",
                    "--source-root",
                    "external-fact-model:deps/runtime",
                    "src/main/java"
                ]
                .into_iter()
                .map(str::to_string)
            )
            .is_none()
        );
        assert!(
            parse_args(
                [
                    "resolver-bench",
                    "--source-root",
                    "source-summary:",
                    "src/main/java"
                ]
                .into_iter()
                .map(str::to_string)
            )
            .is_none()
        );
        assert!(
            parse_args(
                [
                    "resolver-bench",
                    "--source-root-package",
                    "source-summary:deps/runtime:",
                    "src/main/java"
                ]
                .into_iter()
                .map(str::to_string)
            )
            .is_none()
        );
        assert!(
            parse_args(
                [
                    "resolver-bench",
                    "--source-root-package",
                    "source-summary::dep.keep",
                    "src/main/java"
                ]
                .into_iter()
                .map(str::to_string)
            )
            .is_none()
        );
    }

    #[test]
    fn parse_args_accepts_resolver_bench_builtin_pack_baseline_flag() {
        let args = parse_args(
            [
                "resolver-bench",
                "--no-builtin-external-packs",
                "src/main/java",
            ]
            .into_iter()
            .map(str::to_string),
        );

        assert_eq!(
            args,
            Some(Args::ResolverBench {
                root_path: "src/main/java".to_string(),
                external_inputs: ExternalInputPaths {
                    facts_paths: Vec::new(),
                    pack_manifest_paths: Vec::new(),
                    builtin_pack_names: Vec::new(),
                    enable_builtin_external_packs: false,
                },
                source_roots: Vec::new(),
            })
        );
    }

    #[test]
    fn parse_args_accepts_explicit_builtin_pack_for_translation() {
        assert_eq!(
            parse_args(
                [
                    "--builtin-external-pack",
                    "htsjdk.tribble.feature",
                    "Example.java",
                ]
                .into_iter()
                .map(str::to_string)
            ),
            Some(Args::Translate {
                source_path: "Example.java".to_string(),
                external_inputs: ExternalInputPaths {
                    facts_paths: Vec::new(),
                    pack_manifest_paths: Vec::new(),
                    builtin_pack_names: vec!["htsjdk.tribble.feature".to_string()],
                    enable_builtin_external_packs: true,
                },
                context_dirs: Vec::new(),
                context_summary_dirs: Vec::new(),
                context_dir_packages: Vec::new(),
                context_dirs_are_emitted: false,
            })
        );
    }

    #[test]
    fn parse_args_accepts_context_dir_for_translation() {
        assert_eq!(
            parse_args(
                ["--context-dir", "src/main/java/pkg", "Example.java"]
                    .into_iter()
                    .map(str::to_string)
            ),
            Some(Args::Translate {
                source_path: "Example.java".to_string(),
                external_inputs: ExternalInputPaths::default(),
                context_dirs: vec!["src/main/java/pkg".to_string()],
                context_summary_dirs: Vec::new(),
                context_dir_packages: Vec::new(),
                context_dirs_are_emitted: false,
            })
        );
    }

    #[test]
    fn parse_args_accepts_emitted_context_dir_for_translation() {
        assert_eq!(
            parse_args(
                [
                    "--context-dir",
                    "src/main/java/pkg",
                    "--context-dir-emitted",
                    "Example.java",
                ]
                .into_iter()
                .map(str::to_string)
            ),
            Some(Args::Translate {
                source_path: "Example.java".to_string(),
                external_inputs: ExternalInputPaths::default(),
                context_dirs: vec!["src/main/java/pkg".to_string()],
                context_summary_dirs: Vec::new(),
                context_dir_packages: Vec::new(),
                context_dirs_are_emitted: true,
            })
        );
    }

    #[test]
    fn parse_args_accepts_source_summary_context_dir_for_translation() {
        assert_eq!(
            parse_args(
                [
                    "--context-source-summary-dir",
                    "deps/summary/src/main/java",
                    "Example.java",
                ]
                .into_iter()
                .map(str::to_string)
            ),
            Some(Args::Translate {
                source_path: "Example.java".to_string(),
                external_inputs: ExternalInputPaths::default(),
                context_dirs: Vec::new(),
                context_summary_dirs: vec!["deps/summary/src/main/java".to_string()],
                context_dir_packages: Vec::new(),
                context_dirs_are_emitted: false,
            })
        );
    }

    #[test]
    fn parse_args_accepts_selected_primary_files_for_batch_translation() {
        assert_eq!(
            parse_args(
                [
                    "translate-batch",
                    "--primary",
                    "src/main/java",
                    "--primary-file",
                    "pkg/A.java",
                    "--primary-file",
                    "/checkout/pkg/B.java",
                    "--emit-primary-file",
                    "pkg/A.java",
                    "--out-dir",
                    "out",
                ]
                .into_iter()
                .map(str::to_string),
            ),
            Some(Args::TranslateBatch {
                primary_path: "src/main/java".to_string(),
                primary_files: vec!["pkg/A.java".to_string(), "/checkout/pkg/B.java".to_string(),],
                emit_primary_files: vec!["pkg/A.java".to_string()],
                diagnostic_output_primary_files: Vec::new(),
                out_dir: "out".to_string(),
                generated_dir: None,
                external_inputs: ExternalInputPaths::default(),
                context_dirs: Vec::new(),
                context_summary_dirs: Vec::new(),
                context_dir_packages: Vec::new(),
                context_dirs_are_emitted: false,
                jobs: 10,
                phase_events_path: None,
                worker_events_path: None,
            })
        );
    }

    #[test]
    fn parse_args_accepts_package_filtered_context_dir_for_translation() {
        assert_eq!(
            parse_args(
                [
                    "--context-dir-package",
                    "src/main/java:org.example.engine",
                    "Example.java",
                ]
                .into_iter()
                .map(str::to_string)
            ),
            Some(Args::Translate {
                source_path: "Example.java".to_string(),
                external_inputs: ExternalInputPaths::default(),
                context_dirs: Vec::new(),
                context_summary_dirs: Vec::new(),
                context_dir_packages: vec![ContextDirPackage {
                    path: "src/main/java".to_string(),
                    package_prefix: "org.example.engine".to_string(),
                }],
                context_dirs_are_emitted: false,
            })
        );
    }

    #[test]
    fn package_filtered_context_sources_only_load_matching_packages() {
        let temp_dir = std::env::temp_dir().join(format!(
            "new_java2rust_context_filter_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&temp_dir);
        std::fs::create_dir_all(temp_dir.join("src/org/example/engine")).unwrap();
        std::fs::create_dir_all(temp_dir.join("src/org/example/other")).unwrap();
        std::fs::write(
            temp_dir.join("src/org/example/engine/Base.java"),
            "package org.example.engine;\nclass Base {}\n",
        )
        .unwrap();
        std::fs::create_dir_all(temp_dir.join("src/org/example/engine/nested")).unwrap();
        std::fs::write(
            temp_dir.join("src/org/example/engine/nested/Nested.java"),
            "package org.example.engine.nested;\nclass Nested {}\n",
        )
        .unwrap();
        std::fs::write(
            temp_dir.join("src/org/example/other/Other.java"),
            "package org.example.other;\nclass Other {}\n",
        )
        .unwrap();

        let sources = load_context_sources(
            &[],
            &[ContextDirPackage {
                path: temp_dir.join("src").to_string_lossy().to_string(),
                package_prefix: "org.example.engine".to_string(),
            }],
            SourceEncoding::Utf8,
        )
        .unwrap();

        assert_eq!(sources.len(), 2);
        assert!(sources.iter().any(|source| source.contains("class Base")));
        assert!(sources.iter().any(|source| source.contains("class Nested")));
        assert!(!sources.iter().any(|source| source.contains("class Other")));
    }

    #[test]
    fn parse_args_accepts_builtin_pack_baseline_flag_for_translation() {
        let Args::Translate {
            external_inputs, ..
        } = parse_args(
            ["--no-builtin-external-packs", "Example.java"]
                .into_iter()
                .map(str::to_string),
        )
        .expect("translation should accept disabling builtin external packs")
        else {
            panic!("expected translation args");
        };
        assert!(!external_inputs.enable_builtin_external_packs);
        assert!(
            parse_args(
                ["--source-root", "source-summary:deps", "Example.java"]
                    .into_iter()
                    .map(str::to_string)
            )
            .is_none()
        );
    }

    #[test]
    fn external_input_files_are_merged_into_one_fact_set() {
        let temp_dir =
            std::env::temp_dir().join(format!("new_java2rust_cli_inputs_{}", std::process::id()));
        std::fs::create_dir_all(&temp_dir).unwrap();
        let facts_path = temp_dir.join("overrides.facts");
        let manifest_path = temp_dir.join("dep.pack");
        std::fs::write(
            &facts_path,
            "external-api getName DepRecord getter read-only definitely-non-null return=String\n",
        )
        .unwrap();
        std::fs::write(
            &manifest_path,
            "external-pack dep dep external-fact-model semantic target=crate::external::dep\n\
             external-pack dep DepReader external-fact-model semantic target=crate::external::dep\n\
             external-pack-api dep DepReader read semantic getter read-only maybe-null return=DepRecord\n",
        )
        .unwrap();

        let inputs = ExternalInputPaths {
            facts_paths: vec![facts_path.to_string_lossy().to_string()],
            pack_manifest_paths: vec![manifest_path.to_string_lossy().to_string()],
            builtin_pack_names: vec!["htsjdk.tribble.feature".to_string()],
            enable_builtin_external_packs: true,
        };
        let (facts, diagnostics) = load_external_inputs(&inputs).unwrap();

        assert!(diagnostics.is_empty());
        assert_eq!(
            facts
                .external_api_effect_for_receiver(Some("DepRecord"), "getName")
                .unwrap()
                .provenance,
            FactProvenance::UserOverride
        );
        let read = facts
            .external_api_effect_for_receiver(Some("DepReader"), "read")
            .unwrap();
        assert_eq!(read.provenance, FactProvenance::ExternalLibraryPack);
        assert_eq!(read.return_nullability, NullabilityState::MaybeNull);
        assert!(facts.external_library_pack_for_type("dep.Record").is_some());
        assert!(
            facts
                .external_library_pack_for_type("htsjdk.tribble.FeatureReader")
                .is_some()
        );

        std::fs::remove_file(facts_path).unwrap();
        std::fs::remove_file(manifest_path).unwrap();
        std::fs::remove_dir(temp_dir).unwrap();
    }

    #[test]
    fn resolver_bench_external_inputs_register_fact_providers() {
        let temp_dir = std::env::temp_dir().join(format!(
            "new_java2rust_cli_bench_inputs_{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&temp_dir).unwrap();
        let facts_path = temp_dir.join("overrides.facts");
        let manifest_path = temp_dir.join("dep.pack");
        std::fs::write(
            &facts_path,
            "external-api getName DepRecord getter read-only definitely-non-null return=String\n",
        )
        .unwrap();
        std::fs::write(
            &manifest_path,
            "external-pack dep dep rust-crate-mapping mapped target=dep_runtime\n\
             external-pack dep DepReader rust-crate-mapping mapped target=dep_runtime\n\
             external-pack-api dep DepReader read mapped getter read-only maybe-null return=DepRecord\n",
        )
        .unwrap();

        let inputs = ExternalInputPaths {
            facts_paths: vec![facts_path.to_string_lossy().to_string()],
            pack_manifest_paths: vec![manifest_path.to_string_lossy().to_string()],
            builtin_pack_names: vec!["hdf5".to_string()],
            enable_builtin_external_packs: true,
        };
        let mut config =
            new_java2rust::dependency_mode::DependencyModeConfig::for_primary_source_root(
                temp_dir.join("src"),
            );
        let diagnostics = load_external_fact_providers(&inputs, &mut config).unwrap();

        assert!(diagnostics.is_empty());
        assert_eq!(config.fact_providers().len(), 3);
        assert_eq!(
            config.fact_providers()[0].mode(),
            new_java2rust::dependency_mode::DependencyMode::ExternalFactModel
        );
        assert_eq!(
            config.fact_providers()[1].mode(),
            new_java2rust::dependency_mode::DependencyMode::RustCrateMapping
        );
        assert_eq!(
            config.fact_providers()[1]
                .facts()
                .external_library_pack_for_type("dep.Record")
                .unwrap()
                .rust_target
                .as_deref(),
            Some("dep_runtime")
        );
        assert_eq!(
            config.fact_providers()[2].name(),
            "builtin-pack:hdf5".to_string()
        );
        assert_eq!(
            config.fact_providers()[2].mode(),
            new_java2rust::dependency_mode::DependencyMode::RustCrateMapping
        );
        assert!(
            config.fact_providers()[2]
                .facts()
                .external_library_pack_for_type("HDF5File")
                .is_some()
        );

        std::fs::remove_file(facts_path).unwrap();
        std::fs::remove_file(manifest_path).unwrap();
        std::fs::remove_dir(temp_dir).unwrap();
    }

    #[test]
    fn resolver_bench_rejects_mixed_mode_manifest_provider() {
        let temp_dir = std::env::temp_dir().join(format!(
            "new_java2rust_cli_mixed_manifest_{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&temp_dir).unwrap();
        let manifest_path = temp_dir.join("mixed.pack");
        std::fs::write(
            &manifest_path,
            "external-pack dep.a dep.a external-fact-model semantic\n\
             external-pack dep.b dep.b rust-crate-mapping mapped target=dep_b\n",
        )
        .unwrap();

        let inputs = ExternalInputPaths {
            facts_paths: Vec::new(),
            pack_manifest_paths: vec![manifest_path.to_string_lossy().to_string()],
            builtin_pack_names: Vec::new(),
            enable_builtin_external_packs: true,
        };
        let mut config =
            new_java2rust::dependency_mode::DependencyModeConfig::for_primary_source_root("src");
        let err = load_external_fact_providers(&inputs, &mut config).unwrap_err();

        assert!(
            err.contains("failed to register external pack manifest"),
            "{err}"
        );
        assert!(
            err.contains("manifest:") && err.contains("mixed.pack"),
            "{err}"
        );
        assert!(
            err.contains("external-fact-model, rust-crate-mapping"),
            "{err}"
        );
        assert!(
            err.contains("split mixed-mode manifests into separate providers"),
            "{err}"
        );
        assert!(config.fact_providers().is_empty());

        std::fs::remove_file(manifest_path).unwrap();
        std::fs::remove_dir(temp_dir).unwrap();
    }

    #[test]
    fn external_pack_ingestion_keeps_declared_free_function_over_same_named_method() {
        use new_java2rust::facts::{ExternalArgumentAliasPolicy, FactProvenance};
        let temp_dir = std::env::temp_dir().join(format!(
            "new_java2rust_cli_free_function_{}",
            std::process::id()
        ));
        let facade_dir = temp_dir.join("facade/src");
        std::fs::create_dir_all(&facade_dir).unwrap();
        std::fs::write(
            facade_dir.join("lib.rs"),
            r#"
pub struct Value(pub i32);
impl Value {
    pub fn multiply(&self, other: impl std::borrow::Borrow<Value>) -> Result<Value, ()> {
        Ok(Value(self.0 * other.borrow().0))
    }
}
pub fn multiply(
    value: impl std::borrow::Borrow<Value>,
    other: &Value,
) -> Result<Value, ()> { value.borrow().multiply(other) }
"#,
        )
        .unwrap();
        let manifest_path = temp_dir.join("dep.pack");
        std::fs::write(&manifest_path, "external-pack dep Value rust-crate-mapping mapped target=dep_facade path=facade\nexternal-pack-api dep Value multiply mapped getter read-only definitely-non-null params=Value return=Value rust=multiply rust-result=true\nexternal-pack-argument dep Value multiply 0 definitely-non-null read-only borrowed type=Value\n").unwrap();
        let inputs = ExternalInputPaths {
            facts_paths: vec![],
            pack_manifest_paths: vec![manifest_path.to_string_lossy().into_owned()],
            builtin_pack_names: vec![],
            enable_builtin_external_packs: false,
        };
        let (facts, diagnostics) = load_external_inputs(&inputs).unwrap();
        assert!(!diagnostics.has_errors(), "{diagnostics:?}");
        assert!(
            facts
                .facade_abi_for_external_method("Value", "multiply", 1)
                .is_none()
        );
        let arg = facts
            .external_api_argument_effect_for_receiver(Some("Value"), "multiply", 0)
            .unwrap();
        assert_eq!(arg.alias_policy, ExternalArgumentAliasPolicy::Borrowed);
        assert_eq!(arg.provenance, FactProvenance::ExternalLibraryPack);
        assert_eq!(
            facts
                .external_crate_api_mapping_for_receiver("Value", "multiply", Some(1))
                .unwrap()
                .rust_name,
            "multiply"
        );
        std::fs::remove_dir_all(temp_dir).unwrap();
    }

    #[test]
    fn external_pack_ingestion_derives_facade_constructor_args_and_conversions() {
        let temp_dir = std::env::temp_dir().join(format!(
            "new_java2rust_cli_facade_abi_{}",
            std::process::id()
        ));
        let facade_dir = temp_dir.join("facade/src");
        std::fs::create_dir_all(&facade_dir).unwrap();
        std::fs::write(
            facade_dir.join("lib.rs"),
            "pub struct RootAllocator;\n\
             pub struct IntVector;\n\
             pub enum FieldVector { Int(IntVector) }\n\
             impl IntVector {\n\
                 pub fn new(name: impl Into<String>, allocator: &RootAllocator) -> Self { IntVector }\n\
             }\n\
             impl From<IntVector> for FieldVector {\n\
                 fn from(value: IntVector) -> Self { FieldVector::Int(value) }\n\
             }\n",
        )
        .unwrap();
        let manifest_path = temp_dir.join("dep.pack");
        std::fs::write(
            &manifest_path,
            "external-pack dep RootAllocator rust-crate-mapping mapped target=dep_facade path=facade\n\
             external-pack dep IntVector rust-crate-mapping mapped target=dep_facade path=facade\n\
             external-pack dep FieldVector rust-crate-mapping mapped target=dep_facade path=facade\n\
             external-pack-constructor dep IntVector 2 mapped rust-type=IntVector rust=new\n",
        )
        .unwrap();

        let inputs = ExternalInputPaths {
            facts_paths: Vec::new(),
            pack_manifest_paths: vec![manifest_path.to_string_lossy().to_string()],
            builtin_pack_names: Vec::new(),
            enable_builtin_external_packs: false,
        };
        let (facts, diagnostics) = load_external_inputs(&inputs).unwrap();

        assert!(diagnostics.is_empty());
        let allocator_arg = facts
            .external_constructor_argument_effect_for("IntVector", 2, 1)
            .expect("facade &RootAllocator parameter should become a constructor arg fact");
        assert_eq!(
            allocator_arg.parameter_nullability,
            NullabilityState::DefinitelyNonNull
        );
        assert_eq!(
            allocator_arg.alias_policy,
            new_java2rust::facts::ExternalArgumentAliasPolicy::Borrowed
        );
        assert!(
            facts
                .external_conversion_adapter_for("IntVector", "FieldVector")
                .is_some()
        );

        std::fs::remove_dir_all(temp_dir).unwrap();
    }

    #[test]
    fn external_pack_ingestion_keeps_nullable_unconstrained_generic_arguments() {
        let temp_dir = std::env::temp_dir().join(format!(
            "new_java2rust_cli_facade_generic_{}",
            std::process::id()
        ));
        let facade_dir = temp_dir.join("facade/src");
        std::fs::create_dir_all(&facade_dir).unwrap();
        std::fs::write(
            facade_dir.join("lib.rs"),
            "pub struct Assert;\n\
             pub struct Schema;\n\
             pub struct Buffer;\n\
             impl Assert {\n\
                 pub fn get_schema(&self) -> Option<&Schema> { None }\n\
                 pub fn assert_null<T>(_actual: T) {}\n\
                 pub fn set_string<S: Into<String>>(_actual: S) {}\n\
             }\n\
             impl Buffer {\n\
                 pub fn new(_bytes: &mut [u8]) -> Self { Self }\n\
             }\n",
        )
        .unwrap();
        let manifest_path = temp_dir.join("dep.pack");
        std::fs::write(
            &manifest_path,
            "external-pack dep Assert rust-crate-mapping mapped target=dep_facade path=facade\n\
             external-pack dep Schema rust-crate-mapping mapped target=dep_facade path=facade\n\
             external-pack-api dep Assert getSchema mapped getter read-only maybe-null args=0 return=Schema rust=get_schema\n\
             external-pack-api dep Assert assertNull mapped side-effect read-only definitely-non-null args=1 return=void rust=assert_null\n\
             external-pack-argument dep Assert assertNull 0 maybe-null read-only borrowed type=Object\n\
             external-pack-api dep Assert setString mapped side-effect read-only definitely-non-null args=1 return=void rust=set_string\n\
             external-pack-argument dep Assert setString 0 maybe-null read-only borrowed type=String\n\
             external-pack dep Buffer rust-crate-mapping mapped target=dep_facade path=facade\n\
             external-pack-constructor dep Buffer 1 mapped rust-type=Buffer rust=new\n",
        )
        .unwrap();

        let inputs = ExternalInputPaths {
            facts_paths: Vec::new(),
            pack_manifest_paths: vec![manifest_path.to_string_lossy().to_string()],
            builtin_pack_names: Vec::new(),
            enable_builtin_external_packs: false,
        };
        let (facts, diagnostics) = load_external_inputs(&inputs).unwrap();

        assert!(diagnostics.is_empty());
        assert!(
            facts
                .external_api_argument_effect_for_receiver(Some("Assert"), "setString", 0)
                .is_some(),
            "{:?}",
            facts.external_api_argument_effect_facts
        );
        assert_eq!(
            facts
                .external_api_argument_effect_for_receiver(Some("Assert"), "assert_null", 0)
                .expect("unconstrained generic keeps nullable fact")
                .parameter_nullability,
            NullabilityState::MaybeNull
        );
        assert_eq!(
            facts
                .external_api_argument_effect_for_receiver(Some("Assert"), "set_string", 0)
                .expect("bounded generic should infer a required string facade argument")
                .parameter_nullability,
            NullabilityState::DefinitelyNonNull
        );
        let abi = facts
            .facade_abi_for_external_method("Assert", "getSchema", 0)
            .unwrap_or_else(|| {
                panic!(
                    "facade crate signature should generate a structured ABI fact; got {:?}",
                    facts.facade_abi_facts
                )
            });
        assert_eq!(
            abi.receiver,
            new_java2rust::facts::ReceiverAbi::BorrowedSelf
        );
        assert_eq!(
            abi.return_slot,
            new_java2rust::facts::FacadeSlot::Optional(Box::new(
                new_java2rust::facts::FacadeSlot::Borrowed,
            ))
        );
        assert_eq!(abi.result, new_java2rust::facts::ResultAbi::OptionWrapped);
        assert_eq!(abi.rust_path, "dep_facade::Assert::get_schema");
        assert_eq!(
            abi.borrow_source,
            Some(new_java2rust::facts::BorrowSource::Receiver)
        );
        assert_eq!(
            facts
                .external_constructor_argument_effect_for("Buffer", 1, 0)
                .expect("constructor &mut [u8] should become a mutating borrowed argument")
                .argument_mutability,
            new_java2rust::facts::ReceiverMutabilityFact::MutatesReceiver
        );

        std::fs::remove_dir_all(temp_dir).unwrap();
    }

    #[test]
    fn resolver_bench_rejects_unknown_builtin_pack_name() {
        let inputs = ExternalInputPaths {
            facts_paths: Vec::new(),
            pack_manifest_paths: Vec::new(),
            builtin_pack_names: vec!["missing-pack".to_string()],
            enable_builtin_external_packs: true,
        };
        let mut config =
            new_java2rust::dependency_mode::DependencyModeConfig::for_primary_source_root("src");
        let err = load_external_fact_providers(&inputs, &mut config).unwrap_err();
        assert!(err.contains("unknown built-in external pack: missing-pack"));
    }
}

/// Optional authority is minted by this process from the actual original input
/// universe. No text facts/JSON file can manufacture a verified binding.
fn analyze_original_source_inputs(
    jdk: &Path, plan: &LoadedSourcePlan, compiled_paths: &[PathBuf], workspace: &Path, policy: &CliSourceInputPolicy,
) -> Result<new_java2rust::original_java_authority::VerifiedOriginalEnvironment,String> {
    use new_java2rust::original_java_authority::{VerifiedOriginalEnvironment,OwnedOriginalAnalysisRequest,OriginalEncoding};
    plan.validate_unchanged().map_err(|e|e.to_string())?;
    let environment = match policy {
        CliSourceInputPolicy::Uniform(encoding) => VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest {
            jdk_home:jdk.to_path_buf(),source_files:compiled_paths.to_vec(),workspace:workspace.to_path_buf(),
            encoding:match encoding { SourceEncoding::Utf8=>OriginalEncoding::Utf8,SourceEncoding::Iso8859_1=>OriginalEncoding::Iso8859_1 },
        }),
        CliSourceInputPolicy::Manifest(_) => VerifiedOriginalEnvironment::analyze_inputs(jdk,plan,compiled_paths,workspace),
    }?;
    environment.validate_input_plan(plan,compiled_paths)?;
    Ok(environment)
}

fn install_owned_original_analysis(
    facts: &mut new_java2rust::facts::FactSet,
    compiled_paths: &[PathBuf],
    plan: &LoadedSourcePlan,
    policy: &CliSourceInputPolicy,
    has_unmapped_summaries: bool,
) -> Result<Option<Arc<new_java2rust::original_java_authority::VerifiedOriginalEnvironment>>, String> {
    let Some(jdk) = env::var_os("JAVA2RUST_ORIGINAL_ANALYSIS_JDK") else { return Ok(None); };
    if has_unmapped_summaries {
        return Err("original_java_authority_summary_requires_original_mapping: caller-supplied summaries cannot certify original inherited member scope; provide an independent original compilation universe".into());
    }
    plan.validate_unchanged().map_err(|e|e.to_string())?;
    let parsed = plan.select(compiled_paths).map_err(|e|e.to_string())?.into_iter()
        .map(|unit|(unit.canonical_path().to_path_buf(),new_java2rust::parser::parse_java_source(unit.text())))
        .collect::<Vec<_>>();
    let workspace = env::var_os("JAVA2RUST_ORIGINAL_ANALYSIS_WORKSPACE").map(PathBuf::from)
        .unwrap_or_else(|| env::temp_dir().join(format!("java2rust-owned-original-{}-{}",std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos())));
    let environment = Arc::new(analyze_original_source_inputs(Path::new(&jdk), plan, compiled_paths, &workspace, policy)?);
    facts.original_anonymous_class_context = Some(environment.anonymous_class_context(
        &parsed.iter().map(|(path,unit)|(path.clone(),unit)).collect::<Vec<_>>()
    )?);
    facts.original_object_equals_context = Some(environment.object_equals_context(
        &parsed.iter().map(|(path,unit)|(path.clone(),unit)).collect::<Vec<_>>()
    )?);
    facts.original_object_hash_context = Some(environment.object_hash_context(
        &parsed.iter().map(|(path,unit)|(path.clone(),unit)).collect::<Vec<_>>()
    )?);
    facts.original_raw_collection_context = Some(
        environment.raw_collection_context(
            &parsed
                .iter()
                .map(|(path, unit)| (path.clone(), unit))
                .collect::<Vec<_>>(),
        )?,
    );
    Ok(Some(environment))
}

struct OwnedOriginalTypeSelection {
    context: new_java2rust::original_java_authority::VerifiedOriginalTypeSelectionContext,
    units: Vec<(PathBuf, OriginalTypeUnitRole)>,
}

// Preserve decoded text and the complete role/path census. Canonical aliases
// cannot be silently collapsed in only the analyzer or only the binder.
fn canonical_original_type_unit_inputs<'a>(
    units: &[(PathBuf, OriginalTypeUnitRole, &'a str)],
    encoding: SourceEncoding,
) -> Result<Vec<(PathBuf, OriginalTypeUnitRole, &'a str)>, String> {
    let mut seen = std::collections::HashSet::new();
    units.iter().map(|(path, role, source)| {
        let canonical = path.canonicalize().map_err(|error|
            format!("original TYPE source {}: {error}", path.display()))?;
        if !seen.insert(canonical.clone()) {
            return Err(format!("original TYPE duplicate canonical input across roles: {}", canonical.display()));
        }
        let actual = encoding.read(&canonical).map_err(|error|
            format!("original TYPE source {}: {error}", canonical.display()))?;
        if actual != *source {
            return Err(format!("original TYPE decoded source changed: {}", canonical.display()));
        }
        Ok((canonical, *role, *source))
    }).collect()
}

fn canonical_original_type_unit_inputs_with_plan<'a>(
    units: &[(PathBuf, OriginalTypeUnitRole, &'a str)], plan: &LoadedSourcePlan,
) -> Result<Vec<(PathBuf, OriginalTypeUnitRole, &'a str)>, String> {
    plan.validate_unchanged().map_err(|e|e.to_string())?;
    let paths = units.iter().map(|(path,_,_)|path.clone()).collect::<Vec<_>>();
    plan.validate_subset(&paths).map_err(|e|e.to_string())?;
    let mut seen = std::collections::BTreeSet::new();
    units.iter().map(|(path, role, source)| {
        let unit = plan.unit(path).map_err(|e|e.to_string())?;
        if !seen.insert(unit.canonical_path().to_path_buf()) { return Err("original TYPE duplicate canonical input across roles".into()); }
        if unit.text() != *source { return Err(format!("original TYPE decoded source changed: {}",unit.canonical_path().display())); }
        Ok((unit.canonical_path().to_path_buf(),*role,*source))
    }).collect()
}

fn load_owned_original_type_selection(
    primary: &[(PathBuf, &str)],
    context: &[(PathBuf, String)],
    summaries: &[(PathBuf, String)],
    plan: &LoadedSourcePlan,
    policy: &CliSourceInputPolicy,
    facts: &new_java2rust::facts::FactSet,
    shared_environment: Option<&Arc<new_java2rust::original_java_authority::VerifiedOriginalEnvironment>>,
) -> Result<Option<OwnedOriginalTypeSelection>, String> {
    let Some(jdk) = env::var_os("JAVA2RUST_ORIGINAL_TYPE_ANALYSIS_JDK") else {
        return Ok(None);
    };
    let mut inputs = primary.iter().map(|(path, source)|
        (path.clone(), OriginalTypeUnitRole::Primary, *source)).collect::<Vec<_>>();
    inputs.extend(context.iter().map(|(path, source)|
        (path.clone(), OriginalTypeUnitRole::Context, source.as_str())));
    inputs.extend(summaries.iter().map(|(path, source)|
        (path.clone(), OriginalTypeUnitRole::Summary, source.as_str())));
    let inputs = canonical_original_type_unit_inputs_with_plan(&inputs, plan)?;
    let parsed = inputs.iter().map(|(path, role, source)|
        (path.clone(), *role, new_java2rust::parser::parse_java_source(source))).collect::<Vec<_>>();
    let environment = if let Some(environment) = shared_environment {
        let old_jdk = env::var_os("JAVA2RUST_ORIGINAL_ANALYSIS_JDK")
            .ok_or_else(|| "original TYPE shared environment has no original JDK request".to_string())?;
        if PathBuf::from(&jdk).canonicalize().map_err(|error| error.to_string())?
            != PathBuf::from(old_jdk).canonicalize().map_err(|error| error.to_string())? {
            return Err("original TYPE and companion contexts require the same actual JDK execution".into());
        }
        if let Some(workspace) = env::var_os("JAVA2RUST_ORIGINAL_TYPE_ANALYSIS_WORKSPACE") {
            let old_workspace = env::var_os("JAVA2RUST_ORIGINAL_ANALYSIS_WORKSPACE")
                .ok_or_else(|| "original TYPE workspace cannot replace the already analyzed companion execution workspace".to_string())?;
            if PathBuf::from(workspace).canonicalize().map_err(|error| error.to_string())?
                != PathBuf::from(old_workspace).canonicalize().map_err(|error| error.to_string())? {
                return Err("original TYPE and companion contexts require the same actual analysis workspace".into());
            }
        }
        environment.validate_input_plan(plan, &inputs.iter().map(|(path,_,_)|path.clone()).collect::<Vec<_>>())?;
        Arc::clone(environment)
    } else {
        let workspace = env::var_os("JAVA2RUST_ORIGINAL_TYPE_ANALYSIS_WORKSPACE")
            .map(PathBuf::from).unwrap_or_else(|| env::temp_dir().join(format!(
                "java2rust-owned-original-type-{}-{}", std::process::id(),
                std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos(),
            )));
        Arc::new(analyze_original_source_inputs(Path::new(&jdk), plan,
            &inputs.iter().map(|(path,_,_)|path.clone()).collect::<Vec<_>>(), &workspace, policy)?)
    };
    let context = environment.type_selection_context(&parsed.iter()
        .map(|(path, role, unit)| (path.clone(), *role, unit)).collect::<Vec<_>>())?;
    context.validate_companion_contexts(facts)?;
    Ok(Some(OwnedOriginalTypeSelection {
        context,
        units: inputs.into_iter().map(|(path, role, _)| (path, role)).collect(),
    }))
}

#[cfg(test)]
mod original_type_input_contracts {
    use super::*;
    struct Inputs(PathBuf);
    impl Inputs {
        fn new() -> Self {
            let path = env::temp_dir().join(format!("original-type-input-contract-{}-{}", std::process::id(),
                std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
            fs::create_dir(&path).unwrap();
            Self(path)
        }
    }
    impl Drop for Inputs { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); } }

    #[test]
    fn named_type_input_census_preserves_roles_order_and_decoded_bytes() {
        let files = Inputs::new();
        let texts = ["class Primary {}", "class Context {}", "class Summary { String label = \"é\"; }"];
        let paths = [files.0.join("z.java"), files.0.join("a.java"), files.0.join("m.java")];
        for (path, source) in paths.iter().zip(texts) {
            fs::write(path, source.chars().map(|ch| u8::try_from(ch as u32).unwrap()).collect::<Vec<_>>()).unwrap();
        }
        let input = vec![
            (paths[0].clone(), OriginalTypeUnitRole::Primary, texts[0]),
            (paths[1].clone(), OriginalTypeUnitRole::Context, texts[1]),
            (paths[2].clone(), OriginalTypeUnitRole::Summary, texts[2]),
        ];
        let actual = canonical_original_type_unit_inputs(&input, SourceEncoding::Iso8859_1).unwrap();
        assert_eq!(actual.iter().map(|(_, role, _)| *role).collect::<Vec<_>>(),
            vec![OriginalTypeUnitRole::Primary, OriginalTypeUnitRole::Context, OriginalTypeUnitRole::Summary]);
        assert_eq!(actual.iter().map(|(path, _, text)| (path.clone(), *text)).collect::<Vec<_>>(),
            paths.iter().zip(texts).map(|(path, text)| (path.canonicalize().unwrap(), text)).collect::<Vec<_>>());
        assert!(canonical_original_type_unit_inputs(&input, SourceEncoding::Utf8).is_err(), "decoded input authority cannot silently change encoding");
    }

    #[test]
    fn named_type_input_census_rejects_alias_role_overlap_and_stale_text() {
        let files = Inputs::new();
        let path = files.0.join("Primary.java");
        let source = "class Primary {}";
        fs::write(&path, source).unwrap();
        let overlap = vec![
            (path.clone(), OriginalTypeUnitRole::Primary, source),
            (files.0.join(".").join("Primary.java"), OriginalTypeUnitRole::Summary, source),
        ];
        let error = canonical_original_type_unit_inputs(&overlap, SourceEncoding::Utf8).unwrap_err();
        assert!(error.contains("duplicate canonical input"), "{error}");
        fs::write(&path, "class Changed {}").unwrap();
        let stale = vec![(path, OriginalTypeUnitRole::Primary, source)];
        assert!(canonical_original_type_unit_inputs(&stale, SourceEncoding::Utf8).unwrap_err().contains("decoded source changed"));
    }
}

#[cfg(test)]
mod per_source_cli_input_contracts {
    use super::*;
    #[test]
    fn manifest_option_is_explicit_mutually_exclusive_and_reaches_all_source_commands() {
        for args in [
            vec!["--source-encodings-manifest","inputs.json","One.java"],
            vec!["translate-batch","--primary","src","--out-dir","out","--source-encodings-manifest","inputs.json"],
            vec!["resolver-bench","--source-encodings-manifest","inputs.json","src"],
        ] {
            let (_,policy)=parse_args_with_source_inputs(args.into_iter().map(str::to_owned)).unwrap();
            assert_eq!(policy,CliSourceInputPolicy::Manifest(PathBuf::from("inputs.json")));
        }
        for args in [
            vec!["--source-encoding","UTF-8","--source-encodings-manifest","inputs.json","One.java"],
            vec!["--source-encodings-manifest","inputs.json","--source-encoding","UTF-8","One.java"],
            vec!["--source-encodings-manifest","a","--source-encodings-manifest","b","One.java"],
            vec!["--source-encodings-manifest"],
        ] { assert!(parse_args_with_source_inputs(args.into_iter().map(str::to_owned)).is_none()); }
        assert_eq!(parse_args_with_encoding(["One.java".to_owned()].into_iter()).unwrap().1,SourceEncoding::Utf8);
    }
    #[test]
    fn mixed_discovery_keeps_excluded_candidates_roles_and_cached_emission_identity() {
        let root=env::temp_dir().join(format!("java2rust-mixed-cli-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        fs::create_dir_all(root.join("dependencies")).unwrap();
        let primary=root.join("Primary.java");let context=root.join("Context.java");
        let included=root.join("dependencies/Included.java");let excluded=root.join("dependencies/Excluded.java");
        fs::write(&primary,"class Primary {} // 😀").unwrap();
        fs::write(&context,b"class Context {} // caf\xe9").unwrap();
        fs::write(&included,"package chosen;\nclass Included {}").unwrap();
        fs::write(&excluded,"package other; class Excluded {}").unwrap();
        let manifest=root.join("inputs.json");
        let rows=[&primary,&context,&included,&excluded].into_iter().map(|path|
            serde_json::json!([path.to_str().unwrap(),if path==&context {"ISO-8859-1"}else{"UTF-8"},null])
        ).collect::<Vec<_>>();
        fs::write(&manifest,serde_json::to_vec(&serde_json::json!(["java2rust-source-encodings",2,rows])).unwrap()).unwrap();
        let packages=[ContextDirPackage{path:root.join("dependencies").to_str().unwrap().into(),package_prefix:"chosen".into()}];
        let units=load_translation_source_inputs(&[primary.to_str().unwrap().into()],&[context.to_str().unwrap().into()],&[],&packages,&CliSourceInputPolicy::Manifest(manifest)).unwrap();
        assert_eq!(units.plan.units().len(),4);assert_eq!(units.compiled_paths.len(),3);
        assert!(units.context[0].1.contains("café"));assert_eq!(units.summaries.len(),1);assert!(units.summaries[0].1.contains("package chosen"));
        let type_inputs=[(primary.clone(),OriginalTypeUnitRole::Primary,units.primary[0].source()),(context.clone(),OriginalTypeUnitRole::Context,units.context[0].1.as_str()),(included.clone(),OriginalTypeUnitRole::Summary,units.summaries[0].1.as_str())];
        let selected=canonical_original_type_unit_inputs_with_plan(&type_inputs,&units.plan).unwrap();
        assert_eq!(selected.iter().map(|u|u.1).collect::<Vec<_>>(),vec![OriginalTypeUnitRole::Primary,OriginalTypeUnitRole::Context,OriginalTypeUnitRole::Summary]);
        assert_eq!(cached_emission_paths(root.to_str().unwrap(),&["Primary.java".into()],&units.primary).unwrap(),vec![primary.to_str().unwrap().to_owned()]);
        assert!(cached_emission_paths(root.to_str().unwrap(),&["Context.java".into()],&units.primary).is_err());
        fs::write(&excluded,"package other; class Excluded {int changed;}").unwrap();
        assert!(units.plan.validate_unchanged().is_err(),"excluded discovery candidate remains an integrity input");
        fs::remove_dir_all(root).unwrap();
    }
}

#[cfg(test)]
#[path = "cli_typed_facade_ingestion_tests.rs"]
mod cli_typed_facade_ingestion_contracts;

#[cfg(test)]
mod jvm_audit_cli_contracts {
    use super::*;
    struct Files(PathBuf);
    impl Files {
        fn new() -> Self {
            let path = env::temp_dir().join(format!("java2rust-jvm-audit-cli-{}-{}", std::process::id(),
                std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
            fs::create_dir_all(&path).unwrap(); Self(path)
        }
    }
    impl Drop for Files { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); } }
    fn command(extra: &[&str]) -> Vec<String> {
        ["jvm-audit", "--primary", "sources", "--jdk-home", "jdk", "--workspace", "work", "--report", "report.json"]
            .into_iter().chain(extra.iter().copied()).map(str::to_owned).collect()
    }
    #[test]
    fn audit_requires_explicit_paths_and_preserves_source_codec_policy() {
        let (args, policy) = parse_args_with_source_inputs(command(&[]).into_iter()).unwrap();
        assert_eq!(args, Args::JvmAudit { primary_path: "sources".into(), jdk_home: "jdk".into(), workspace: "work".into(), report_path: "report.json".into() });
        assert_eq!(policy, CliSourceInputPolicy::Uniform(SourceEncoding::Utf8));
        let (_, policy) = parse_args_with_source_inputs(command(&["--source-encoding", "ISO-8859-1"]).into_iter()).unwrap();
        assert_eq!(policy, CliSourceInputPolicy::Uniform(SourceEncoding::Iso8859_1));
        let (_, policy) = parse_args_with_source_inputs(command(&["--source-encodings-manifest", "codecs.json"]).into_iter()).unwrap();
        assert_eq!(policy, CliSourceInputPolicy::Manifest("codecs.json".into()));
        for missing in ["--primary", "--jdk-home", "--workspace", "--report"] {
            let mut args = command(&[]); let at = args.iter().position(|v| v == missing).unwrap(); args.drain(at..at+2);
            assert!(parse_args_with_source_inputs(args.into_iter()).is_none());
        }
    }
    #[test]
    fn audit_rejects_subsets_unknown_duplicate_and_conflicting_codec_options() {
        for options in [
            vec!["--primary-file", "One.java"], vec!["--owner", "One"], vec!["--primary", "other"],
            vec!["--jdk-home", "other"], vec!["--workspace", "other"], vec!["--report", "other"],
            vec!["--source-encoding", "UTF-8", "--source-encodings-manifest", "codecs.json"],
            vec!["--source-encodings-manifest", "a", "--source-encodings-manifest", "b"],
            vec!["--source-encoding", "UTF-8", "--source-encoding", "UTF-8"], vec!["--report"],
        ] { assert!(parse_args_with_source_inputs(command(&options).into_iter()).is_none(), "{options:?}"); }
        assert!(parse_args_with_source_inputs(["jvm-audit", "--primary", "--report"].into_iter().map(str::to_owned)).is_none());
    }
    #[test]
    fn audit_discovery_loads_complete_sorted_mixed_codec_census() {
        let files = Files::new(); fs::create_dir_all(files.0.join("nested")).unwrap();
        let a = files.0.join("Alpha.java"); let z = files.0.join("nested/Zulu.java");
        fs::write(&a, "class Alpha {} // 😀").unwrap(); fs::write(&z, b"class Zulu {} // caf\xe9").unwrap();
        let manifest = files.0.join("codecs.json");
        fs::write(&manifest, serde_json::to_vec(&serde_json::json!(["java2rust-source-encodings",2,[
            [a.to_str().unwrap(), "UTF-8", null], [z.to_str().unwrap(), "ISO-8859-1", null]
        ]])).unwrap()).unwrap();
        let inputs = load_jvm_audit_inputs(files.0.to_str().unwrap(), &CliSourceInputPolicy::Manifest(manifest.clone())).unwrap();
        assert_eq!(inputs.compiled_paths, vec![a.canonicalize().unwrap(), z.canonicalize().unwrap()]);
        assert_eq!(inputs.plan.units().len(), 2); assert_eq!(inputs.primary.len(), 2);
        assert!(inputs.primary[1].source().contains("café"));
        assert!(load_jvm_audit_inputs(files.0.to_str().unwrap(), &CliSourceInputPolicy::Uniform(SourceEncoding::Utf8)).is_err());
        let extra = files.0.join("Extra.java"); fs::write(extra, "class Extra {}").unwrap();
        assert!(load_jvm_audit_inputs(files.0.to_str().unwrap(), &CliSourceInputPolicy::Manifest(manifest)).is_err(), "manifest cannot trim the directory census");
    }
    #[test]
    fn audit_report_publication_replaces_complete_json_atomically() {
        let files = Files::new(); let path = files.0.join("reports/audit.json");
        write_jvm_audit_report(&path, &serde_json::json!({"frontiers":["unsupported"]})).unwrap();
        let report: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        assert_eq!(report["frontiers"][0], "unsupported");
        write_jvm_audit_report(&path, &serde_json::json!({"frontiers":[]})).unwrap();
        let report: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        assert!(report["frontiers"].as_array().unwrap().is_empty());
        assert_eq!(fs::read_dir(path.parent().unwrap()).unwrap().count(), 1);
    }
}

#[cfg(test)]
mod jvm_component_cli_contracts {
    use super::*;
    fn command(extra: &[&str]) -> Vec<String> {
        ["jvm-component", "--primary", "sources", "--jdk-home", "jdk", "--workspace", "work", "--out-dir", "out"]
            .into_iter().chain(extra.iter().copied()).map(str::to_owned).collect()
    }
    #[test]
    fn component_defaults_to_all_and_requires_complete_input_paths() {
        let (args, policy) = parse_args_with_source_inputs(command(&[]).into_iter()).unwrap();
        assert_eq!(args, Args::JvmComponent {
            primary_path: "sources".into(), jdk_home: "jdk".into(), workspace: "work".into(),
            out_dir: "out".into(), selection: None,
        });
        assert_eq!(policy, CliSourceInputPolicy::Uniform(SourceEncoding::Utf8));
        for flag in ["--primary", "--jdk-home", "--workspace", "--out-dir"] {
            let mut args = command(&[]);
            let at = args.iter().position(|arg| arg == flag).unwrap();
            args.drain(at..at + 2);
            assert!(parse_args_with_source_inputs(args.into_iter()).is_none(), "{flag}");
        }
        let discovery = ["jvm-callbacks", "--primary", "sources", "--jdk-home", "jdk", "--workspace", "work", "--out", "manifest.json"];
        let (args, _) = parse_args_with_source_inputs(discovery.into_iter().map(str::to_owned)).unwrap();
        assert_eq!(args, Args::JvmCallbacks { primary_path: "sources".into(), jdk_home: "jdk".into(), workspace: "work".into(), out: "manifest.json".into() });
        for flag in ["--primary", "--jdk-home", "--workspace", "--out"] {
            let mut args = discovery.into_iter().map(str::to_owned).collect::<Vec<_>>();
            let at = args.iter().position(|arg| arg == flag).unwrap();
            args.drain(at..at + 2);
            assert!(parse_args_with_source_inputs(args.into_iter()).is_none(), "{flag}");
        }
    }
    #[test]
    fn component_selection_is_explicit_and_preserves_codec_policy() {
        let (args, policy) = parse_args_with_source_inputs(command(&[
            "--selection", "selection.json", "--source-encoding", "ISO-8859-1",
        ]).into_iter()).unwrap();
        assert!(matches!(args, Args::JvmComponent { selection: Some(path), .. } if path == PathBuf::from("selection.json")));
        assert_eq!(policy, CliSourceInputPolicy::Uniform(SourceEncoding::Iso8859_1));
        for extra in [
            vec!["--selected-ids", "0"], vec!["--primary-file", "One.java"],
            vec!["--selection", "one.json", "--selection", "two.json"],
            vec!["--source-encoding", "UTF-8", "--source-encodings-manifest", "codecs.json"],
            vec!["--out-dir", "other"], vec!["--workspace", "other"], vec!["--selection"],
        ] {
            assert!(parse_args_with_source_inputs(command(&extra).into_iter()).is_none(), "{extra:?}");
        }
        for flag in ["--selection", "--primary-file", "--out"] {
            assert!(parse_args_with_source_inputs([
                "jvm-callbacks", "--primary", "sources", "--jdk-home", "jdk",
                "--workspace", "work", "--out", "manifest.json", flag, "extra",
            ].into_iter().map(str::to_owned)).is_none(), "{flag}");
        }
    }
    #[test]
    fn invalid_selection_fails_before_compiler_workspace_or_output_creation() {
        let root = env::temp_dir().join(format!("jvm-component-cli-{}-{}", std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        fs::create_dir(&root).unwrap();
        let selection = root.join("selection.json");
        for text in ["{}", "{\"schema\":2,\"callbacks\":[]}", "{\"schema\":1,\"callbacks\":[],\"ids\":[0]}"] {
            fs::write(&selection, text).unwrap();
            assert!(run_jvm_component("absent-primary", root.join("absent-jdk"), root.join("work"),
                &root.join("out"), Some(&selection), &CliSourceInputPolicy::Uniform(SourceEncoding::Utf8)).is_err());
            assert!(!root.join("work").exists());
            assert!(!root.join("out").exists());
        }
        let manifest = root.join("existing.json");
        fs::write(&manifest, b"retained output").unwrap();
        assert!(run_jvm_callbacks("absent-primary", root.join("absent-jdk"), root.join("work"),
            &manifest, &CliSourceInputPolicy::Uniform(SourceEncoding::Utf8)).is_err());
        assert_eq!(fs::read(&manifest).unwrap(), b"retained output");
        assert!(!root.join("work").exists());
        fs::remove_dir_all(root).unwrap();
    }
}

#[cfg(test)]
mod diagnostic_output_contracts {
    use super::*;
    #[test]
    fn diagnostic_output_cli_rejects_deployment_filter_combination() {
        let args=["translate-batch","--primary","src","--diagnostic-output-primary-file","A.java","--out-dir","out"];
        assert!(matches!(parse_args(args.into_iter().map(str::to_owned)),Some(Args::TranslateBatch{diagnostic_output_primary_files,..})if diagnostic_output_primary_files==vec!["A.java"]));
        let args=["translate-batch","--primary","src","--emit-primary-file","A.java","--diagnostic-output-primary-file","A.java","--out-dir","out"];
        assert!(parse_args(args.into_iter().map(str::to_owned)).is_none());
    }
    #[test]
    fn diagnostic_marker_is_ineligible_even_when_every_input_is_selected() {
        let dir=std::env::temp_dir().join(format!("diagnostic-marker-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        fs::create_dir(&dir).unwrap();let path=dir.join("A.java");fs::write(&path,"class A {}").unwrap();
        let sources=vec![new_java2rust::BatchSource::new(path.to_str().unwrap(),"class A {}")];
        let requested=sources.iter().map(|source|source.path().to_owned()).collect();
        fs::write(&path,"class ChangedOnDisk {}").unwrap();
        let marker=diagnostic_output_marker(&sources,&[],&[],false,&requested,&ExternalInputPaths::default(),"DIAGNOSTIC_PARTIAL_OUTPUT",None).unwrap();
        assert_eq!(marker["acceptance_eligible"],false);assert_eq!(marker["native_translation_accepted"],false);
        assert_eq!(marker["not_lowered_in_diagnostic"].as_array().unwrap().len(),0);
        assert_eq!(marker["status"],"DIAGNOSTIC_PARTIAL_OUTPUT");
        { use sha2::{Digest,Sha256};
          assert_eq!(marker["analyzed_primary_inputs"][0]["retained_decoded_utf8_sha256"],format!("{:x}",Sha256::digest(b"class A {}")));
        }
        fs::remove_dir_all(dir).unwrap();
    }
}
