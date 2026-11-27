//! Owned original Java versus generated Rust/JVM class-literal identity and initialization.
//! The oracle and original algorithm classes are never on the generated classpath.
use crate::{
    jvm_component,
    jvm_source_scaffold::{self as scaffold, JavacRequest, SourceUnit},
    original_java_authority::{
        OriginalEncoding, OwnedOriginalAnalysisRequest, VerifiedOriginalEnvironment,
    },
    source_input::SourceEncoding,
};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
    process::Command,
    sync::Arc,
    time::{SystemTime, UNIX_EPOCH},
};
fn hash(path: &Path) -> String {
    format!("{:x}", Sha256::digest(std::fs::read(path).unwrap()))
}
fn files(root: &Path, output: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(root).unwrap() {
        let entry = entry.unwrap();
        let path = entry.path();
        let kind = entry.file_type().unwrap();
        assert!(
            !kind.is_symlink(),
            "fixture/runtime input symlink: {}",
            path.display()
        );
        if kind.is_dir() {
            if !matches!(
                entry.file_name().to_str(),
                Some("target" | ".tmp" | ".git" | "__pycache__")
            ) {
                files(&path, output);
            }
        } else if kind.is_file() {
            output.push(path);
        }
    }
}
fn program(name: &std::ffi::OsStr) -> PathBuf {
    let path = PathBuf::from(name);
    if path.is_absolute() {
        return path;
    }
    std::env::split_paths(&std::env::var_os("PATH").unwrap())
        .map(|dir| dir.join(&path))
        .find(|path| path.is_file())
        .expect("required executable on PATH")
}
struct Inputs {
    work: PathBuf,
    rows: BTreeMap<PathBuf, String>,
}
impl Inputs {
    fn new(work: &Path, paths: Vec<PathBuf>) -> Self {
        let rows = paths
            .into_iter()
            .map(|path| {
                let digest = hash(&path);
                (path, digest)
            })
            .collect();
        let own = Self {
            work: work.into(),
            rows,
        };
        own.write("INPUTS-BEFORE.json");
        own
    }
    fn current(&self) -> BTreeMap<PathBuf, String> {
        self.rows
            .keys()
            .map(|path| (path.clone(), hash(path)))
            .collect()
    }
    fn write(&self, name: &str) {
        std::fs::write(
            self.work.join(name),
            serde_json::to_vec_pretty(&self.current()).unwrap(),
        )
        .unwrap();
    }
    fn check(&self) {
        assert_eq!(
            self.rows,
            self.current(),
            "source/tool/artifact drift; {}",
            self.work.display()
        );
    }
    fn add(&mut self, paths: impl IntoIterator<Item = PathBuf>) {
        self.check();
        for path in paths {
            let digest = hash(&path);
            assert!(self.rows.insert(path, digest).is_none());
        }
        self.write("INPUTS-EXTENDED.json");
    }
}
impl Drop for Inputs {
    fn drop(&mut self) {
        self.write("INPUTS-AFTER.json");
        if !std::thread::panicking() {
            self.check();
        }
    }
}
const OWNED_RUNNER: &str = r#"
import sys,os,json
sys.dont_write_bytecode=True
from pathlib import Path
spec=json.loads(Path(sys.argv[1]).read_text())
sys.path.insert(0,spec['helpers'])
from checkpoint_process import run_child
out=Path(spec['work']);env=dict(os.environ)
for key in spec['remove']:env.pop(key,None)
env.update(spec['env'])
result=run_child(spec['command'],Path(spec['cwd']),env,out/(spec['label']+'.stdout'),out/(spec['label']+'.stderr'),spec['timeout'])
(out/(spec['label']+'.lifecycle.json')).write_text(json.dumps(result,indent=2)+'\n')
sys.exit(0 if result['exit_code']==0 and result['direct_child_reaped'] and result['error'] is None and result['pending_signal'] is None and all(item.get('terminal_reaped') is True for item in result['cleanup']) else 1)
"#;
fn run(work: &Path, label: &str, command: &mut Command, guard: &Inputs, repo: &Path) -> Vec<u8> {
    guard.check();
    let runner = work.join("owned-run.py");
    let spec = work.join(format!("{label}.command.json"));
    let mut env = BTreeMap::new();
    let mut remove = vec![];
    for (name, value) in command.get_envs() {
        match value {
            Some(value) => {
                env.insert(
                    name.to_string_lossy().into_owned(),
                    value.to_string_lossy().into_owned(),
                );
            }
            None => remove.push(name.to_string_lossy().into_owned()),
        }
    }
    env.insert("RUST_MIN_STACK".into(), "8388608".into());
    remove.extend(
        [
            "JAVA_TOOL_OPTIONS",
            "_JAVA_OPTIONS",
            "JDK_JAVA_OPTIONS",
            "JDK_JAVAC_OPTIONS",
            "CLASSPATH",
        ]
        .map(str::to_string),
    );
    std::fs::write(&spec,serde_json::to_vec_pretty(&serde_json::json!({
        "helpers":repo.join("scripts"),"work":work,"label":label,"timeout":900,
        "command":std::iter::once(command.get_program()).chain(command.get_args()).map(|v|v.to_string_lossy()).collect::<Vec<_>>(),
        "cwd":command.get_current_dir().unwrap_or(work),"env":env,"remove":remove,
    })).unwrap()).unwrap();
    let process = Command::new("/usr/bin/python3")
        .arg(&runner)
        .arg(&spec)
        .env("PYTHONDONTWRITEBYTECODE", "1")
        .output()
        .unwrap();
    guard.check();
    let lifecycle: serde_json::Value = serde_json::from_slice(
        &std::fs::read(work.join(format!("{label}.lifecycle.json"))).unwrap(),
    )
    .unwrap();
    assert!(
        process.status.success()
            && lifecycle["exit_code"] == 0
            && lifecycle["direct_child_reaped"] == true
            && lifecycle["error"].is_null(),
        "{label}: {lifecycle}\n{}\nartifacts: {}",
        String::from_utf8_lossy(&std::fs::read(work.join(format!("{label}.stderr"))).unwrap()),
        work.display()
    );
    let stderr = std::fs::read(work.join(format!("{label}.stderr"))).unwrap();
    assert!(
        !String::from_utf8_lossy(&stderr).contains("WARNING in native method")
            && !String::from_utf8_lossy(&stderr).contains("FATAL ERROR in native method")
    );
    std::fs::read(work.join(format!("{label}.stdout"))).unwrap()
}
#[test]
fn class_literals_preserve_exact_sites_arrays_source_identity_and_initialization() {
    assert_eq!(
        std::env::var("RUST_MIN_STACK").as_deref(),
        Ok("8388608"),
        "use established libtest launcher"
    );
    let repo = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let fixture = repo.join("tests/fixtures/jvm_class_literals");
    let jdk = std::env::var_os("JAVA_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| "/usr/lib/jvm/java-19-openjdk-amd64".into());
    assert!(
        std::fs::read_to_string(jdk.join("release"))
            .unwrap()
            .contains("JAVA_VERSION=\"19")
    );
    let work = std::env::temp_dir().join(format!(
        "jvm-class-literals-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&work).unwrap();
    std::fs::write(work.join("owned-run.py"), OWNED_RUNNER).unwrap();
    let probe = fixture.join("ClassLiteralProbe.java");
    let payload = fixture.join("LiteralTarget.java");
    let counter = fixture.join("LiteralCounter.java");
    let oracle = fixture.join("ClassLiteralOracle.java");
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let runtime = repo.join("runtime/java-jvm");
    let mut paths = vec![
        probe.clone(),
        payload.clone(),
        counter.clone(),
        oracle.clone(),
        fixture.join("caller.rs"),
        repo.join("src/jvm_class_literal_component_tests.rs"),
        work.join("owned-run.py"),
        repo.join("scripts/checkpoint_process.py"),
        program(std::ffi::OsStr::new("/usr/bin/python3")),
        program(&cargo),
        std::env::current_exe().unwrap(),
    ];
    for part in [
        "bin/java",
        "bin/javac",
        "lib/modules",
        "release",
        "lib/server/libjvm.so",
    ] {
        paths.push(jdk.join(part));
    }
    files(&runtime, &mut paths);
    let mut guard = Inputs::new(&work, paths);
    let empty = work.join("empty");
    let original_classes = work.join("original");
    std::fs::create_dir(&empty).unwrap();
    std::fs::create_dir(&original_classes).unwrap();
    run(
        &work,
        "original-javac",
        Command::new(jdk.join("bin/javac"))
            .args(["-J-Xss8m", "-proc:none", "-encoding", "UTF-8", "-classpath"])
            .arg(&empty)
            .arg("-sourcepath")
            .arg(&empty)
            .arg("-d")
            .arg(&original_classes)
            .arg(&probe)
            .arg(&payload)
            .arg(&counter)
            .arg(&oracle),
        &guard,
        &repo,
    );
    let mut original_artifacts = vec![];
    files(&original_classes, &mut original_artifacts);
    guard.add(original_artifacts);
    let baseline = run(
        &work,
        "original-java",
        Command::new(jdk.join("bin/java"))
            .args(["-Xss8m", "-Xcheck:jni", "-cp"])
            .arg(&original_classes)
            .arg("ClassLiteralOracle"),
        &guard,
        &repo,
    );
    let lines = String::from_utf8(baseline.clone()).unwrap();
    assert_eq!(
        lines,
        "before=0\nfields=true:true:true\nsites=true:true:true\nargument=true:true\nstore=true\narray=true:true\nsource=true\nshadow=true:true:true\nliteral-init=0\nactive-init=1:1\n"
    );
    let original = Arc::new(
        VerifiedOriginalEnvironment::analyze_jvm(&OwnedOriginalAnalysisRequest {
            jdk_home: jdk.clone(),
            source_files: vec![probe.clone(), payload.clone(), counter.clone()],
            encoding: OriginalEncoding::Utf8,
            workspace: work.join("owned"),
        })
        .unwrap(),
    );
    let plan = scaffold::plan(
        original.clone(),
        &[
            SourceUnit::read(&probe, SourceEncoding::Utf8).unwrap(),
            SourceUnit::read(&payload, SourceEncoding::Utf8).unwrap(),
            SourceUnit::read(&counter, SourceEncoding::Utf8).unwrap(),
        ],
    )
    .unwrap();
    let expected = Arc::new(
        scaffold::compile_headers(
            &plan,
            &JavacRequest {
                jdk_home: jdk.clone(),
                workspace: work.join("headers"),
                classpath: vec![],
            },
        )
        .unwrap(),
    );
    let mut expected_binaries = BTreeSet::from([
        "ClassLiteralProbe".to_string(),
        "ClassLiteralProbe$String".to_string(),
        "LiteralTarget".to_string(),
        "LiteralCounter".to_string(),
        plan.bridge_binary_name().to_string(),
    ]);
    if let Some(helper) = expected.cast_helpers().class_key() {
        helper.validate_in(&expected).unwrap();
        assert!(expected_binaries.insert(helper.binary_name().to_string()));
    }
    assert_eq!(
        expected.classes().keys().cloned().collect::<BTreeSet<_>>(),
        expected_binaries
    );
    let unsupported = BTreeSet::from(["primitive", "nothing", "sourceArray"]);
    let negative_ids = plan
        .callbacks()
        .iter()
        .filter(|site| {
            site.declaration()
                .is_some_and(|id| unsupported.contains(id.original_name()))
        })
        .map(|site| site.id())
        .collect::<Vec<_>>();
    assert_eq!(negative_ids.len(), 3);
    let ids = plan
        .callbacks()
        .iter()
        .filter(|site| !negative_ids.contains(&site.id()))
        .map(|site| site.id())
        .collect::<Vec<_>>();
    assert!(!ids.is_empty());
    let component = jvm_component::compile_selected_callbacks(
        &jvm_component::Request {
            source_files: vec![probe.clone(), payload.clone(), counter.clone()],
            jdk_home: jdk.clone(),
            workspace: work.join("compiler"),
            canonical_owner: "ClassLiteralProbe".into(),
            methods: vec![],
        },
        original.clone(),
        expected.clone(),
        &ids,
    )
    .unwrap();
    assert_eq!(
        component
            .unbound_callbacks
            .iter()
            .copied()
            .collect::<BTreeSet<_>>(),
        negative_ids.iter().copied().collect::<BTreeSet<_>>()
    );
    for id in &negative_ids {
        let error = jvm_component::compile_selected_callbacks(
            &jvm_component::Request {
                source_files: vec![probe.clone(), payload.clone(), counter.clone()],
                jdk_home: jdk.clone(),
                workspace: work.join(format!("negative-{id}")),
                canonical_owner: "ClassLiteralProbe".into(),
                methods: vec![],
            },
            original.clone(),
            expected.clone(),
            &[*id],
        )
        .err()
        .expect("unsupported literal must decline");
        assert!(error.contains("jvm_class_literal_type"), "{error}");
    }
    assert!(!component.rust.contains("compile_error!"));
    let project = work.join("generated");
    std::fs::create_dir_all(project.join("src")).unwrap();
    std::fs::write(project.join("Cargo.toml"),format!("[package]\nname=\"class-literal-jvm-probe\"\nversion=\"0.0.0\"\nedition=\"2024\"\n[dependencies]\njava2rust-jvm={{path={:?}}}\n",runtime)).unwrap();
    std::fs::write(
        project.join("src/main.rs"),
        std::fs::read(fixture.join("caller.rs")).unwrap(),
    )
    .unwrap();
    std::fs::write(project.join("src/component.rs"), &component.rust).unwrap();
    for (relative, bytes) in &component.assets {
        assert!(
            !relative.is_absolute()
                && !relative
                    .components()
                    .any(|p| matches!(p, std::path::Component::ParentDir))
        );
        let target = project.join("src").join(relative);
        std::fs::create_dir_all(target.parent().unwrap()).unwrap();
        std::fs::write(target, bytes.as_ref()).unwrap();
    }
    let mut generated_inputs = vec![];
    files(&project, &mut generated_inputs);
    guard.add(generated_inputs);
    let target = std::env::var_os("JAVA2RUST_JVM_CALLBACK_TARGET_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| work.join("cargo-target"));
    assert!(!target.starts_with(&repo));
    std::fs::write(work.join("ENVIRONMENT.json"),serde_json::to_vec_pretty(&serde_json::json!({"RUST_MIN_STACK":"8388608","jdk":jdk,"cargo":cargo,"external_target":target,"jvm_classpath":"","check_jni":true,"callback_ids":ids,"expected_classes":expected_binaries})).unwrap()).unwrap();
    let actual = run(
        &work,
        "generated-cargo",
        Command::new(&cargo)
            .args(["run", "--offline", "--quiet", "--manifest-path"])
            .arg(project.join("Cargo.toml"))
            .current_dir(&project)
            .env("CARGO_TARGET_DIR", &target)
            .env("JAVA2RUST_JVM_JDK", &jdk)
            .env("JAVA_HOME", &jdk)
            .env("CARGO_NET_OFFLINE", "true")
            .env("CARGO_PROFILE_DEV_OPT_LEVEL", "0")
            .env("CARGO_PROFILE_DEV_DEBUG", "0")
            .env("CARGO_PROFILE_DEV_INCREMENTAL", "false")
            .env("CARGO_INCREMENTAL", "0")
            .env("RUSTUP_AUTO_INSTALL", "0")
            .env("LD_LIBRARY_PATH", jdk.join("lib/server")),
        &guard,
        &repo,
    );
    assert_eq!(
        actual,
        baseline,
        "actual JVM state/algorithm parity; {}",
        work.display()
    );
    original.validate_unchanged().unwrap();
    expected.plan().validate_unchanged().unwrap();
    guard.check();
    std::fs::write(work.join("RESULT.json"),serde_json::to_vec_pretty(&serde_json::json!({"status":"PASS_SELECTED_CLASS_LITERAL_PARITY","rows":10,"actual":String::from_utf8_lossy(&actual),"callback_ids":ids,"unbound_callbacks":component.unbound_callbacks,"scope":"selected class literals; unsupported primitive, void and Source-array literals remain frontiers","all_external_children_owned_and_reaped":true})).unwrap()).unwrap();
}
