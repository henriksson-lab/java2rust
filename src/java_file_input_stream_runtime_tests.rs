use super::*;

#[test]
fn descriptor_file_input_stream_preserves_live_bytes_owner_and_base_aliases() {
    let mut facts=crate::stdlib::rust_stdlib_signature_facts();
    facts.java_string_identity_representation=true;
    let translated=crate::translate_source_with_facts(
        "import java.io.FileInputStream; class FisRuntimeAnchor { static FileInputStream open(String path) throws Exception { return new FileInputStream(path); } }", &facts);
    assert!(!translated.diagnostics.has_errors(),"{:?}",translated.diagnostics);
    let body=r#"
mod descriptor_fis_probe {
 use super::*;
 use std::io::Write;
 fn text(value:&str)->JavaString{JavaString::from_units(value.encode_utf16().collect())}
 fn open(path:&std::path::Path)->FileInputStream{FileInputStream::new(text(path.to_str().unwrap())).unwrap()}
 fn error(result:Result<FileInputStream,JavaException>,class:&str,message:Option<&str>){
  let error=result.unwrap_err();assert_eq!(error.class_name(),class);
  assert_eq!(error.get_message().map(|text|text.units().to_vec()),
   message.map(|text|text.encode_utf16().collect::<Vec<_>>()));
 }
 pub fn run(root:&std::path::Path){
  let path=root.join("live");std::fs::write(&path,b"ABC").unwrap();
  let fis=open(&path);let original=fis.java_original_reference();let id=fis.java_reference_identity();
  let base:InputStream=fis.clone().into();let recovered=base.java_file_input_stream_original().unwrap();
  assert_eq!(original.java_reference_identity(),id);assert_eq!(recovered.java_reference_identity(),id);
  assert!(fis.java_object_equals(Some(&recovered)));assert!(!fis.java_object_equals(None));
  assert_eq!(fis.java_object_hash_code(),recovered.java_object_hash_code());
  assert_eq!(fis.java_original_class_name(),"java.io.FileInputStream");
  assert_eq!(fis.java_original_class_parents(),&["java.lang.Object","java.io.InputStream","java.io.Closeable","java.lang.AutoCloseable"]);
  let expected=format!("java.io.FileInputStream@{:x}",fis.java_object_hash_code()as u32);
  assert_eq!(fis.java_object_to_string_utf16(),expected.encode_utf16().collect::<Vec<_>>());
  assert_eq!(fis.read_0().unwrap(),65);assert_eq!(base.read_0().unwrap(),66);assert_eq!(recovered.read_0().unwrap(),67);
  assert_eq!(fis.read_0().unwrap(),-1);base.close().unwrap();base.close().unwrap();
  assert_eq!(original.read_0().unwrap_err().class_name(),"IOException");
  assert_eq!(recovered.read_0().unwrap_err().class_name(),"IOException");
  let distinct=open(&path);assert_ne!(distinct.java_reference_identity(),id);assert!(!fis.java_object_equals(Some(&distinct)));distinct.close().unwrap();
  assert!(InputStream::from_bytes(vec![65]).java_file_input_stream_original().is_none());
  assert!(InputStream::empty().java_file_input_stream_original().is_none());
  struct Other;
  impl JavaInputStreamDispatch for Other { fn identity(&self)->*const(){self as *const Self as *const ()} }
  assert!(InputStream::from_source(Other).java_file_input_stream_original().is_none());
  let genuine=open(&path);let genuine_base:InputStream=genuine.clone().into();
  let wrapped:InputStream=BufferedInputStream::new(genuine.clone(),8).into();
  assert!(wrapped.java_file_input_stream_original().is_none(),"an IO delegate is not the wrapper's original Java object");
  assert!(genuine_base.java_file_input_stream_original().is_some(),"revocation is per view, never the shared descriptor");
  let copied=Some(wrapped.clone()).unwrap();assert!(copied.java_file_input_stream_original().is_none());
  let nested:InputStream=BufferedInputStream::new(copied,8).into();
  assert!(nested.java_file_input_stream_original().is_none());
  assert_eq!(wrapped.read_0().unwrap(),65);wrapped.close().unwrap();
  assert_eq!(genuine.read_0().unwrap_err().class_name(),"IOException");
  assert!(genuine_base.java_file_input_stream_original().is_some(),"close does not erase the genuine original Class");


  std::fs::write(&path,b"A").unwrap();let append=open(&path);assert_eq!(append.read_0().unwrap(),65);
  std::fs::OpenOptions::new().append(true).open(&path).unwrap().write_all(b"B").unwrap();
  assert_eq!(append.read_0().unwrap(),66);append.close().unwrap();
  std::fs::write(&path,b"ABC").unwrap();let overwrite=open(&path);assert_eq!(overwrite.read_0().unwrap(),65);
  std::fs::write(&path,b"XYZ").unwrap();assert_eq!(overwrite.read_0().unwrap(),89);overwrite.close().unwrap();
  std::fs::write(&path,b"ABC").unwrap();let truncate=open(&path);assert_eq!(truncate.read_0().unwrap(),65);
  std::fs::OpenOptions::new().write(true).truncate(true).open(&path).unwrap();
  assert_eq!(truncate.read_0().unwrap(),-1);truncate.close().unwrap();
  std::fs::write(&path,b"ABC").unwrap();let replaced=open(&path);assert_eq!(replaced.read_0().unwrap(),65);
  let replacement=root.join("replacement");std::fs::write(&replacement,b"XYZ").unwrap();std::fs::rename(&replacement,&path).unwrap();
  assert_eq!(replaced.read_0().unwrap(),66);assert_eq!(open(&path).read_0().unwrap(),88);replaced.close().unwrap();

  std::fs::write(&path,[65u8,255,66]).unwrap();let ranged=open(&path);let mut buffer=[7i8;5];
  for (offset,length) in [(-1,1),(0,-1),(6,0),(4,2)] {
   assert_eq!(ranged.read_3(&mut buffer,offset,length).unwrap_err().class_name(),"IndexOutOfBoundsException");
  }
  assert_eq!(ranged.read_3(&mut buffer,5,0).unwrap(),0);assert_eq!(ranged.read_0().unwrap(),65);
  assert_eq!(ranged.read_3(&mut buffer,1,3).unwrap(),2);assert_eq!(buffer,[7,-1,66,7,7]);
  assert_eq!(ranged.read(&mut buffer).unwrap(),-1);assert_eq!(ranged.read_3(&mut buffer,5,0).unwrap(),0);
  ranged.close().unwrap();assert_eq!(ranged.read_3(&mut buffer,0,0).unwrap(),0);
  assert_eq!(ranged.read_3(&mut buffer,0,1).unwrap_err().class_name(),"IOException");
  assert_eq!(ranged.read_3(&mut buffer,-1,0).unwrap_err().class_name(),"IndexOutOfBoundsException");

  let file=File::new_1(text(path.to_str().unwrap()));let from_file=FileInputStream::new(file).unwrap();
  assert_eq!(from_file.read_0().unwrap(),65);from_file.close().unwrap();
  error(FileInputStream::new(None::<JavaString>),"NullPointerException",None);
  error(FileInputStream::new(None::<File>),"NullPointerException",None);
  let missing=format!("{}//missing//child/",root.display());
  let normalized_missing=format!("{}/missing/child (No such file or directory)",root.display());
  let directory_message=format!("{} (Is a directory)",root.display());
  for from_file in [false,true] {
   let construct=|value:JavaString|if from_file{FileInputStream::new(File::new_1(value))}else{FileInputStream::new(value)};
   error(construct(text(&missing)),"FileNotFoundException",Some(&normalized_missing));
   error(construct(text(root.to_str().unwrap())),"FileNotFoundException",Some(&directory_message));
   error(construct(text("")),"FileNotFoundException",Some(" (No such file or directory)"));
   error(construct(JavaString::from_units(vec![97,0,98])),"FileNotFoundException",Some("Invalid file path"));
   #[cfg(target_os="linux")]
   {
    let normalized=construct(text("/dev//null/")).unwrap();assert_eq!(normalized.read_0().unwrap(),-1);normalized.close().unwrap();
    error(construct(text("/dev//null/child/")),"FileNotFoundException",Some("/dev/null/child (Not a directory)"));
   }
  }
  #[cfg(target_os="linux")]
  error(Err(java_file_input_stream_open_exception("denied",std::io::Error::from_raw_os_error(13))),
   "FileNotFoundException",Some("denied (Permission denied)"));
  error(Err(java_file_input_stream_open_exception("custom",std::io::Error::other("host detail"))),
   "FileNotFoundException",Some("custom (host detail)"));
 }
}
fn main(){let root=std::env::current_dir().unwrap();descriptor_fis_probe::run(&root);}
"#;
    let source=format!("{}\n{body}",translated.rust);
    let root=std::env::temp_dir().join(format!("descriptor_fis_runtime_{}_{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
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
    command.args(["--edition=2024","--crate-name","descriptor_fis_runtime_probe","-C","debuginfo=0","-C","debug-assertions=on","-C","overflow-checks=on"])
        .arg(&path).arg("-o").arg(&binary);
    for(name,library)in libraries {command.arg("--extern").arg(format!("{name}={}",library.display()));}
    let compiled=command.output().unwrap();assert!(compiled.status.success(),"{}; retained {}",String::from_utf8_lossy(&compiled.stderr),root.display());
    let run=std::process::Command::new(&binary).current_dir(&root).env("RUST_MIN_STACK","8388608").output().unwrap();
    assert!(run.status.success(),"{}; retained {}",String::from_utf8_lossy(&run.stderr),root.display());
    std::fs::remove_dir_all(root).unwrap();
}
