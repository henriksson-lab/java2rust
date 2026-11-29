//! Shared test support for verifying that generated Rust actually compiles.
//!
//! Lived in `tests/idiom_gaps.rs` only, which is why `slot_shape_design` -- 596
//! tests, many asserting on rendered types -- had **no** generated-crate check
//! at all and could not tell a stale expectation from a type error. That is the
//! blind spot claude_audits/0018 describes, inside the suite itself.

#![allow(dead_code)]

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Fixture {
    pub(crate) relative_path: PathBuf,
    pub(crate) source: String,
}

pub(crate) fn load_java_fixtures(root: impl AsRef<Path>) -> std::io::Result<Vec<Fixture>> {
    let root = root.as_ref();
    let mut files = Vec::new();
    collect_java_files(root, root, &mut files)?;
    files.sort_by(|a, b| a.relative_path.cmp(&b.relative_path));
    Ok(files)
}

fn collect_java_files(root: &Path, dir: &Path, out: &mut Vec<Fixture>) -> std::io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.is_dir() {
            collect_java_files(root, &path, out)?;
        } else if path.extension().and_then(|e| e.to_str()) == Some("java") {
            out.push(Fixture {
                relative_path: path.strip_prefix(root).unwrap_or(&path).to_path_buf(),
                source: fs::read_to_string(&path)?,
            });
        }
    }
    Ok(())
}

pub struct GeneratedCrateModule {
    pub name: &'static str,
    pub rust: String,
    pub tests: &'static str,
}

/// Export each producer-owned runtime tree once and link dependent bundles from
/// that same tree, preserving Cargo package identity across dependency edges.
pub(crate) fn export_runtime_dependencies(
    crate_dir: &Path,
    required: &[new_java2rust::runtime_assets::RuntimeBundle],
) -> String {
    let mut exported = Vec::new();
    let mut linked = Vec::new();
    let mut manifest = String::new();
    for &bundle in required {
        if linked.contains(&bundle) {
            continue;
        }
        linked.push(bundle);
        let owner = bundle.export_owner(required);
        let destination = crate_dir.join(format!("java-runtime-{}", owner.name()));
        if !exported.contains(&owner) {
            owner.write_to(&destination).unwrap();
            exported.push(owner);
        }
        manifest.push_str(&format!(
            "{} = {{ path = {:?} }}\n",
            bundle.cargo_package_name(),
            bundle.cargo_path_at(&destination)
        ));
    }
    manifest
}

pub(crate) fn cargo_check_generated_modules(crate_name: &str, modules: Vec<GeneratedCrateModule>) {
    cargo_verify_generated_modules(crate_name, modules, "check");
}

pub(crate) fn cargo_test_generated_modules(crate_name: &str, modules: Vec<GeneratedCrateModule>) {
    cargo_verify_generated_modules(crate_name, modules, "test");
}

/// Verify an actual multi-file translation through production crate assembly.
/// A peer emitted by the batch is not an opaque stand-in in each isolated file.
pub(crate) fn cargo_check_translated_batch_sources(
    name: &str,
    sources: &[new_java2rust::BatchSource],
) {
    verify_translated_batch_sources(name, sources, None, None, None, false);
}

pub(crate) fn cargo_run_translated_batch_sources(
    name: &str,
    sources: &[new_java2rust::BatchSource],
    probe_main: &str,
) {
    verify_translated_batch_sources(name, sources, Some(probe_main), None, None, false);
}

pub(crate) fn cargo_observe_translated_batch_sources(
    name: &str,
    sources: &[new_java2rust::BatchSource],
    probe_main: &str,
) -> (WatchedOutput, PathBuf) {
    verify_translated_batch_sources(name, sources, Some(probe_main), None, None, true)
        .expect("batch probe output")
}

pub(crate) fn cargo_run_translated_batch_sources_with_facts(
    name: &str,
    sources: &[new_java2rust::BatchSource],
    probe_main: &str,
    facts: &str,
) {
    verify_translated_batch_sources(name, sources, Some(probe_main), Some(facts), None, false);
}

/// Observe only the program's streams, excluding Cargo/compiler diagnostics.
pub(crate) fn cargo_observe_translated_batch_sources_with_external_pack(
    name: &str,
    sources: &[new_java2rust::BatchSource],
    probe_main: &str,
    manifest: &Path,
) -> (WatchedOutput, PathBuf) {
    verify_translated_batch_sources(name, sources, Some(probe_main), None, Some(manifest), true)
        .expect("batch probe output")
}

/// Observe production assembly with original-Java declaration and type authority.
pub(crate) fn cargo_observe_translated_batch_sources_with_original_analysis(
    name: &str,
    sources: &[new_java2rust::BatchSource],
    probe_main: &str,
) -> (WatchedOutput, PathBuf) {
    verify_translated_batch_sources_with_authority(
        name,
        sources,
        Some(probe_main),
        None,
        None,
        true,
        true,
    )
    .expect("batch probe output")
}

pub(crate) fn cargo_observe_translated_batch_sources_with_original_analysis_and_facts(
    name: &str, sources: &[new_java2rust::BatchSource], probe_main: &str, facts: &str,
) -> (WatchedOutput, PathBuf) {
    verify_translated_batch_sources_with_authority(
        name, sources, Some(probe_main), Some(facts), None, true, true,
    ).expect("batch probe output")
}

fn verify_translated_batch_sources(
    name: &str,
    sources: &[new_java2rust::BatchSource],
    probe_main: Option<&str>,
    facts: Option<&str>,
    external_pack_manifest: Option<&Path>,
    capture_output: bool,
) -> Option<(WatchedOutput, PathBuf)> {
    verify_translated_batch_sources_with_authority(
        name,
        sources,
        probe_main,
        facts,
        external_pack_manifest,
        capture_output,
        false,
    )
}

/// The thin Rust executable represents the original Java main entry. Runtime
/// thread metadata belongs to that adapter, not to any SOURCE method named main.
fn native_java_main_entry(main: &str, out: &Path) -> String {
    let support = fs::read_to_string(out.join("generated-shared-support.rs")).unwrap_or_default();
    if !support.contains("pub fn java_class_initialization_register_current_thread_name(") {
        return main.to_owned();
    }
    let mut parser = tree_sitter::Parser::new();
    parser
        .set_language(&tree_sitter_rust::LANGUAGE.into())
        .unwrap();
    let tree = parser.parse(main, None).expect("Rust entry parse");
    assert!(!tree.root_node().has_error(), "invalid Rust caller adapter");
    let mut cursor = tree.root_node().walk();
    let entries = tree
        .root_node()
        .named_children(&mut cursor)
        .filter(|node| {
            node.kind() == "function_item"
                && node
                    .child_by_field_name("name")
                    .is_some_and(|name| name.utf8_text(main.as_bytes()).ok() == Some("main"))
        })
        .collect::<Vec<_>>();
    assert_eq!(
        entries.len(),
        1,
        "one actual top-level Rust entry is required"
    );
    let body = entries[0].child_by_field_name("body").expect("main body");
    let mut registered = main.to_owned();
    registered.insert_str(body.start_byte() + 1,
        "\nlet _ = translated::java_class_initialization_register_current_thread_name(\"main\".into());\n");
    registered
}

fn verify_translated_batch_sources_with_authority(
    name: &str,
    sources: &[new_java2rust::BatchSource],
    probe_main: Option<&str>,
    facts: Option<&str>,
    external_pack_manifest: Option<&Path>,
    capture_output: bool,
    original_analysis: bool,
) -> Option<(WatchedOutput, PathBuf)> {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("new_java2rust_batch_{name}_{unique}"));
    let primary = dir.join("java");
    for source in sources {
        let relative = Path::new(source.path());
        assert!(
            relative.is_relative()
                && relative
                    .components()
                    .all(|part| matches!(part, std::path::Component::Normal(_)))
        );
        let path = primary.join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, source.source()).unwrap();
    }
    let out = dir.join("out");
    let mut command = Command::new(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("scripts/translate-focused-package.sh"),
    );
    if let Some(facts) = facts {
        let facts_path = dir.join("external.facts");
        fs::write(&facts_path, facts).unwrap();
        command.arg("--facts").arg(facts_path);
    }
    if let Some(manifest) = external_pack_manifest {
        command.arg("--external-pack-manifest").arg(manifest);
    }
    command
        .args([
            "--skip-resolver-bench",
            "--offline-cargo",
            "--jobs",
            "2",
            "--primary",
        ])
        .arg(&primary)
        .arg("--out")
        .arg(&out)
        .env("NEW_JAVA2RUST_BIN", env!("CARGO_BIN_EXE_new-java2rust"))
        .env_remove("CARGO_MAKEFLAGS")
        .env_remove("MAKEFLAGS");
    if original_analysis {
        let jdk = std::env::var_os("JAVA_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("/usr/lib/jvm/java-19-openjdk-amd64"));
        command
            .env("JAVA2RUST_ORIGINAL_ANALYSIS_JDK", &jdk)
            .env("JAVA2RUST_ORIGINAL_TYPE_ANALYSIS_JDK", &jdk)
            .env(
                "JAVA2RUST_ORIGINAL_ANALYSIS_WORKSPACE",
                dir.join("owned-analysis"),
            );
    }
    let output = run_with_watchdog(&mut command, generated_crate_verify_timeout());
    assert!(
        output.status.is_some_and(|status| status.success()),
        "{}\n{}\nfixture: {}",
        output.stdout,
        output.stderr,
        dir.display()
    );
    let mut observed = None;
    if let Some(main) = probe_main {
        // A separate consumer checks behavior without changing generated Rust.
        let probe = dir.join("probe");
        fs::create_dir_all(probe.join("src")).unwrap();
        fs::write(probe.join("Cargo.toml"), format!(
            "[package]\nname=\"batch-behavior-probe\"\nversion=\"0.0.0\"\nedition=\"2024\"\n[dependencies]\ntranslated={{package=\"new-java2rust-focused-output\",path={:?}}}\n",
            out.join("generated-crate").to_str().unwrap(),
        )).unwrap();
        let main = native_java_main_entry(main, &out);
        fs::write(probe.join("src/main.rs"), main).unwrap();
        let mut command = Command::new(env!("CARGO"));
        command
            .args([
                if capture_output { "build" } else { "run" },
                "--quiet",
                "--offline",
            ])
            .current_dir(&probe)
            .env("CARGO_TARGET_DIR", probe.join("target"))
            .env_remove("CARGO_MAKEFLAGS")
            .env_remove("MAKEFLAGS");
        let output = run_with_watchdog(&mut command, generated_crate_verify_timeout());
        assert!(
            output.status.is_some_and(|status| status.success()),
            "{}\n{}\nfixture: {}",
            output.stdout,
            output.stderr,
            dir.display()
        );
        if capture_output {
            let mut command = Command::new(probe.join("target/debug/batch-behavior-probe"));
            let output = run_with_watchdog(&mut command, generated_crate_verify_timeout());
            assert!(
                output.status.is_some_and(|status| status.success()),
                "{}\n{}\nfixture: {}",
                output.stdout,
                output.stderr,
                dir.display()
            );
            observed = Some((output, dir.clone()));
        }
    }
    if !capture_output {
        fs::remove_dir_all(dir).unwrap();
    }
    observed
}

pub(crate) fn cargo_check_generated_modules_fails_with(
    crate_name: &str,
    modules: Vec<GeneratedCrateModule>,
    expected_stderr: &str,
) {
    let run = cargo_run_generated_modules(crate_name, modules, "check");
    let Some(status) = run.output.status else {
        panic!("generated crate check for {crate_name} timed out before producing diagnostics");
    };
    assert!(
        !status.success(),
        "generated crate check for {crate_name} unexpectedly succeeded"
    );
    assert!(
        run.output.stderr.contains(expected_stderr),
        "generated crate check for {crate_name} did not include expected diagnostic {expected_stderr:?}\nstderr:\n{}",
        run.output.stderr
    );
    let _ = fs::remove_dir_all(&run.crate_dir);
}

/// How long a nested `cargo` invocation may run before its test fails.
///
/// A nested cargo that never returns is indistinguishable, to anything waiting
/// on this suite, from one that passed — see
/// `claude_audits/0035-idiom-gaps-suite-never-terminates.md`. The watchdog turns
/// a hang into a named failure so a baseline can be established at all.
pub(crate) const GENERATED_CRATE_VERIFY_TIMEOUT: Duration = Duration::from_secs(300);

pub(crate) fn generated_crate_verify_timeout() -> Duration {
    std::env::var("NEW_JAVA2RUST_GENERATED_CRATE_TIMEOUT_SECS")
        .ok()
        .and_then(|raw| raw.parse::<u64>().ok())
        .map(Duration::from_secs)
        .unwrap_or(GENERATED_CRATE_VERIFY_TIMEOUT)
}

/// Outcome of a watched child process. `status` is `None` when the watchdog
/// fired and the child was killed.
pub(crate) struct WatchedOutput {
    pub(crate) status: Option<std::process::ExitStatus>,
    pub(crate) stdout: String,
    pub(crate) stderr: String,
}

pub(crate) fn run_with_watchdog(command: &mut Command, timeout: Duration) -> WatchedOutput {
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();

    // Drain both pipes on their own threads: a child that fills a pipe buffer
    // while we are waiting on the other one would deadlock regardless of the
    // watchdog.
    let mut stdout_pipe = child.stdout.take().unwrap();
    let mut stderr_pipe = child.stderr.take().unwrap();
    let stdout_reader = std::thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = stdout_pipe.read_to_end(&mut buf);
        buf
    });
    let stderr_reader = std::thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = stderr_pipe.read_to_end(&mut buf);
        buf
    });

    let deadline = Instant::now() + timeout;
    let status = loop {
        match child.try_wait().unwrap() {
            Some(status) => break Some(status),
            None if Instant::now() >= deadline => {
                let _ = child.kill();
                let _ = child.wait();
                break None;
            }
            None => std::thread::sleep(Duration::from_millis(25)),
        }
    };

    WatchedOutput {
        status,
        stdout: String::from_utf8_lossy(&stdout_reader.join().unwrap_or_default()).into_owned(),
        stderr: String::from_utf8_lossy(&stderr_reader.join().unwrap_or_default()).into_owned(),
    }
}

pub(crate) fn cargo_verify_generated_modules(
    crate_name: &str,
    modules: Vec<GeneratedCrateModule>,
    cargo_command: &str,
) {
    cargo_verify_generated_modules_with_edition(crate_name, modules, cargo_command, "2024");
}

/// Exercise production-edition temporary lifetimes without changing the
/// existing suite's default edition or repairing any generated Rust.
pub(crate) fn cargo_verify_generated_modules_with_edition(
    crate_name: &str,
    modules: Vec<GeneratedCrateModule>,
    cargo_command: &str,
    edition: &str,
) {
    cargo_verify_generated_modules_with_dependencies(
        crate_name,
        modules,
        cargo_command,
        edition,
        &[],
    );
}

pub(crate) fn cargo_verify_generated_modules_with_dependencies(
    crate_name: &str,
    modules: Vec<GeneratedCrateModule>,
    cargo_command: &str,
    edition: &str,
    dependencies: &[(&str, &Path)],
) {
    let run = cargo_run_generated_modules_with_dependencies(
        crate_name,
        modules,
        cargo_command,
        edition,
        dependencies,
    );
    verify_generated_crate_run(run, crate_name, cargo_command, None);
}

pub(crate) fn cargo_verify_generated_modules_with_expected_tests(
    crate_name: &str,
    modules: Vec<GeneratedCrateModule>,
    edition: &str,
    dependencies: &[(&str, &Path)],
    expected_tests: usize,
) {
    let run = cargo_run_generated_modules_with_dependencies(
        crate_name,
        modules,
        "test",
        edition,
        dependencies,
    );
    verify_generated_crate_run(run, crate_name, "test", Some(expected_tests));
}

fn verify_generated_crate_run(
    run: GeneratedCrateRun,
    crate_name: &str,
    cargo_command: &str,
    expected_tests: Option<usize>,
) {
    let timeout = generated_crate_verify_timeout();
    let Some(status) = run.output.status else {
        panic!(
            "generated crate {cargo_command} for {crate_name} did not finish within {}s and was killed",
            timeout.as_secs()
        );
    };

    if !status.success() {
        keep_sources_discard_build_artifacts(&run.crate_dir);
        panic!(
            "generated crate {cargo_command} failed for {crate_name}\nstdout:\n{}\nstderr:\n{}",
            run.output.stdout, run.output.stderr
        );
    }
    if let Some(expected) = expected_tests {
        assert!(expected > 0, "generated test cohort must be nonempty");
        let passed: usize = run
            .output
            .stdout
            .lines()
            .filter_map(|line| {
                line.strip_prefix("test result: ok. ")?
                    .split_whitespace()
                    .next()?
                    .parse::<usize>()
                    .ok()
            })
            .sum();
        if passed != expected {
            keep_sources_discard_build_artifacts(&run.crate_dir);
            panic!("generated test census differs for {crate_name}: expected {expected}, passed {passed}\n{}",run.output.stdout);
        }
    }
    if std::env::var("JAVA2RUST_TEST_KEEP_GENERATED_SOURCES").as_deref() == Ok("1") {
        fs::write(run.crate_dir.join("verified-cargo.stdout"), &run.output.stdout).unwrap();
        fs::write(run.crate_dir.join("verified-cargo.stderr"), &run.output.stderr).unwrap();
        keep_sources_discard_build_artifacts(&run.crate_dir);
    } else {
        let _ = fs::remove_dir_all(&run.crate_dir);
    }
}

struct GeneratedCrateRun {
    crate_dir: PathBuf,
    output: WatchedOutput,
}

fn cargo_run_generated_modules(
    crate_name: &str,
    modules: Vec<GeneratedCrateModule>,
    cargo_command: &str,
) -> GeneratedCrateRun {
    cargo_run_generated_modules_with_edition(crate_name, modules, cargo_command, "2024")
}

fn cargo_run_generated_modules_with_edition(
    crate_name: &str,
    modules: Vec<GeneratedCrateModule>,
    cargo_command: &str,
    edition: &str,
) -> GeneratedCrateRun {
    cargo_run_generated_modules_with_dependencies(crate_name, modules, cargo_command, edition, &[])
}

fn cargo_run_generated_modules_with_dependencies(
    crate_name: &str,
    modules: Vec<GeneratedCrateModule>,
    cargo_command: &str,
    edition: &str,
    dependencies: &[(&str, &Path)],
) -> GeneratedCrateRun {
    assert!(matches!(edition, "2021" | "2024"));
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let crate_dir = std::env::temp_dir().join(format!("new_java2rust_{crate_name}_{unique}"));
    let src_dir = crate_dir.join("src");
    fs::create_dir_all(&src_dir).unwrap();
    let mut dependency_manifest = String::new();
    let mut runtime_bundles = Vec::new();
    for module in &modules {
        for bundle in new_java2rust::runtime_assets::RuntimeBundle::required_by_rust(&module.rust) {
            if !runtime_bundles.contains(&bundle) {
                runtime_bundles.push(bundle);
            }
        }
    }
    if !dependencies.is_empty() || !runtime_bundles.is_empty() {
        dependency_manifest.push_str("\n[dependencies]\n");
        for (name, path) in dependencies {
            dependency_manifest.push_str(&format!("{name} = {{ path = {:?} }}\n", path));
        }
        dependency_manifest.push_str(&export_runtime_dependencies(&crate_dir, &runtime_bundles));
    }
    fs::write(
        crate_dir.join("Cargo.toml"),
        format!(
            "[package]\nname = \"new-java2rust-{crate_name}-{unique}\"\nversion = \"0.0.0\"\nedition = \"{edition}\"\n\n[lib]\npath = \"src/lib.rs\"\n{dependency_manifest}"
        ),
    )
    .unwrap();
    let mut lib_rs = String::new();
    for module in modules {
        lib_rs.push_str(&format!(
            "pub mod {} {{\n{}\n{}\n}}\n",
            module.name, module.rust, module.tests
        ));
    }
    fs::write(src_dir.join("lib.rs"), lib_rs).unwrap();

    let mut command = Command::new(env!("CARGO"));
    command
        .arg(cargo_command)
        .arg("--tests")
        .arg("--quiet")
        .current_dir(&crate_dir)
        // A nested cargo that inherits the outer run's jobserver blocks
        // indefinitely waiting for a token the parent will never hand out, and
        // an inherited CARGO_TARGET_DIR would make every generated crate
        // contend on one build lock. Both are hangs, not failures.
        .env_remove("CARGO_MAKEFLAGS")
        .env_remove("MAKEFLAGS")
        .env("CARGO_TARGET_DIR", crate_dir.join("target"));

    let timeout = generated_crate_verify_timeout();
    let output = run_with_watchdog(&mut command, timeout);

    if output.status.is_none() {
        keep_sources_discard_build_artifacts(&crate_dir);
        panic!(
            "generated crate {cargo_command} for {crate_name} did not finish within {}s and was killed; \
             crate sources kept at {}",
            timeout.as_secs(),
            crate_dir.display()
        );
    };

    GeneratedCrateRun { crate_dir, output }
}

/// Keep a failed crate's `Cargo.toml` and `src/`, drop its `target/`.
///
/// A failing crate is kept so it can be inspected, which is right — but it was
/// kept *whole*, and `target/` is ~99% of its bytes and entirely regenerable by
/// re-running `cargo` in the directory. With ~146 failures a run and no upper
/// bound on runs, the leftovers reached **10,525 directories / 31 GB** and
/// filled the root filesystem. The suite then failed 404 of 684 tests for no
/// reason but disk, which is exactly the "a metric can silently report the wrong
/// thing" failure
/// [0018](../claude_audits/0018-the-compile-error-metric-cannot-see-silent-failures.md)
/// is about — and it had already perturbed one gate run by a single test before
/// it became obvious.
pub(crate) fn keep_sources_discard_build_artifacts(crate_dir: &std::path::Path) {
    let _ = fs::remove_dir_all(crate_dir.join("target"));
}
/// Compile and execute the same self-checking Java fixture before translating
/// it. A zero Java result is the independent oracle, not a copied Rust algorithm.
pub(crate) fn verify_java_fixture_zero_contract(
    crate_name: &str,
    java_class: &str,
    relative_path: &str,
    source: &str,
    tests: &'static str,
) {
    verify_java_sources_zero_contract(java_class, &[(relative_path, source)]);
    let translated = new_java2rust::translate_source(source);
    assert!(
        !translated.diagnostics.has_errors(),
        "{:?}",
        translated.diagnostics
    );
    cargo_verify_generated_modules_with_edition(
        crate_name,
        vec![GeneratedCrateModule {
            name: "fixture",
            rust: translated.rust,
            tests,
        }],
        "test",
        "2021",
    );
}

pub(crate) fn verify_java_sources_zero_contract(java_class: &str, sources: &[(&str, &str)]) {
    use std::process::Command;
    use std::time::{Duration, SystemTime, UNIX_EPOCH};
    let scratch = std::env::temp_dir().join(format!(
        "java2rust-java-fixture-oracle-{}",
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&scratch).unwrap();
    let source_paths = sources
        .iter()
        .map(|(relative_path, source)| {
            let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(relative_path);
            assert_eq!(std::fs::read_to_string(&path).unwrap(), *source);
            path
        })
        .collect::<Vec<_>>();
    let compiled = run_with_watchdog(
        Command::new("javac")
            .arg("-J-Xss8m")
            .arg("-d")
            .arg(&scratch)
            .args(source_paths),
        Duration::from_secs(30),
    );
    assert!(
        compiled.status.is_some_and(|status| status.success()),
        "{}",
        compiled.stderr
    );
    let oracle = run_with_watchdog(
        Command::new("java")
            .arg("-Xss8m")
            .arg("-Xmx128m")
            .arg("-cp")
            .arg(&scratch)
            .arg(java_class),
        Duration::from_secs(30),
    );
    assert!(
        oracle.status.is_some_and(|status| status.success()),
        "{}",
        oracle.stderr
    );
    assert_eq!(oracle.stdout.trim(), "0");
    std::fs::remove_dir_all(scratch).unwrap();
}
