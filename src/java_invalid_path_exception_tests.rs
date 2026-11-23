#[test]
fn invalid_path_exception_retains_structured_lossless_payload_and_throwable_identity() {
    for managed in [false,true] {
        let output=managed.then(||{
            let mut facts=crate::stdlib::rust_stdlib_signature_facts();
            facts.java_string_identity_representation=true;
            let output=crate::translate_source_with_facts(
                "class InvalidPathAnchor {static void fail() throws Exception {throw new Exception();}}",&facts);
            assert!(!output.diagnostics.has_errors(),"{:?}",output.diagnostics);
            output
        });
        let runtime=if let Some(output)=&output {
            assert!(output.rust.contains("pub type JavaExceptionText = JavaString;"),"actual managed exception producer");
            output.rust.clone()
        } else {
            // Build the actual scalar producer directly: translation may
            // independently select managed String storage for its program.
            let items=[crate::stdlib::java_utf16_string_support_item(),
                crate::stdlib::java_append_value_trait_support_item(),
                crate::stdlib::java_floating_point_display_support_item(),
                crate::exception_lowering::java_exception_support_item_with_facts(&crate::facts::FactSet::default())];
            let mut runtime=items.into_iter().map(|item|match item {
                crate::rust_ir::RustItem::Raw(text)=>text,_=>panic!("actual runtime fragment"),
            }).collect::<Vec<_>>().join("\n");
            assert!(runtime.contains("pub type JavaExceptionText = String;"),"actual scalar exception producer");
            // Reflection is outside this payload test. This only satisfies
            // the unused Throwable.get_class signature, as in iterator hosts.
            runtime.push_str(r#"
struct JavaClass<T>(std::marker::PhantomData<T>);
impl<T> JavaClass<T> {
 fn for_name<S:Into<String>>(_:S)->Self {Self(std::marker::PhantomData)}
}
"#);
            runtime
        };
        let body=r#"
mod invalid_path_payload_probe {
 use super::*;
 fn units(text:JavaExceptionText)->Vec<u16>{text.java_text_view().units().to_vec()}
 pub fn run(managed:bool){
  let error=JavaException::from_invalid_path_units("a\0b".encode_utf16().collect(),"Nul character not allowed",1);
  assert_eq!(error.class_name(),"InvalidPathException");
  for target in ["java.nio.file.InvalidPathException","IllegalArgumentException","RuntimeException","Exception"] {
   assert!(error.is_instance(&[target]),"native path exception ancestry: {target}");
  }
  assert!(!error.is_instance(&["java.io.IOException"]));
  assert_eq!(units(error.get_input()),vec![97,0,98]);
  assert_eq!(units(error.get_reason()),"Nul character not allowed".encode_utf16().collect::<Vec<_>>());
  assert_eq!(error.get_index(),1);
  assert_eq!(units(error.get_message().unwrap()),"Nul character not allowed at index 1: a\0b".encode_utf16().collect::<Vec<_>>());
  assert_eq!(units(error.to_string()),"java.nio.file.InvalidPathException: Nul character not allowed at index 1: a\0b".encode_utf16().collect::<Vec<_>>());
  let mismatch=JavaException::from_constructor("ProviderMismatchException",None,None);
  assert!(mismatch.is_instance(&["java.nio.file.ProviderMismatchException"]));
  assert!(mismatch.is_instance(&["java.lang.IllegalArgumentException"]));
  let copied=error.clone();assert_eq!(copied.reference_identity(),error.reference_identity());
  copied.add_suppressed(JavaException::new("IOException","suppressed"));
  assert_eq!(error.get_suppressed().len(),1);
  assert_eq!(units(copied.get_input()),vec![97,0,98]);
  let no_index=JavaException::from_invalid_path_units(vec![],"bad",-1);
  assert_eq!(no_index.get_index(),-1);assert_eq!(units(no_index.get_message().unwrap()),"bad: ".encode_utf16().collect::<Vec<_>>());
  for forged in [JavaException::new("InvalidPathException","text"),
   JavaException::new("IOException","text").with_runtime_class("InvalidPathException"),
   JavaException::with_cause("InvalidPathException","text",error.clone())] {
   assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(||forged.get_input())).is_err());
   assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(||forged.get_reason())).is_err());
   assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(||forged.get_index())).is_err());
  }
  let invalid=std::panic::catch_unwind(||JavaException::from_invalid_path_units(vec![],"bad",-2)).unwrap_err();
  assert_eq!(invalid.downcast_ref::<JavaException>().unwrap().class_name(),"IllegalArgumentException");
  if managed {
   let raw=JavaException::from_invalid_path(java_exception_text_from_utf16(JavaUtf16::from_units(vec![120,0xdc00])),
    java_exception_text_from_utf16(JavaUtf16::from_units(vec![82,0xd800])),2);
   assert_eq!(units(raw.get_input()),vec![120,0xdc00]);assert_eq!(units(raw.get_reason()),vec![82,0xd800]);
   let mut expected=vec![82,0xd800];expected.extend(" at index 2: ".encode_utf16());expected.extend([120,0xdc00]);
   assert_eq!(units(raw.get_message().unwrap()),expected);
  } else {
   assert!(std::panic::catch_unwind(||JavaException::from_invalid_path_units(vec![0xd800],"bad",0)).is_err(),
    "scalar backend rejects malformed UTF16 instead of replacing it");
  }
 }
}
"#;
        let source=format!("{runtime}\n{body}\nfn main(){{invalid_path_payload_probe::run({managed});}}");
        let root=std::env::temp_dir().join(format!("invalid_path_payload_{}_{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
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
        let mut command=std::process::Command::new("rustc");command.args(["--edition=2024","--crate-name","invalid_path_payload_probe","-C","debuginfo=0","-C","debug-assertions=on","-C","overflow-checks=on"])
            .arg(&path).arg("-o").arg(&binary);
        for(name,library)in libraries{command.arg("--extern").arg(format!("{name}={}",library.display()));}
        let compiled=command.output().unwrap();assert!(compiled.status.success(),"{}; retained {}",String::from_utf8_lossy(&compiled.stderr),root.display());
        let run=std::process::Command::new(&binary).env("RUST_MIN_STACK","8388608").output().unwrap();
        assert!(run.status.success(),"{}; retained {}",String::from_utf8_lossy(&run.stderr),root.display());
        std::fs::remove_dir_all(root).unwrap();
    }
}
