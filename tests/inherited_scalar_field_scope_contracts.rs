mod common;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
#[test]
fn owned_cross_unit_parent_initializers_keep_imports_outside_constructor_parameter_scope() {
    let source =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/inherited_scalar_scope");
    let names = [
        "left/Constants.java",
        "right/Constants.java",
        "parent/Parent.java",
        "child/Child.java",
    ];
    let dir = std::env::temp_dir().join(format!(
        "inherited-scalar-scope-{}",
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let java = dir.join("java");
    let classes = dir.join("classes");
    let empty = dir.join("empty");
    for path in [&java, &classes, &empty] {
        std::fs::create_dir_all(path).unwrap();
    }
    for name in names {
        let to = java.join(name);
        std::fs::create_dir_all(to.parent().unwrap()).unwrap();
        std::fs::copy(source.join(name), to).unwrap();
    }
    let jdk = PathBuf::from(
        std::env::var_os("JAVA_HOME")
            .expect("actual original JDK is required for owned TYPE analysis"),
    );
    let mut javac = Command::new(jdk.join("bin/javac"));
    javac
        .args(["-proc:none", "-encoding", "UTF-8", "--class-path"])
        .arg(&empty)
        .arg("--source-path")
        .arg(&empty)
        .arg("-d")
        .arg(&classes);
    for name in names {
        javac.arg(java.join(name));
    }
    let original = common::run_with_watchdog(&mut javac, Duration::from_secs(30));
    assert!(
        original.status.is_some_and(|status| status.success()),
        "{}",
        original.stderr
    );
    let original = common::run_with_watchdog(
        Command::new(jdk.join("bin/java"))
            .arg("-cp")
            .arg(&classes)
            .arg("child.Child"),
        Duration::from_secs(30),
    );
    assert!(
        original.status.is_some_and(|status| status.success()),
        "{}",
        original.stderr
    );
    assert_eq!(original.stdout, "7\n9\n99\n");
    let out = dir.join("out");
    let workspace = dir.join("owned-original-type");
    let translated = common::run_with_watchdog(
        Command::new(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("scripts/translate-focused-package.sh"),
        )
        .args([
            "--skip-resolver-bench",
            "--offline-cargo",
            "--jobs",
            "2",
            "--primary",
        ])
        .arg(&java)
        .arg("--out")
        .arg(&out)
        .env("NEW_JAVA2RUST_BIN", env!("CARGO_BIN_EXE_new-java2rust"))
        .env("JAVA2RUST_ORIGINAL_TYPE_ANALYSIS_JDK", &jdk)
        .env("JAVA2RUST_ORIGINAL_TYPE_ANALYSIS_WORKSPACE", &workspace)
        .env_remove("JAVA2RUST_ORIGINAL_ANALYSIS_JDK")
        .env_remove("JAVA2RUST_ORIGINAL_ANALYSIS_WORKSPACE")
        .env("PYTHONDONTWRITEBYTECODE", "1")
        .env("RUST_MIN_STACK", "8388608")
        .env("CARGO_TARGET_DIR", dir.join("assembly-target"))
        .env_remove("CARGO_MAKEFLAGS")
        .env_remove("MAKEFLAGS"),
        Duration::from_secs(180),
    );
    assert!(
        translated.status.is_some_and(|status| status.success()),
        "{}\n{}\nfixture:{}",
        translated.stdout,
        translated.stderr,
        dir.display()
    );
    let probe = dir.join("probe");
    std::fs::create_dir_all(probe.join("src")).unwrap();
    std::fs::write(probe.join("Cargo.toml"),format!("[package]\nname=\"inherited-scalar-consumer\"\nversion=\"0.0.0\"\nedition=\"2024\"\n[dependencies]\ntranslated={{package=\"new-java2rust-focused-output\",path={:?}}}\n",out.join("generated-crate"))).unwrap();
    std::fs::write(probe.join("src/main.rs"),"mod inherited_scope_consumer {pub fn run(){translated::Child::main(&[]);}} fn main(){inherited_scope_consumer::run();}\n").unwrap();
    let rust = common::run_with_watchdog(
        Command::new(env!("CARGO"))
            .args(["run", "--offline", "--quiet"])
            .current_dir(&probe)
            .env("CARGO_TARGET_DIR", probe.join("target"))
            .env("RUST_MIN_STACK", "8388608")
            .env_remove("CARGO_MAKEFLAGS")
            .env_remove("MAKEFLAGS"),
        Duration::from_secs(180),
    );
    assert!(
        rust.status.is_some_and(|status| status.success()),
        "{}\nfixture:{}",
        rust.stderr,
        dir.display()
    );
    assert_eq!(rust.stdout, original.stdout);
    std::fs::remove_dir_all(dir).unwrap();
}
