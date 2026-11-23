//! Class.isInstance uses original runtime Class metadata, including nullable
//! erased arguments and actual native base views, rather than Rust downcasts.
use crate::facts::FactSet;

#[test]
fn class_instance_metadata_preserves_null_ancestry_arrays_and_unknown_refusal() {
    let mut facts=crate::stdlib::rust_stdlib_signature_facts();facts.java_string_identity_representation=true;
    let translated=crate::translate_source_with_facts(
        r#"import java.io.FileInputStream;
import java.util.Properties;
class ClassInstanceProbe {
 interface StringOpener {FileInputStream apply(String value) throws Exception;}
 interface FileOpener {FileInputStream apply(java.io.File value) throws Exception;}
 static Object pass(Object value){return value;}
 static FileInputStream open(String path) throws Exception{return new FileInputStream(path);}
 static int run() throws Exception {
  if (FileInputStream.class.isInstance(null)) return 1;
  if (!String.class.isInstance("value")) return 2;
  if (!Object.class.isInstance("value")) return 3;
  if (!Object.class.isInstance(7)) return 4;
  if (!Integer.class.isInstance(7)) return 5;
  if (int.class.isInstance(7)) return 6;
  FileInputStream stream = open("/dev/null");
  Object original = pass(stream);
  if (!FileInputStream.class.isInstance(original)) return 7;
  if (!Object.class.isInstance(original)) return 8;
  if (original == null) return 9;
  stream.close();
  Properties values = new Properties();
  Object previous = "original";
  values.put("old", previous);
  Object prior = values.put("old", "replacement");
  if (!Object.class.isInstance(prior)) return 10;
  if (!Object.class.isInstance(prior)) return 11;
  if (prior != previous) return 12;
  try {
   open("/dev//null//java2rust-fis-impossible-child/");
   return 13;
  } catch (java.io.FileNotFoundException expected) {
   if (!expected.getMessage().equals("/dev/null/java2rust-fis-impossible-child (Not a directory)")) return 14;
  }
  FileInputStream normalized = open("/dev//null/");
  if (normalized.read() != -1) return 15;
  normalized.close();
  try {open(null);return 16;}
  catch (NullPointerException expected) {if(expected.getMessage()!=null)return 17;}
  try {new FileInputStream((java.io.File)null);return 18;}
  catch (NullPointerException expected) {if(expected.getMessage()!=null)return 19;}
  StringOpener stringOpener=FileInputStream::new;
  try {stringOpener.apply(null);return 20;}
  catch (NullPointerException expected) {if(expected.getMessage()!=null)return 21;}
  FileOpener fileOpener=FileInputStream::new;
  try {fileOpener.apply(null);return 22;}
  catch (NullPointerException expected) {if(expected.getMessage()!=null)return 23;}
  return 0;
 }
}"#,&facts);
    assert!(!translated.diagnostics.has_errors(),"{:?}",translated.diagnostics);
    let body=r#"
mod class_instance_metadata_probe {
 use super::*;
 trait RustExit { fn rust_exit(self)->i32; }
 impl RustExit for i32 { fn rust_exit(self)->i32 { self } }
 impl<E:std::fmt::Debug> RustExit for Result<i32,E> {
  fn rust_exit(self)->i32 { self.expect("actual translated Class.isInstance fixture") }
 }
 pub fn run(){
  assert_eq!(ClassInstanceProbe::run().rust_exit(),0,"actual translated Java calls");
  let text=JavaString::from_units(vec![65]);
  let string=JavaErasedValue::from_java_string_with_object_equals(text);
  assert!(JavaClass::<()>::literal("java.lang.String").is_instance(Some(&string)));
  assert!(JavaClass::<()>::literal("java.lang.Object").is_instance(Some(string.clone())));
  assert!(JavaClass::<()>::literal("java.lang.CharSequence").is_instance(Some(&string)));
  assert!(!JavaClass::<()>::literal("java.lang.Integer").is_instance(Some(&string)));
  let integer=JavaErasedValue::from_java_boxed_integer_with_object_equals(JavaBoxedInteger::new(7));
  assert!(JavaClass::<()>::literal("java.lang.Integer").is_instance(Some(&integer)));
  assert!(JavaClass::<()>::literal("java.lang.Number").is_instance(Some(&integer)));
  assert!(!JavaClass::<()>::literal("int").is_instance(Some(&integer)));
  assert!(!JavaClass::<()>::literal("java.lang.String").is_instance(None::<Box<dyn std::any::Any>>));
  let erased:Option<Box<dyn std::any::Any>>=Some(Box::new(string.clone()));
  assert!(JavaClass::<()>::literal("java.lang.String").is_instance(erased));
  assert!(string.synchronized_reference().is_none(),"a local header does not invent synchronized storage");
  let synchronized=JavaSyncErasedReference::from_java_string_with_object_equals(JavaString::from_units(vec![65]));
  assert!(JavaClass::<()>::literal("java.lang.String").is_instance(Some(&synchronized)));
  let array:Box<dyn std::any::Any>=Box::new(vec![1i32,2]);
  assert!(JavaClass::<()>::literal("[I").is_instance(Some(&array)));
  assert!(JavaClass::<()>::literal("java.lang.Object").is_instance(Some(&array)));
  assert!(JavaClass::<()>::literal("java.lang.Cloneable").is_instance(Some(&array)));
  assert!(JavaClass::<()>::literal("java.io.Serializable").is_instance(Some(&array)));
  assert!(!JavaClass::<()>::literal("[J").is_instance(Some(&array)));
  assert!(!JavaClass::<()>::literal("[Ljava.lang.Object;").is_instance(Some(&array)));
  let reference_owner=java_register_local_array_class(
   std::rc::Rc::new(std::cell::RefCell::new(vec![JavaString::from_units(vec![66])])),
   "[Ljava.lang.String;");
  let reference_array=JavaErasedValue::from_native_reference(reference_owner);
  assert!(JavaClass::<()>::literal("[Ljava.lang.String;").is_instance(Some(&reference_array)));
  assert!(JavaClass::<()>::literal("[Ljava.lang.Object;").is_instance(Some(&reference_array)));
  let path=JavaString::from_units("/dev/null".encode_utf16().collect());
  let fis=FileInputStream::new(path).unwrap();let base:InputStream=fis.clone().into();
  let base_object:Option<Box<dyn std::any::Any>>=Some(Box::new(base.clone()));
  assert!(JavaClass::<()>::literal("java.io.FileInputStream").is_instance(base_object));
  let owner:Box<dyn std::any::Any>=Box::new(fis.clone());
  for class in ["java.io.FileInputStream","java.io.InputStream","java.io.Closeable","java.lang.AutoCloseable","java.lang.Object"] {
   assert!(JavaClass::<()>::literal(class).is_instance(Some(&owner)),"{class}");
  }
  assert!(!JavaClass::<()>::literal("java.lang.Number").is_instance(Some(&owner)));
  fis.close().unwrap();
  struct Unknown;
  let unknown:Box<dyn std::any::Any>=Box::new(Unknown);
  assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(||
   JavaClass::<()>::literal("java.lang.Object").is_instance(Some(&unknown)))).is_err(),
   "unknown original metadata must not be guessed true/false");
  let metadata=JavaClass::<()>::for_name("java.lang.String");
  assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| metadata.is_instance(Some(&string)))).is_err(),
   "legacy name lookup cannot mint a genuine Class receiver");
  assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(||
   metadata.is_instance(None::<Box<dyn std::any::Any>>))).is_err(),
   "null argument does not grant authority to metadata-only Class");
  let primitive_metadata=JavaClass::<()>::for_name("int");
  assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(||
   primitive_metadata.is_instance(Some(&integer)))).is_err(),
   "primitive metadata also needs original Class birth before returning false");
 }
}
fn main(){class_instance_metadata_probe::run();}
"#;
    let source=format!("{}\n{body}",translated.rust);
    let root=std::env::temp_dir().join(format!("class_is_instance_{}_{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir(&root).unwrap();let path=root.join("probe.rs");let binary=root.join("probe");std::fs::write(&path,source).unwrap();
    let mut libraries=Vec::new();
    for bundle in translated.runtime_bundles() {
        let export=root.join(format!("runtime-bundle-{}",bundle.name()));bundle.write_to(&export).unwrap();
        let name=bundle.cargo_package_name().replace('-',"_");let library=root.join(format!("lib{name}.rlib"));
        let compiled=std::process::Command::new("rustc").args(["--edition=2024","--crate-type=rlib","--crate-name"]).arg(&name)
            .args(["-C","debuginfo=0","-C","debug-assertions=on","-C","overflow-checks=on"])
            .arg(bundle.cargo_path_at(&export).join("src/lib.rs")).arg("-o").arg(&library).output().unwrap();
        assert!(compiled.status.success(),"{}; retained {}",String::from_utf8_lossy(&compiled.stderr),root.display());libraries.push((name,library));
    }
    let mut command=std::process::Command::new("rustc");
    command.args(["--edition=2024","--crate-name","class_instance_metadata_probe","-C","debuginfo=0","-C","debug-assertions=on","-C","overflow-checks=on"])
        .arg(&path).arg("-o").arg(&binary);
    for(name,library)in libraries {command.arg("--extern").arg(format!("{name}={}",library.display()));}
    let compiled=command.output().unwrap();assert!(compiled.status.success(),"{}; retained {}",String::from_utf8_lossy(&compiled.stderr),root.display());
    let run=std::process::Command::new(&binary).env("RUST_MIN_STACK","8388608").output().unwrap();
    assert!(run.status.success(),"{}; retained {}",String::from_utf8_lossy(&run.stderr),root.display());
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn source_and_mapped_class_owners_do_not_gain_builtin_receiver_authority() {
    let facts=crate::stdlib::rust_stdlib_signature_facts();
    let mut env=crate::types::TypeEnv::default();env.insert_type_param_declaration("Class",None);
    assert!(crate::native_class_header::selected_in_env(&crate::parser::parse_type("Class"),&env,&facts).is_none());
    let parsed=crate::parser::parse_java_source("class Class {boolean isInstance(Object value){return true;}}");
    let mut source=facts.clone();source.extend_from(crate::resolve::declaration_facts_from_program(&parsed.program));
    assert!(crate::native_class_header::selected_in_env(&crate::parser::parse_type("Class"),&crate::types::TypeEnv::default(),&source).is_none());
    let mut mapped=facts;
    mapped.external_crate_type_mapping_facts.push(crate::facts::ExternalCrateTypeMappingFact {
        type_name:"java.lang.Class".into(),rust_type_name:"JavaClass".into(),reference_identity_method:None,
        provenance:crate::facts::FactProvenance::UserOverride,
    });
    assert!(crate::native_class_header::selected_in_env(&crate::parser::parse_type("java.lang.Class"),&crate::types::TypeEnv::default(),&mapped).is_none());
}
