//! Opt-in real Commons CLI milestone: selected production callback bodies only.
//! Recipe: JAVA2RUST_COMMONS_CLI_SOURCE=<untouched 1.9.0 checkout> JAVA_HOME=<JDK19>
//! RUST_MIN_STACK=8388608 cargo test --lib actual_commons_cli_public_option_constructors_and_validator_callbacks_match_original_jdk -- --ignored --exact
//! Add the module-qualified test name when invoking a standalone libtest host.
use crate::{
    java_ir::{Member, Modifier},
    jvm_component,
    jvm_source_scaffold::{self as scaffold, CallbackKind, JavacRequest, SourceUnit},
    original_java_authority::{
        OriginalDeclarationId, OriginalEncoding, OriginalJavaTypeSelection as TypeGraph,
        OriginalTypeSelectionInput, OriginalTypeUnitRole, OwnedOriginalAnalysisRequest,
        VerifiedOriginalEnvironment,
    },
    source_input::SourceEncoding,
};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::Arc,
    time::{SystemTime, UNIX_EPOCH},
};
const COMMIT: &str = "698b238276c0e22e97e4aec703a0b00201d29666";
const PIN_ROWS_SHA: &str = "9387a9189fe43bbacb538b0c626b7b1c68c09ec94ec0409dca3f138da5594fa1";
fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
fn hash(path: &Path) -> String {
    digest(&std::fs::read(path).unwrap())
}
// The external oracle/caller/demand bytes are test inputs, not execution authority.
// Capture before the first git/tool command and check on every exit path.
struct FixtureInputGuard {
    rows: BTreeMap<PathBuf, (PathBuf, String)>,
    work: Option<PathBuf>,
}
impl FixtureInputGuard {
    fn new(root: &Path) -> Self {
        let base = root.join("tests/fixtures/jvm_cli_callback_delivery");
        let expected = [
            (
                base.join("oracle/org/apache/commons/cli/CallbackOracle.java"),
                ORACLE.as_bytes(),
            ),
            (base.join("caller.rs"), CALLER.as_bytes()),
            (
                base.join("selection-contract.json"),
                SELECTION_CONTRACT.as_bytes(),
            ),
        ];
        let mut rows = BTreeMap::new();
        for (path, compiled) in expected {
            let bytes = std::fs::read(&path).unwrap();
            assert_eq!(
                bytes,
                compiled,
                "compiled fixture input differs: {}",
                path.display()
            );
            rows.insert(path.clone(), (path.canonicalize().unwrap(), digest(&bytes)));
        }
        Self { rows, work: None }
    }
    fn current(&self) -> Result<BTreeMap<PathBuf, (PathBuf, String)>, String> {
        self.rows
            .keys()
            .map(|path| {
                let canonical = path.canonicalize().map_err(|e| e.to_string())?;
                let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
                Ok((path.clone(), (canonical, digest(&bytes))))
            })
            .collect()
    }
    fn record_before(&mut self, work: &Path) {
        self.work = Some(work.to_owned());
        std::fs::write(
            work.join("FIXTURE-INPUTS-BEFORE.json"),
            serde_json::to_vec_pretty(&self.rows).unwrap(),
        )
        .unwrap();
    }
}
impl Drop for FixtureInputGuard {
    fn drop(&mut self) {
        let current = self.current();
        if let Some(work) = &self.work {
            let after = match &current {
                Ok(rows) => serde_json::to_vec_pretty(rows).unwrap(),
                Err(error) => {
                    serde_json::to_vec_pretty(&serde_json::json!({"error":error})).unwrap()
                }
            };
            std::fs::write(work.join("FIXTURE-INPUTS-AFTER.json"), after).unwrap();
        }
        if current.as_ref() != Ok(&self.rows) {
            if std::thread::panicking() {
                eprintln!("external fixture changed during failing callback test: {current:?}");
                std::process::abort();
            }
            panic!("external fixture changed during callback test: {current:?}");
        }
    }
}
fn run(work: &Path, label: &str, command: &mut Command) -> Output {
    let output = command.output().unwrap();
    std::fs::write(work.join(format!("{label}.stdout")), &output.stdout).unwrap();
    std::fs::write(work.join(format!("{label}.stderr")), &output.stderr).unwrap();
    std::fs::write(
        work.join(format!("{label}.command")),
        format!("{command:?}\n"),
    )
    .unwrap();
    assert!(
        output.status.success(),
        "{label}: {command:?}\n{}\n{}\nartifacts: {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
        work.display()
    );
    output
}
fn clean_java(command: &mut Command) -> &mut Command {
    for name in [
        "JAVA_TOOL_OPTIONS",
        "_JAVA_OPTIONS",
        "JDK_JAVA_OPTIONS",
        "JDK_JAVAC_OPTIONS",
        "CLASSPATH",
    ] {
        command.env_remove(name);
    }
    command
}
fn pin_rows(pin: &Path, work: &Path, epoch: &str) -> BTreeMap<String, String> {
    let head = run(
        work,
        &format!("{epoch}-git-head"),
        Command::new("git")
            .arg("-C")
            .arg(pin)
            .args(["rev-parse", "HEAD"]),
    );
    assert_eq!(String::from_utf8(head.stdout).unwrap().trim(), COMMIT);
    let status = run(
        work,
        &format!("{epoch}-git-status"),
        Command::new("git")
            .arg("-C")
            .arg(pin)
            .args(["status", "--porcelain"]),
    );
    assert!(
        status.stdout.is_empty(),
        "corpus checkout must remain untouched"
    );
    let files = run(
        work,
        &format!("{epoch}-git-files"),
        Command::new("git")
            .arg("-C")
            .arg(pin)
            .args(["ls-files", "-z"]),
    );
    let rows = files
        .stdout
        .split(|b| *b == 0)
        .filter(|s| !s.is_empty())
        .map(|name| {
            let name = std::str::from_utf8(name).unwrap().to_string();
            let value = hash(&pin.join(&name));
            (name, value)
        })
        .collect::<BTreeMap<_, _>>();
    assert_eq!(rows.len(), 116);
    assert_eq!(digest(&serde_json::to_vec(&rows).unwrap()), PIN_ROWS_SHA);
    rows
}
fn descriptor(graph: &TypeGraph) -> String {
    match graph {
        TypeGraph::Declared { binary_name, .. } => format!("L{};", binary_name.replace('.', "/")),
        TypeGraph::Array(element) => format!("[{}", descriptor(element)),
        TypeGraph::Primitive(name) => match name.as_str() {
            "boolean" => "Z",
            "byte" => "B",
            "short" => "S",
            "char" => "C",
            "int" => "I",
            "long" => "J",
            "float" => "F",
            "double" => "D",
            _ => panic!("unproved primitive"),
        }
        .into(),
        TypeGraph::Void => "V".into(),
        _ => panic!("selected CLI declaration requires missing exact erasure receipt"),
    }
}
fn flags(modifiers: &[Modifier]) -> u16 {
    let mut result = 0;
    for (modifier, bit) in [
        (Modifier::Public, 1),
        (Modifier::Private, 2),
        (Modifier::Protected, 4),
        (Modifier::Static, 8),
        (Modifier::Final, 16),
        (Modifier::Native, 256),
        (Modifier::Abstract, 1024),
    ] {
        if modifiers.contains(&modifier) {
            result |= bit;
        }
    }
    result
}
fn compilation_error(work: &Path, stage: &str, error: String) -> ! {
    std::fs::write(work.join(format!("{stage}-ERROR.txt")), &error).unwrap();
    panic!("{stage}: {error}\nartifacts: {}", work.display())
}
const ORACLE: &str = include_str!(
    "../tests/fixtures/jvm_cli_callback_delivery/oracle/org/apache/commons/cli/CallbackOracle.java"
);
const CALLER: &str = include_str!("../tests/fixtures/jvm_cli_callback_delivery/caller.rs");
const SELECTION_CONTRACT: &str =
    include_str!("../tests/fixtures/jvm_cli_callback_delivery/selection-contract.json");
#[test]
#[ignore = "explicit untouched Commons CLI1.9.0 checkout +JDK19; real production selected-callback parity"]
fn actual_commons_cli_public_option_constructors_and_validator_callbacks_match_original_jdk() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut fixture_inputs = FixtureInputGuard::new(&root);
    let pin = PathBuf::from(
        std::env::var_os("JAVA2RUST_COMMONS_CLI_SOURCE")
            .expect("set explicit untouched Commons CLI1.9.0 checkout"),
    )
    .canonicalize()
    .unwrap();
    let jdk = std::env::var_os("JAVA_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/usr/lib/jvm/java-19-openjdk-amd64"))
        .canonicalize()
        .unwrap();
    assert!(
        std::fs::read_to_string(jdk.join("release"))
            .unwrap()
            .contains("JAVA_VERSION=\"19"),
        "pinned JDK19 required"
    );
    let work = std::env::temp_dir().join(format!(
        "jvm-real-cli-callback-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&work).unwrap();
    eprintln!("actual CLI selected callback artifacts: {}", work.display());
    fixture_inputs.record_before(&work);
    let before = pin_rows(&pin, &work, "before");
    std::fs::write(
        work.join("PIN-BEFORE.json"),
        serde_json::to_vec_pretty(&before).unwrap(),
    )
    .unwrap();
    let sources = before
        .keys()
        .filter(|p| p.starts_with("src/main/java/") && p.ends_with(".java"))
        .map(|p| pin.join(p))
        .collect::<Vec<_>>();
    assert_eq!(sources.len(), 26);
    let runtime = root.join("runtime/java-jvm");
    let mut protected = vec![
        jdk.join("bin/java"),
        jdk.join("bin/javac"),
        jdk.join("lib/modules"),
        jdk.join("release"),
        jdk.join("lib/server/libjvm.so"),
    ];
    for p in [
        "Cargo.toml",
        "Cargo.lock",
        "build.rs",
        "native/bridge.c",
        "native/bridge.h",
        "src/lib.rs",
        "src/platform.rs",
        "src/platform_ffi.rs",
    ] {
        protected.push(runtime.join(p));
    }
    protected.extend(fixture_inputs.rows.keys().cloned());
    let tools_before = protected
        .iter()
        .map(|p| (p.clone(), hash(p)))
        .collect::<BTreeMap<_, _>>();
    std::fs::write(
        work.join("TOOLS-BEFORE.json"),
        serde_json::to_vec_pretty(&tools_before).unwrap(),
    )
    .unwrap();
    let oracle = work.join("oracle-source/org/apache/commons/cli/CallbackOracle.java");
    std::fs::create_dir_all(oracle.parent().unwrap()).unwrap();
    std::fs::write(&oracle, ORACLE).unwrap();
    let original_classes = work.join("original-classes");
    std::fs::create_dir(&original_classes).unwrap();
    run(
        &work,
        "original-javac",
        clean_java(&mut Command::new(jdk.join("bin/javac")))
            .args([
                "-J-Xss8m",
                "-proc:none",
                "-encoding",
                "UTF-8",
                "-classpath",
                "",
                "-sourcepath",
                "",
                "-d",
            ])
            .arg(&original_classes)
            .args(&sources)
            .arg(&oracle),
    );
    let baseline = run(
        &work,
        "original-java",
        clean_java(&mut Command::new(jdk.join("bin/java")))
            .arg("-Xss8m")
            .arg("-cp")
            .arg(&original_classes)
            .arg("org.apache.commons.cli.CallbackOracle"),
    );
    assert_eq!(
        String::from_utf8(baseline.stdout.clone())
            .unwrap()
            .lines()
            .count(),
        131
    );
    let prior120 = baseline
        .stdout
        .split_inclusive(|byte| *byte == b'\n')
        .take(120)
        .flatten()
        .copied()
        .collect::<Vec<_>>();
    assert_eq!(
        digest(&prior120),
        "fc5a81374074698bdc8477c412661e95511bc3035aecdfbb45fdf4e88ebcdefa",
        "prior120 rows remain byteexact prefix"
    );
    let prior113 = baseline
        .stdout
        .split_inclusive(|byte| *byte == b'\n')
        .take(113)
        .flatten()
        .copied()
        .collect::<Vec<_>>();
    assert_eq!(
        digest(&prior113),
        "582319abef694f13103014d445b214ae0289e0d1235f8be3a80f72c825b4fd25",
        "prior113 rows remain byteexact prefix"
    );
    let prior110 = baseline
        .stdout
        .split_inclusive(|byte| *byte == b'\n')
        .take(110)
        .flatten()
        .copied()
        .collect::<Vec<_>>();
    assert_eq!(
        digest(&prior110),
        "a019d313b50058e0c3a5027d3945e6a18049dea509e9ed87ff80eda5b6cc4dc6"
    );
    let prior96 = baseline
        .stdout
        .split_inclusive(|byte| *byte == b'\n')
        .take(96)
        .flatten()
        .copied()
        .collect::<Vec<_>>();
    assert_eq!(
        digest(&prior96),
        "923fad6a44d1174041a03af11206836c84a30317924d5c882c5bcdfb2a021040"
    );
    let prior_rows = baseline
        .stdout
        .split_inclusive(|byte| *byte == b'\n')
        .take(56)
        .flatten()
        .copied()
        .collect::<Vec<_>>();
    assert_eq!(
        digest(&prior_rows),
        "ce50e3d67329038a0cfd87cde87ec5b315f726e401dcc95177f3fc76901874a5",
        "prior56 rows must remain byteexact prefix"
    );

    let prior82 = baseline
        .stdout
        .split_inclusive(|byte| *byte == b'\n')
        .take(82)
        .flatten()
        .copied()
        .collect::<Vec<_>>();
    assert_eq!(
        digest(&prior82),
        "9122a60b01c5672b57892dcf09d3af023044d410758f742089b58398902d68bb",
        "prior82 rows remain byteexact prefix"
    );
    let original = Arc::new(
        VerifiedOriginalEnvironment::analyze_jvm(&OwnedOriginalAnalysisRequest {
            jdk_home: jdk.clone(),
            source_files: sources.clone(),
            encoding: OriginalEncoding::Utf8,
            workspace: work.join("owned"),
        })
        .unwrap_or_else(|e| compilation_error(&work, "owned-analysis", e)),
    );
    // Diagnostic census includes unsupported observations; positive helper
    // inventory alone must never silently omit an original production loop.
    let iteration_observations = original.iteration_observations();
    assert_eq!(
        iteration_observations.len(),
        13,
        "complete pinned enhanced-for syntax census"
    );
    let mut iteration_sites = BTreeSet::new();
    let mut iteration_kinds = BTreeMap::<String, usize>::new();
    let iteration_rows = iteration_observations.iter().map(|row| {
        let site = row.original_site().expect("all thirteen original loops have genuine syntax sites");
        assert!(sources.contains(&row.source().to_path_buf()));
        assert!(iteration_sites.insert((row.source().to_path_buf(), site.whole_span().start(), site.whole_span().end())));
        let kind = format!("{:?}", row.kind());
        *iteration_kinds.entry(kind.clone()).or_default() += 1;
        assert_eq!(row.is_supported(), row.frontier().is_empty(), "explicit frontier/status agreement");
        serde_json::json!({"source":row.source(),"whole_start":site.whole_span().start(),"whole_end":site.whole_span().end(),"kind":kind,"supported":row.is_supported(),"frontier":row.frontier()})
    }).collect::<Vec<_>>();
    assert_eq!(
        iteration_kinds,
        BTreeMap::from([("Array".to_string(), 2), ("Iterable".to_string(), 11)]),
        "owned attributed loop kinds, not a char-only syntactic guess"
    );
    std::fs::write(
        work.join("ITERATION-CENSUS.json"),
        serde_json::to_vec_pretty(&iteration_rows).unwrap(),
    )
    .unwrap();
    let units = sources
        .iter()
        .map(|p| SourceUnit::read(p, SourceEncoding::Utf8).unwrap())
        .collect::<Vec<_>>();
    let plan = scaffold::plan(Arc::clone(&original), &units)
        .unwrap_or_else(|e| compilation_error(&work, "headers-plan", e));
    let expected = Arc::new(
        scaffold::compile_headers(
            &plan,
            &JavacRequest {
                jdk_home: jdk.clone(),
                workspace: work.join("headers"),
                classpath: vec![],
            },
        )
        .unwrap_or_else(|e| compilation_error(&work, "headers-javac", e)),
    );
    // The untouched pin has31 SOURCE definitions plus its generated Bridge.
    // Compare exact identities, then extend by the authenticated helper catalog;
    // a larger anonymous class count is not a substitute for this closure.
    let mut definition_binaries = [
        "org.apache.commons.cli.AlreadySelectedException",
        "org.apache.commons.cli.AmbiguousOptionException",
        "org.apache.commons.cli.BasicParser",
        "org.apache.commons.cli.Char",
        "org.apache.commons.cli.CommandLine",
        "org.apache.commons.cli.CommandLine$Builder",
        "org.apache.commons.cli.CommandLineParser",
        "org.apache.commons.cli.Converter",
        "org.apache.commons.cli.DefaultParser",
        "org.apache.commons.cli.DefaultParser$Builder",
        "org.apache.commons.cli.DeprecatedAttributes",
        "org.apache.commons.cli.DeprecatedAttributes$Builder",
        "org.apache.commons.cli.GnuParser",
        "org.apache.commons.cli.HelpFormatter",
        "org.apache.commons.cli.HelpFormatter$Builder",
        "org.apache.commons.cli.HelpFormatter$OptionComparator",
        "org.apache.commons.cli.MissingArgumentException",
        "org.apache.commons.cli.MissingOptionException",
        "org.apache.commons.cli.Option",
        "org.apache.commons.cli.Option$Builder",
        "org.apache.commons.cli.OptionBuilder",
        "org.apache.commons.cli.OptionGroup",
        "org.apache.commons.cli.OptionValidator",
        "org.apache.commons.cli.Options",
        "org.apache.commons.cli.ParseException",
        "org.apache.commons.cli.Parser",
        "org.apache.commons.cli.PatternOptionBuilder",
        "org.apache.commons.cli.PosixParser",
        "org.apache.commons.cli.TypeHandler",
        "org.apache.commons.cli.UnrecognizedOptionException",
        "org.apache.commons.cli.Util",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect::<std::collections::BTreeSet<_>>();
    assert_eq!(definition_binaries.len(), 31);
    assert!(definition_binaries.insert(plan.bridge_binary_name().to_owned()));
    assert_eq!(definition_binaries.len(), 32);
    expected
        .cast_helpers()
        .validate_environment(&original)
        .unwrap();
    let helper = expected
        .cast_helpers()
        .class_key()
        .expect("actual CLI original contains genuine reference-result cast tapes");
    helper.validate_in(&expected).unwrap();
    assert!(
        definition_binaries.insert(helper.binary_name().to_owned()),
        "compiler helper must not impersonate an original definition"
    );
    assert_eq!(
        expected
            .classes()
            .keys()
            .cloned()
            .collect::<std::collections::BTreeSet<_>>(),
        definition_binaries
    );
    let definition_hashes = definition_binaries
        .iter()
        .map(|binary| {
            (
                binary.clone(),
                digest(
                    expected
                        .class_bytes(binary)
                        .expect("exact original/helper definition bytes"),
                ),
            )
        })
        .collect::<BTreeMap<_, _>>();
    std::fs::write(
        work.join("DEFINITION-CENSUS.json"),
        serde_json::to_vec_pretty(&serde_json::json!({
            "original_definition_count":32,"helper_binary":helper.binary_name(),
            "helper_sha256":digest(expected.class_bytes(helper.binary_name()).unwrap()),
            "actual_definitions":definition_hashes,
        }))
        .unwrap(),
    )
    .unwrap();
    let parsed = units
        .iter()
        .map(|u| crate::parser::parse_java_source(u.source()))
        .collect::<Vec<_>>();
    let context = original
        .type_selection_context(
            &sources
                .iter()
                .zip(&parsed)
                .map(|(p, u)| (p.clone(), OriginalTypeUnitRole::Primary, u))
                .collect::<Vec<_>>(),
        )
        .unwrap();
    let inputs = sources
        .iter()
        .zip(&units)
        .zip(&parsed)
        .map(|((p, u), parsed)| OriginalTypeSelectionInput {
            path: Some(p.as_path()),
            role: OriginalTypeUnitRole::Primary,
            source: u.source(),
            program: &parsed.program,
        })
        .collect::<Vec<_>>();
    let census = context.validate_raw_units(&inputs).unwrap();
    let mut method_ids = Vec::<OriginalDeclarationId>::new();
    let mut field_ids = Vec::<OriginalDeclarationId>::new();
    let mut public_ctors = Vec::<OriginalDeclarationId>::new();
    let mut private_ctors = Vec::<OriginalDeclarationId>::new();
    let mut exception_ctors = Vec::<OriginalDeclarationId>::new();
    let mut selection_rows = Vec::new();
    let getters = [
        ("getOpt", "()Ljava/lang/String;"),
        ("getLongOpt", "()Ljava/lang/String;"),
        ("getDescription", "()Ljava/lang/String;"),
        ("getArgs", "()I"),
        ("getArgName", "()Ljava/lang/String;"),
        ("getType", "()Ljava/lang/Object;"),
        ("getValueSeparator", "()C"),
        ("setValueSeparator", "(C)V"),
        ("acceptsArg", "()Z"),
        ("add", "(Ljava/lang/String;)V"),
        ("clearValues", "()V"),
        ("hasValueSeparator", "()Z"),
        ("processValue", "(Ljava/lang/String;)V"),
        ("hasArg", "()Z"),
        ("hasArgs", "()Z"),
        ("hasLongOpt", "()Z"),
        ("hasOptionalArg", "()Z"),
        ("isRequired", "()Z"),
        ("getSince", "()Ljava/lang/String;"),
        ("getValuesList", "()Ljava/util/List;"),
        (
            "getDeprecated",
            "()Lorg/apache/commons/cli/DeprecatedAttributes;",
        ),
        (
            "builder",
            "(Ljava/lang/String;)Lorg/apache/commons/cli/Option$Builder;",
        ),
        ("getKey", "()Ljava/lang/String;"),
        ("setRequired", "(Z)V"),
    ];
    let builder_methods = [
        ("toType", "(Ljava/lang/Class;)Ljava/lang/Class;"),
        (
            "argName",
            "(Ljava/lang/String;)Lorg/apache/commons/cli/Option$Builder;",
        ),
        ("build", "()Lorg/apache/commons/cli/Option;"),
        (
            "desc",
            "(Ljava/lang/String;)Lorg/apache/commons/cli/Option$Builder;",
        ),
        (
            "longOpt",
            "(Ljava/lang/String;)Lorg/apache/commons/cli/Option$Builder;",
        ),
        ("numberOfArgs", "(I)Lorg/apache/commons/cli/Option$Builder;"),
        (
            "option",
            "(Ljava/lang/String;)Lorg/apache/commons/cli/Option$Builder;",
        ),
        ("optionalArg", "(Z)Lorg/apache/commons/cli/Option$Builder;"),
        ("required", "(Z)Lorg/apache/commons/cli/Option$Builder;"),
        (
            "since",
            "(Ljava/lang/String;)Lorg/apache/commons/cli/Option$Builder;",
        ),
        (
            "type",
            "(Ljava/lang/Class;)Lorg/apache/commons/cli/Option$Builder;",
        ),
        (
            "valueSeparator",
            "(C)Lorg/apache/commons/cli/Option$Builder;",
        ),
    ];
    let validator_methods = [
        ("isValidChar", "(C)Z"),
        ("isValidOpt", "(C)Z"),
        ("search", "([CC)Z"),
        ("validate", "(Ljava/lang/String;)Ljava/lang/String;"),
    ];
    let options_methods = [
        ("getMatchingOptions", "(Ljava/lang/String;)Ljava/util/List;"),
        (
            "addOption",
            "(Lorg/apache/commons/cli/Option;)Lorg/apache/commons/cli/Options;",
        ),
        (
            "addOptionGroup",
            "(Lorg/apache/commons/cli/OptionGroup;)Lorg/apache/commons/cli/Options;",
        ),
        ("getOptionGroups", "()Ljava/util/Collection;"),
        ("getOptions", "()Ljava/util/Collection;"),
        ("helpOptions", "()Ljava/util/List;"),
    ];
    let group_methods = [
        ("getOptions", "()Ljava/util/Collection;"),
        ("isRequired", "()Z"),
        ("setRequired", "(Z)V"),
        ("getSelected", "()Ljava/lang/String;"),
        ("setSelected", "(Lorg/apache/commons/cli/Option;)V"),
        ("toString", "()Ljava/lang/String;"),
    ];
    let util_methods = [
        ("isEmpty", "(Ljava/lang/String;)Z"),
        (
            "stripLeadingHyphens",
            "(Ljava/lang/String;)Ljava/lang/String;",
        ),
    ];
    let ambiguous_methods = [
        (
            "createMessage",
            "(Ljava/lang/String;Ljava/util/Collection;)Ljava/lang/String;",
        ),
        ("getMatchingOptions", "()Ljava/util/Collection;"),
    ];
    let unrecognized_methods = [("getOption", "()Ljava/lang/String;")];
    let already_methods = [
        ("getOption", "()Lorg/apache/commons/cli/Option;"),
        ("getOptionGroup", "()Lorg/apache/commons/cli/OptionGroup;"),
    ];
    let missing_methods = [
        ("createMessage", "(Ljava/util/List;)Ljava/lang/String;"),
        ("getMissingOptions", "()Ljava/util/List;"),
    ];
    let ctor_descriptors = [
        "(Ljava/lang/String;ZLjava/lang/String;)V",
        "(Ljava/lang/String;Ljava/lang/String;)V",
        "(Ljava/lang/String;Ljava/lang/String;ZLjava/lang/String;)V",
    ]
    .into_iter()
    .collect::<BTreeSet<_>>();
    let mut observed_ctors = BTreeSet::new();
    let mut observed_methods = BTreeSet::new();
    let mut observed_fields = BTreeSet::new();
    fn owners<'a>(
        types: &'a [crate::java_ir::TypeDecl],
        out: &mut Vec<&'a crate::java_ir::TypeDecl>,
    ) {
        for owner in types {
            out.push(owner);
            for member in &owner.members {
                if let Member::Type(child) = member {
                    owners(std::slice::from_ref(child), out);
                }
            }
        }
    }
    for (unit_index, parsed) in parsed.iter().enumerate() {
        let mut declarations = Vec::new();
        owners(&parsed.program.types, &mut declarations);
        for owner in declarations {
            let binary = &owner.source_names.as_ref().unwrap().binary;
            let wanted: &[(&str, &str)] = match binary.as_str() {
                "org.apache.commons.cli.Option" => &getters,
                "org.apache.commons.cli.Option$Builder" => &builder_methods,
                "org.apache.commons.cli.OptionValidator" => &validator_methods,
                "org.apache.commons.cli.Options" => &options_methods,
                "org.apache.commons.cli.OptionGroup" => &group_methods,
                "org.apache.commons.cli.Util" => &util_methods,
                "org.apache.commons.cli.AmbiguousOptionException" => &ambiguous_methods,
                "org.apache.commons.cli.UnrecognizedOptionException" => &unrecognized_methods,
                "org.apache.commons.cli.AlreadySelectedException" => &already_methods,
                "org.apache.commons.cli.MissingOptionException" => &missing_methods,
                _ => continue,
            };
            let validator = binary.ends_with(".OptionValidator");
            let builder = binary.ends_with(".Option$Builder");
            let options_owner = binary == "org.apache.commons.cli.Options";
            let util_owner = binary == "org.apache.commons.cli.Util";
            let group_owner = binary == "org.apache.commons.cli.OptionGroup";
            let header =
                crate::jvm_class_metadata::parse(expected.class_bytes(binary).unwrap()).unwrap();
            let type_unit = census.unit(unit_index).unwrap();
            let original_owner = owner
                .source_names
                .as_ref()
                .unwrap()
                .original_declaration
                .as_ref()
                .unwrap();
            for member in &owner.members {
                match member {
                    Member::Method(method)
                        if wanted.iter().any(|(name, _)| *name == method.name) =>
                    {
                        let id = method
                            .original_type_context
                            .as_ref()
                            .unwrap()
                            .named_declaration_at(method.span, "method_declaration")
                            .unwrap();
                        assert!(id.is_direct_method_of(original_owner));
                        let mut desc = "(".to_owned();
                        for index in 0..method.params.len() {
                            desc.push_str(&descriptor(
                                type_unit
                                    .method_parameter(method, index)
                                    .unwrap()
                                    .selected(),
                            ));
                        }
                        desc.push(')');
                        desc.push_str(&descriptor(
                            type_unit.method_return(method).unwrap().selected(),
                        ));
                        if !wanted.iter().any(|(name, expected)| {
                            *name == id.original_name() && *expected == desc
                        }) {
                            continue;
                        }
                        let compiled = header
                            .methods()
                            .iter()
                            .filter(|m| m.name() == id.original_name() && m.descriptor() == desc)
                            .collect::<Vec<_>>();
                        assert_eq!(compiled.len(), 1);
                        assert_eq!(compiled[0].flags() & 0x051f, flags(&method.modifiers));
                        // Stateful Option coverage includes the original private
                        // and package-private helpers, with their access intact.
                        let stateful_access =
                            match (binary.as_str(), id.original_name(), desc.as_str()) {
                                ("org.apache.commons.cli.Option", "acceptsArg", "()Z")
                                | ("org.apache.commons.cli.Option", "clearValues", "()V")
                                | (
                                    "org.apache.commons.cli.Option",
                                    "processValue",
                                    "(Ljava/lang/String;)V",
                                ) => Some(0),
                                (
                                    "org.apache.commons.cli.Option",
                                    "add",
                                    "(Ljava/lang/String;)V",
                                ) => Some(0x0002),
                                ("org.apache.commons.cli.Option", "hasValueSeparator", "()Z") => {
                                    Some(0x0001)
                                }
                                (
                                    "org.apache.commons.cli.Options",
                                    "getOptionGroups",
                                    "()Ljava/util/Collection;",
                                )
                                | (
                                    "org.apache.commons.cli.Options",
                                    "helpOptions",
                                    "()Ljava/util/List;",
                                ) => Some(0),
                                (
                                    "org.apache.commons.cli.AmbiguousOptionException",
                                    "createMessage",
                                    "(Ljava/lang/String;Ljava/util/Collection;)Ljava/lang/String;",
                                ) => Some(0x000a),
                                (
                                    "org.apache.commons.cli.MissingOptionException",
                                    "createMessage",
                                    "(Ljava/util/List;)Ljava/lang/String;",
                                ) => Some(0x000a),
                                _ => None,
                            };
                        if let Some(access) = stateful_access {
                            assert_eq!(flags(&method.modifiers) & 0x000f, access);
                        } else if util_owner {
                            assert!(method.modifiers.contains(&Modifier::Static));
                            assert_eq!(flags(&method.modifiers) & 0x000f, 0x0008);
                        } else if validator || (builder && id.original_name() == "toType") {
                            assert!(method.modifiers.contains(&Modifier::Static));
                        } else {
                            assert!(method.modifiers.contains(&Modifier::Public));
                        }
                        assert!(observed_methods.insert((
                            binary.clone(),
                            id.original_name().to_owned(),
                            desc.clone()
                        )));
                        method_ids.push(id.clone());
                        selection_rows.push(format!(
                            "method {binary}.{} {desc} flags={:x}",
                            id.original_name(),
                            compiled[0].flags()
                        ));
                    }
                    Member::Constructor(ctor)
                        if binary == "org.apache.commons.cli.Option"
                            || builder
                            || binary == "org.apache.commons.cli.AmbiguousOptionException"
                            || binary == "org.apache.commons.cli.UnrecognizedOptionException"
                            || binary == "org.apache.commons.cli.AlreadySelectedException"
                            || binary == "org.apache.commons.cli.MissingOptionException" =>
                    {
                        let id = ctor
                            .original_type_context
                            .as_ref()
                            .unwrap()
                            .named_declaration_at(ctor.span, "constructor_declaration")
                            .unwrap();
                        assert!(id.is_direct_constructor_of(original_owner));
                        let mut desc = "(".to_owned();
                        for index in 0..ctor.params.len() {
                            desc.push_str(&descriptor(
                                type_unit
                                    .constructor_parameter(ctor, index)
                                    .unwrap()
                                    .selected(),
                            ));
                        }
                        desc.push_str(")V");
                        let compiled = header
                            .methods()
                            .iter()
                            .filter(|m| m.name() == "<init>" && m.descriptor() == desc)
                            .collect::<Vec<_>>();
                        assert_eq!(compiled.len(), 1);
                        assert_eq!(compiled[0].flags() & 0x051f, flags(&ctor.modifiers));
                        let exception_descriptors: Option<&[&str]> = match binary.as_str() {
                            "org.apache.commons.cli.AmbiguousOptionException" => {
                                Some(&["(Ljava/lang/String;Ljava/util/Collection;)V"])
                            }
                            "org.apache.commons.cli.UnrecognizedOptionException" => {
                                Some(&["(Ljava/lang/String;Ljava/lang/String;)V"])
                            }
                            "org.apache.commons.cli.AlreadySelectedException" => Some(&[
                                "(Lorg/apache/commons/cli/OptionGroup;Lorg/apache/commons/cli/Option;)V",
                                "(Ljava/lang/String;)V",
                                "(Ljava/lang/String;Lorg/apache/commons/cli/OptionGroup;Lorg/apache/commons/cli/Option;)V",
                            ]),
                            "org.apache.commons.cli.MissingOptionException" => {
                                Some(&["(Ljava/util/List;)V", "(Ljava/lang/String;)V"])
                            }
                            _ => None,
                        };
                        if let Some(expected) = exception_descriptors {
                            if !expected.contains(&desc.as_str()) {
                                continue;
                            }
                            if binary == "org.apache.commons.cli.AlreadySelectedException"
                                && desc
                                    == "(Ljava/lang/String;Lorg/apache/commons/cli/OptionGroup;Lorg/apache/commons/cli/Option;)V"
                            {
                                assert!(ctor.modifiers.contains(&Modifier::Private));
                            } else {
                                assert!(ctor.modifiers.contains(&Modifier::Public));
                            }
                            exception_ctors.push(id.clone());
                        } else if ctor.modifiers.contains(&Modifier::Public) {
                            assert!(!builder);
                            assert!(ctor_descriptors.contains(desc.as_str()));
                            observed_ctors.insert(desc.clone());
                            public_ctors.push(id.clone());
                        } else {
                            assert!(ctor.modifiers.contains(&Modifier::Private));
                            assert_eq!(
                                desc,
                                if builder {
                                    "(Ljava/lang/String;)V"
                                } else {
                                    "(Lorg/apache/commons/cli/Option$Builder;)V"
                                }
                            );
                            private_ctors.push(id.clone());
                        }
                        selection_rows.push(format!(
                            "constructor {binary} {desc} flags={:x}",
                            compiled[0].flags()
                        ));
                    }
                    Member::Field(field) if field.initializer.is_some() => {
                        let id = field.original_type_use.as_ref().unwrap().declaration();
                        let expected_descriptor = if options_owner {
                            match id.original_name() {
                                "shortOpts" | "longOpts" | "optionGroups" => "Ljava/util/Map;",
                                "requiredOpts" => "Ljava/util/List;",
                                _ => continue,
                            }
                        } else if group_owner {
                            match id.original_name() {
                                "optionMap" => "Ljava/util/Map;",
                                _ => continue,
                            }
                        } else if util_owner {
                            match id.original_name() {
                                "EMPTY_STRING_ARRAY" => "[Ljava/lang/String;",
                                _ => continue,
                            }
                        } else {
                            match (validator, builder, id.original_name()) {
                                (
                                    true,
                                    false,
                                    "ADDITIONAL_OPTION_CHARS" | "ADDITIONAL_LONG_CHARS",
                                ) => "[C",
                                (false, true, "DEFAULT_TYPE" | "type") => "Ljava/lang/Class;",
                                (false, _, "argCount") => "I",
                                (false, false, "type") => "Ljava/lang/Class;",
                                (false, false, "values") => "Ljava/util/List;",
                                (false, false, "EMPTY_ARRAY") => "[Lorg/apache/commons/cli/Option;",
                                _ => continue,
                            }
                        };
                        assert!(id.is_direct_field_of(original_owner));
                        let desc = descriptor(type_unit.field(field).unwrap().selected());
                        assert_eq!(desc, expected_descriptor);
                        let compiled = header
                            .fields()
                            .iter()
                            .filter(|f| f.name() == id.original_name() && f.descriptor() == desc)
                            .collect::<Vec<_>>();
                        assert_eq!(compiled.len(), 1);
                        assert_eq!(
                            compiled[0].flags() & 0x005f,
                            flags(&field.modifiers) & 0x005f
                        );
                        assert!(
                            observed_fields.insert((binary.clone(), id.original_name().to_owned()))
                        );
                        field_ids.push(id.clone());
                        selection_rows
                            .push(format!("field {binary}.{} {desc}", id.original_name()));
                    }
                    _ => {}
                }
            }
        }
    }
    let expected_methods = [
        ("org.apache.commons.cli.Option", getters.as_slice()),
        ("org.apache.commons.cli.Options", options_methods.as_slice()),
        (
            "org.apache.commons.cli.OptionGroup",
            group_methods.as_slice(),
        ),
        ("org.apache.commons.cli.Util", util_methods.as_slice()),
        (
            "org.apache.commons.cli.AmbiguousOptionException",
            ambiguous_methods.as_slice(),
        ),
        (
            "org.apache.commons.cli.UnrecognizedOptionException",
            unrecognized_methods.as_slice(),
        ),
        (
            "org.apache.commons.cli.AlreadySelectedException",
            already_methods.as_slice(),
        ),
        (
            "org.apache.commons.cli.MissingOptionException",
            missing_methods.as_slice(),
        ),
        (
            "org.apache.commons.cli.Option$Builder",
            builder_methods.as_slice(),
        ),
        (
            "org.apache.commons.cli.OptionValidator",
            validator_methods.as_slice(),
        ),
    ]
    .into_iter()
    .flat_map(|(owner, methods)| {
        methods
            .iter()
            .map(move |(name, desc)| (owner.to_owned(), (*name).to_owned(), (*desc).to_owned()))
    })
    .collect::<BTreeSet<_>>();
    assert_eq!(
        observed_methods, expected_methods,
        "exact selected original methods including overload descriptors"
    );
    assert_eq!(observed_fields.len(), 15);
    assert_eq!(
        observed_ctors,
        ctor_descriptors.into_iter().map(str::to_owned).collect()
    );
    assert_eq!(method_ids.len(), expected_methods.len());
    for (index, id) in method_ids.iter().enumerate() {
        assert!(
            !method_ids[..index].contains(id),
            "duplicate original method declaration"
        );
    }
    assert_eq!(field_ids.len(), 15);
    assert_eq!(public_ctors.len(), 3);
    assert_eq!(private_ctors.len(), 2);
    assert_eq!(exception_ctors.len(), 7);
    let ids = plan
        .callbacks()
        .iter()
        .filter(|site| match (site.kind(), site.declaration()) {
            (CallbackKind::MethodBody, Some(id)) => method_ids.contains(id),
            (CallbackKind::FieldInitializerRhs, Some(id)) => field_ids.contains(id),
            (CallbackKind::ConstructorArgument, Some(id)) => exception_ctors.contains(id),
            (CallbackKind::ConstructorStatements | CallbackKind::ConstructorFinalRhs, Some(id)) => {
                public_ctors.contains(id)
                    || private_ctors.contains(id)
                    || exception_ctors.contains(id)
            }
            _ => false,
        })
        .map(|site| site.id())
        .collect::<Vec<_>>();
    assert_eq!(
        ids.len(),
        93,
        "complete selected Builder/state/Options/exception-construction milestone"
    );
    assert_eq!(
        ids.iter().copied().collect::<BTreeSet<_>>().len(),
        ids.len()
    );
    for id in &method_ids {
        assert_eq!(
            plan.callbacks()
                .iter()
                .filter(|s| s.kind() == CallbackKind::MethodBody
                    && s.declaration() == Some(id)
                    && ids.contains(&s.id()))
                .count(),
            1,
            "selected original method body omitted"
        );
    }
    for id in &field_ids {
        assert_eq!(
            plan.callbacks()
                .iter()
                .filter(|s| s.kind() == CallbackKind::FieldInitializerRhs
                    && s.declaration() == Some(id)
                    && ids.contains(&s.id()))
                .count(),
            1,
            "selected original field RHS omitted"
        );
    }
    let private_sites = plan
        .callbacks()
        .iter()
        .filter(|s| s.declaration().is_some_and(|id| private_ctors.contains(id)))
        .collect::<Vec<_>>();
    assert_eq!(
        private_sites.len(),
        6,
        "all five private Option(Builder) actions and the Builder(String) body must be selected"
    );
    assert!(
        plan.callbacks()
            .iter()
            .any(|s| s.kind() == CallbackKind::ConstructorFinalRhs && ids.contains(&s.id()))
    );
    assert!(
        plan.callbacks()
            .iter()
            .any(|s| s.kind() == CallbackKind::ConstructorStatements && ids.contains(&s.id()))
    );

    assert!(
        plan.callbacks()
            .iter()
            .filter(|s| s.declaration().is_some_and(|id| private_ctors.contains(id)))
            .all(|s| ids.contains(&s.id()))
    );
    assert!(
        plan.callbacks()
            .iter()
            .filter(|s| s.declaration().is_some_and(|id| public_ctors.contains(id)))
            .all(|s| s.kind() != CallbackKind::ConstructorArgument)
    );
    assert_eq!(
        plan.callbacks().len(),
        420,
        "complete untouched CLI callback manifest"
    );
    let prior_callbacks = [
        214, 215, 216, 217, 218, 219, 220, 224, 228, 229, 230, 231, 233, 234, 235, 237, 238, 240,
        241, 242, 243, 244, 245, 246, 247, 248, 249, 250, 251, 258, 259, 261, 262, 265, 266, 267,
        268, 273, 274, 275, 277, 279, 281, 284, 296, 332, 333, 334, 335, 336, 337,
    ];
    assert!(
        prior_callbacks.iter().all(|id| ids.contains(id)),
        "prior51 callback coverage must remain selected"
    );
    let expected_callbacks = prior_callbacks
        .into_iter()
        .chain([252, 253, 255, 282, 285])
        .chain([338, 339, 340, 341, 349, 415, 417, 419])
        .chain([264, 293, 322, 325, 327, 329, 342, 346, 352, 353, 358])
        .chain([5, 6, 7, 8, 413, 414])
        .chain([0, 1, 2, 3, 4, 210, 211, 212, 213, 326, 330, 331])
        .collect::<BTreeSet<_>>();
    assert_eq!(
        ids.iter().copied().collect::<BTreeSet<_>>(),
        expected_callbacks,
        "only exact AlreadySelected/MissingOption closure may join prior81"
    );

    let unbound=plan.callbacks().iter().filter(|s|!ids.contains(&s.id())).map(|s|serde_json::json!({"id":s.id(),"kind":format!("{:?}",s.kind()),"owner":s.owner().original_name(),"source":s.source(),"range":s.original_range()})).collect::<Vec<_>>();
    let expected_unbound = 420usize - expected_callbacks.len();
    assert_eq!(
        unbound.len(),
        expected_unbound,
        "exact complement of the checked420 source census and selected original callback inventory"
    );
    std::fs::write(work.join("SELECTION.json"),serde_json::to_vec_pretty(&serde_json::json!({"selected":ids,"declarations":selection_rows,"unbound":unbound,"private_builder_constructors":"exact original Option(Builder) and Builder(String) actions selected"})).unwrap()).unwrap();
    let component = jvm_component::compile_selected_callbacks(
        &jvm_component::Request {
            source_files: sources.clone(),
            jdk_home: jdk.clone(),
            workspace: work.join("compiler"),
            canonical_owner: "org.apache.commons.cli.Option".into(),
            methods: vec![],
        },
        Arc::clone(&original),
        Arc::clone(&expected),
        &ids,
    )
    .unwrap_or_else(|e| compilation_error(&work, "selected-production", e));
    assert_eq!(
        unbound.len(),
        expected_unbound,
        "checked original callback complement remains unchanged after generation"
    );
    assert_eq!(component.unbound_callbacks.len(), unbound.len());
    let project = work.join("generated");
    std::fs::create_dir_all(project.join("src")).unwrap();
    std::fs::write(project.join("Cargo.toml"),format!("[package]\nname=\"actual-cli-selected-callback-probe\"\nversion=\"0.0.0\"\nedition=\"2024\"\n[dependencies]\njava2rust-jvm={{path={:?}}}\n",runtime)).unwrap();
    std::fs::write(project.join("src/component.rs"), component.rust).unwrap();
    std::fs::write(project.join("src/main.rs"), CALLER).unwrap();
    for (path, bytes) in component.assets {
        assert!(
            !path.is_absolute()
                && !path
                    .components()
                    .any(|c| matches!(c, std::path::Component::ParentDir))
        );
        let p = project.join("src").join(path);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, bytes.as_ref()).unwrap();
    }
    let target = std::env::var_os("JAVA2RUST_JVM_CLI_CALLBACK_TARGET_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| std::env::temp_dir().join("new-java2rust-jvm-cli-callback-target"));
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    std::fs::write(work.join("ENVIRONMENT.json"),serde_json::to_vec_pretty(&serde_json::json!({"RUST_MIN_STACK":"8388608","CARGO_TARGET_DIR":target,"CARGO_PROFILE_DEV_INCREMENTAL":"false","JAVA2RUST_JVM_JDK":jdk,"generated_classpath":"","check_jni":true})).unwrap()).unwrap();
    let actual = run(
        &work,
        "generated-cargo",
        clean_java(&mut Command::new(cargo))
            .args(["run", "--offline", "--quiet", "--manifest-path"])
            .arg(project.join("Cargo.toml"))
            .current_dir(&project)
            .env("JAVA2RUST_JVM_JDK", &jdk)
            .env("CARGO_TARGET_DIR", &target)
            .env("CARGO_NET_OFFLINE", "true")
            .env("CARGO_PROFILE_DEV_OPT_LEVEL", "0")
            .env("CARGO_PROFILE_DEV_DEBUG", "0")
            .env("CARGO_PROFILE_DEV_INCREMENTAL", "false")
            .env("CARGO_INCREMENTAL", "0")
            .env("RUST_MIN_STACK", "8388608")
            .env("LD_LIBRARY_PATH", jdk.join("lib/server")),
    );
    assert_eq!(
        actual.stdout,
        baseline.stdout,
        "exact original JDK/generated production selected callback parity; artifacts: {}",
        work.display()
    );
    let stderr = String::from_utf8_lossy(&actual.stderr);
    assert!(
        !stderr.contains("WARNING in native method")
            && !stderr.contains("FATAL ERROR in native method"),
        "{stderr}"
    );
    original.validate_unchanged().unwrap();
    expected.plan().validate_unchanged().unwrap();
    let after = pin_rows(&pin, &work, "after");
    assert_eq!(after, before);
    let tools_after = protected
        .iter()
        .map(|p| (p.clone(), hash(p)))
        .collect::<BTreeMap<_, _>>();
    assert_eq!(tools_before, tools_after);
    std::fs::write(work.join("RESULT.json"),serde_json::to_vec_pretty(&serde_json::json!({"status":"PASS_SELECTED_ACTUAL_CLI_COMPONENT_PARITY_NOT_WHOLE_SOURCE_AUTHORITY","pin_before":before,"pin_after":after,"tools_before":tools_before,"tools_after":tools_after,"selected":ids,"unbound":unbound,"definition_classes":expected.classes().len(),"original_rows":131,"prior120_stdout_sha256":"fc5a81374074698bdc8477c412661e95511bc3035aecdfbb45fdf4e88ebcdefa","prior113_stdout_sha256":"582319abef694f13103014d445b214ae0289e0d1235f8be3a80f72c825b4fd25","prior110_stdout_sha256":"a019d313b50058e0c3a5027d3945e6a18049dea509e9ed87ff80eda5b6cc4dc6","prior96_stdout_sha256":"923fad6a44d1174041a03af11206836c84a30317924d5c882c5bcdfb2a021040","prior82_stdout_sha256":"9122a60b01c5672b57892dcf09d3af023044d410758f742089b58398902d68bb","external_target":target,"stdout_sha256":digest(&actual.stdout)})).unwrap()).unwrap();
}
