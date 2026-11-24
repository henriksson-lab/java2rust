//! Independent original-Java vs generated selected callback component parity.
//! The oracle is never part of the generated definition/classpath closure.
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
    collections::BTreeMap,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::Arc,
    time::{SystemTime, UNIX_EPOCH},
};
fn hash(path: &Path) -> String {
    format!("{:x}", Sha256::digest(std::fs::read(path).unwrap()))
}
fn clean_java(command: &mut Command) -> &mut Command {
    for key in [
        "JAVA_TOOL_OPTIONS",
        "_JAVA_OPTIONS",
        "JDK_JAVA_OPTIONS",
        "JDK_JAVAC_OPTIONS",
        "CLASSPATH",
    ] {
        command.env_remove(key);
    }
    command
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
const CALLER: &str = r#"
include!("component.rs");
mod probe_local {
use super::with_selected_jvm_callbacks;
use java2rust_jvm::{JavaArgument as A,JavaRef,Jvm,Method,Error};
fn u(value:&str)->Vec<u16>{value.encode_utf16().collect()}
fn method<'a>(vm:&'a Jvm,class:&java2rust_jvm::JavaClass<'a>,name:&str,descriptor:&str)->java2rust_jvm::Result<'a,Method<'a>>{vm.declared_method(class,&u(name),&u(descriptor))}
fn object<'a>(value:java2rust_jvm::JavaValue<'a>)->java2rust_jvm::Result<'a,JavaRef<'a>>{Ok(value.into_reference()?.expect("nonnull probe result"))}
pub fn run(){
 let mut vm=Jvm::start("",true).unwrap();
 {
  let absent=vm.load_class(&u("CallbackBodyProbe"),false);
  assert!(matches!(absent,Err(Error::Java(_))),"original algorithms must be absent from classpath");
 }
 with_selected_jvm_callbacks(&vm,|context|{
  let definition=context._definitions.classes.get("CallbackBodyProbe").expect("exact compiler definition");
  let class=definition.class();let ctor=vm.declared_constructor(class,&u("(I)V"))?;
  let get=method(&vm,class,"get","()I")?;let set=method(&vm,class,"set","(I)V")?;
  let first=method(&vm,class,"first","()C")?;let write=method(&vm,class,"write","(C)V")?;
  let units=method(&vm,class,"getUnits","()[C")?;let sum=method(&vm,class,"sum","()I")?;
  let shift=method(&vm,class,"shift","(I)I")?;
  let or_lazy=method(&vm,class,"orLazy","(ZLCallbackBodyProbe;)Z")?;
  let and_lazy=method(&vm,class,"andLazy","(ZLCallbackBodyProbe;)Z")?;
  let classified=method(&vm,class,"classified","(C)Z")?;
  let guarded=method(&vm,class,"guarded","(C)Z")?;
  let formatted=method(&vm,class,"formatted","(CC)Ljava/lang/String;")?;
  let parsed_plus=method(&vm,class,"parsedPlus","(Ljava/lang/String;I)I")?;
  let label=method(&vm,class,"label","()Ljava/lang/String;")?;
  let maybe=method(&vm,class,"maybe","(Z)Ljava/lang/String;")?;let check=method(&vm,class,"check","(Z)V")?;
  let probe=ctor.begin_birth()?.finish(&[A::Int(11)])?;
  println!("created={}:{}:{}",get.invoke_virtual(Some(&probe),&[])?.into_int()?,first.invoke_virtual(Some(&probe),&[])?.into_char()?,sum.invoke_virtual(Some(&probe),&[])?.into_int()?);
  let alias=object(units.invoke_virtual(Some(&probe),&[])?)?;
  vm.char_array_set(Some(&alias),0,0xd800)?;
  let observed=object(units.invoke_virtual(Some(&probe),&[])?)?;
  println!("alias={}:{}:{}",vm.same(Some(&alias),Some(&observed))?,first.invoke_virtual(Some(&probe),&[])?.into_char()?,sum.invoke_virtual(Some(&probe),&[])?.into_int()?);
  set.invoke_virtual(Some(&probe),&[A::Int(-3)])?.into_void()?;write.invoke_virtual(Some(&probe),&[A::Char(64)])?.into_void()?;
  println!("mutated={}:{}:{}",get.invoke_virtual(Some(&probe),&[])?.into_int()?,first.invoke_virtual(Some(&probe),&[])?.into_char()?,sum.invoke_virtual(Some(&probe),&[])?.into_int()?);
  let mut shifts=Vec::new();
  for distance in [0,1,31,32,33,-1,i32::MIN,i32::MAX,63] { shifts.push(shift.invoke_virtual(Some(&probe),&[A::Int(distance)])?.into_int()?.to_string()); }
  println!("shift={}",shifts.join(":"));
  let or_skipped=or_lazy.invoke_virtual(Some(&probe),&[A::Boolean(true),A::Reference(None)])?.into_boolean()?;
  let and_skipped=and_lazy.invoke_virtual(Some(&probe),&[A::Boolean(false),A::Reference(None)])?.into_boolean()?;
  let mut null_errors=Vec::new();
  for (method,left) in [(&or_lazy,false),(&and_lazy,true)] {
   let error=match method.invoke_virtual(Some(&probe),&[A::Boolean(left),A::Reference(None)]) {Err(Error::Java(error))=>error,Err(other)=>return Err(other),Ok(_)=>panic!("missing lazy null failure")};
   null_errors.push(vm.class_name(&vm.class_of(&error)?)?==u("java.lang.NullPointerException"));
  }
  let before=get.invoke_virtual(Some(&probe),&[])?.into_int()?;
  let mut lazy=Vec::new();
  for (method,left) in [(&or_lazy,false),(&and_lazy,true),(&or_lazy,true),(&and_lazy,false)] { lazy.push(method.invoke_virtual(Some(&probe),&[A::Boolean(left),A::Reference(Some(&probe))])?.into_boolean()?); }
  println!("lazy={}:{}:{}:{}:{}:{}:{}:{}:{}",or_skipped,and_skipped,null_errors[0],null_errors[1],lazy[0],lazy[1],lazy[2],lazy[3],get.invoke_virtual(Some(&probe),&[])?.into_int()?-before);
  let mut composed=Vec::new();
  for (method,unit) in [(&classified,64),(&classified,65),(&classified,35),(&guarded,64),(&guarded,65)] {composed.push(method.invoke_virtual(Some(&probe),&[A::Char(unit)])?.into_boolean()?.to_string());}
  let formatted_text=object(formatted.invoke_virtual(Some(&probe),&[A::Char(120),A::Char(121)])?)?;
  let forty_one=vm.new_string(&u("41"))?;
  println!("composed={}:{}:{}",composed.join(":"),String::from_utf16(&vm.string_units(&formatted_text)?).unwrap(),parsed_plus.invoke_virtual(Some(&probe),&[A::Reference(Some(&forty_one)),A::Int(1)])?.into_int()?);
  let bad=vm.new_string(&u("bad"))?;
  let parse_error=match parsed_plus.invoke_virtual(Some(&probe),&[A::Reference(Some(&bad)),A::Int(1)]) {Err(Error::Java(error))=>error,Err(other)=>return Err(other),Ok(_)=>panic!("missing parse failure")};
  let parse_class=vm.class_name(&vm.class_of(&parse_error)?)?;let parse_message=vm.throwable_message(&parse_error)?.expect("parse message");
  println!("parse={}:{}",String::from_utf16(&parse_class).unwrap(),String::from_utf16(&vm.string_units(&parse_message)?).unwrap());
  let text=object(label.invoke_virtual(Some(&probe),&[])?)?;let present=object(maybe.invoke_virtual(Some(&probe),&[A::Boolean(true)])?)?;let missing=maybe.invoke_virtual(Some(&probe),&[A::Boolean(false)])?.into_reference()?;
  println!("label={}:{}:{}",String::from_utf16(&vm.string_units(&text)?).unwrap(),vm.same(Some(&text),Some(&present))?,missing.is_none());
  check.invoke_virtual(Some(&probe),&[A::Boolean(false)])?.into_void()?;
  let error=match check.invoke_virtual(Some(&probe),&[A::Boolean(true)]) {Err(Error::Java(error))=>error,Err(other)=>return Err(other),Ok(_)=>panic!("missing exception")};
  let error_class=vm.class_name(&vm.class_of(&error)?)?;let message=vm.throwable_message(&error)?.expect("probe exception message");
  println!("error={}:{}",String::from_utf16(&error_class).unwrap(),String::from_utf16(&vm.string_units(&message)?).unwrap());
  let second=ctor.begin_birth()?.finish(&[A::Int(5)])?;let fresh=object(units.invoke_virtual(Some(&second),&[])?)?;
  println!("fresh={}:{}:{}",get.invoke_virtual(Some(&second),&[])?.into_int()?,first.invoke_virtual(Some(&second),&[])?.into_char()?,!vm.same(Some(&alias),Some(&fresh))?);
  Ok(())
 }).unwrap();
 vm.close().unwrap();
}
}
fn main(){probe_local::run()}
"#;
#[test]
fn selected_callback_component_runs_original_algorithms_on_actual_jvm_storage() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let jdk = std::env::var_os("JAVA_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/usr/lib/jvm/java-19-openjdk-amd64"));
    let work = std::env::temp_dir().join(format!(
        "jvm-callback-component-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&work).unwrap();
    let probe = root.join("tests/fixtures/jvm_component/CallbackBodyProbe.java");
    let oracle = root.join("tests/fixtures/jvm_component/CallbackBodyOracle.java");
    let runtime = root.join("runtime/java-jvm");
    let mut protected = vec![
        probe.clone(),
        oracle.clone(),
        jdk.join("bin/java"),
        jdk.join("bin/javac"),
        jdk.join("lib/modules"),
        jdk.join("release"),
        jdk.join("lib/server/libjvm.so"),
    ];
    for part in [
        "Cargo.toml",
        "Cargo.lock",
        "build.rs",
        "src/lib.rs",
        "src/platform.rs",
        "src/platform_ffi.rs",
        "native/bridge.c",
        "native/bridge.h",
    ] {
        protected.push(runtime.join(part));
    }
    let before = protected
        .iter()
        .map(|path| (path.clone(), hash(path)))
        .collect::<BTreeMap<_, _>>();
    std::fs::write(
        work.join("INPUTS.json"),
        serde_json::to_vec_pretty(&before).unwrap(),
    )
    .unwrap();
    let original_classes = work.join("original");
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
            .arg(&probe)
            .arg(&oracle),
    );
    let baseline = run(
        &work,
        "original-java",
        clean_java(&mut Command::new(jdk.join("bin/java")))
            .arg("-Xss8m")
            .arg("-cp")
            .arg(&original_classes)
            .arg("CallbackBodyOracle"),
    );
    assert_eq!(
        String::from_utf8_lossy(&baseline.stdout),
        "created=12:97:207\nalias=true:55296:55406\nmutated=-3:64:159\nshift=-3:2147483646:1:-3:2147483646:1:-3:1:1\nlazy=true:false:true:true:true:true:true:false:2\ncomposed=true:true:false:false:false:x:y:42\nparse=java.lang.NumberFormatException:For input string: \"bad\"\nlabel=callback:true:true\nerror=java.lang.IllegalArgumentException:invalid\nfresh=6:97:true\n"
    );
    let original = Arc::new(
        VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest {
            jdk_home: jdk.clone(),
            source_files: vec![probe.clone()],
            encoding: OriginalEncoding::Utf8,
            workspace: work.join("owned"),
        })
        .unwrap(),
    );
    let plan = scaffold::plan(
        Arc::clone(&original),
        &[SourceUnit::read(&probe, SourceEncoding::Utf8).unwrap()],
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
    assert!(
        expected
            .classes()
            .keys()
            .all(|name| name == "CallbackBodyProbe" || name == plan.bridge_binary_name())
    );
    let ids = plan
        .callbacks()
        .iter()
        .map(|site| site.id())
        .collect::<Vec<_>>();
    assert!(!ids.is_empty());
    let other_original = Arc::new(
        VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest {
            jdk_home: jdk.clone(),
            source_files: vec![probe.clone()],
            encoding: OriginalEncoding::Utf8,
            workspace: work.join("other-owned"),
        })
        .unwrap(),
    );
    match jvm_component::compile_selected_callbacks(
        &jvm_component::Request {
            source_files: vec![probe.clone()],
            jdk_home: jdk.clone(),
            workspace: work.join("wrong-universe"),
            canonical_owner: "CallbackBodyProbe".into(),
            methods: vec![],
        },
        other_original,
        Arc::clone(&expected),
        &ids,
    ) {
        Err(error) => assert!(
            error.contains("same owned original analysis execution"),
            "{error}"
        ),
        Ok(_) => {
            panic!("independent owned analysis must not borrow the scaffold execution universe")
        }
    }
    let component = match jvm_component::compile_selected_callbacks(
        &jvm_component::Request {
            source_files: vec![probe.clone()],
            jdk_home: jdk.clone(),
            workspace: work.join("compiler"),
            canonical_owner: "CallbackBodyProbe".into(),
            methods: vec![],
        },
        Arc::clone(&original),
        Arc::clone(&expected),
        &ids,
    ) {
        Ok(component) => component,
        Err(error) => {
            std::fs::write(work.join("COMPILATION-ERROR.txt"), &error).unwrap();
            panic!(
                "selected callback compilation: {error}\nartifacts: {}",
                work.display()
            );
        }
    };
    assert!(component.unbound_callbacks.is_empty());
    let project = work.join("generated");
    std::fs::create_dir_all(project.join("src")).unwrap();
    std::fs::write(project.join("Cargo.toml"),format!("[package]\nname=\"selected-jvm-callback-probe\"\nversion=\"0.0.0\"\nedition=\"2024\"\n[dependencies]\njava2rust-jvm={{path={:?}}}\n",runtime)).unwrap();
    std::fs::write(project.join("src/component.rs"), &component.rust).unwrap();
    std::fs::write(project.join("src/main.rs"), CALLER).unwrap();
    for (path, bytes) in &component.assets {
        assert!(
            !path.is_absolute()
                && !path
                    .components()
                    .any(|p| matches!(p, std::path::Component::ParentDir))
        );
        let target = project.join("src").join(path);
        std::fs::create_dir_all(target.parent().unwrap()).unwrap();
        std::fs::write(target, bytes.as_ref()).unwrap();
    }
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let target = std::env::var_os("JAVA2RUST_JVM_CALLBACK_TARGET_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            std::env::temp_dir().join("new-java2rust-jvm-callback-component-target")
        });
    std::fs::write(work.join("ENVIRONMENT.json"),serde_json::to_vec_pretty(&serde_json::json!({"RUST_MIN_STACK":"8388608","CARGO_TARGET_DIR":target,"JAVA2RUST_JVM_JDK":jdk,"cargo":cargo.to_string_lossy(),"generated_jvm_classpath":"","generated_check_jni":true})).unwrap()).unwrap();
    let actual = run(
        &work,
        "generated-cargo",
        Command::new(&cargo)
            .args(["run", "--offline", "--quiet", "--manifest-path"])
            .arg(project.join("Cargo.toml"))
            .current_dir(&project)
            .env("JAVA2RUST_JVM_JDK", &jdk)
            .env("CARGO_TARGET_DIR", &target)
            .env("CARGO_NET_OFFLINE", "true")
            .env("CARGO_PROFILE_DEV_OPT_LEVEL", "0")
            .env("CARGO_PROFILE_DEV_DEBUG", "0")
            .env("CARGO_PROFILE_DEV_INCREMENTAL", "false")
            .env("RUST_MIN_STACK", "8388608")
            .env("LD_LIBRARY_PATH", jdk.join("lib/server")),
    );
    assert_eq!(
        actual.stdout,
        baseline.stdout,
        "original/generated selected callback parity; artifacts: {}",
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
    let after = protected
        .iter()
        .map(|path| (path.clone(), hash(path)))
        .collect::<BTreeMap<_, _>>();
    assert_eq!(before, after);
    std::fs::write(work.join("RESULT.json"),serde_json::to_vec_pretty(&serde_json::json!({"status":"PASS_BOUNDED_SELECTED_CALLBACK_COMPONENT_PARITY","before":before,"after":after,"callback_ids":ids,"unbound_callbacks":component.unbound_callbacks,"external_target":target,"stdout":String::from_utf8_lossy(&actual.stdout),"scope":"selected component only; no arbitrary external Bridge caller/SOURCE execution authority claim"})).unwrap()).unwrap();
}
