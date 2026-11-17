use super::*;

#[test]
fn original_hash_capabilities_preserve_headers_errors_laziness_and_sync_views() {
    let body = r#"
mod hash_capability_probe {
use super::*;
use std::cell::{Cell,RefCell};
use std::rc::Rc;
struct Header(Rc<Cell<i32>>);
impl JavaReferenceIdentity for Header {
    fn java_reference_identity(&self)->*const(){Rc::as_ptr(&self.0).cast()}
}
pub fn run() {
    let state=Rc::new(Cell::new(17));let calls=Rc::new(Cell::new(0));
    let reentrant=Rc::new(RefCell::new(Vec::<i32>::new()));
    let original=JavaErasedValue::from_native_reference(Header(state.clone()));
    let identity=original.java_reference_identity();
    let (observed,seen,alias)=(state.clone(),calls.clone(),reentrant.clone());
    let header=original.with_java_canonical_object_hash_projection(move || {
        let (observed,seen,alias)=(observed.clone(),seen.clone(),alias.clone());
        Box::new(JavaCanonicalObjectHashOperation::from_fn(move || {
            seen.set(seen.get()+1);alias.borrow_mut().push(observed.get());Ok(observed.get())
        })) as Box<dyn JavaCanonicalObjectHash>
    });
    assert_eq!(calls.get(),0,"attachment runs no Java code");
    let copied=header.clone();let query=JavaObjectHashQuery::try_from_erased(Some(&copied)).unwrap();
    assert_eq!(calls.get(),0,"view construction runs no Java hashCode");
    assert_eq!(copied.java_reference_identity(),identity);
    assert_eq!(query.hash_result().unwrap(),17);state.set(29);
    assert_eq!(query.hash_result().unwrap(),29);assert_eq!(calls.get(),2);
    assert_eq!(&*reentrant.borrow(),&[17,29]);
    assert!(header.synchronized_reference().is_none(),"local owner cannot be upgraded");
    let unknown=JavaErasedValue::from_native_reference(Header(state));
    assert!(JavaObjectHashQuery::try_from_erased(Some(&unknown)).is_none(),"reference identity is not selected hash permission");
    let error=JavaObjectHashQuery::from_original_operation(Box::new(JavaCanonicalObjectHashOperation::from_fn(||Err(JavaException::new("IllegalStateException","hash".to_string())))));
    assert_eq!(error.hash_result().unwrap_err().class_name(),"IllegalStateException");
    assert_eq!(JavaObjectHashQuery::try_from_erased(None).unwrap().hash_result().unwrap(),0);
    let original=JavaString::intern_literal("Aa");let identity=original.java_reference_identity();
    let local=JavaErasedValue::from_java_string_with_object_equals(original.clone());
    assert_eq!(JavaObjectHashQuery::try_from_erased(Some(&local)).unwrap().hash_result().unwrap(),2112);
    assert!(JavaObjectEqualsQuery::try_from_erased(Some(&local)).is_some());
    let sync=JavaSyncErasedReference::from_java_string_with_object_equals(original);
    assert_eq!(sync.java_reference_identity(),identity);
    let worker=std::thread::Builder::new().stack_size(8*1024*1024).spawn(move || {
        let local=sync.local_view();let roundtrip=local.synchronized_reference().expect("real original sync storage remains sync");
        let view=roundtrip.local_view();
        assert_eq!(JavaObjectHashQuery::try_from_erased(Some(&view)).unwrap().hash_result().unwrap(),2112);
        assert!(JavaObjectEqualsQuery::try_from_erased(Some(&view)).unwrap().matches_result(Some(&view)).unwrap());
    }).unwrap();worker.join().unwrap();
    let integer=JavaSyncErasedReference::from_java_boxed_integer_with_object_equals(JavaBoxedInteger::new(900));
    assert_eq!(JavaObjectHashQuery::try_from_erased(Some(&integer)).unwrap().hash_result().unwrap(),900);
}
}
fn main(){hash_capability_probe::run();}
"#;
    // A shared static List plus an actual selected query requires retained
    // native collection runtime. A returned empty ArrayList alone can lower
    // to a plain Vec and legitimately requests no collection support.
    let translation = crate::translate_source("import java.util.*; class ListQueryRuntimeAnchor { static final List<String> values=new ArrayList<String>(); static boolean contains(String query){ return values.contains(query); } }");
    assert!(!translation.diagnostics.has_errors(), "{:?}", translation.diagnostics);
    assert!(translation.rust.contains("pub fn java_native_list_index_of_object_query_result"));
    let source = format!("{}\n{body}", translation.rust);
    let stem = format!("java_object_hash_{}_{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos());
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
    command.args(["--edition=2024","--crate-name","hash_capability_probe"]).args(["-C","debuginfo=0","-C","debug-assertions=on","-C","overflow-checks=on"])
        .arg(&path).arg("-o").arg(&binary);
    for(name,library)in libraries{command.arg("--extern").arg(format!("{name}={}",library.display()));}
    let compiled=command.output().unwrap();assert!(compiled.status.success(),"{}; retained {}",String::from_utf8_lossy(&compiled.stderr),directory.display());
    let run=std::process::Command::new(&binary).output().unwrap();assert!(run.status.success(),"{}; retained {}",String::from_utf8_lossy(&run.stderr),directory.display());
    std::fs::remove_dir_all(directory).unwrap();
}
