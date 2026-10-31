mod storage {
    include!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/src/java_erased_storage.rs"
    ));
}
use std::{
    cell::RefCell,
    rc::Rc,
    sync::{Arc, Mutex},
};
use storage::{JavaErasedStorage, JavaSyncErasedStorage};

#[path = "common/mod.rs"]
mod common;

struct NoClone {
    value: i32,
}

#[test]
fn local_erasure_retains_mutable_nonclone_owner_without_sync_promotion() {
    let owner = Rc::new(RefCell::new(NoClone { value: 1 }));
    let erased = JavaErasedStorage::local(owner.clone());
    let alias = erased.clone();
    assert_eq!(erased.identity_ptr(), alias.identity_ptr());
    assert!(erased.synchronized().is_none());
    let recovered = alias
        .as_any()
        .downcast_ref::<Rc<RefCell<NoClone>>>()
        .unwrap();
    assert!(Rc::ptr_eq(&owner, recovered));
    recovered.borrow_mut().value = 7;
    assert_eq!(owner.borrow().value, 7);
    drop(owner);
    drop(erased);
    assert_eq!(recovered.borrow().value, 7);
}

#[test]
fn synchronized_erasure_crosses_threads_and_returns_local_view_of_same_nonclone_owner() {
    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<JavaSyncErasedStorage>();
    let owner = Arc::new(Mutex::new(NoClone { value: 1 }));
    let erased = JavaSyncErasedStorage::new(owner.clone());
    let identity = erased.identity_ptr() as usize;
    let for_thread = erased.clone();
    std::thread::spawn(move || {
        assert_eq!(for_thread.identity_ptr() as usize, identity);
        for_thread
            .as_any()
            .downcast_ref::<Arc<Mutex<NoClone>>>()
            .unwrap()
            .lock()
            .unwrap()
            .value = 19;
    })
    .join()
    .unwrap();
    let local = erased.into_local();
    let alias = local.clone();
    assert_eq!(local.identity_ptr(), alias.identity_ptr());
    let synchronized = local.synchronized().unwrap();
    assert_eq!(synchronized.identity_ptr() as usize, identity);
    let recovered = alias
        .as_any()
        .downcast_ref::<Arc<Mutex<NoClone>>>()
        .unwrap();
    assert!(Arc::ptr_eq(&owner, recovered));
    assert_eq!(owner.lock().unwrap().value, 19);
}

#[test]
fn boxed_payloads_and_exclusive_mutation_preserve_allocation_rules() {
    let mut local = JavaErasedStorage::from_boxed_local(Box::new(NoClone { value: 3 }));
    let alias = local.clone();
    assert!(local.get_mut().is_none());
    drop(alias);
    local
        .get_mut()
        .unwrap()
        .downcast_mut::<NoClone>()
        .unwrap()
        .value = 5;
    assert_eq!(local.as_any().downcast_ref::<NoClone>().unwrap().value, 5);
    let boxed: Box<dyn std::any::Any + Send + Sync> = Box::new(NoClone { value: 6 });
    let mut local = JavaSyncErasedStorage::from_boxed(boxed).into_local();
    let alias = local.synchronized().unwrap();
    assert!(local.get_mut().is_none());
    drop(alias);
    local
        .get_mut()
        .unwrap()
        .downcast_mut::<NoClone>()
        .unwrap()
        .value = 8;
    assert_eq!(local.as_any().downcast_ref::<NoClone>().unwrap().value, 8);
}

#[test]
fn sync_constructor_rejects_local_payload_at_original_typed_boundary() {
    use std::{
        fs,
        process::Command,
        time::{SystemTime, UNIX_EPOCH},
    };
    let base = std::env::temp_dir().join(format!(
        "java2rust-erased-domain-reject-{}",
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&base).unwrap();
    let source = base.join("reject.rs");
    let runtime =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/java_erased_storage.rs");
    fs::write(&source,format!("include!({runtime:?});\nfn main() {{ let _ = JavaSyncErasedStorage::new(std::rc::Rc::new(std::cell::RefCell::new(1))); }}\n")).unwrap();
    let result = Command::new("rustc")
        .arg("--edition=2024")
        .arg(&source)
        .arg("-o")
        .arg(base.join("reject"))
        .output()
        .unwrap();
    assert!(
        !result.status.success(),
        "local payload unexpectedly accepted"
    );
    let errors = String::from_utf8(result.stderr).unwrap();
    assert!(
        errors.contains("Send") && errors.contains("Sync") && errors.contains("Rc<RefCell"),
        "{errors}"
    );
    fs::remove_dir_all(base).unwrap();
}

#[test]
fn emitted_erasure_keeps_synchronized_payload_and_native_reference_identity() {
    let translation = new_java2rust::translate_source(
        "class ErasedStorageDomainProbe { static Object keep(Object value) { return value; } }",
    );
    assert!(
        !translation.diagnostics.has_errors(),
        "{:?}",
        translation.diagnostics
    );
    common::cargo_test_generated_modules(
        "erased_storage_domains",
        vec![common::GeneratedCrateModule {
            name: "fixture",
            rust: translation.rust,
            tests: r#"
struct NoClone { value:std::sync::atomic::AtomicI32 }
#[test] fn synchronized_payload_moves_then_projects_locally_without_copying_owner() {
    let owner=std::sync::Arc::new(NoClone {value:std::sync::atomic::AtomicI32::new(1)});
    let storage=JavaSyncErasedStorage::new(owner.clone());
    let fallback_identity=storage.identity_ptr() as usize;
    let storage=std::thread::spawn(move|| {
        storage.as_any().downcast_ref::<std::sync::Arc<NoClone>>().unwrap().value.store(23,std::sync::atomic::Ordering::SeqCst);
        storage
    }).join().unwrap();
    let erased=JavaErasedValue::from_synchronized_storage(storage);
    assert_eq!(erased.java_reference_identity() as usize,fallback_identity);
    let forwarded=JavaErasedValue::new(erased.clone());
    assert_eq!(forwarded.java_reference_identity(),erased.java_reference_identity());
    let recovered=java_retarget_erased_generic_value_result::<_,std::sync::Arc<NoClone>>(forwarded).unwrap();
    assert!(std::sync::Arc::ptr_eq(&owner,&recovered));
    assert_eq!(recovered.value.load(std::sync::atomic::Ordering::SeqCst),23);
}
#[test] fn native_numeric_header_identity_survives_synchronized_payload_and_local_object_views() {
    let original=JavaBoxedInteger::value_of(192);
    let storage=JavaSyncErasedStorage::new(original.clone());
    let storage=std::thread::spawn(move||storage).join().unwrap();
    let erased=JavaErasedValue::from_synchronized_storage(storage);
    assert_eq!(erased.java_reference_identity(),original.java_reference_identity());
    let recovered=java_retarget_erased_generic_value_result::<_,JavaBoxedInteger>(erased.clone()).unwrap();
    assert_eq!(recovered.java_reference_identity(),original.java_reference_identity());
    let wrong=java_retarget_erased_generic_value_result::<_,JavaBoxedLong>(erased);
    assert!(wrong.is_err());
}
"#,
        }],
    );
}

#[test]
fn synchronized_reference_facets_stay_lazy_live_and_transferable() {
    let translation = new_java2rust::translate_source(
        "class SyncFacetProbe { static Object keep(Object value) { return value; } }",
    );
    assert!(
        !translation.diagnostics.has_errors(),
        "{:?}",
        translation.diagnostics
    );
    common::cargo_test_generated_modules(
        "sync_erased_facets",
        vec![common::GeneratedCrateModule {
            name: "fixture",
            rust: translation.rust,
            tests: r#"
use std::sync::{Arc,Mutex,atomic::{AtomicUsize,Ordering}};
struct IterableOwner { values:Mutex<Vec<i32>>, view_builds:AtomicUsize, iterator_calls:AtomicUsize }
fn iterable_reference(owner:Arc<IterableOwner>)->JavaSyncErasedReference {
    let factory_owner=owner.clone();
    JavaSyncErasedReference::from_native_reference(owner)
        .with_reference_array_projection(JavaSyncErasedProjection::Absent)
        .with_iterable_projection(JavaSyncErasedProjection::from_factory(move|| {
            factory_owner.view_builds.fetch_add(1,Ordering::SeqCst);
            let original=factory_owner.clone();let identity=original.java_reference_identity();
            Ok(JavaErasedIterableView::from_factory(identity,move|| {
                original.iterator_calls.fetch_add(1,Ordering::SeqCst);
                assert!(original.values.try_lock().is_ok());
                let cursor=std::rc::Rc::new(std::cell::Cell::new(0usize));
                let h=cursor.clone();let n=cursor.clone();let h_owner=original.clone();let n_owner=original.clone();
                Ok(JavaErasedIterator::from_operations(
                    move||Ok(h.get()<h_owner.values.lock().unwrap().len()),
                    move|| {
                        let value=n_owner.values.lock().unwrap().get(n.get()).copied()
                            .ok_or_else(||JavaException::new("NoSuchElementException",String::new()))?;
                        n.set(n.get()+1);Ok(Some(Box::new(JavaBoxedInteger::value_of(value))))
                    },
                    ||Err(JavaException::new("UnsupportedOperationException","read-only iterator".to_owned()))))
            }))
        }))
}
#[test] fn iterable_views_and_cursor_aliases_keep_the_original_nonclone_owner() {
    fn send_sync<T:Send+Sync>(){} send_sync::<JavaSyncErasedReference>();
    let owner=Arc::new(IterableOwner {values:Mutex::new(vec![11,22]),view_builds:AtomicUsize::new(0),iterator_calls:AtomicUsize::new(0)});
    let reference=iterable_reference(owner.clone());let identity=reference.java_reference_identity();
    let forwarded=JavaSyncErasedReference::new(reference.clone());assert_eq!(identity,forwarded.java_reference_identity());
    let reference=std::thread::spawn(move|| {
        let local=JavaErasedValue::new(forwarded);
        assert!(java_erased_iterable_type_test_result(Some(&local)).unwrap());
        assert!(!java_reference_array_type_test_result(Some(&local)).unwrap());
        local.synchronized_reference().unwrap()
    }).join().unwrap();
    assert_eq!(owner.view_builds.load(Ordering::SeqCst),0);
    assert_eq!(owner.iterator_calls.load(Ordering::SeqCst),0);
    let boxed=JavaErasedValue::from_boxed_object(Box::new(reference.clone()));
    assert_eq!(boxed.java_reference_identity(),identity);
    assert!(boxed.synchronized_reference().is_some());
    let view=java_erased_iterable_cast_result(Some(&reference)).unwrap().unwrap();
    assert_eq!(view.java_reference_identity(),identity);assert_eq!(owner.view_builds.load(Ordering::SeqCst),1);
    assert_eq!(owner.iterator_calls.load(Ordering::SeqCst),0);
    let iterator=view.iterator_result().unwrap();let alias=iterator.clone();
    for (cursor,expected) in [(&iterator,11),(&alias,22)] {
        let value=cursor.next_result().unwrap().unwrap();
        assert_eq!(value.downcast_ref::<JavaBoxedInteger>().unwrap().primitive_value(),expected);
    }
    assert!(!iterator.has_next_result().unwrap());owner.values.lock().unwrap().push(33);
    assert!(alias.has_next_result().unwrap());assert!(alias.next_result().unwrap().is_some());
    assert!(iterator.next_result().is_err());assert!(iterator.remove_result().is_err());
    assert_eq!(owner.iterator_calls.load(Ordering::SeqCst),1);
    let local_only=boxed.with_iterable_projection(JavaErasedIterableProjection::Present(view));
    assert!(local_only.synchronized_reference().is_none());
}
#[test] fn array_views_keep_runtime_class_live_elements_and_checked_stores_across_threads() {
    let owner=java_register_sync_array_class(Arc::new(Mutex::new(vec![Some(JavaString::fresh("old")),None])),"[Ljava.lang.String;");
    let builds=Arc::new(AtomicUsize::new(0));let factory_owner=owner.clone();let count=builds.clone();
    let reference=JavaSyncErasedReference::from_native_reference(owner.clone())
        .with_iterable_projection(JavaSyncErasedProjection::Absent)
        .with_reference_array_projection(JavaSyncErasedProjection::from_factory(move|| {
            count.fetch_add(1,Ordering::SeqCst);
            let encode_owner=factory_owner.clone();let decode_owner=factory_owner.clone();
            JavaReferenceArrayView::from_shared_array(factory_owner.clone(),|value|value.clone(),
                move|value| { assert!(encode_owner.try_lock().is_ok());value.map(|v|Box::new(v) as Box<dyn std::any::Any>) },
                move|value| { assert!(decode_owner.try_lock().is_ok());value.map(|v|v.downcast::<JavaString>().map(|v|*v)
                    .map_err(|_|JavaException::new("ClassCastException","String".to_owned()))).transpose() }
            )?.ok_or_else(||JavaException::new("ClassCastException","missing array metadata".to_owned()))
        }));
    let reference=std::thread::spawn(move|| {
        let local=JavaErasedValue::new(reference);
        assert!(java_reference_array_type_test_result(Some(&local)).unwrap());
        local.synchronized_reference().unwrap()
    }).join().unwrap();
    assert_eq!(builds.load(Ordering::SeqCst),0);
    let view={let _held=owner.lock().unwrap();java_reference_array_cast_result(Some(&reference)).unwrap().unwrap()};
    assert_eq!(builds.load(Ordering::SeqCst),1);assert_eq!(view.runtime_class(),"[Ljava.lang.String;");
    assert_eq!(view.java_reference_identity(),reference.java_reference_identity());
    assert_eq!(java_erased_any_class_known(&reference).unwrap().get_name(),"[Ljava.lang.String;");
    let replacement=JavaString::fresh("new");view.set_result(0,Some(Box::new(replacement.clone()))).unwrap();
    assert!(owner.lock().unwrap()[0].as_ref().unwrap().java_identity_eq(&replacement));
    assert!(view.get_result(1).unwrap().is_none());
    assert!(view.get_result(-1).is_err());assert!(view.set_result(0,Some(Box::new(JavaBoxedInteger::value_of(3)))).is_err());
    let read=view.get_result(0).unwrap().unwrap();assert!(read.downcast_ref::<JavaString>().unwrap().java_identity_eq(&replacement));
    assert!(reference.local_view().synchronized_reference().is_some());
}
#[test] fn unknown_absent_and_failed_cast_metadata_do_not_call_factories_during_type_tests() {
    let counts=Arc::new(AtomicUsize::new(0));let counted=counts.clone();
    let projection:JavaSyncErasedProjection<JavaErasedIterableView>=JavaSyncErasedProjection::from_factory(move|| {
        counted.fetch_add(1,Ordering::SeqCst);Err(JavaException::new("IllegalStateException","failed metadata projection".to_owned()))
    });
    assert_eq!(projection.type_test(),Some(true));assert_eq!(counts.load(Ordering::SeqCst),0);
    assert!(projection.try_cast("Iterable").unwrap().is_err());assert_eq!(counts.load(Ordering::SeqCst),1);
    let unknown:JavaSyncErasedProjection<JavaErasedIterableView>=JavaSyncErasedProjection::Unknown;
    assert_eq!(unknown.type_test(),None);assert!(unknown.try_cast("Iterable").is_none());
    let absent:JavaSyncErasedProjection<JavaErasedIterableView>=JavaSyncErasedProjection::Absent;
    assert_eq!(absent.type_test(),Some(false));assert!(absent.try_cast("Iterable").unwrap().is_err());
}
"#,
        }],
    );
}

#[test]
fn synchronized_projection_rejects_local_captured_callback_owner() {
    use std::{
        fs,
        process::Command,
        time::{SystemTime, UNIX_EPOCH},
    };
    let base = std::env::temp_dir().join(format!(
        "java2rust-sync-facet-reject-{}",
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&base).unwrap();
    let runtime = include_str!("../src/java_sync_erased_reference.rs");
    let generic = runtime
        .split("/// Complete synchronized payload")
        .next()
        .unwrap();
    let source = base.join("reject.rs");
    fs::write(
        &source,
        format!(
            r#"
struct JavaException;
impl JavaException {{ fn new(_: &str, _: String)->Self {{ Self }} }}
{generic}
fn main() {{
    let local=std::rc::Rc::new(std::cell::Cell::new(1));
    let _=JavaSyncErasedProjection::<()>::from_factory(move|| {{ local.set(2);Ok(()) }});
}}
"#
        ),
    )
    .unwrap();
    let output = Command::new("rustc")
        .arg("--edition=2024")
        .arg(&source)
        .arg("-o")
        .arg(base.join("reject"))
        .output()
        .unwrap();
    let errors = String::from_utf8(output.stderr).unwrap();
    assert!(!output.status.success());
    assert!(
        errors.contains("Send") && errors.contains("Sync") && errors.contains("Rc<Cell"),
        "{errors}"
    );
    assert!(
        !errors.contains("cannot find"),
        "unrelated missing-runtime error: {errors}"
    );
    fs::remove_dir_all(base).unwrap();
}
