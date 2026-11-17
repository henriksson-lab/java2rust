use super::*;

#[test]
fn actual_properties_runtime_preserves_headers_defaults_names_and_checked_reentry() {
    let body = r#"
mod properties_probe {
use super::*;
use std::cell::Cell;use std::rc::Rc;
fn text(value:&str)->JavaString {JavaString::intern_literal(value)}
fn local(value:&str)->JavaErasedValue {JavaErasedValue::from_java_string_with_object_equals(text(value))}
fn key(value:&str)->JavaPropertiesObjectKey<JavaErasedValue>{JavaPropertiesObjectKey::from_native_string(text(value))}
fn same(a:&JavaErasedValue,b:&JavaErasedValue)->bool{a.java_reference_identity()==b.java_reference_identity()}
#[derive(Clone)]struct ObjectHeader(Rc<Cell<i32>>);
impl JavaReferenceIdentity for ObjectHeader{fn java_reference_identity(&self)->*const(){Rc::as_ptr(&self.0).cast()}}
fn object_key(map:JavaProperties,header:JavaErasedValue,hashes:Rc<Cell<i32>>,equals:Rc<Cell<i32>>,throw_hash:bool,throw_equals:bool)->JavaPropertiesObjectKey<JavaErasedValue>{
 let hash_map=map.clone();let hash_count=hashes.clone();
 let hash=JavaObjectHashQuery::from_original_operation(Box::new(JavaCanonicalObjectHashOperation::from_fn(move||{
  hash_count.set(hash_count.get()+1);let _=hash_map.size_0();
  if throw_hash {Err(JavaException::new("IllegalStateException","hash-marker".to_string()))} else {Ok(71)}
 })));
 let equals_map=map;let equals_count=equals;
 let operation=JavaObjectEqualsQuery::from_original_operation(Box::new(JavaCanonicalObjectEqualsOperation::from_fn(move|other:Option<&JavaErasedValue>|{
  equals_count.set(equals_count.get()+1);assert_eq!(equals_map.size_0(),1,"callback reads same original Properties without a held payload guard");
  if throw_equals {return Err(JavaException::new("IllegalArgumentException","equals-marker".to_string()));}
  Ok(other.is_some())
 })));
 JavaPropertiesObjectKey::from_original_operations(header,hash,operation)
}
fn names(properties:&JavaProperties)->Vec<JavaErasedValue>{let enumeration=properties.property_names_0().unwrap();let mut items=Vec::new();while enumeration.has_more_elements().unwrap(){items.push(enumeration.next_element().unwrap());}assert_eq!(enumeration.next_element().err().unwrap().class_name(),"NoSuchElementException");items}
pub fn run(){
 let defaults=JavaProperties::new_0();let default_value=text("base");
 defaults.set_property_2(Some(text("k")),Some(default_value.clone())).unwrap();
 let props=JavaProperties::new_1(Some(defaults.read_view()));
 let integer=JavaErasedValue::from_java_boxed_integer_with_object_equals(JavaBoxedInteger::new(7));
 assert!(props.put_2(Some(key("k")),Some(integer.clone())).unwrap().is_none());
 assert_eq!(props.get_property_1(Some(text("k"))).unwrap().unwrap().java_reference_identity(),default_value.java_reference_identity(),"non-String local value follows defaults without copying payload");
 assert!(same(&props.get_1(Some(key("k"))).unwrap().unwrap(),&integer),"ordinary get ignores defaults");
 let changed=text("changed");defaults.set_property_2(Some(text("k")),Some(changed.clone())).unwrap();
 assert_eq!(props.get_property_1(Some(text("k"))).unwrap().unwrap().java_reference_identity(),changed.java_reference_identity(),"defaults alias remains live");
 let value=JavaString::intern_literal(JavaUtf16::from_units(vec![0x76,0xd800,0xdfff,0xdc00]));
 let previous=props.set_property_2(Some(text("k")),Some(value.clone())).unwrap().unwrap();assert!(same(&previous,&integer));
 assert_eq!(props.get_property_1(Some(text("k"))).unwrap().unwrap().java_reference_identity(),value.java_reference_identity(),"String output is original immutable header");
 let fallback=text("fallback");assert_eq!(props.get_property_2(Some(text("missing")),Some(fallback.clone())).unwrap().unwrap().java_reference_identity(),fallback.java_reference_identity());
 assert!(props.get_property_2(Some(text("missing")),None).unwrap().is_none());
 assert_eq!(props.get_property_2(None,Some(text("already-evaluated"))).err().unwrap().class_name(),"NullPointerException");
 let before=props.size_0();assert_eq!(props.put_2(None,Some(local("v"))).err().unwrap().class_name(),"NullPointerException");
 assert_eq!(props.put_2(Some(key("absent")),None).err().unwrap().class_name(),"NullPointerException");assert_eq!(props.size_0(),before);assert!(!props.contains_key_1(Some(key("absent"))).unwrap());assert!(props.contains_key_1(Some(key("k"))).unwrap());assert_eq!(props.contains_key_1(None).err().unwrap().class_name(),"NullPointerException");
 // Defaults names precede local duplicates in this kernel, retaining the
 // observed JDK19 original default-key allocation without asserting order.
 let original_default_key=text("duplicate");defaults.set_property_2(Some(original_default_key.clone()),Some(text("d"))).unwrap();
 props.set_property_2(Some(text("duplicate")),Some(text("l"))).unwrap();
 let enumeration=props.property_names_0().unwrap();let alias=enumeration.clone();
 props.set_property_2(Some(text("after")),Some(text("later"))).unwrap();
 let mut observed=Vec::new();while alias.has_more_elements().unwrap(){observed.push(alias.next_element().unwrap());}
 assert!(!enumeration.has_more_elements().unwrap(),"Enumeration aliases share progress");
 assert!(!observed.iter().any(|h|JavaMapKey::java_map_key_eq(h.as_any().downcast_ref::<JavaString>().unwrap(),&text("after"))),"names are snapshot");
 let duplicate=observed.iter().find(|h|JavaMapKey::java_map_key_eq(h.as_any().downcast_ref::<JavaString>().unwrap(),&text("duplicate"))).unwrap();
 assert_eq!(duplicate.java_reference_identity(),original_default_key.java_reference_identity());
 let bad=JavaProperties::new_0();
 let numeric=JavaErasedValue::from_java_boxed_integer_with_object_equals(JavaBoxedInteger::new(900));
 bad.put_2(Some(JavaPropertiesObjectKey::try_from_original_header(numeric).expect("paired original native Integer capabilities")),Some(local("v"))).unwrap();
 assert_eq!(bad.property_names_0().err().unwrap().class_name(),"ClassCastException","construction validates before returning cursor");
 assert_eq!(JavaProperties::new_1(Some(bad.read_view())).property_names_0().err().unwrap().class_name(),"ClassCastException","bad defaults key validated too");
 let _=names(&props);
 // Hash once per query, query-directed equals, same-identity shortcut, and
 // sentinel propagation before mutation. Object payload has no Clone demand.
 let callback_map=JavaProperties::new_0();let a=JavaErasedValue::from_native_reference(ObjectHeader(Rc::new(Cell::new(1))));
 let ah=Rc::new(Cell::new(0));let ae=Rc::new(Cell::new(0));
 callback_map.put_2(Some(object_key(callback_map.clone(),a.clone(),ah.clone(),ae.clone(),false,false)),Some(local("one"))).unwrap();
 assert_eq!((ah.get(),ae.get()),(1,0));
 let b=JavaErasedValue::from_native_reference(ObjectHeader(Rc::new(Cell::new(2))));let bh=Rc::new(Cell::new(0));let be=Rc::new(Cell::new(0));
 let old=callback_map.put_2(Some(object_key(callback_map.clone(),b.clone(),bh.clone(),be.clone(),false,false)),Some(local("two"))).unwrap().unwrap();
 assert!(JavaMapKey::java_map_key_eq(old.as_any().downcast_ref::<JavaString>().unwrap(),&text("one")));
 assert_eq!((ah.get(),ae.get(),bh.get(),be.get()),(1,0,1,1),"stored key hash/equals never called by a query");
 let ih=Rc::new(Cell::new(0));let ie=Rc::new(Cell::new(0));
 assert!(callback_map.get_1(Some(object_key(callback_map.clone(),a.clone(),ih.clone(),ie.clone(),false,true))).unwrap().is_some());
 assert_eq!((ih.get(),ie.get()),(1,0),"map identity shortcut precedes equals override");
 let th=Rc::new(Cell::new(0));let te=Rc::new(Cell::new(0));
 assert_eq!(callback_map.put_2(Some(object_key(callback_map.clone(),b.clone(),th.clone(),te.clone(),true,false)),Some(local("bad"))).err().unwrap().class_name(),"IllegalStateException");assert_eq!((th.get(),te.get()),(1,0));
 assert_eq!(callback_map.put_2(Some(object_key(callback_map.clone(),b,th.clone(),te.clone(),false,true)),Some(local("bad"))).err().unwrap().class_name(),"IllegalArgumentException");assert_eq!((th.get(),te.get()),(2,1));assert_eq!(callback_map.size_0(),1);
 // Missing proof remains an explicit admission failure, not Java null/hash0.
 struct MissingOperation;assert!(JavaPropertiesObjectKey::try_from_original_header(JavaErasedValue::new(MissingOperation)).is_none());
 // Exact Sync original owns Sync entries; read view is SAME Arc but not a
 // local mutator carrier. No local-to-Sync payload promotion is involved.
 fn send_sync<T:Send+Sync>(){}send_sync::<JavaSyncProperties>();
 let sync_defaults=JavaSyncProperties::new_0();let sync=JavaSyncProperties::new_1(Some(sync_defaults.clone()));
 sync_defaults.set_property_2(Some(text("sync")),Some(text("old"))).unwrap();let view=sync.read_view();
 assert_eq!(view.java_reference_identity(),sync.java_reference_identity());
 sync_defaults.set_property_2(Some(text("sync")),Some(text("new"))).unwrap();
 assert!(JavaMapKey::java_map_key_eq(&view.get_property_1(Some(text("sync"))).unwrap().unwrap(),&text("new")));
 let local_with_sync_defaults=JavaProperties::new_1(Some(sync.read_view()));
 assert!(local_with_sync_defaults.get_property_1(Some(text("sync"))).unwrap().is_some());assert!(!sync.contains_key_1(Some(key("sync"))).unwrap(),"containsKey ignores defaults");
 sync.set_property_2(Some(text("own")),Some(text("value"))).unwrap();assert_eq!(view.size_0(),1);
 let checked_sync=sync.clone();let header=JavaSyncErasedReference::from_java_string_with_object_equals(text("own"));
 let hash=JavaObjectHashQuery::from_original_operation(Box::new(JavaCanonicalObjectHashOperation::from_fn(move||{assert_eq!(checked_sync.size_0(),1);Ok(java_string_hash_code(text("own")))})));
 let checked_sync=sync.clone();let equals=JavaObjectEqualsQuery::from_original_operation(Box::new(JavaCanonicalObjectEqualsOperation::from_fn(move|other:Option<&JavaErasedValue>|{assert_eq!(checked_sync.size_0(),1);Ok(other.is_some())})));
 assert!(sync.get_1(Some(JavaPropertiesObjectKey::from_original_operations(header,hash,equals))).unwrap().is_some(),"Sync payload mutex released before original callbacks");
 // An Object query is transient: a genuinely local Rc SOURCE header can
 // query a Sync map without being stored or acquiring a Sync projection.
 let local_alias=Rc::new(Cell::new(5));
 let local_query=JavaErasedValue::from_native_reference(ObjectHeader(local_alias.clone()));
 assert!(local_query.synchronized_reference().is_none());
 let hash=JavaObjectHashQuery::from_original_operation(Box::new(JavaCanonicalObjectHashOperation::from_fn(||Ok(java_string_hash_code(text("own"))))));
 let observed_sync=sync.clone();let equals=JavaObjectEqualsQuery::from_original_operation(Box::new(JavaCanonicalObjectEqualsOperation::from_fn(move|other:Option<&JavaErasedValue>|{
  assert_eq!(observed_sync.size_0(),1);Ok(other.and_then(|h|h.as_any().downcast_ref::<JavaString>()).is_some_and(|key|JavaMapKey::java_map_key_eq(key,&text("own"))))
 })));
 let original_sync_value=sync.get_property_1(Some(text("own"))).unwrap().unwrap();
 let result:JavaSyncErasedReference=sync.get_1(Some(JavaPropertiesObjectKey::from_original_operations(local_query,hash,equals))).unwrap().unwrap();
 assert_eq!(result.local_view().as_any().downcast_ref::<JavaString>().unwrap().java_reference_identity(),original_sync_value.java_reference_identity(),"result stays original Sync stored header");
 assert_eq!(Rc::strong_count(&local_alias),1,"query was not retained in Sync storage");assert!(view.contains_key_1(Some(key("own"))).unwrap());

}
}
fn main(){properties_probe::run();}
"#;
    let translation = crate::translate_source("import java.io.StringReader; class PropertiesRuntimeAnchor {static StringReader make(){return new StringReader(\"anchor\");}}");
    assert!(!translation.diagnostics.has_errors(), "{:?}", translation.diagnostics);
    let kernel = if translation.rust.contains("pub struct JavaPropertiesObjectKey") { "" } else { include_str!("java_properties.rs") };
    let source = format!("{}\n{kernel}\n{body}", translation.rust);
    let directory = std::env::temp_dir().join(format!("java_properties_kernel_{}_{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir(&directory).unwrap();let path=directory.join("probe.rs");let binary=directory.join("probe");std::fs::write(&path,source).unwrap();
    let mut libraries=Vec::new();
    for bundle in translation.runtime_bundles(){
        let export=directory.join(format!("runtime-bundle-{}",bundle.name()));bundle.write_to(&export).unwrap();let name=bundle.cargo_package_name().replace('-',"_");let library=directory.join(format!("lib{name}.rlib"));
        let compiled=std::process::Command::new("rustc").args(["--edition=2024","--crate-type=rlib","--crate-name"]).arg(&name).args(["-C","debuginfo=0","-C","debug-assertions=on","-C","overflow-checks=on"]).arg(bundle.cargo_path_at(&export).join("src/lib.rs")).arg("-o").arg(&library).output().unwrap();
        assert!(compiled.status.success(),"{}; retained {}",String::from_utf8_lossy(&compiled.stderr),directory.display());libraries.push((name,library));
    }
    let mut command=std::process::Command::new("rustc");command.args(["--edition=2024","--crate-name","properties_kernel_probe","-C","debuginfo=0","-C","debug-assertions=on","-C","overflow-checks=on"]).arg(&path).arg("-o").arg(&binary);
    for(name,library)in libraries{command.arg("--extern").arg(format!("{name}={}",library.display()));}
    let compiled=command.output().unwrap();assert!(compiled.status.success(),"{}; retained {}",String::from_utf8_lossy(&compiled.stderr),directory.display());
    let run=std::process::Command::new(&binary).output().unwrap();assert!(run.status.success(),"{}; retained {}",String::from_utf8_lossy(&run.stderr),directory.display());std::fs::remove_dir_all(directory).unwrap();
}

#[test]
fn properties_and_native_enumeration_emit_one_complete_iterator_dependency_group() {
    let source = "import java.util.Properties; import java.util.Enumeration; class NamesKernel {static int count(){Properties p=new Properties();p.setProperty(\"key\",\"value\");Enumeration<?> names=p.propertyNames();int count=0;while(names.hasMoreElements()){names.nextElement();count++;}return count;}}";
    let output = crate::translate_source(source);
    assert!(!output.diagnostics.has_errors(), "{:?}", output.diagnostics);
    assert_eq!(output.rust.matches("pub struct JavaIteratorSpliterator<T>").count(), 1,
        "Properties and cursor support share the same complete adapter");
    assert_eq!(output.rust.matches("pub enum JavaIteratorRemoveStatus").count(), 1,
        "the checked iterator status has one nominal owner");
}
