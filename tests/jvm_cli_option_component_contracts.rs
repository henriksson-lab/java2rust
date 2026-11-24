//! Opt-in component parity on an independently supplied, untouched CLI checkout.
//! Run with JAVA2RUST_COMMONS_CLI_SOURCE=<checkout> and --ignored. This proves
//! selected primitive bodies on mechanical storage, not SOURCE/JVM integration.
#[path = "common/mod.rs"]
mod common;

use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    process::Command,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

fn run(command: &mut Command) -> common::WatchedOutput {
    let output = common::run_with_watchdog(command, Duration::from_secs(300));
    assert!(
        output.status.is_some_and(|status| status.success()),
        "{command:?}\n{}\n{}",
        output.stdout,
        output.stderr
    );
    output
}
fn clean_java_environment(command: &mut Command) {
    for key in [
        "JAVA_TOOL_OPTIONS",
        "_JAVA_OPTIONS",
        "JDK_JAVA_OPTIONS",
        "JDK_JAVAC_OPTIONS",
        "CLASSPATH",
    ] {
        command.env_remove(key);
    }
}
fn inventory(root: &Path) -> BTreeMap<PathBuf, String> {
    fn visit(root: &Path, directory: &Path, out: &mut BTreeMap<PathBuf, String>) {
        let mut entries = std::fs::read_dir(directory)
            .unwrap()
            .map(Result::unwrap)
            .collect::<Vec<_>>();
        entries.sort_by_key(|entry| entry.file_name());
        for entry in entries {
            if entry.file_name() == ".git" {
                continue;
            }
            let path = entry.path();
            if path.is_dir() {
                visit(root, &path, out);
            } else {
                out.insert(
                    path.strip_prefix(root).unwrap().to_owned(),
                    format!("{:x}", Sha256::digest(std::fs::read(&path).unwrap())),
                );
            }
        }
    }
    let mut rows = BTreeMap::new();
    visit(root, root, &mut rows);
    rows
}
fn compile_java(jdk: &Path, sources: &[PathBuf], output: &Path) {
    std::fs::create_dir_all(output).unwrap();
    let mut command = Command::new(jdk.join("bin/javac"));
    clean_java_environment(&mut command);
    run(command
        .args([
            "-J-Xss8m",
            "-g",
            "-proc:none",
            "-encoding",
            "UTF-8",
            "-classpath",
            "",
            "-sourcepath",
            "",
            "-d",
        ])
        .arg(output)
        .args(sources));
}

#[test]
#[ignore = "requires JAVA2RUST_COMMONS_CLI_SOURCE pinned Commons CLI 1.9.0 checkout and JDK19"]
fn actual_cli_option_primitive_bodies_execute_without_original_option_runtime() {
    assert_eq!(
        std::env::var("RUST_MIN_STACK").as_deref(),
        Ok("8388608"),
        "use the maintained 8MB standalone-host recipe"
    );
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let checkout = PathBuf::from(
        std::env::var_os("JAVA2RUST_COMMONS_CLI_SOURCE")
            .expect("explicit untouched Commons CLI 1.9.0 checkout required"),
    )
    .canonicalize()
    .unwrap();
    let head = run(Command::new("git")
        .arg("-C")
        .arg(&checkout)
        .args(["rev-parse", "HEAD"]));
    assert_eq!(
        head.stdout.trim(),
        "698b238276c0e22e97e4aec703a0b00201d29666"
    );
    assert!(
        run(Command::new("git")
            .arg("-C")
            .arg(&checkout)
            .args(["status", "--porcelain"]))
        .stdout
        .is_empty(),
        "pin must be clean"
    );
    let before = inventory(&checkout);
    assert_eq!(before.len(), 116, "complete pinned input census");
    let mut sources = before
        .keys()
        .filter(|path| {
            path.starts_with("src/main/java")
                && path
                    .extension()
                    .is_some_and(|extension| extension == "java")
        })
        .map(|path| checkout.join(path))
        .collect::<Vec<_>>();
    sources.sort();
    assert_eq!(sources.len(), 26);
    let jdk = std::env::var_os("JAVA_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/usr/lib/jvm/java-19-openjdk-amd64"));
    assert!(
        std::fs::read_to_string(jdk.join("release"))
            .unwrap()
            .lines()
            .any(|line| line.starts_with("JAVA_VERSION=\"19")),
        "independent oracle requires JDK19"
    );
    let jdk_before = ["bin/java", "bin/javac", "lib/modules", "release"].map(|path| {
        (
            jdk.join(path),
            Sha256::digest(std::fs::read(jdk.join(path)).unwrap()).to_vec(),
        )
    });
    let work = std::env::temp_dir().join(format!(
        "jvm-cli-option-component-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&work).unwrap();
    let methods = [
        ("getArgs", vec![]),
        ("hasArg", vec![]),
        ("hasArgs", vec![]),
        ("hasOptionalArg", vec![]),
        ("hasValueSeparator", vec![]),
        ("isRequired", vec![]),
        ("setArgs", vec!["I"]),
        ("setOptionalArg", vec!["Z"]),
        ("setRequired", vec!["Z"]),
        ("getValueSeparator", vec![]),
        ("setValueSeparator", vec!["C"]),
    ]
    .into_iter()
    .map(|(name, parameters)| new_java2rust::jvm_component::Method {
        name: name.into(),
        parameters: parameters.into_iter().map(str::to_string).collect(),
    })
    .collect();
    let code = new_java2rust::jvm_component::compile(&new_java2rust::jvm_component::Request {
        source_files: sources.clone(),
        jdk_home: jdk.clone(),
        workspace: work.join("compiler"),
        canonical_owner: "org.apache.commons.cli.Option".into(),
        methods,
    })
    .unwrap();
    assert!(
        !code.contains("JavaOption::"),
        "no original implementation fallback"
    );
    let oracle = work.join("CliOptionBodyOracle.java");
    std::fs::write(&oracle, ORIGINAL_ORACLE).unwrap();
    let original = work.join("original");
    let mut original_sources = sources.clone();
    original_sources.push(oracle);
    compile_java(&jdk, &original_sources, &original);
    let mut original_command = Command::new(jdk.join("bin/java"));
    clean_java_environment(&mut original_command);
    let expected = run(original_command
        .arg("-Xss8m")
        .arg("-cp")
        .arg(&original)
        .arg("CliOptionBodyOracle"));
    let storage = work.join("storage");
    compile_java(
        &jdk,
        &[root.join("tests/fixtures/jvm_component/OptionBodyState.java")],
        &storage,
    );
    assert!(!storage.join("org/apache/commons/cli/Option.class").exists());
    let project = work.join("probe");
    std::fs::create_dir_all(project.join("src")).unwrap();
    std::fs::write(project.join("Cargo.toml"), format!("[package]\nname=\"jvm-cli-option-body-probe\"\nversion=\"0.0.0\"\nedition=\"2024\"\n[dependencies]\njava2rust-jvm={{path={:?}}}\n", root.join("runtime/java-jvm"))).unwrap();
    std::fs::write(project.join("src/component.rs"), code).unwrap();
    std::fs::write(project.join("src/main.rs"), RUST_ORACLE).unwrap();
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let actual = run(Command::new(cargo)
        .args(["run", "--offline", "--quiet", "--manifest-path"])
        .arg(project.join("Cargo.toml"))
        .arg("--")
        .arg(&storage)
        .env("JAVA2RUST_JVM_JDK", &jdk)
        .env("CARGO_TARGET_DIR", project.join("target"))
        .env("LD_LIBRARY_PATH", jdk.join("lib/server"))
        .env("RUST_MIN_STACK", "8388608"));
    assert_eq!(
        actual.stdout, expected.stdout,
        "actual CLI method bodies / independent original javac parity"
    );
    assert!(
        !actual.stderr.contains("WARNING in native method"),
        "{}",
        actual.stderr
    );
    assert_eq!(
        inventory(&checkout),
        before,
        "all pinned source/input bytes unchanged"
    );
    assert_eq!(
        run(Command::new("git")
            .arg("-C")
            .arg(&checkout)
            .args(["rev-parse", "HEAD"]))
        .stdout,
        head.stdout
    );
    assert!(
        run(Command::new("git")
            .arg("-C")
            .arg(&checkout)
            .args(["status", "--porcelain"]))
        .stdout
        .is_empty()
    );
    for (path, hash) in jdk_before {
        assert_eq!(Sha256::digest(std::fs::read(path).unwrap()).to_vec(), hash);
    }
}

const ORIGINAL_ORACLE: &str = r#"
import org.apache.commons.cli.Option;
public class CliOptionBodyOracle {
    public static void main(String[] args) {
        Option value = new Option("x", false, "description");
        for (int count : new int[] {Integer.MIN_VALUE, -3, -2, -1, 0, 1, 2, Integer.MAX_VALUE}) {
            for (char unit : new char[] {0, 1, 0x7fff, 0x8000, '\ud800', '\udfff', 0xffff}) {
                value.setArgs(count); value.setOptionalArg(count > 0); value.setRequired((count & 1) == 0); value.setValueSeparator(unit);
                System.out.println(value.getArgs()+":"+value.hasArg()+":"+value.hasArgs()+":"+value.hasOptionalArg()+":"+value.isRequired()+":"+(int)value.getValueSeparator()+":"+value.hasValueSeparator());
            }
        }
        try { ((Option)null).getArgs(); throw new AssertionError("null read"); }
        catch (NullPointerException expected) { System.out.println("nullRead=NullPointerException"); }
        try { ((Option)null).setArgs(17); throw new AssertionError("null write"); }
        catch (NullPointerException expected) { System.out.println("nullWrite=NullPointerException"); }
        Option alias = value; alias.setArgs(99);
        if (value.getArgs() != 99) throw new AssertionError("alias");
        value.setArgs(73); value.setOptionalArg(true); value.setRequired(false); value.setValueSeparator('\udfff');
        System.out.println("alias=99;javaMutation="+alias.getArgs()+","+alias.hasOptionalArg()+","+alias.isRequired()+","+(int)alias.getValueSeparator());
    }
}
"#;

const RUST_ORACLE: &str = r#"
mod component;
use java2rust_jvm::{Error,Jvm};
fn text(value:&str)->Vec<u16>{value.encode_utf16().collect()}
fn npe(vm:&Jvm,error:Error){let Error::Java(throwable)=error else{panic!("actual Java NPE required")};assert_eq!(vm.class_name(&vm.class_of(&throwable).unwrap()).unwrap(),text("java.lang.NullPointerException"));}
fn main(){let classes=std::env::args().nth(1).unwrap();let mut vm=Jvm::start(&classes,true).unwrap();{
 let absent=vm.load_class(&text("org.apache.commons.cli.Option"),false);assert!(matches!(absent,Err(Error::Java(_))));drop(absent);
 let bytes=std::fs::read(std::path::Path::new(&classes).join("OptionBodyState.class")).unwrap();
 let loader=vm.new_definition_loader().unwrap();let definition=vm.define_class(&loader,&bytes).unwrap();
 let bodies=component::bind_jvm_field_bodies(&vm,&definition).unwrap();let value=vm.new_public_zero(definition.class()).unwrap();
 for count in[i32::MIN,-3,-2,-1,0,1,2,i32::MAX]{for unit in[0,1,0x7fff,0x8000,0xd800,0xdfff,0xffff]{
  bodies.set_args(Some(&value),count).unwrap();bodies.set_optional_arg(Some(&value),count>0).unwrap();bodies.set_required(Some(&value),(count&1)==0).unwrap();bodies.set_value_separator(Some(&value),component::JavaCodeUnit(unit)).unwrap();
  println!("{}:{}:{}:{}:{}:{}:{}",bodies.get_args(Some(&value)).unwrap(),bodies.has_arg(Some(&value)).unwrap(),bodies.has_args(Some(&value)).unwrap(),bodies.has_optional_arg(Some(&value)).unwrap(),bodies.is_required(Some(&value)).unwrap(),bodies.get_value_separator(Some(&value)).unwrap().0,bodies.has_value_separator(Some(&value)).unwrap());
 }}
 npe(&vm,bodies.get_args(None).unwrap_err());println!("nullRead=NullPointerException");
 npe(&vm,bodies.set_args(None,17).unwrap_err());println!("nullWrite=NullPointerException");
 let alias=value.clone();bodies.set_args(Some(&alias),99).unwrap();assert_eq!(bodies.get_args(Some(&value)).unwrap(),99);
 vm.call_public_void_zero(&value,&text("mutateFromJava")).unwrap();
 println!("alias=99;javaMutation={},{},{},{}",bodies.get_args(Some(&alias)).unwrap(),bodies.has_optional_arg(Some(&alias)).unwrap(),bodies.is_required(Some(&alias)).unwrap(),bodies.get_value_separator(Some(&alias)).unwrap().0);
 let other_loader=vm.new_definition_loader().unwrap();let other=vm.define_class(&other_loader,&bytes).unwrap();let wrong=vm.new_public_zero(other.class()).unwrap();
 assert!(matches!(bodies.set_args(Some(&wrong),42),Err(Error::Host(error))if error.code==-9));assert_eq!(bodies.get_args(Some(&alias)).unwrap(),73);
}vm.close().unwrap();}
"#;
