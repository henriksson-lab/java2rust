use super::*;

#[test]
fn actual_runtime_sorts_headers_without_clone_payload_or_callback_guard() {
    let runtime = crate::translate_source("import java.util.Iterator; import java.util.Arrays; class SortRuntimeDependency { static int run() { Iterator<Integer> values = Arrays.asList(1).iterator(); return values.next(); } }");
    assert!(!runtime.diagnostics.has_errors(), "{:?}", runtime.diagnostics);
    let collection = if runtime.rust.contains("pub struct JavaNativeCollectionStorage") { String::new() } else { java_native_collection_runtime_support() };
    let access = if runtime.rust.contains("pub fn java_native_collection_sort_by_result") { "" } else { java_native_collection_iterator_runtime_support() };
    let body = r#"
mod sort_kernel_probe {
    use super::*;
    use std::{rc::Rc, cell::{Cell, RefCell}, sync::{Arc, Mutex}};
    // Deliberately not Clone: copying the Java header is an explicit operation.
    struct Header { owner: Rc<Cell<i32>>, key: i32 }
    fn copy(value: &Header) -> Header { Header { owner: Rc::clone(&value.owner), key: value.key } }
    fn header(key: i32) -> Header { Header { owner: Rc::new(Cell::new(0)), key } }
    pub fn run() {
        let first = header(2); let first_owner = Rc::clone(&first.owner);
        let last = header(2); let last_owner = Rc::clone(&last.owner);
        let source = Rc::new(RefCell::new(JavaNativeCollection::list(vec![first, header(1), last], true)));
        let alias = Rc::clone(&source); let count = Cell::new(0);
        let before = source.borrow().modification_count();
        java_native_collection_sort_by_result(&source, |a,b| {
            assert_eq!(alias.borrow().len(),3); count.set(count.get()+1); a.owner.set(a.owner.get()+1);
            Ok(if a.key < b.key {-1} else if a.key == b.key {0} else {1})
        }, copy).unwrap();
        assert!(count.get()>0);
        let values = source.borrow().sort_snapshot(copy).unwrap().unwrap().0;
        assert_eq!(values.iter().map(|v|v.key).collect::<Vec<_>>(),vec![1,2,2]);
        assert!(Rc::ptr_eq(&values[1].owner,&first_owner) && Rc::ptr_eq(&values[2].owner,&last_owner));
        assert_eq!(source.borrow().modification_count(),before+1);
        let linked = Rc::new(RefCell::new(JavaNativeCollection::list_with_sort_policy(vec![2,1], true, false, JavaNativeListSortPolicy::DefaultList)));
        let before = linked.borrow().modification_count();
        java_native_collection_sort_by_result(&linked, |a,b|Ok(a-b), |v|*v).unwrap();
        assert_eq!(linked.borrow().modification_count(),before);
        // The default algorithm creates its writeback iterator only after
        // callbacks; this narrow tail-add case is not ArrayList's mod gate.
        let extended = Rc::new(RefCell::new(JavaNativeCollection::list_with_sort_policy(vec![2,1], true, false, JavaNativeListSortPolicy::DefaultList)));
        let alias = Rc::clone(&extended); let once = Cell::new(false);
        java_native_collection_sort_by_result(&extended, |a,b| {
            if !once.replace(true) { alias.borrow_mut().list_add_result(3).unwrap(); } Ok(a-b)
        }, |v|*v).unwrap();
        assert_eq!(extended.borrow().cloned_items(),vec![1,2,3]);
        let backing = Rc::new(RefCell::new(vec![2,1]));
        let array = Rc::new(RefCell::new(JavaNativeCollection::from_local_array(Rc::clone(&backing))));
        java_native_collection_sort_by_result(&array, |a,b|Ok(a-b), |v|*v).unwrap();
        assert_eq!(*backing.borrow(),vec![1,2]);
        for small in [JavaNativeCollection::<i32>::immutable_empty(true), JavaNativeCollection::immutable_singleton(1,true)] {
            java_native_collection_sort_by_result(&Rc::new(RefCell::new(small)), |_,_|panic!("no small-list comparison"), |v|*v).unwrap();
        }
        let readonly = Rc::new(RefCell::new(JavaNativeCollection::unmodifiable_from_local_collection(Rc::clone(&linked))));
        assert_eq!(java_native_collection_sort_by_result(&readonly, |_,_|panic!("readonly before comparator"), |v|*v).unwrap_err().class_name(),"UnsupportedOperationException");
        let sync = Arc::new(Mutex::new(JavaSyncNativeCollection::list(vec![2,1],true)));
        let alias = Arc::clone(&sync);
        java_native_collection_sort_by_result(&sync, |a,b| {assert_eq!(alias.lock().unwrap().len(),2);Ok(a-b)}, |v|*v).unwrap();
        assert_eq!(sync.lock().unwrap().cloned_items(),vec![1,2]);
        let thrown = java_native_collection_sort_by_result(&source, |_,_|Err(JavaException::new("IllegalArgumentException","sentinel")),copy).unwrap_err();
        assert_eq!(thrown.class_name(),"IllegalArgumentException");
    }
}
fn main() { sort_kernel_probe::run(); }
"#;
    let directory = std::env::temp_dir().join(format!("retained_sort_kernel_{}_{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir(&directory).unwrap();
    let path = directory.join("probe.rs"); let binary = directory.join("probe");
    std::fs::write(&path, format!("{}\n{collection}\n{access}\n{body}",runtime.rust)).unwrap();
    let mut libraries = Vec::new();
    for bundle in runtime.runtime_bundles() {
        let export=directory.join(format!("runtime-bundle-{}",bundle.name()));bundle.write_to(&export).unwrap();
        let name=bundle.cargo_package_name().replace('-',"_");let library=directory.join(format!("lib{name}.rlib"));
        let compiled=std::process::Command::new("rustc").args(["--edition=2024","--crate-type=rlib","--crate-name"]).arg(&name).args(["-C","debuginfo=0"]).arg(bundle.cargo_path_at(&export).join("src/lib.rs")).arg("-o").arg(&library).output().unwrap();
        assert!(compiled.status.success(),"{}; retained {}",String::from_utf8_lossy(&compiled.stderr),directory.display());libraries.push((name,library));
    }
    let mut command=std::process::Command::new("rustc");command.args(["--edition=2024","--crate-name","retained_sort_probe","-C","debuginfo=0","-C","debug-assertions=on","-C","overflow-checks=on"]).arg(&path).arg("-o").arg(&binary);
    for(name,library)in libraries{command.arg("--extern").arg(format!("{name}={}",library.display()));}
    let compiled=command.output().unwrap();assert!(compiled.status.success(),"{}; retained {}",String::from_utf8_lossy(&compiled.stderr),directory.display());
    let run=std::process::Command::new(&binary).output().unwrap();assert!(run.status.success(),"{}; retained {}",String::from_utf8_lossy(&run.stderr),directory.display());
    std::fs::remove_dir_all(directory).unwrap();
}
