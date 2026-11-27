//! Caller-sensitive linkage facts used to design compiler-owned adapters.
//! This is a JVM contract, not evidence of translated CLI execution.
use java2rust_jvm::{JavaArgument, Jvm};
use std::{path::{Path,PathBuf},process::Command,time::{SystemTime,UNIX_EPOCH}};
fn u(text:&str)->Vec<u16>{text.encode_utf16().collect()}
fn javac(jdk:&Path, classes:&Path, sources:&[PathBuf]) {
    let mut command=Command::new(jdk.join("bin/javac"));
    for key in ["JAVA_TOOL_OPTIONS","_JAVA_OPTIONS","JDK_JAVA_OPTIONS","JDK_JAVAC_OPTIONS","CLASSPATH"] {command.env_remove(key);}
    let output=command.args(["-J-Xss8m","-proc:none","-encoding","UTF-8","-d"]).arg(classes).args(sources).output().unwrap();
    assert!(output.status.success(),"javac: {}",String::from_utf8_lossy(&output.stderr));
}
#[test]
fn caller_sensitive_lookup_preserves_source_module_loader_initialization_and_access() {
    let scratch=std::env::temp_dir().join(format!("j2r-caller-scope-{}-{}",std::process::id(),SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()));
    let world=scratch.join("world");let host=scratch.join("host");std::fs::create_dir_all(&world).unwrap();std::fs::create_dir(&host).unwrap();
    let source=Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/java/callerscope");
    let jdk=Path::new(env!("JAVA2RUST_JVM_BUILD_JDK"));
    let files=["Caller","LookupHost","OnlyChild","NameFunction","CtorFunction","Foreign","ScopeFace"].map(|name|source.join(format!("world/{name}.java")));
    javac(jdk,&world,&files);javac(jdk,&host,&[source.join("CallerScopeProbe.java")]);
    let mut vm=Jvm::start(host.to_str().unwrap(),true).unwrap();
    {
        assert!(vm.load_class(&u("world.Caller"),false).is_err(),"world classes escaped child loader");
        let class=vm.load_class(&u("CallerScopeProbe"),true).unwrap();
        let method=vm.declared_method(&class,&u("run"),&u("(Ljava/lang/String;)Ljava/lang/String;")).unwrap();
        let path=vm.new_string(&u(world.to_str().unwrap())).unwrap();
        let result=method.invoke_static(&[JavaArgument::Reference(Some(&path))]).unwrap().into_reference().unwrap().unwrap();
        assert_eq!(vm.string_units(&result).unwrap(),u("caller-scope-contract-pass"));
    }
    vm.close().unwrap();
}
