use super::*;

#[test]
fn file_runtime_preserves_java_text_owner_and_fresh_native_allocations() {
    let body=r#"
mod file_runtime_probe {
use super::*;
fn text(value:&str)->JavaString {JavaString::from_units(value.encode_utf16().collect())}
fn same(left:&JavaString,right:&JavaString)->bool {left.java_identity_eq(right)}
fn send_sync<T:Send+Sync>(){}
pub fn run(){
 send_sync::<File>();
 let path=text("a/./b");
 let file=File::from_java_string_result(Some(path.clone())).unwrap();
 assert!(same(&file.get_path(),&path));
 assert!(same(&file.to_string(),&path));
 assert!(same(&file.java_object_to_string(),&path));
 assert_eq!(file.java_object_to_string_utf16(),path.units());
 let original_identity=file.java_reference_identity();
 // The File allocation owns one successful Path cache, including races.
 let cached=file.to_path_result().unwrap();
 assert!(cached.same_reference(&file.to_path_result().unwrap()));
 assert!(cached.same_reference(&file.clone().to_path_result().unwrap()));
 let concurrent=file.clone();
 let from_thread=std::thread::spawn(move || concurrent.to_path_result().unwrap()).join().unwrap();
 assert!(cached.same_reference(&from_thread));
 let racing_file=File::new_1(text("race/cache"));
 let barrier=std::sync::Arc::new(std::sync::Barrier::new(8));
 let handles=(0..8).map(|_| {
  let file=racing_file.clone();let barrier=barrier.clone();
  std::thread::spawn(move || {barrier.wait();file.to_path_result().unwrap()})
 }).collect::<Vec<_>>();
 let results=handles.into_iter().map(|thread|thread.join().unwrap()).collect::<Vec<_>>();
 assert!(results.iter().all(|path|path.same_reference(&results[0])));
 assert!(!cached.same_reference(&File::new_1(path.clone()).to_path_result().unwrap()));
 assert!(same(&cached.to_string(),&cached.to_string()));
 assert!(!same(&cached.to_string(),&path));
 assert!(same(&cached.to_file().get_path(),&cached.to_string()));
 send_sync::<Path>();send_sync::<JavaNioFileSystem>();
 let absolute_path=Path::from_java_string_result(Some(text("/a/../.."))).unwrap();
 let global_root=absolute_path.get_root().unwrap();
 assert!(global_root.same_reference(&absolute_path.normalize()));
 assert!(same(&global_root.to_string(),&absolute_path.normalize().to_string()));
 assert!(global_root.same_reference(&Path::from_java_string_result(Some(text("/other"))).unwrap().get_root().unwrap()));
 assert!(!global_root.same_reference(&Path::from_java_string_result(Some(text("/"))).unwrap()));
 assert!(global_root.get_file_name().is_none());
 assert!(global_root.same_reference(&global_root.to_absolute_path()));
 assert!(cached.get_file_system().same_reference(&global_root.get_file_system()));
 let joined=Path::from_java_strings_result(Some(text("a")),Some(vec![Some(text("/b"))])).unwrap();
 assert_eq!(joined.native_text(),"a/b");
 assert_eq!(joined.resolve_sibling_string_result(Some(text("c"))).unwrap().native_text(),"a/c");
 assert_eq!(joined.get_file_name().unwrap().native_text(),"b");
 let null_tail=Path::from_java_strings_result(Some(JavaString::from_units(vec![0])),None).unwrap_err();
 assert_eq!(null_tail.class_name(),"NullPointerException");
 assert_eq!(null_tail.get_message().unwrap().units(),text("Cannot read the array length because \"more\" is null").units());
 let null_first=Path::from_java_strings_result(None,None).unwrap_err();assert!(null_first.get_message().is_none());
 let null_segment=Path::from_java_strings_result(Some(JavaString::from_units(vec![0])),Some(vec![None])).unwrap_err();
 assert_eq!(null_segment.get_message().unwrap().units(),text("Cannot invoke \"String.isEmpty()\" because \"segment\" is null").units());
 let invalid=Path::from_java_string_result(Some(JavaString::from_units(vec![47,47,120,0,47]))).unwrap_err();
 assert_eq!(invalid.get_input().units(),&[47,47,120,0,47]);assert_eq!(invalid.get_index(),-1);
 assert_eq!(invalid.get_reason().units(),text("Nul character not allowed").units());
 let nul_input=JavaString::from_units(vec![120,0,121]);
 let nul_reason=JavaString::intern_literal("Nul character not allowed");
 let encoding_reason=JavaString::intern_literal("Malformed input or input contains unmappable characters");
 let nul_no_more=Path::from_java_strings_result(Some(nul_input.clone()),Some(vec![])).unwrap_err();
 assert!(same(&nul_no_more.get_input(),&nul_input),"zero tail preserves original InvalidPathException input header");
 assert!(same(&nul_no_more.get_reason(),&nul_reason),"native NUL reason is the interned literal");
 let nul_empty_segment=Path::from_java_strings_result(Some(nul_input.clone()),Some(vec![Some(text(""))])).unwrap_err();
 assert_eq!(nul_empty_segment.get_input().units(),nul_input.units());
 assert!(!same(&nul_empty_segment.get_input(),&nul_input),"a present empty segment still creates a new joined input");
 assert!(same(&nul_empty_segment.get_reason(),&nul_reason));
 let malformed_input=JavaString::from_units(vec![120,0xd800,121]);
 let malformed_unchanged=Path::from_java_string_result(Some(malformed_input.clone())).unwrap_err();
 assert!(same(&malformed_unchanged.get_input(),&malformed_input));
 assert!(same(&malformed_unchanged.get_reason(),&encoding_reason));
 let normalized_malformed_input=JavaString::from_units(vec![47,47,0xd800,47]);
 let normalized_malformed=Path::from_java_string_result(Some(normalized_malformed_input.clone())).unwrap_err();
 assert_eq!(normalized_malformed.get_input().units(),&[47,0xd800]);
 assert!(!same(&normalized_malformed.get_input(),&normalized_malformed_input));
 assert!(same(&normalized_malformed.get_reason(),&encoding_reason));
 let malformed=Path::from_java_string_result(Some(JavaString::from_units(vec![47,47,0xd800,47]))).unwrap_err();
 assert_eq!(malformed.get_input().units(),&[47,0xd800]);
 let failed_file=File::new_1(JavaString::from_units(vec![0]));
 let first_failure=failed_file.to_path_result().unwrap_err();let second_failure=failed_file.to_path_result().unwrap_err();
 assert_ne!(first_failure.reference_identity(),second_failure.reference_identity());
 assert!(same(&first_failure.get_input(),&failed_file.get_path()),"File.toPath error retains File.getPath owner");
 assert!(same(&second_failure.get_input(),&failed_file.get_path()));
 assert!(same(&first_failure.get_reason(),&nul_reason));
 assert!(std::panic::catch_unwind(||Path::default().java_reference_identity()).is_err());
 assert!(std::panic::catch_unwind(||Path::new("unchecked")).is_err());
 let alias=file.java_original_reference();
 let synchronized=file.java_sync_original_reference();
 assert_eq!(file.java_reference_identity(),alias.java_reference_identity());
 assert_eq!(file.java_reference_identity(),synchronized.java_reference_identity());
 let other=File::from_java_string_result(Some(path.clone())).unwrap();
 assert_ne!(file.java_reference_identity(),other.java_reference_identity());
 assert!(file.java_object_equals(Some(&other)));assert!(!file.java_object_equals(None));
 let expected=path.units().iter().fold(0i32,|h,&u|h.wrapping_mul(31).wrapping_add(i32::from(u)))^1234321;
 assert_eq!(file.java_object_hash_code(),expected);
 assert_eq!(file.java_original_class_name(),"java.io.File");
 assert_eq!(file.java_original_class_parents(),&["java.lang.Object","java.io.Serializable","java.lang.Comparable"]);
 let normalized_input=text("///a//b///");
 let normalized=File::new_1(normalized_input.clone());
 assert_eq!(normalized.get_path().units(),text("/a/b").units());
 assert!(!same(&normalized.get_path(),&normalized_input));
 assert!(same(&normalized.get_path(),&normalized.to_string()));
 for path in ["","/","a/./b","a/../b","a\\b"] {
  let original=text(path);let file=File::new_1(original.clone());
  assert!(same(&original,&file.get_path()),"normalization must retain unchanged path reference");
 }
 let malformed=JavaString::from_units(vec![120,0xd800,121]);
 let malformed_file=File::new_1(malformed.clone());
 assert!(same(&malformed_file.get_path(),&malformed));
 assert_eq!(malformed_file.java_object_to_string_utf16(),vec![120,0xd800,121]);
 assert_eq!(AsRef::<std::path::Path>::as_ref(&malformed_file),std::path::Path::new("x?y"));
 let malformed_file_error=malformed_file.to_path_result().unwrap_err();
 assert_eq!(malformed_file_error.class_name(),"InvalidPathException");
 assert!(same(&malformed_file_error.get_input(),&malformed_file.get_path()));
 assert!(same(&malformed_file_error.get_reason(),&encoding_reason));
 let nul=File::new_1(JavaString::from_units(vec![120,0,121]));
 assert_eq!(nul.get_path().units(),&[120,0,121]);
 assert_eq!(nul.to_path_result().unwrap_err().class_name(),"InvalidPathException");
 assert_eq!((&nul).into_file_path_value_result().unwrap_err().class_name(),"FileNotFoundException");
 assert!(!nul.exists());
 assert_eq!(File::from_java_string_result(None).unwrap_err().class_name(),"NullPointerException");
 let absent_parent=File::new_2(None::<JavaString>,text("child"));
 assert_eq!(absent_parent.get_path().units(),text("child").units());
 let empty_parent=File::new_2(text(""),text("child"));
 assert_eq!(empty_parent.get_path().units(),text("/child").units());
 let parent=File::new_1(text("/a"));let child=File::new_2(&parent,text("/child"));
 assert_eq!(child.get_path().units(),text("/a/child").units());
 assert_ne!(parent.java_reference_identity(),child.java_reference_identity());
 let root=File::new_1(text("/"));assert!(root.get_parent_file().is_none());
 let absolute=File::new_1(text("/a/./b"));
 assert!(same(&absolute.get_path(),&absolute.get_absolute_path()));
 let first=absolute.get_absolute_file();let second=absolute.get_absolute_file();
 assert_ne!(first.java_reference_identity(),absolute.java_reference_identity());
 assert_ne!(first.java_reference_identity(),second.java_reference_identity());
 assert!(same(&first.get_path(),&absolute.get_path()));
 let relative=File::new_1(text("a/../b"));let resolved=relative.get_absolute_file();
 assert!(resolved.is_absolute());
 let mut expected=std::env::current_dir().unwrap().to_str().unwrap().to_owned();
 if !expected.ends_with('/') {expected.push('/');}expected.push_str("a/../b");
 assert_eq!(resolved.get_path().units(),text(&expected).units());
 let empty=File::new_1(text(""));assert!(empty.get_absolute_file().is_absolute());
 assert!(std::panic::catch_unwind(||File::default().java_reference_identity()).is_err());
 assert!(std::panic::catch_unwind(||File::default().java_original_reference()).is_err());
 // Every view retains the same complete native allocation after another drops.
 drop(file);assert_eq!(alias.java_reference_identity(),original_identity);
 assert_eq!(synchronized.java_reference_identity(),original_identity);

 // Exercise the SAME selected factory inventory as production Object erasure.
 let native=File::new_1(path.clone());let native_id=native.java_reference_identity();
 let local=__FILE_LOCAL__(native.java_original_reference());
 let sync=__FILE_SYNC__(native.java_sync_original_reference());
 assert_eq!(local.java_reference_identity(),native_id);
 assert_eq!(sync.java_reference_identity(),native_id);
 let local_alias=local.clone();let sync_alias=sync.clone();
 let recovered=__FILE_CAST__(&local_alias).unwrap();
 assert_eq!(recovered.java_reference_identity(),native_id);
 assert!(same(&recovered.get_path(),&path));
 assert_eq!(__FILE_CAST__(&sync_alias).unwrap().java_reference_identity(),native_id);
 let local_from_sync=sync.local_view();
 assert_eq!(local_from_sync.java_reference_identity(),native_id);
 let synchronized_again=local.synchronized_reference().expect("File factory retains genuine synchronized storage");
 assert_eq!(synchronized_again.java_reference_identity(),native_id);
 for view in [&local,&local_alias,&local_from_sync] {
  assert!(same(&java_erased_any_object_string_result(view).unwrap().unwrap(),&path));
  assert_eq!(java_erased_any_class_known(view).unwrap().get_name(),"java.io.File");
  assert_eq!(java_erased_any_hash_code_result(view).unwrap(),native.java_object_hash_code());
 }
 assert!(java_erased_any_equals_result(&local,Some(&local_from_sync)).unwrap());
 let separate=__FILE_LOCAL__(File::new_1(path.clone()));
 assert_ne!(separate.java_reference_identity(),native_id);
 assert!(java_erased_any_equals_result(&local,Some(&separate)).unwrap());
 let wrong=JavaErasedValue::from_native_reference(text("other"));
 assert_eq!(__FILE_CAST__(&wrong).unwrap_err().class_name(),"ClassCastException");
 assert!(std::panic::catch_unwind(||__FILE_LOCAL__(File::default())).is_err());
 assert!(std::panic::catch_unwind(||__FILE_SYNC__(File::default())).is_err());
 // Real Sync factories carry both the owner and stored String across threads.
 let thread_id=native_id as usize;let thread_path=path.clone();
 std::thread::spawn(move ||{
  let view=synchronized_again.local_view();
  assert_eq!(view.java_reference_identity() as usize,thread_id);
  let restored=__FILE_CAST__(&view).unwrap();
  assert_eq!(restored.java_reference_identity() as usize,thread_id);
  assert!(same(&restored.get_path(),&thread_path));
  assert!(same(&java_erased_any_object_string_result(&view).unwrap().unwrap(),&thread_path));
 }).join().unwrap();
 drop(native);drop(local);drop(sync);drop(local_from_sync);
 assert_eq!(__FILE_CAST__(&local_alias).unwrap().java_reference_identity(),native_id);
 assert!(same(&__FILE_CAST__(&sync_alias).unwrap().get_path(),&path));
}
}
fn main(){file_runtime_probe::run();}
"#;
    let mut facts = crate::stdlib::rust_stdlib_signature_facts();
    facts.java_string_identity_representation = true;
    let translation = crate::translate_source_with_facts("import java.io.File; class FileKernelAnchor { static File make(String value) { return new File(value); } static Object erased(File value) { return value; } }", &facts);
    assert!(!translation.diagnostics.has_errors(), "{:?}", translation.diagnostics);
    let recipe=crate::external_original_reference_provider::selected(
        &JavaType::Named{name:"java.io.File".into(),args:vec![]},
        &crate::types::TypeEnv::default(),&facts,
    ).expect("current genuine native File receipt");
    let local=crate::external_original_reference_runtime::factory_path(recipe,&facts,false).unwrap();
    let sync=crate::external_original_reference_runtime::factory_path(recipe,&facts,true).unwrap();
    let cast=crate::external_original_reference_runtime::checked_cast_path(recipe,&facts).unwrap();
    for path in [&local,&sync,&cast] {
        assert!(translation.rust.contains(&format!("pub fn {path}")),"selected endpoint missing from actual emitted runtime: {path}");
    }
    let body=body.replace("__FILE_LOCAL__",&local).replace("__FILE_SYNC__",&sync).replace("__FILE_CAST__",&cast);
    let source=format!("{}\n{body}",translation.rust);
    let root=std::env::temp_dir().join(format!("java_file_runtime_{}_{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir(&root).unwrap();let path=root.join("probe.rs");let binary=root.join("probe");std::fs::write(&path,source).unwrap();
    let mut libraries=Vec::new();
    for bundle in translation.runtime_bundles() {
        let export=root.join(format!("runtime-bundle-{}",bundle.name()));bundle.write_to(&export).unwrap();
        let name=bundle.cargo_package_name().replace('-',"_");let library=root.join(format!("lib{name}.rlib"));
        let compiled=std::process::Command::new("rustc").args(["--edition=2024","--crate-type=rlib","--crate-name"]).arg(&name)
            .args(["-C","debuginfo=0","-C","debug-assertions=on","-C","overflow-checks=on"])
            .arg(bundle.cargo_path_at(&export).join("src/lib.rs")).arg("-o").arg(&library).output().unwrap();
        assert!(compiled.status.success(),"{}; retained {}",String::from_utf8_lossy(&compiled.stderr),root.display());libraries.push((name,library));
    }
    let mut command=std::process::Command::new("rustc");
    command.args(["--edition=2024","--crate-name","file_runtime_probe","-C","debuginfo=0","-C","debug-assertions=on","-C","overflow-checks=on"])
        .arg(&path).arg("-o").arg(&binary);
    for(name,library)in libraries { command.arg("--extern").arg(format!("{name}={}",library.display())); }
    let compiled=command.output().unwrap();assert!(compiled.status.success(),"{}; retained {}",String::from_utf8_lossy(&compiled.stderr),root.display());
    let run=std::process::Command::new(&binary).env("RUST_MIN_STACK","8388608").output().unwrap();
    assert!(run.status.success(),"{}; retained {}",String::from_utf8_lossy(&run.stderr),root.display());
    std::fs::remove_dir_all(root).unwrap();
}
