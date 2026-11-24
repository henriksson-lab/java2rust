use std::{
    path::{Path, PathBuf},
    process::{Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};
fn run(command: &mut Command) -> Output {
    let out = command.output().unwrap();
    assert!(
        out.status.success(),
        "{command:?}\n{}\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    out
}
fn jdk() -> PathBuf {
    std::env::var_os("JAVA_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/usr/lib/jvm/java-19-openjdk-amd64"))
}
fn compile_java(jdk: &Path, source: &Path, out: &Path) {
    std::fs::create_dir_all(out).unwrap();
    let mut command = Command::new(jdk.join("bin/javac"));
    for key in [
        "JAVA_TOOL_OPTIONS",
        "_JAVA_OPTIONS",
        "JDK_JAVA_OPTIONS",
        "JDK_JAVAC_OPTIONS",
        "CLASSPATH",
    ] {
        command.env_remove(key);
    }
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
        .arg(out)
        .arg(source));
}
#[test]
fn primitive_source_bodies_execute_on_jvm_fields_without_java_algorithm_fallback() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let jdk = jdk();
    let work = std::env::temp_dir().join(format!(
        "jvm-component-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&work).unwrap();
    let source = root.join("tests/fixtures/jvm_component/PrimitiveBodyProbe.java");
    let methods = [
        ("get", vec![]),
        ("set", vec!["I"]),
        ("has", vec![]),
        ("shadow", vec!["I"]),
        ("negative", vec![]),
        ("constant", vec![]),
        ("skip", vec!["Z"]),
        ("setFlag", vec!["Z"]),
        ("flag", vec![]),
        ("setUnit", vec!["C"]),
        ("unit", vec![]),
    ]
    .into_iter()
    .map(|(name, parameters)| new_java2rust::jvm_component::Method {
        name: name.into(),
        parameters: parameters.into_iter().map(str::to_string).collect(),
    })
    .collect();
    let code = new_java2rust::jvm_component::compile(&new_java2rust::jvm_component::Request {
        source_files: vec![source.clone()],
        jdk_home: jdk.clone(),
        workspace: work.join("compiler"),
        canonical_owner: "PrimitiveBodyProbe".into(),
        methods,
    })
    .unwrap();
    assert!(
        !code.contains("PrimitiveBodyProbe::"),
        "component must not call the original implementation"
    );
    let original = work.join("original");
    compile_java(&jdk, &source, &original);
    let expected = run(Command::new(jdk.join("bin/java"))
        .arg("-Xss8m")
        .arg("-cp")
        .arg(&original)
        .arg("PrimitiveBodyProbe"));
    let storage = work.join("storage");
    compile_java(
        &jdk,
        &root.join("tests/fixtures/jvm_component/FieldState.java"),
        &storage,
    );
    let project = work.join("probe");
    std::fs::create_dir_all(project.join("src")).unwrap();
    std::fs::write(project.join("Cargo.toml"),format!("[package]\nname=\"jvm-component-probe\"\nversion=\"0.0.0\"\nedition=\"2024\"\n[dependencies]\njava2rust-jvm={{path={:?}}}\n",root.join("runtime/java-jvm"))).unwrap();
    std::fs::write(project.join("src/component.rs"), code).unwrap();
    std::fs::write(project.join("src/main.rs"),r#"
mod component;
use java2rust_jvm::{Error,Jvm};
fn text(s:&str)->Vec<u16>{s.encode_utf16().collect()}
fn main(){let classes=std::env::args().nth(1).unwrap();let mut vm=Jvm::start(&classes,true).unwrap();{
 let absent=vm.load_class(&text("PrimitiveBodyProbe"),false);assert!(matches!(absent,Err(Error::Java(_))));drop(absent);
 let bytes=std::fs::read(std::path::Path::new(&classes).join("FieldState.class")).unwrap();
 let loader=vm.new_definition_loader().unwrap();let definition=vm.define_class(&loader,&bytes).unwrap();
 let bodies=component::bind_jvm_field_bodies(&vm,&definition).unwrap();let receiver=vm.new_public_zero(definition.class()).unwrap();
 for count in[i32::MIN,-2,-1,0,1,2,i32::MAX]{bodies.set(Some(&receiver),count).unwrap();bodies.set_flag(Some(&receiver),count>0).unwrap();bodies.set_unit(Some(&receiver),component::JavaCodeUnit(0xd800)).unwrap();println!("{}:{}:{}:{}:{}:{}:{}:{}",bodies.get(Some(&receiver)).unwrap(),bodies.has(Some(&receiver)).unwrap(),bodies.shadow(Some(&receiver),5).unwrap(),bodies.negative(Some(&receiver)).unwrap(),bodies.constant(Some(&receiver)).unwrap(),bodies.skip(Some(&receiver),true).unwrap(),bodies.flag(Some(&receiver)).unwrap(),bodies.unit(Some(&receiver)).unwrap().0);}
 let null=bodies.constant(None).unwrap_err();let Error::Java(throwable)=null else{panic!("missing actual Java null error")};assert_eq!(vm.class_name(&vm.class_of(&throwable).unwrap()).unwrap(),text("java.lang.NullPointerException"));println!("null=NullPointerException");
 let alias=receiver.clone();bodies.set(Some(&alias),99).unwrap();assert_eq!(bodies.get(Some(&receiver)).unwrap(),99);
 vm.call_public_void_zero(&receiver,&text("mutateFromJava")).unwrap();assert_eq!(bodies.get(Some(&alias)).unwrap(),73);assert!(bodies.flag(Some(&alias)).unwrap());assert_eq!(bodies.unit(Some(&alias)).unwrap().0,0xdfff);
 let other_loader=vm.new_definition_loader().unwrap();let other=vm.define_class(&other_loader,&bytes).unwrap();let wrong=vm.new_public_zero(other.class()).unwrap();assert!(matches!(bodies.set(Some(&wrong),42),Err(Error::Host(e))if e.code==-9));assert_eq!(bodies.get(Some(&alias)).unwrap(),73);
}vm.close().unwrap();}
"#).unwrap();
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let out = run(Command::new(cargo)
        .args(["run", "--offline", "--quiet", "--manifest-path"])
        .arg(project.join("Cargo.toml"))
        .arg("--")
        .arg(&storage)
        .env("JAVA2RUST_JVM_JDK", &jdk)
        .env("CARGO_TARGET_DIR", project.join("target"))
        .env("LD_LIBRARY_PATH", jdk.join("lib/server"))
        .env("RUST_MIN_STACK", "8388608"));
    assert_eq!(
        out.stdout, expected.stdout,
        "independent original Java / generated Rust field-body parity"
    );
    assert!(!String::from_utf8_lossy(&out.stderr).contains("WARNING in native method"));
}
