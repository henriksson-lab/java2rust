use super::*;

#[test]
fn original_class_and_checked_string_capabilities_preserve_identity_laziness_and_domains() {
    let body = r#"
mod original_reference_capability_probe {
use super::*;
use std::cell::Cell;
use std::rc::Rc;
use std::sync::{Arc, atomic::{AtomicI32, AtomicUsize, Ordering}};
struct LocalOwner(Rc<Cell<i32>>);
impl JavaReferenceIdentity for LocalOwner {
    fn java_reference_identity(&self) -> *const () { Rc::as_ptr(&self.0).cast() }
}
#[derive(Clone)]
struct ExactView(Rc<Cell<i32>>);
#[derive(Clone)]
struct OtherView(Rc<Cell<i32>>);
struct SyncOwner(Arc<AtomicI32>);
impl JavaReferenceIdentity for SyncOwner {
    fn java_reference_identity(&self) -> *const () { Arc::as_ptr(&self.0).cast() }
}
pub fn run() {
    const NAME: &str = "CapabilityOwner$$LambdaSite@17";
    let class = JavaClass::<()>::synthetic_literal_with_parents(NAME, "CapabilityOwner$$LambdaSite17", &["java.lang.Object", "CapabilitySiteIface"]).unwrap();
    let again = JavaClass::<()>::synthetic_literal_with_parents(NAME, "CapabilityOwner$$LambdaSite17", &["CapabilitySiteIface", "java.lang.Object"]).unwrap();
    assert_eq!(class, again);
    assert_eq!(class.get_simple_name(), "CapabilityOwner$$LambdaSite17");
    assert_eq!(class.get_known_java_canonical_name(), Some(None));
    assert_eq!(java_runtime_class_enum_kind(NAME), Some(false));
    assert_eq!(java_runtime_class_interface_kind(NAME), Some(false));
    assert!(java_runtime_class_is_final(NAME));
    assert!(JavaClass::<()>::literal("CapabilitySiteIface").is_assignable_from(&class).unwrap());
    assert!(!JavaClass::<()>::literal("OtherSiteIface").is_assignable_from(&class).unwrap());
    assert_eq!(JavaClass::<()>::for_name_result(NAME).unwrap_err().class_name(), "ClassNotFoundException");
    assert_eq!(JavaClass::<()>::synthetic_literal_with_parents(NAME, "CapabilityOwner$$LambdaSite17", &["OtherSiteIface"]).unwrap_err().class_name(), "LinkageError");
    assert!(JavaClass::<()>::literal("CapabilitySiteIface").is_assignable_from(&class).unwrap(), "conflict cannot union or replace ancestry");
    let unregistered = JavaClass::<()>::synthetic_literal("CapabilityOwner$$LambdaSite@unregistered", "Unregistered");
    assert!(!java_runtime_class_ancestry_complete(&unregistered.get_name()), "naming alone grants no ancestry");
    assert!(JavaClass::<()>::literal("CapabilitySiteIface").is_assignable_from(&unregistered).is_err());

    let state=Rc::new(Cell::new(-1)); let calls=Rc::new(Cell::new(0));
    let original=JavaErasedValue::from_unprojected_source_reference(LocalOwner(state.clone()));
    let identity=original.java_reference_identity();
    assert!(java_erased_any_class_known(&original).is_none(), "payload/identity does not invent a Class witness");
    assert!(original.source_interface_projection::<Box<dyn JavaCanonicalObjectString>>().is_none());
    let (seen, selected, selected_class)=(calls.clone(), state.clone(), class.clone());
    let exact_owner=state.clone();
    let header=original.with_source_interface_projection::<ExactView, _>(move || ExactView(exact_owner.clone()))
        .with_java_runtime_class(class.clone()).with_java_canonical_object_string_projection(move || {
        let (seen, selected, selected_class)=(seen.clone(), selected.clone(), selected_class.clone());
        Box::new(JavaCanonicalObjectStringOperation::from_fn(move || {
            java_default_object_string_result(&selected_class, || {
                seen.set(seen.get()+1);
                assert!(JavaClass::<()>::literal("CapabilitySiteIface").is_assignable_from(&selected_class).unwrap(), "no metadata lock spans a checked callback");
                if selected.get()==42 { Err(JavaException::new("IllegalStateException", "selected hash failure".to_owned())) }
                else { Ok(selected.get()) }
            })
        })) as Box<dyn JavaCanonicalObjectString>
    });
    assert_eq!(calls.get(), 0, "attachment and Class registration execute no Java operations");
    let alias=header.clone();
    assert_eq!(java_erased_any_class_known(&alias).unwrap(), class);
    assert_eq!(alias.java_reference_identity(), identity);
    let exact=alias.try_downcast_clone::<ExactView>().expect("exact positive carrier is recovered before original payload");
    assert!(Rc::ptr_eq(&exact.0, &state));
    assert!(alias.try_downcast_clone::<OtherView>().is_err(), "equal Rust layout is not an exact positive key");
    assert!(alias.try_downcast_clone::<JavaClass<()>>().is_err(), "Class metadata wrapper cannot cast the object into a Class token");
    assert_eq!(calls.get(), 0, "Class/projection query is not toString/hash invocation");
    assert_eq!(java_erased_any_object_string_result(&alias).unwrap().unwrap().units(), format!("{NAME}@ffffffff").encode_utf16().collect::<Vec<u16>>().as_slice());
    assert_eq!(calls.get(), 1);
    assert!(header.synchronized_reference().is_none(), "metadata never upgrades a local owner");
    state.set(42);
    assert_eq!(java_erased_any_object_string_result(&header).unwrap_err().class_name(), "IllegalStateException");
    assert_eq!(calls.get(), 2, "selected virtual hash executes once at toString invocation");
    let null_calls=Rc::new(Cell::new(0)); let observed=null_calls.clone();
    let null_header=JavaErasedValue::from_unprojected_source_reference(LocalOwner(state)).with_java_canonical_object_string_projection(move || {
        let observed=observed.clone();
        Box::new(JavaCanonicalObjectStringOperation::from_fn(move || { observed.set(observed.get()+1); Ok(None) })) as Box<dyn JavaCanonicalObjectString>
    });
    assert_eq!(null_calls.get(), 0);
    assert!(java_erased_any_object_string_result(&null_header).unwrap().is_none(), "nullable toString stays null before display");
    assert_eq!(null_calls.get(), 1);
    assert_eq!(java_erased_any_to_string(&null_header).units(), &[110,117,108,108]);
    assert_eq!(null_calls.get(), 2);
    assert_eq!(calls.get(), 2, "explicit nullable override never calls default hash");

    let state=Arc::new(AtomicI32::new(31)); let calls=Arc::new(AtomicUsize::new(0));
    let original=JavaSyncErasedReference::from_unprojected_source_reference(SyncOwner(state.clone()));
    let identity=original.java_reference_identity() as usize;
    let (observed, seen, selected_class)=(state.clone(),calls.clone(),class.clone());
    let sync=original.with_java_runtime_class(class.clone()).with_java_canonical_object_string_projection(move || {
        let (observed, seen, selected_class)=(observed.clone(),seen.clone(),selected_class.clone());
        Box::new(JavaCanonicalObjectStringOperation::from_fn(move || java_default_object_string_result(&selected_class, || {
            seen.fetch_add(1,Ordering::SeqCst); Ok(observed.load(Ordering::SeqCst))
        }))) as Box<dyn JavaCanonicalObjectString>
    });
    assert_eq!(calls.load(Ordering::SeqCst),0);
    let worker=std::thread::Builder::new().stack_size(8388608).spawn(move || {
        let local=sync.local_view(); let restored=local.synchronized_reference().expect("real synchronized payload retains transferable metadata");
        let copied=restored.local_view();
        assert_eq!(copied.java_reference_identity() as usize,identity);
        assert_eq!(java_erased_any_class_known(&copied).unwrap(),class);
        assert_eq!(java_erased_any_object_string_result(&copied).unwrap().unwrap().units(),format!("{NAME}@1f").encode_utf16().collect::<Vec<u16>>().as_slice());
    }).unwrap();
    worker.join().unwrap();
    assert_eq!(calls.load(Ordering::SeqCst),1);
}
}
fn main(){original_reference_capability_probe::run();}
"#;
    let translation = crate::translate_source("import java.util.*; interface CapabilitySiteIface { Object get(); } interface OtherSiteIface { Object get(); } class OriginalReferenceRuntimeAnchor { static final List<String> values=new ArrayList<String>(); static boolean contains(String query){ return values.contains(query); } }");
    assert!(!translation.diagnostics.has_errors(), "{:?}", translation.diagnostics);
    let source=format!("{}\n{body}",translation.rust);
    let root=std::env::temp_dir().join(format!("java_original_reference_capability_{}_{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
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
    command.args(["--edition=2024","--crate-name","original_reference_capability_probe","-C","debuginfo=0","-C","debug-assertions=on","-C","overflow-checks=on"])
        .arg(&path).arg("-o").arg(&binary);
    for(name,library)in libraries { command.arg("--extern").arg(format!("{name}={}",library.display())); }
    let compiled=command.output().unwrap();assert!(compiled.status.success(),"{}; retained {}",String::from_utf8_lossy(&compiled.stderr),root.display());
    let run=std::process::Command::new(&binary).env("RUST_MIN_STACK","8388608").output().unwrap();
    assert!(run.status.success(),"{}; retained {}",String::from_utf8_lossy(&run.stderr),root.display());
    std::fs::remove_dir_all(root).unwrap();
}
