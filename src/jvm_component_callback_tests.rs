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
fn npe<'a>(vm:&'a Jvm,result:java2rust_jvm::Result<'a,java2rust_jvm::JavaValue<'a>>)->java2rust_jvm::Result<'a,bool>{
 match result { Err(Error::Java(error))=>Ok(vm.class_name(&vm.class_of(&error)?)?==u("java.lang.NullPointerException")),Err(other)=>Err(other),Ok(_)=>panic!("missing field null failure") }
}
fn hex(units:&[u16])->String{units.iter().map(|unit|format!("{unit:04x}")).collect::<Vec<_>>().join("")}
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
  let base=context._definitions.classes.get("CallbackFieldBase").unwrap().class();
  let derived=context._definitions.classes.get("CallbackFieldDerived").unwrap().class();
  let constant_owner=context._definitions.classes.get("CallbackConstantOwner").unwrap().class();
  let static_child=context._definitions.classes.get("CallbackStaticChild").unwrap().class();
  let base_hidden=vm.declared_field(base,&u("hidden"),&u("I"))?;
  let derived_hidden=vm.declared_field(derived,&u("hidden"),&u("I"))?;
  let marks=vm.declared_field(class,&u("marks"),&u("I"))?;
  let qualifiers=vm.declared_field(class,&u("qualifierCalls"),&u("I"))?;
  let rhs_calls=vm.declared_field(class,&u("rhsCalls"),&u("I"))?;
  let read_hidden=method(&vm,class,"readHidden","(LCallbackFieldBase;)I")?;
  let read_derived=method(&vm,class,"readDerivedHidden","(LCallbackFieldDerived;)I")?;
  let read_inherited=method(&vm,class,"readInherited","(LCallbackFieldDerived;)I")?;
  let kept=object(method(&vm,class,"getKept","()Ljava/lang/Object;")?.invoke_virtual(Some(&probe),&[])?)?;
  println!("fields={}:{}:{}:{}",read_hidden.invoke_virtual(Some(&probe),&[A::Reference(Some(&probe))])?.into_int()?,read_derived.invoke_virtual(Some(&probe),&[A::Reference(Some(&probe))])?.into_int()?,read_inherited.invoke_virtual(Some(&probe),&[A::Reference(Some(&probe))])?.into_int()?,vm.same(Some(&kept),Some(&probe))?);
  method(&vm,class,"writeHidden","(LCallbackFieldBase;I)V")?.invoke_virtual(Some(&probe),&[A::Reference(Some(&probe)),A::Int(42)])?.into_void()?;
  method(&vm,class,"writeDerivedHidden","(LCallbackFieldDerived;I)V")?.invoke_virtual(Some(&probe),&[A::Reference(Some(&probe)),A::Int(43)])?.into_void()?;
  println!("hidden={}:{}:{}:{}",base_hidden.get_int(Some(&probe))?,derived_hidden.get_int(Some(&probe))?,read_hidden.invoke_virtual(Some(&probe),&[A::Reference(Some(&probe))])?.into_int()?,read_derived.invoke_virtual(Some(&probe),&[A::Reference(Some(&probe))])?.into_int()?);
  let transfer=method(&vm,class,"transfer","(LCallbackFieldBase;Ljava/lang/Object;)Ljava/lang/Object;")?;
  let base_alias=method(&vm,class,"baseAlias","(LCallbackFieldBase;)Ljava/lang/Object;")?;
  let derived_alias=method(&vm,class,"derivedAlias","(LCallbackFieldDerived;)Ljava/lang/Object;")?;
  let returned=object(transfer.invoke_virtual(Some(&probe),&[A::Reference(Some(&probe)),A::Reference(Some(&text))])?)?;
  let retained=object(base_alias.invoke_virtual(Some(&probe),&[A::Reference(Some(&probe))])?)?;
  let same=vm.same(Some(&returned),Some(&text))? && vm.same(Some(&retained),Some(&text))?;
  let other_null=derived_alias.invoke_virtual(Some(&probe),&[A::Reference(Some(&probe))])?.into_reference()?.is_none();
  let null_return=transfer.invoke_virtual(Some(&probe),&[A::Reference(Some(&probe)),A::Reference(None)])?.into_reference()?.is_none();
  println!("references={}:{}:{}:{}",same,other_null,null_return,base_alias.invoke_virtual(Some(&probe),&[A::Reference(Some(&probe))])?.into_reference()?.is_none());
  let constant=method(&vm,class,"staticConstant","(LCallbackConstantOwner;)I")?;
  let folded=constant.invoke_virtual(Some(&probe),&[A::Reference(None)])?.into_int()?;
  let constant_text=object(method(&vm,class,"constantText","(LCallbackConstantOwner;)Ljava/lang/String;")?.invoke_virtual(Some(&probe),&[A::Reference(None)])?)?;
  println!("constants-null={}:{}:{}:{}:{}",folded,hex(&vm.string_units(&constant_text)?),method(&vm,class,"outerConstant","()I")?.invoke_virtual(Some(&probe),&[])?.into_int()?,qualifiers.get_static()?.into_int()?,marks.get_static()?.into_int()?);
  let instance_constant=method(&vm,class,"instanceConstant","(LCallbackFieldBase;)I")?;
  let instance=instance_constant.invoke_virtual(Some(&probe),&[A::Reference(Some(&probe))])?.into_int()?;
  let instance_null=npe(&vm,instance_constant.invoke_virtual(Some(&probe),&[A::Reference(None)]))?;
  let owner=vm.declared_constructor(constant_owner,&u("()V"))?.begin_birth()?.finish(&[])?;
  println!("constants-live={}:{}:{}:{}:{}",instance,instance_null,constant.invoke_virtual(Some(&probe),&[A::Reference(Some(&owner))])?.into_int()?,qualifiers.get_static()?.into_int()?,marks.get_static()?.into_int()?);
  method(&vm,class,"resetMarks","()V")?.invoke_virtual(Some(&probe),&[])?.into_void()?;
  let static_read=method(&vm,class,"staticThroughChild","()I")?;
  let live=static_read.invoke_virtual(Some(&probe),&[])?.into_int()?;let first_marks=marks.get_static()?.into_int()?;
  let again=static_read.invoke_virtual(Some(&probe),&[])?.into_int()?;
  println!("static-init={}:{}:{}:{}",live,first_marks,again,marks.get_static()?.into_int()?);
  let _child=vm.declared_constructor(static_child,&u("()V"))?.begin_birth()?.finish(&[])?;
  println!("static-child={}",marks.get_static()?.into_int()?);
  let plain=method(&vm,class,"plainStore","(LCallbackFieldBase;)V")?;
  let compound=method(&vm,class,"compoundStore","(LCallbackFieldBase;)V")?;
  plain.invoke_virtual(Some(&probe),&[A::Reference(Some(&probe))])?.into_void()?;
  let plain_value=base_hidden.get_int(Some(&probe))?;let after_plain=rhs_calls.get_static()?.into_int()?;
  compound.invoke_virtual(Some(&probe),&[A::Reference(Some(&probe))])?.into_void()?;
  let compound_value=base_hidden.get_int(Some(&probe))?;let after_compound=rhs_calls.get_static()?.into_int()?;
  let plain_null=npe(&vm,plain.invoke_virtual(Some(&probe),&[A::Reference(None)]))?;let after_plain_null=rhs_calls.get_static()?.into_int()?;
  let compound_null=npe(&vm,compound.invoke_virtual(Some(&probe),&[A::Reference(None)]))?;
  println!("stores={}:{}:{}:{}:{}:{}:{}:{}",plain_value,compound_value,after_plain,after_compound,plain_null,after_plain_null,compound_null,rhs_calls.get_static()?.into_int()?);

  let collision=object(method(&vm,class,"collisionAlias","()Ljava/lang/String;")?.invoke_virtual(Some(&probe),&[])?)?;
  println!("collision={}",String::from_utf16(&vm.string_units(&collision)?).unwrap());
  let choose=method(&vm,class,"choose","(ZLjava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;")?;
  let choose_null=method(&vm,class,"chooseNull","(ZLjava/lang/Object;)Ljava/lang/Object;")?;
  let first_ref=choose.invoke_virtual(Some(&probe),&[A::Boolean(true),A::Reference(Some(&text)),A::Reference(Some(&probe))])?.into_reference()?;
  let second_ref=choose.invoke_virtual(Some(&probe),&[A::Boolean(false),A::Reference(Some(&text)),A::Reference(Some(&probe))])?.into_reference()?;
  let first_null=choose.invoke_virtual(Some(&probe),&[A::Boolean(true),A::Reference(None),A::Reference(Some(&probe))])?.into_reference()?;
  let second_null=choose.invoke_virtual(Some(&probe),&[A::Boolean(false),A::Reference(Some(&text)),A::Reference(None)])?.into_reference()?;
  let nullable_present=choose_null.invoke_virtual(Some(&probe),&[A::Boolean(true),A::Reference(Some(&text))])?.into_reference()?;
  let nullable_missing=choose_null.invoke_virtual(Some(&probe),&[A::Boolean(false),A::Reference(Some(&text))])?.into_reference()?;
  println!("conditional-identity={}:{}:{}:{}:{}:{}",vm.same(first_ref.as_ref(),Some(&text))?,vm.same(second_ref.as_ref(),Some(&probe))?,first_null.is_none(),second_null.is_none(),vm.same(nullable_present.as_ref(),Some(&text))?,nullable_missing.is_none());
  let choose_label=method(&vm,class,"chooseLabel","(ZLCallbackBodyProbe;)Ljava/lang/String;")?;
  let conditional_skipped=choose_label.invoke_virtual(Some(&probe),&[A::Boolean(true),A::Reference(None)])?.into_reference()?;
  let conditional_called=choose_label.invoke_virtual(Some(&probe),&[A::Boolean(false),A::Reference(Some(&second))])?.into_reference()?;
  let conditional_null=npe(&vm,choose_label.invoke_virtual(Some(&probe),&[A::Boolean(false),A::Reference(None)]))?;
  let second_label=label.invoke_virtual(Some(&second),&[])?.into_reference()?;
  println!("conditional-lazy={}:{}:{}",vm.same(conditional_skipped.as_ref(),Some(&text))?,vm.same(conditional_called.as_ref(),second_label.as_ref())?,conditional_null);
  let default_type=method(&vm,class,"defaultType","(Ljava/lang/Class;)Ljava/lang/Class;")?;
  let string_class=vm.load_class(&u("java.lang.String"),false)?;let integer_class=vm.load_class(&u("java.lang.Integer"),false)?;
  let default_class=default_type.invoke_static(&[A::Reference(None)])?.into_reference()?;
  let input_class=default_type.invoke_static(&[A::Reference(Some(integer_class.as_reference()))])?.into_reference()?;
  let default_again=default_type.invoke_static(&[A::Reference(None)])?.into_reference()?;
  println!("conditional-class={}:{}:{}",vm.same(default_class.as_ref(),Some(string_class.as_reference()))?,vm.same(input_class.as_ref(),Some(integer_class.as_reference()))?,vm.same(default_class.as_ref(),default_again.as_ref())?);
  let mut conditional_units=Vec::new();
  for name in ["unitChoice","unitArgument"] {let selected=method(&vm,class,name,"(ZC)C")?;for (c,value) in [(true,0xd800u16),(false,0xd800),(true,0xffff),(false,0xffff)]{conditional_units.push(selected.invoke_virtual(Some(&probe),&[A::Boolean(c),A::Char(value)])?.into_char()?.to_string());}}
  let unit_pair=method(&vm,class,"unitPair","(ZCC)C")?;for (c,x,y) in [(true,0xd800u16,0xffffu16),(false,0xd800,0xffff),(true,0xffff,0xd800),(false,0xffff,0xd800)]{conditional_units.push(unit_pair.invoke_virtual(Some(&probe),&[A::Boolean(c),A::Char(x),A::Char(y)])?.into_char()?.to_string());}
  let unit_widen=method(&vm,class,"unitWiden","(ZC)I")?;for (c,value) in [(true,0xd800u16),(false,0xd800),(true,0xffff),(false,0xffff)]{conditional_units.push(unit_widen.invoke_virtual(Some(&probe),&[A::Boolean(c),A::Char(value)])?.into_int()?.to_string());}
  println!("conditional-units={}",conditional_units.join(":"));
  let null_type=method(&vm,class,"nullType","()Ljava/lang/Class;")?;
  println!("conditional-null-argument={}",null_type.invoke_static(&[])?.into_reference()?.is_none());
  let get_items=method(&vm,class,"getItems","()Ljava/util/List;")?;
  let item_count=method(&vm,class,"countItems","()I")?;
  let put_item=method(&vm,class,"putItem","(Ljava/lang/String;)Z")?;
  let empty_items=method(&vm,class,"emptyItems","()Z")?;
  let has_item=method(&vm,class,"hasItem","(Ljava/lang/Object;)Z")?;
  let clear_items=method(&vm,class,"clearItems","()V")?;
  let items=object(get_items.invoke_virtual(Some(&probe),&[])?)?;
  let array_list=vm.load_class(&u("java.util.ArrayList"),false)?;
  let get_item=method(&vm,&array_list,"get","(I)Ljava/lang/Object;")?;
  let empty_before=empty_items.invoke_virtual(Some(&probe),&[])?.into_boolean()?;
  let first_added=put_item.invoke_virtual(Some(&probe),&[A::Reference(Some(&text))])?.into_boolean()?;
  let first_count=item_count.invoke_virtual(Some(&probe),&[])?.into_int()?;
  let contains_label=has_item.invoke_virtual(Some(&probe),&[A::Reference(Some(&text))])?.into_boolean()?;
  let missing_null=has_item.invoke_virtual(Some(&probe),&[A::Reference(None)])?.into_boolean()?;
  let null_added=put_item.invoke_virtual(Some(&probe),&[A::Reference(None)])?.into_boolean()?;
  let null_count=item_count.invoke_virtual(Some(&probe),&[])?.into_int()?;
  let contains_null=has_item.invoke_virtual(Some(&probe),&[A::Reference(None)])?.into_boolean()?;
  let first_identity=vm.same(get_item.invoke_virtual(Some(&items),&[A::Int(0)])?.into_reference()?.as_ref(),Some(&text))?;
  let list_identity=vm.same(get_items.invoke_virtual(Some(&probe),&[])?.into_reference()?.as_ref(),Some(&items))?;
  clear_items.invoke_virtual(Some(&probe),&[])?;
  println!("interface-list={}:{}:{}:{}:{}:{}:{}:{}:{}:{}:{}:{}",empty_before,first_added,first_count,contains_label,missing_null,null_added,null_count,contains_null,first_identity,list_identity,item_count.invoke_virtual(Some(&probe),&[])?.into_int()?,empty_items.invoke_virtual(Some(&probe),&[])?.into_boolean()?);
  rhs_calls.set_static(A::Int(0))?;
  let put_on=method(&vm,class,"putOn","(Ljava/util/List;Ljava/lang/String;)Z")?;
  let interface_null=npe(&vm,put_on.invoke_static(&[A::Reference(None),A::Reference(Some(&text))]))?;
  let calls_after_null=rhs_calls.get_static()?.into_int()?;
  let next_added=put_on.invoke_static(&[A::Reference(Some(&items)),A::Reference(Some(&text))])?.into_boolean()?;
  println!("interface-order={}:{}:{}:{}:{}:{}",interface_null,calls_after_null,next_added,rhs_calls.get_static()?.into_int()?,item_count.invoke_virtual(Some(&probe),&[])?.into_int()?,vm.same(get_item.invoke_virtual(Some(&items),&[A::Int(0)])?.into_reference()?.as_ref(),Some(&text))?);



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
        "created=12:97:207\nalias=true:55296:55406\nmutated=-3:64:159\nshift=-3:2147483646:1:-3:2147483646:1:-3:1:1\nlazy=true:false:true:true:true:true:true:false:2\ncomposed=true:true:false:false:false:x:y:42\nparse=java.lang.NumberFormatException:For input string: \"bad\"\nlabel=callback:true:true\nerror=java.lang.IllegalArgumentException:invalid\nfresh=6:97:true\nfields=10:30:20:true\nhidden=42:43:42:43\nreferences=true:true:true:true\nconstants-null=41:0041d8000042:71:2:0\nconstants-live=29:true:41:5:8\nstatic-init=5:56:5:56\nstatic-child=567\nstores=37:74:1:2:true:3:true:3\ncollision=C\nconditional-identity=true:true:true:true:true:true\nconditional-lazy=true:true:true\nconditional-class=true:true:true\nconditional-units=55296:1:65535:1:55296:1:65535:1:55296:65535:65535:55296:55296:-1:65535:-1\nconditional-null-argument=true\ninterface-list=true:true:1:true:false:true:2:true:true:true:0:true\ninterface-order=true:1:true:2:1:true\n"
    );
    assert_eq!(
        String::from_utf8_lossy(&baseline.stdout).lines().count(),
        26
    );
    let original = Arc::new(
        VerifiedOriginalEnvironment::analyze_jvm(&OwnedOriginalAnalysisRequest {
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
    let mut definition_binaries = [
        "CallbackBodyProbe", "CallbackBodyProbe$ConstantReader", "CallbackFieldBase",
        "CallbackFieldDerived", "CallbackConstantOwner", "CallbackStaticOwner",
        "CallbackStaticChild", plan.bridge_binary_name(),
    ].into_iter().map(str::to_owned).collect::<std::collections::BTreeSet<_>>();
    let mut helper_hashes = BTreeMap::new();
    if let Some(helper) = expected.cast_helpers().class_key() {
        helper.validate_in(&expected).unwrap();
        assert!(definition_binaries.insert(helper.binary_name().to_owned()), "helper must not impersonate an original definition");
        let bytes = expected.class_bytes(helper.binary_name()).expect("authenticated helper bytes");
        helper_hashes.insert(helper.binary_name().to_owned(), format!("{:x}", Sha256::digest(bytes)));
    }
    assert_eq!(expected.classes().keys().cloned().collect::<std::collections::BTreeSet<_>>(), definition_binaries);
    std::fs::write(work.join("HELPER-DEFINITIONS.json"), serde_json::to_vec_pretty(&helper_hashes).unwrap()).unwrap();
    let ids = plan
        .callbacks()
        .iter()
        .map(|site| site.id())
        .collect::<Vec<_>>();
    assert!(!ids.is_empty());
    std::fs::write(work.join("CALLBACK-MANIFEST.json"), serde_json::to_vec_pretty(
        &plan.callbacks().iter().map(|site| serde_json::json!({
            "id": site.id(), "kind": format!("{:?}", site.kind()), "owner": format!("{:?}", site.owner()),
            "declaration": site.declaration().map(|id| format!("{id:?}")), "selected": true,
        })).collect::<Vec<_>>()
    ).unwrap()).unwrap();
    let legacy_original = Arc::new(VerifiedOriginalEnvironment::analyze(&OwnedOriginalAnalysisRequest {
        jdk_home: jdk.clone(), source_files: vec![probe.clone()],
        encoding: OriginalEncoding::Utf8, workspace: work.join("legacy-owned"),
    }).unwrap());
    let legacy_plan = scaffold::plan(Arc::clone(&legacy_original), &[SourceUnit::read(&probe, SourceEncoding::Utf8).unwrap()]).unwrap();
    let legacy_expected = Arc::new(scaffold::compile_headers(&legacy_plan, &JavacRequest {
        jdk_home: jdk.clone(), workspace: work.join("legacy-headers"), classpath: vec![],
    }).unwrap());
    let legacy_ids = legacy_plan.callbacks().iter().map(|site|site.id()).collect::<Vec<_>>();
    let legacy_request = jvm_component::Request {
        source_files: vec![probe.clone()], jdk_home: jdk.clone(),
        workspace: work.join("legacy-compiler"), canonical_owner: "CallbackBodyProbe".into(), methods: vec![],
    };
    match jvm_component::compile_selected_callbacks(&legacy_request, Arc::clone(&legacy_original), Arc::clone(&legacy_expected), &legacy_ids) {
        Err(error) => assert!(error.contains("jvm_result_use_epoch_required"), "{error}"),
        Ok(_) => panic!("same-environment legacy analysis cannot emit executable JVM callbacks"),
    }
    assert!(!legacy_request.workspace.exists(), "missing-epoch rejection must precede body preparation");
    legacy_original.validate_unchanged().unwrap();
    legacy_expected.plan().validate_unchanged().unwrap();
    let other_original = Arc::new(
        VerifiedOriginalEnvironment::analyze_jvm(&OwnedOriginalAnalysisRequest {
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
