#[test]
fn qualified_native_parse_exception_catalogue_does_not_claim_source_short_name(){
    assert_eq!(crate::stdlib::jdk_exception_binary_name("java.text.ParseException"),Some("java.text.ParseException"));
    assert_eq!(crate::stdlib::jdk_exception_binary_name("ParseException"),None);
    assert!(crate::stdlib::is_known_throwable_carrier_type("java.text.ParseException"));
}

#[test]
fn native_text_parse_exception_retains_offset_message_identity_and_source_cause_namespace(){
    for managed in [false,true] {
        let output=managed.then(||{
            let mut facts=crate::stdlib::rust_stdlib_signature_facts();facts.java_string_identity_representation=true;
            let output=crate::translate_source_with_facts(r#"package org.apache.commons.cli;
class ParseException extends Exception {
 ParseException(Throwable cause){super(cause);}
 int getErrorOffset(){return 73;}
}
class NativeParseSubclass extends java.text.ParseException {
 static int births;
 NativeParseSubclass(String message,int offset){super(message,offset);births++;}
}
class ParseErrorAnchor {
 static int trace;
 static Throwable wrap(Throwable cause){return new ParseException(cause);}
 static java.text.ParseException nativeError(String message){return new java.text.ParseException(message,-3);}
 static int nativeOffset(String message){return nativeError(message).getErrorOffset();}
 static java.text.ParseException nativeAbsent(){return nativeError(null);}
 static int nativeOffsetAbsent(){return nativeOffset(null);}
 static int sourceOffset(){return new ParseException(null).getErrorOffset();}
 static int inheritedOffset(){
  NativeParseSubclass.births=0;
  int value=new NativeParseSubclass("native",19).getErrorOffset();
  return NativeParseSubclass.births==1?value:-99;
 }
 static String message(boolean fail) throws Exception {
  trace=trace*10+1;if(fail)throw new Exception("message");return "input";
 }
 static int offset(){trace=trace*10+2;return 23;}
 static int ordered() throws Exception {
  trace=0;java.text.ParseException error=new java.text.ParseException(message(false),offset());
  if(trace!=12)return 1;return error.getErrorOffset()==23?0:2;
 }
 static int throwingMessage(){
  trace=0;try {new java.text.ParseException(message(true),offset());return 3;}
  catch(Exception expected){return trace==1?0:4;}
 }
}
"#,&facts);
            assert!(!output.diagnostics.has_errors(),"{:?}",output.diagnostics);
            let owner=output.rust.split_once("impl ParseErrorAnchor {").expect("actual SOURCE owner").1;
            let constructor=owner.split_once("pub fn native_error").unwrap().1.split("\n    pub fn ").next().unwrap();
            assert!(constructor.contains("JavaException::from_text_parse_exception("),"{constructor}");
            let getter=owner.split_once("pub fn native_offset(").unwrap().1.split("\n    pub fn ").next().unwrap();
            assert!(getter.contains("get_error_offset("),"{getter}");
            output
        });
        let runtime=if let Some(output)=&output {
            assert!(output.rust.contains("pub type JavaExceptionText = JavaString;"));
            output.rust.clone()
        } else {
            let items=[crate::stdlib::java_utf16_string_support_item(),crate::stdlib::java_append_value_trait_support_item(),
                crate::stdlib::java_floating_point_display_support_item(),
                crate::exception_lowering::java_exception_support_item_with_facts(&crate::facts::FactSet::default())];
            let mut runtime=items.into_iter().map(|item|match item {crate::rust_ir::RustItem::Raw(text)=>text,_=>panic!("actual runtime fragment")})
                .collect::<Vec<_>>().join("\n");
            assert!(runtime.contains("pub type JavaExceptionText = String;"));
            runtime.push_str(r#"
// Only the unused Throwable.get_class signature needs this token stub.
struct JavaClass<T>(std::marker::PhantomData<T>);
impl<T> JavaClass<T>{fn for_name<S:Into<String>>(_:S)->Self{Self(std::marker::PhantomData)}}
"#);runtime
        };
        let adapter=if managed {r#"
trait CompleteSourceWrap {fn complete(self)->JavaException;}
impl CompleteSourceWrap for JavaException {fn complete(self)->JavaException{self}}
impl CompleteSourceWrap for Result<JavaException,JavaException> {fn complete(self)->JavaException{self.unwrap()}}
impl CompleteSourceWrap for Option<JavaException> {fn complete(self)->JavaException{self.unwrap()}}
impl CompleteSourceWrap for Result<Option<JavaException>,JavaException> {fn complete(self)->JavaException{self.unwrap().unwrap()}}
fn source_wrap(error:JavaException)->Option<JavaException>{Some(ParseErrorAnchor::wrap(error).complete())}
fn same_message(left:&JavaExceptionText,right:&JavaExceptionText){assert!(left.java_identity_eq(right));}
trait CompleteNativeOffset {fn offset(self)->i32;}
impl CompleteNativeOffset for i32 {fn offset(self)->i32{self}}
impl CompleteNativeOffset for Result<i32,JavaException> {fn offset(self)->i32{self.unwrap()}}
fn check_java_constructor(message:JavaExceptionText){
 let native=ParseErrorAnchor::native_error(Some(message.clone())).complete();
 assert_eq!(native.get_error_offset(),-3);assert!(native.is_instance(&["java.text.ParseException"]));
 same_message(&message,&native.get_message().unwrap());
 assert_eq!(ParseErrorAnchor::native_offset(None).offset(),-3);
 assert!(ParseErrorAnchor::native_absent().complete().get_message().is_none());
 assert_eq!(ParseErrorAnchor::source_offset().offset(),73,"SOURCE method keeps its own dispatch");
 assert_eq!(ParseErrorAnchor::inherited_offset().offset(),19,"native subclass inherits stored offset");
 assert_eq!(ParseErrorAnchor::ordered().offset(),0,"constructor arguments run once left to right");
 assert_eq!(ParseErrorAnchor::throwing_message().offset(),0,"throwing first argument skips second");
}
"#} else {r#"
fn source_wrap(_:JavaException)->Option<JavaException>{None}
fn same_message(_: &JavaExceptionText,_:&JavaExceptionText){}
fn check_java_constructor(_:JavaExceptionText){}
"#};
        let body=r#"
mod text_parse_exception_probe {
 use super::*;
 fn units(text:JavaExceptionText)->Vec<u16>{text.java_text_view().units().to_vec()}
 pub fn run(managed:bool){
  let message=java_exception_text_from_utf16(JavaUtf16::from_scalar("bad input"));
  check_java_constructor(message.clone());
  let native=JavaException::from_text_parse_exception(Some(message.clone()),-3);
  assert_eq!(native.class_name(),"java.text.ParseException");assert_eq!(native.get_error_offset(),-3);
  assert_eq!(units(native.get_message().unwrap()),"bad input".encode_utf16().collect::<Vec<_>>());
  same_message(&message,&native.get_message().unwrap());
  assert!(native.is_instance(&["java.text.ParseException"]));assert!(native.is_instance(&["java.lang.Exception"]));
  assert!(native.is_instance(&["java.lang.Throwable"]));assert!(!native.is_instance(&["java.lang.RuntimeException"]));
  assert!(!native.is_instance(&["ParseException","org.apache.commons.cli.ParseException"]));
  let alias=native.clone();assert_eq!(alias.reference_identity(),native.reference_identity());
  alias.add_suppressed(JavaException::new("IOException","suppressed"));assert_eq!(native.get_suppressed().len(),1);
  assert_eq!(alias.get_error_offset(),-3);same_message(&alias.get_message().unwrap(),&native.get_message().unwrap());
  let absent=JavaException::from_text_parse_exception(None,i32::MIN);assert!(absent.get_message().is_none());
  assert_eq!(absent.get_error_offset(),i32::MIN);
  for forged in [JavaException::new("java.text.ParseException","text"),
   JavaException::new("Exception","text").with_runtime_class("java.text.ParseException")] {
   assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(||forged.get_error_offset())).is_err());
  }
  if let Some(wrapped)=source_wrap(native.clone()) {
   assert!(managed);assert_eq!(java_exception_runtime_name("ParseException"),"org.apache.commons.cli.ParseException");
   assert!(wrapped.is_instance(&["ParseException","org.apache.commons.cli.ParseException"]));
   assert!(!wrapped.is_instance(&["java.text.ParseException"]));
   let cause=wrapped.get_cause().unwrap();assert_eq!(cause.reference_identity(),native.reference_identity());
   assert_eq!(cause.get_error_offset(),-3);assert_eq!(units(cause.get_message().unwrap()),units(native.get_message().unwrap()));
   let text=units(wrapped.get_message().unwrap());
   assert!(text.starts_with(&"java.text.ParseException: bad input".encode_utf16().collect::<Vec<_>>()));
   assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(||wrapped.get_error_offset())).is_err());
  }
  if managed {
   let input=JavaUtf16::from_units(vec![65,0xd800,0xdc01,0xdc00]);
   let failure=JavaException::from_text_parse_failure(&input,4);
   let mut expected="Unparseable date: \"".encode_utf16().collect::<Vec<_>>();expected.extend(input.units());expected.push(34);
   assert_eq!(units(failure.get_message().unwrap()),expected);assert_eq!(failure.get_error_offset(),4);
   let raw=JavaException::from_text_parse_exception(Some(java_exception_text_from_utf16(JavaUtf16::from_units(vec![120,0xd800,121]))),-1);
   assert_eq!(units(raw.get_message().unwrap()),vec![120,0xd800,121]);
  } else {
   let failure=JavaException::from_text_parse_failure(&JavaUtf16::from_scalar("bad"),2);
   assert_eq!(units(failure.get_message().unwrap()),"Unparseable date: \"bad\"".encode_utf16().collect::<Vec<_>>());
   assert!(std::panic::catch_unwind(||JavaException::from_text_parse_failure(&JavaUtf16::from_units(vec![0xd800]),0)).is_err());
  }
 }
}
"#;
        let source=format!("{runtime}\n{adapter}\n{body}\nfn main(){{text_parse_exception_probe::run({managed});}}");
        let root=std::env::temp_dir().join(format!("text_parse_exception_{}_{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir(&root).unwrap();let path=root.join("probe.rs");let binary=root.join("probe");std::fs::write(&path,source).unwrap();
        let mut libraries=Vec::new();
        for bundle in output.iter().flat_map(|output|output.runtime_bundles()){
            let export=root.join(format!("runtime-bundle-{}",bundle.name()));bundle.write_to(&export).unwrap();
            let name=bundle.cargo_package_name().replace('-',"_");let library=root.join(format!("lib{name}.rlib"));
            let compiled=std::process::Command::new("rustc").args(["--edition=2024","--crate-type=rlib","--crate-name"]).arg(&name)
                .args(["-C","debuginfo=0","-C","debug-assertions=on","-C","overflow-checks=on"])
                .arg(bundle.cargo_path_at(&export).join("src/lib.rs")).arg("-o").arg(&library).output().unwrap();
            assert!(compiled.status.success(),"{}; retained {}",String::from_utf8_lossy(&compiled.stderr),root.display());libraries.push((name,library));
        }
        let mut command=std::process::Command::new("rustc");command.args(["--edition=2024","--crate-name","text_parse_exception_probe","-C","debuginfo=0","-C","debug-assertions=on","-C","overflow-checks=on"])
            .arg(&path).arg("-o").arg(&binary);
        for(name,library)in libraries{command.arg("--extern").arg(format!("{name}={}",library.display()));}
        let compiled=command.output().unwrap();assert!(compiled.status.success(),"{}; retained {}",String::from_utf8_lossy(&compiled.stderr),root.display());
        let run=std::process::Command::new(&binary).env("RUST_MIN_STACK","8388608").output().unwrap();
        assert!(run.status.success(),"{}; retained {}",String::from_utf8_lossy(&run.stderr),root.display());std::fs::remove_dir_all(root).unwrap();
    }
}
