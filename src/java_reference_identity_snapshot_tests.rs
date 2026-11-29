use super::*;

#[test]
fn legacy_reference_identity_snapshots_retain_actual_owner_without_payload_copy() {
    let body = r#"
mod reference_identity_snapshot_probe {
use super::*;
use std::rc::Rc;
use std::sync::{Arc,Mutex};
fn retain_numeric<T: JavaReferenceIdentity + Clone + std::any::Any>(original:T) -> JavaReferenceIdentitySnapshot {
    let identity=original.java_reference_identity();
    let legacy:Box<dyn std::any::Any>=Box::new(original.clone());
    assert_eq!(java_erased_reference_identity(legacy.as_ref()),Some(identity),"existing positive identity registry");
    let retained=java_try_retain_reference_identity(legacy.as_ref()).expect("existing native reference endpoint must remain supported");
    assert_eq!(retained.java_reference_identity(),identity);
    assert!(retained._owner.is::<T>(),"retain exact original header/view, never unbox or rebox");
    drop(legacy);drop(original);
    assert_eq!(retained.java_reference_identity(),identity);
    retained
}
struct InertNumber(Arc<()>);
impl JavaReferenceIdentity for InertNumber {
    fn java_reference_identity(&self)->*const () { Arc::as_ptr(&self.0).cast() }
}
impl JavaNumberAccess for InertNumber {
    fn int_value_result(&self)->Result<i32,JavaException>{panic!("identity invoked source intValue")}
    fn long_value_result(&self)->Result<i64,JavaException>{panic!("identity invoked source longValue")}
    fn float_value_result(&self)->Result<f32,JavaException>{panic!("identity invoked source floatValue")}
    fn double_value_result(&self)->Result<f64,JavaException>{panic!("identity invoked source doubleValue")}
    fn number_class(&self)->JavaClass<()>{panic!("identity invoked source class operation")}
    fn number_original_reference(&self)->Box<dyn std::any::Any>{panic!("identity invoked source original-reference operation")}
    fn number_original_reference_borrow(&self)->&dyn std::any::Any{panic!("identity invoked source original-reference borrow")}
}
fn numeric_references() {
    retain_numeric(JavaBoxedByte::new(1));
    retain_numeric(JavaBoxedShort::new(2));
    retain_numeric(JavaBoxedInteger::new(3));
    retain_numeric(JavaBoxedLong::new(4));
    retain_numeric(JavaBoxedFloat::new(5.0));
    retain_numeric(JavaBoxedDouble::new(6.0));
    for cached in [JavaBoxedInteger::value_of(7),JavaBoxedInteger::value_of(7)] {
        assert_eq!(retain_numeric(cached).java_reference_identity(),JavaBoxedInteger::value_of(7).java_reference_identity());
    }
    assert_eq!(retain_numeric(JavaBoxedLong::value_of(7)).java_reference_identity(),JavaBoxedLong::value_of(7).java_reference_identity());
    let fresh_a=retain_numeric(JavaBoxedInteger::new(7));
    let fresh_b=retain_numeric(JavaBoxedInteger::new(7));
    assert_ne!(fresh_a.java_reference_identity(),fresh_b.java_reference_identity(),"explicit constructors stay distinct from each other and cache");
    assert_ne!(fresh_a.java_reference_identity(),JavaBoxedInteger::value_of(7).java_reference_identity());
    let positive_zero=retain_numeric(JavaBoxedFloat::new(0.0));
    let negative_zero=retain_numeric(JavaBoxedFloat::new(-0.0));
    assert_ne!(positive_zero.java_reference_identity(),negative_zero.java_reference_identity());
    let double_positive_zero=retain_numeric(JavaBoxedDouble::new(0.0));
    let double_negative_zero=retain_numeric(JavaBoxedDouble::new(-0.0));
    assert_ne!(double_positive_zero.java_reference_identity(),double_negative_zero.java_reference_identity());
    let nan_a=retain_numeric(JavaBoxedDouble::new(f64::from_bits(0x7ff8000000000001)));
    let nan_b=retain_numeric(JavaBoxedDouble::new(f64::from_bits(0x7ff8000000000002)));
    assert_ne!(nan_a.java_reference_identity(),nan_b.java_reference_identity(),"NaN value equality cannot merge headers");
    let float_nan_a=retain_numeric(JavaBoxedFloat::new(f32::from_bits(0x7fc00001)));
    let float_nan_b=retain_numeric(JavaBoxedFloat::new(f32::from_bits(0x7fc00002)));
    assert_ne!(float_nan_a.java_reference_identity(),float_nan_b.java_reference_identity());

    let local_owner=Arc::new(());let local_weak=Arc::downgrade(&local_owner);
    let local=retain_numeric(JavaLocalNumber::from_source(InertNumber(local_owner.clone())));
    drop(local_owner);assert!(local_weak.upgrade().is_some());drop(local);assert!(local_weak.upgrade().is_none());
    let sync_owner=Arc::new(());let sync_weak=Arc::downgrade(&sync_owner);
    let sync=retain_numeric(JavaSyncNumber::from_source(InertNumber(sync_owner.clone())));
    drop(sync_owner);assert!(sync_weak.upgrade().is_some());drop(sync);assert!(sync_weak.upgrade().is_none());
    let nested_owner=Arc::new(());let nested_weak=Arc::downgrade(&nested_owner);
    let nested=JavaLocalNumber::from_source(JavaLocalNumber::from(JavaSyncNumber::from_source(InertNumber(nested_owner.clone()))));
    let retained=retain_numeric(nested);drop(nested_owner);
    assert!(nested_weak.upgrade().is_some());drop(retained);assert!(nested_weak.upgrade().is_none());
    let nullable:Option<Box<dyn std::any::Any>>=Some(Box::new(JavaBoxedLong::value_of(9)));
    let kept=nullable.as_ref().map(|header|java_try_retain_reference_identity(header.as_ref()).unwrap());
    assert_eq!(kept.unwrap().java_reference_identity(),JavaBoxedLong::value_of(9).java_reference_identity());
}
pub fn run() {
    numeric_references();
    struct Unknown(i32);
    assert!(java_try_retain_reference_identity(&Unknown(7)).is_none());
    assert!(java_try_retain_reference_identity(&7i32).is_none());
    assert!(java_try_retain_reference_identity(&JavaErasedValue::new(7i32)).is_none(),"opaque storage allocation is not Java reference identity");
    assert!(java_try_retain_reference_identity(&JavaErasedValue::new(Unknown(7))).is_none());
    assert!(java_try_retain_reference_identity(&JavaSyncErasedReference::new(7i32)).is_none());
    let opaque:Box<dyn std::any::Any>=Box::new(JavaErasedValue::new(Unknown(8)));
    assert!(java_try_retain_reference_identity(&opaque).is_none(),"transport does not upgrade opaque storage");
    assert!(java_try_retain_reference_identity(&"plain Rust payload".to_owned()).is_none());
    let absent:Option<Box<dyn std::any::Any>>=None;
    assert!(absent.as_ref().map(|value|java_try_retain_reference_identity(value.as_ref())).is_none());

    assert!(java_try_retain_reference_identity(&SnapshotOwner::new()).is_none(),"copied SOURCE payload is not an owning header");
    let original=Arc::new(Mutex::new(SnapshotOwner::new()));
    let weak=Arc::downgrade(&original);
    let identity=Arc::as_ptr(&original) as *const ();
    let legacy:Box<dyn std::any::Any>=Box::new(original.clone());
    let alias=java_try_retain_reference_identity(legacy.as_ref()).expect("actual SOURCE header registry");
    assert_eq!(alias.java_reference_identity(),identity);
    original.lock().unwrap().value=19;
    drop(original);drop(legacy);
    assert_eq!(weak.upgrade().unwrap().lock().unwrap().value,19,"snapshot retains original mutable allocation");
    drop(alias);assert!(weak.upgrade().is_none(),"snapshot owns, rather than leaks, original header");

    let owner=Rc::new(JavaPlainObject::new());let weak=Rc::downgrade(&owner);
    let header=JavaErasedValue::from_native_reference(owner.clone())
        .with_java_runtime_class(JavaClass::<()>::literal("java.lang.Object"))
        .with_java_canonical_object_string_projection(|| Box::new(JavaCanonicalObjectStringOperation::from_fn(|| panic!("identity retention must not invoke Java toString"))) as Box<dyn JavaCanonicalObjectString>);
    let identity=header.java_reference_identity();
    let legacy:Box<dyn std::any::Any>=Box::new(Box::new(header) as Box<dyn std::any::Any>);
    let kept=java_try_retain_reference_identity(&legacy).expect("nested existing complete header");
    assert_eq!(kept.java_reference_identity(),identity);
    let kept_header=kept._owner.downcast_ref::<JavaErasedValue>().unwrap();
    assert_eq!(kept_header.java_runtime_class().unwrap(),JavaClass::<()>::literal("java.lang.Object"));
    assert!(kept_header.source_interface_projection::<Box<dyn JavaCanonicalObjectString>>().is_some());
    assert!(kept_header.synchronized_reference().is_none(),"local owner never becomes Sync");
    drop(owner);drop(legacy);assert!(weak.upgrade().is_some());drop(kept);assert!(weak.upgrade().is_none());

    let sync=JavaSyncErasedReference::from_native_reference(Arc::new(JavaPlainObject::new()));
    let sync_identity=sync.java_reference_identity();
    let sync_kept=java_try_retain_reference_identity(&sync).expect("positive synchronized original identity");
    assert_eq!(sync_kept.java_reference_identity(),sync_identity);
    let copied=sync_kept._owner.downcast_ref::<JavaSyncErasedReference>().unwrap();
    assert_eq!(copied.java_reference_identity(),sync_identity);

    let text=JavaString::intern_literal("kept native string");
    let identity=text.java_reference_identity();
    let legacy:Box<dyn std::any::Any>=Box::new(text.clone());
    let kept=java_try_retain_reference_identity(legacy.as_ref()).expect("native identity String header");
    assert_eq!(kept.java_reference_identity(),identity);drop(legacy);
    assert_eq!(kept.java_reference_identity(),text.java_reference_identity());

    let array=java_register_local_array_class(Rc::new(std::cell::RefCell::new(vec![1i32,2])),"[I");
    let weak=Rc::downgrade(&array);let identity=Rc::as_ptr(&array) as *const ();
    let legacy:Box<dyn std::any::Any>=Box::new(array.clone());
    let kept=java_try_retain_reference_identity(legacy.as_ref()).expect("live registered array allocation");
    array.borrow_mut()[0]=9;drop(array);drop(legacy);
    assert_eq!(kept.java_reference_identity(),identity);
    assert_eq!(weak.upgrade().unwrap().borrow()[0],9,"no array element copy");
    drop(kept);assert!(weak.upgrade().is_none());
    let unregistered=Rc::new(std::cell::RefCell::new(vec![1i32,2]));
    assert!(java_try_retain_reference_identity(&unregistered).is_none(),"same Rust array-like type without actual birth evidence declines");
}
}
fn main(){reference_identity_snapshot_probe::run();}
"#;
    run_emitted_reference_probe(body);
}

#[test]
fn reference_identity_retention_reuses_exact_source_header_and_enum_inventory() {
    let parsed=crate::parser::parse_java_source("enum RetainedEnum { ONLY } class RetainedOwner { int value; }");
    assert!(!parsed.diagnostics.has_errors());
    let inventory=source_erased_object_reference_types(&[&parsed.program],&FactSet::default(),None);
    assert!(inventory.contains("RetainedEnum"),"enum wrappers already expose original singleton identity");
    assert!(inventory.contains("std::rc::Rc<RetainedOwner>"));
    assert!(inventory.contains("std::sync::Arc<RetainedOwner>"));
    assert!(!inventory.contains("RetainedOwner"),"Clone on a plain SOURCE payload grants no retention capability");
    assert!(!inventory.contains("String"));
    assert!(!inventory.contains("i32"));
}

#[test]
fn numeric_identity_retention_uses_same_eight_header_inventory_as_legacy_dispatch() {
    let actual=native_number_reference_runtime_types().collect::<Vec<_>>();
    assert_eq!(actual,vec!["JavaBoxedByte","JavaBoxedShort","JavaBoxedInteger","JavaBoxedLong","JavaBoxedFloat","JavaBoxedDouble","JavaLocalNumber","JavaSyncNumber"]);
    let item=java_erased_object_runtime_support_item_with_source_programs_facts_and_representations(&[],&[],&FactSet::default(),None,false);
    let crate::rust_ir::RustItem::Raw(text)=item else{panic!("actual runtime support item")};
    let retained=text.split("// java2rust: exact-native-reference-retention-begin").nth(1).unwrap()
        .split("// java2rust: exact-native-reference-retention-end").next().unwrap();
    let body=text.split("pub fn java_try_retain_reference_identity(").nth(1).unwrap();
    let native=body.find("// java2rust: exact-native-reference-retention-begin").unwrap();
    assert!(body.find("let identity = original.reference_identity?").unwrap() < native,
        "opaque erased headers must decline before exact native carrier lookup");
    assert!(body.find("if let Some(inner) = java_erased_reference_transport_inner(value)").unwrap() < native,
        "owning transport shells must be unwrapped before exact native carrier lookup");
    assert!(native < body.find("if let Some(original) = java_erased_known_reference_header(value)").unwrap(),
        "native identity must not ask a SOURCE projection to supply another header");
    for ty in actual {
        assert!(retained.contains(&format!("downcast_ref::<{ty}>()")),"missing existing native header {ty}");
    }
    assert!(!retained.contains("downcast_ref::<JavaBoxedNumber>()"),"do not expand exact old inventory");
    assert!(!retained.contains("primitive_value"));
    assert!(!retained.contains("number_original_reference"));
}

fn run_emitted_reference_probe(body: &str) {
    let translation = crate::translate_source("import java.util.*; class SnapshotOwner { int value; void set(int v){value=v;} } class SnapshotAnchor { static final List<String> values=new ArrayList<String>(); static final SnapshotOwner owner=new SnapshotOwner(); static boolean contains(String query){ return values.contains(query); } }");
    assert!(!translation.diagnostics.has_errors(), "{:?}", translation.diagnostics);
    let source=format!("{}\n{body}",translation.rust);
    let root=std::env::temp_dir().join(format!("java_reference_identity_snapshot_{}_{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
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
    command.args(["--edition=2024","--crate-name","reference_identity_snapshot_probe","-C","debuginfo=0","-C","debug-assertions=on","-C","overflow-checks=on"])
        .arg(&path).arg("-o").arg(&binary);
    for(name,library)in libraries { command.arg("--extern").arg(format!("{name}={}",library.display())); }
    let compiled=command.output().unwrap();assert!(compiled.status.success(),"{}; retained {}",String::from_utf8_lossy(&compiled.stderr),root.display());
    let run=std::process::Command::new(&binary).env("RUST_MIN_STACK","8388608").output().unwrap();
    assert!(run.status.success(),"{}; retained {}",String::from_utf8_lossy(&run.stderr),root.display());
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn native_throwable_erased_transport_retains_class_identity_cause_and_shared_state() {
    run_emitted_reference_probe(r#"
mod native_throwable_erased_probe {
    use super::*;
    pub fn run() {
        let cause = JavaException::new("IOException", "cause");
        let original = JavaException::with_cause("IllegalStateException", "state", cause.clone());
        let identity = original.reference_identity();
        let separate = JavaException::with_cause("IllegalStateException", "state", cause.clone());
        assert_ne!(separate.reference_identity(), identity, "equal payloads are not one live Throwable");
        let weak = std::sync::Arc::downgrade(&original.suppressed);
        let legacy: Box<dyn std::any::Any> = Box::new(original.clone());
        assert_eq!(java_erased_any_class(legacy.as_ref()).get_name(), "java.lang.IllegalStateException");
        assert_eq!(JavaReferenceIdentity::java_reference_identity(legacy.as_ref()), identity);
        assert_eq!(java_erased_reference_identity(legacy.as_ref()), Some(identity));
        let copied = java_clone_erased_object_ref(&legacy);
        assert!(copied.is::<JavaException>(), "copy retains exact internal header carrier");
        let kept = java_try_retain_reference_identity(&legacy).expect("actual native Throwable header");
        assert!(kept._owner.is::<JavaException>());
        assert_eq!(kept.java_reference_identity(), identity);
        drop(original);
        drop(legacy);
        assert!(weak.upgrade().is_some(), "copy/snapshot retain original state");
        let header = kept._owner.downcast_ref::<JavaException>().unwrap();
        let copy = copied.downcast_ref::<JavaException>().unwrap();
        assert_eq!(header.get_class().get_name(), "java.lang.IllegalStateException");
        assert_eq!(header.get_cause().unwrap().reference_identity(), cause.reference_identity());
        assert_eq!(copy.get_cause().unwrap().reference_identity(), cause.reference_identity());
        let suppressed = JavaException::new("Exception", "suppressed");
        header.add_suppressed_result(suppressed.clone()).unwrap();
        let seen = copy.get_suppressed();
        assert_eq!(seen.len(), 1);
        assert_eq!(seen[0].as_ref().unwrap().reference_identity(), suppressed.reference_identity());
        let nested: Box<dyn std::any::Any> = Box::new(copied);
        assert_eq!(java_erased_any_class(&nested).get_name(), "java.lang.IllegalStateException");
        assert_eq!(java_erased_reference_identity(&nested), Some(identity));
        assert_eq!(java_try_retain_reference_identity(&nested).unwrap().java_reference_identity(), identity);
        drop(nested);
        drop(kept);
        assert!(weak.upgrade().is_none(), "transport owns state without leaking it");
        struct ForeignException;
        assert!(java_erased_any_class_known(&ForeignException).is_none());
        assert!(java_erased_reference_identity(&ForeignException).is_none());
        assert!(java_try_retain_reference_identity(&ForeignException).is_none());
    }
}
fn main() { native_throwable_erased_probe::run(); }
"#);
}
