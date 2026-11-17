use super::*;

#[test]
fn object_queries_use_complete_runtime_header_identity_results_and_reentrant_reads() {
    let body = r#"
mod list_query_probe {
use super::*;
use std::cell::{Cell,RefCell};
use std::rc::Rc;
// Neither stored slots nor object payloads implement Clone or JavaMapKey.
struct Header(Rc<Cell<i32>>);
impl JavaReferenceIdentity for Header {
 fn java_reference_identity(&self)->*const(){Rc::as_ptr(&self.0).cast()}
}
struct Stored(Option<JavaErasedValue>);
fn stored(value:Rc<Cell<i32>>)->Stored{Stored(Some(JavaErasedValue::from_native_reference(Header(value))))}
fn copy(value:&Stored)->Stored{Stored(value.0.as_ref().map(|header|<JavaErasedValue as Clone>::clone(header)))}
fn project(value:Stored)->Option<JavaErasedValue>{value.0}
fn query<F>(operation:F)->JavaObjectEqualsQuery
where F:Fn(Option<&JavaErasedValue>)->Result<bool,JavaException>+'static {
 JavaObjectEqualsQuery::from_original_operation(Box::new(JavaCanonicalObjectEqualsOperation::from_fn(operation)))
}
fn identity_query(value:&Rc<Cell<i32>>)->JavaObjectEqualsQuery{
 let identity=Rc::as_ptr(value) as usize;
 query(move|other|Ok(other.is_some_and(|header|header.java_reference_identity() as usize==identity)))
}
pub fn run(){
 // Publication keeps the exact Integer allocation and its class-specific
 // content equality. A distinct same-valued Long is not an Integer.
 let original=JavaBoxedInteger::new(900);
 let identity=original.java_reference_identity();
 let native=JavaErasedValue::from_java_boxed_integer_with_object_equals(original);
 assert_eq!(native.java_reference_identity(),identity);
 let native_query=JavaObjectEqualsQuery::try_from_erased(Some(&native as &dyn std::any::Any)).expect("typed native Integer equality operation");
 let equal=JavaErasedValue::from_native_reference(JavaBoxedInteger::new(900));
 assert_ne!(native.java_reference_identity(),equal.java_reference_identity());
 assert!(native_query.matches_result(Some(&equal)).unwrap());
 assert!(native_query.matches_result(Some(&native)).unwrap());
 assert!(!native_query.matches_result(None).unwrap());
 let unequal=JavaErasedValue::from_native_reference(JavaBoxedInteger::new(901));
 assert!(!native_query.matches_result(Some(&unequal)).unwrap());
 let other_class=JavaErasedValue::from_native_reference(JavaBoxedLong::new(900));
 assert!(!native_query.matches_result(Some(&other_class)).unwrap());
 let first=Rc::new(Cell::new(1));let second=Rc::new(Cell::new(2));
 let list=Rc::new(RefCell::new(JavaNativeCollection::list(vec![stored(first.clone()),stored(second.clone()),Stored(None)],true)));
 assert_eq!(java_native_list_index_of_object_query_result(&list,&identity_query(&second),copy,project).unwrap(),1);
 assert!(java_native_list_contains_object_query_result(&list,&identity_query(&first),copy,project).unwrap());
 assert!(java_native_list_remove_object_query_result(&list,&identity_query(&first),copy,project).unwrap());
 first.set(17);assert_eq!(first.get(),17,"removing membership does not remove the Java object");
 let retained=list.java_read(|items|items.get_with_copy(0,copy)).unwrap();
 assert_eq!(retained.0.as_ref().unwrap().java_reference_identity(),Rc::as_ptr(&second).cast());
 second.set(29);assert_eq!(retained.0.as_ref().unwrap().as_any().downcast_ref::<Header>().unwrap().0.get(),29);
 let null=JavaObjectEqualsQuery::null();
 assert!(java_native_list_contains_object_query_result(&list,&null,copy,project).unwrap());
 assert!(java_native_list_remove_object_query_result(&list,&null,copy,project).unwrap());
 assert!(!java_native_list_contains_object_query_result(&list,&null,copy,project).unwrap());
 let calls=Rc::new(Cell::new(0));let count=calls.clone();
 let self_identity=Rc::as_ptr(&second) as usize;
 let no_identity_shortcut=query(move|other|{assert_eq!(other.unwrap().java_reference_identity() as usize,self_identity);count.set(count.get()+1);Ok(false)});
 assert!(!java_native_list_contains_object_query_result(&list,&no_identity_shortcut,copy,project).unwrap());assert_eq!(calls.get(),1);
 let calls=Rc::new(Cell::new(0));let count=calls.clone();
 let throwing=query(move|_|{count.set(count.get()+1);Err(JavaException::new("IllegalStateException","query-marker".to_string()))});
 assert_eq!(java_native_list_remove_object_query_result(&list,&throwing,copy,project).err().unwrap().class_name(),"IllegalStateException");
 assert_eq!(calls.get(),1);assert_eq!(list.java_read(|items|items.len()),1);
 // Replacement is nonstructural, as in the original Java oracle. User code
 // must run without a list borrow, and the next indexed read sees replacement.
 let one=Rc::new(Cell::new(1));let two=Rc::new(Cell::new(2));let replacement=Rc::new(Cell::new(9));
 let mutable=Rc::new(RefCell::new(JavaNativeCollection::list(vec![stored(one),stored(two)],true)));
 let alias=mutable.clone();let calls=Rc::new(Cell::new(0));let count=calls.clone();let expected=replacement.clone();
 let reentrant=query(move|other|{
  count.set(count.get()+1);
  if count.get()==1 {alias.java_write(|items|items.list_set_result(1,stored(expected.clone())))?;}
  Ok(other.is_some_and(|header|header.as_any().downcast_ref::<Header>().unwrap().0.get()==9))
 });
 assert_eq!(java_native_list_index_of_object_query_result(&mutable,&reentrant,copy,project).unwrap(),1);assert_eq!(calls.get(),2);
 // Fixed-size removal searches first and rejects only a matching mutation.
 let value=Rc::new(Cell::new(3));let fixed=Rc::new(RefCell::new(JavaNativeCollection::list(vec![stored(value.clone())],false)));
 assert!(!java_native_list_remove_object_query_result(&fixed,&JavaObjectEqualsQuery::null(),copy,project).unwrap());
 assert_eq!(java_native_list_remove_object_query_result(&fixed,&identity_query(&value),copy,project).err().unwrap().class_name(),"UnsupportedOperationException");
 let wrapped=Rc::new(RefCell::new(JavaNativeCollection::unmodifiable_from_local_collection(fixed)));
 let untouched=Rc::new(Cell::new(0));let seen=untouched.clone();
 let must_not_run=query(move|_|{seen.set(seen.get()+1);Ok(false)});
 assert_eq!(java_native_list_remove_object_query_result(&wrapped,&must_not_run,copy,project).err().unwrap().class_name(),"UnsupportedOperationException");assert_eq!(untouched.get(),0);
 // A selected synchronized allocation uses the same short-access protocol;
 // the callback can acquire the same mutex without a held receiver lock.
 let sync=std::sync::Arc::new(std::sync::Mutex::new(JavaSyncNativeCollection::list(vec![7_i32],true)));
 let sync_alias=sync.clone();let checked=query(move|_|{assert_eq!(sync_alias.java_read(|items|items.len()),1);Ok(true)});
 assert!(java_native_list_contains_object_query_result(&sync,&checked,|value|*value,|_|None).unwrap());
}
}
fn main(){list_query_probe::run();}
"#;
    // A shared static List plus an actual selected query requires retained
    // native collection runtime. A returned empty ArrayList alone can lower
    // to a plain Vec and legitimately requests no collection support.
    let translation = crate::translate_source("import java.util.*; class ListQueryRuntimeAnchor { static final List<String> values=new ArrayList<String>(); static boolean contains(String query){ return values.contains(query); } }");
    assert!(!translation.diagnostics.has_errors(), "{:?}", translation.diagnostics);
    assert!(translation.rust.contains("pub fn java_native_list_index_of_object_query_result"));
    let source = format!("{}\n{body}", translation.rust);
    let stem = format!("java_list_object_query_{}_{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos());
    let directory = std::env::temp_dir().join(stem);
    std::fs::create_dir(&directory).unwrap();
    let path = directory.join("probe.rs");let binary=directory.join("probe");std::fs::write(&path,source).unwrap();
    let mut libraries=Vec::new();
    for bundle in translation.runtime_bundles() {
        let export=directory.join(format!("runtime-bundle-{}",bundle.name()));bundle.write_to(&export).unwrap();
        let name=bundle.cargo_package_name().replace('-',"_");let library=directory.join(format!("lib{name}.rlib"));
        let compiled=std::process::Command::new("rustc").args(["--edition=2024","--crate-type=rlib","--crate-name"]).arg(&name)
            .args(["-C","debuginfo=0","-C","debug-assertions=on","-C","overflow-checks=on"])
            .arg(bundle.cargo_path_at(&export).join("src/lib.rs")).arg("-o").arg(&library).output().unwrap();
        assert!(compiled.status.success(),"{}; retained {}",String::from_utf8_lossy(&compiled.stderr),directory.display());libraries.push((name,library));
    }
    let mut command=std::process::Command::new("rustc");
    command.args(["--edition=2024","--crate-name","list_query_probe"]).args(["-C","debuginfo=0","-C","debug-assertions=on","-C","overflow-checks=on"])
        .arg(&path).arg("-o").arg(&binary);
    for(name,library)in libraries{command.arg("--extern").arg(format!("{name}={}",library.display()));}
    let compiled=command.output().unwrap();assert!(compiled.status.success(),"{}; retained {}",String::from_utf8_lossy(&compiled.stderr),directory.display());
    let run=std::process::Command::new(&binary).output().unwrap();assert!(run.status.success(),"{}; retained {}",String::from_utf8_lossy(&run.stderr),directory.display());
    std::fs::remove_dir_all(directory).unwrap();
}
