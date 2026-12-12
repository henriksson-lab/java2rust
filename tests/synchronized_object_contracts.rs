#[path = "common/mod.rs"]
mod common;

#[test]
fn erased_array_headers_keep_live_cast_facets_and_checked_stores() {
    std::thread::Builder::new()
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            common::verify_java_fixture_zero_contract(
                "synchronized_array_object",
                "SynchronizedArrayObjectProbe",
                "tests/fixtures/SynchronizedArrayObjectProbe.java",
                include_str!("fixtures/SynchronizedArrayObjectProbe.java"),
                r#"
trait Value { fn value(self) -> i32; }
impl Value for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> Value for Result<i32, E> {
    fn value(self) -> i32 { self.unwrap() }
}
#[test] fn original_java_array_alias_cast_and_store_contracts() {
    JavaNativeClassOriginProfile::Jdk19OrdinaryClasspath.install().expect("explicit JDK19 classpath origin profile");
    assert_eq!(SynchronizedArrayObjectProbe::run().value(), 0);
}
#[test] fn generic_array_view_erasure_keeps_original_operation_capabilities() {
    let owner = java_register_sync_array_class(std::sync::Arc::new(std::sync::Mutex::new(
        vec![Some(JavaString::fresh("value"))])), "[Ljava.lang.String;");
    let original = java_erase_sync_final_reference_array(owner.clone());
    let local = java_reference_array_cast_result(Some(&original)).unwrap().unwrap();
    let sync = JavaSyncReferenceArrayView::from_local_view(&local).unwrap();
    let identity = owner.java_reference_identity();
    let carriers = [
        JavaErasedValue::new(local.clone()),
        JavaErasedValue::from_boxed_object(Box::new(local.clone())),
        JavaErasedValue::from_native_reference(local),
        JavaErasedValue::new(sync.clone()),
        JavaErasedValue::from_boxed_object(Box::new(sync.clone())),
        JavaErasedValue::from_native_reference(sync.clone()),
        JavaErasedValue::from_synchronized_storage(JavaSyncErasedStorage::new(sync.clone())),
        JavaSyncErasedReference::from_storage(JavaSyncErasedStorage::new(sync.clone())).local_view(),
        JavaSyncErasedReference::from_native_reference(sync.clone()).local_view(),
        JavaSyncErasedReference::new(sync).local_view(),
    ];
    for carrier in carriers {
        let view = java_reference_array_cast_result(Some(&carrier)).unwrap().unwrap();
        assert_eq!(view.java_reference_identity(), identity);
        view.set_result(0, Some(Box::new(JavaString::fresh("alias")))).unwrap();
        assert_eq!(owner.lock().unwrap()[0].as_ref().unwrap().to_string(), "alias".into());
        assert_eq!(view.set_result(0, Some(Box::new(JavaBoxedInteger::new(8)))).unwrap_err().class_name(), "ArrayStoreException");
    }
    let local_owner = java_register_local_array_class(std::rc::Rc::new(std::cell::RefCell::new(
        vec![Some(JavaString::fresh("local"))])), "[Ljava.lang.String;");
    let original = java_erase_local_final_reference_array(local_owner.clone());
    let local = java_reference_array_cast_result(Some(original.as_ref())).unwrap().unwrap();
    for carrier in [JavaErasedValue::new(local.clone()),
        JavaErasedValue::from_boxed_object(Box::new(local.clone())),
        JavaErasedValue::from_native_reference(local)] {
        assert!(carrier.synchronized_reference().is_none());
        let view = java_reference_array_cast_result(Some(&carrier)).unwrap().unwrap();
        assert_eq!(view.java_reference_identity(), local_owner.java_reference_identity());
        view.set_result(0, None).unwrap();
        assert!(local_owner.borrow()[0].is_none());
    }
}
#[test] fn synchronized_array_view_transfers_the_original_owner_and_checks_stores() {
    let owner = java_register_sync_array_class(std::sync::Arc::new(std::sync::Mutex::new(
        vec![Some(JavaString::fresh("before")), None])), "[Ljava.lang.String;");
    let original = java_erase_sync_final_reference_array(owner.clone());
    let local = java_reference_array_cast_result(Some(&original)).unwrap().unwrap();
    let view = JavaSyncReferenceArrayView::from_local_view(&local).unwrap();
    fn transferable<T: Send + Sync>(_: &T) {}
    transferable(&view);
    let identity = owner.java_reference_identity() as usize;
    let before_identity = owner.lock().unwrap()[0].as_ref().unwrap().java_reference_identity() as usize;
    assert_eq!(view.java_reference_identity() as usize, identity);
    assert_eq!(view.runtime_class(), "[Ljava.lang.String;");
    assert_eq!(view.length(), 2);
    let moved = std::thread::spawn(move || {
        let before = view.get_sync_result(0).unwrap().unwrap();
        let after = JavaSyncErasedReference::from_native_reference(JavaString::fresh("after"));
        view.set_sync_result(0, Some(after)).unwrap();
        assert!(view.get_sync_result(1).unwrap().is_none());
        let wrong = JavaSyncErasedReference::from_native_reference(JavaBoxedInteger::new(7));
        assert_eq!(view.set_sync_result(1, Some(wrong)).unwrap_err().class_name(), "ArrayStoreException");
        assert_eq!(view.get_result(-1).unwrap_err().class_name(), "ArrayIndexOutOfBoundsException");
        assert_eq!(view.get_result(2).unwrap_err().class_name(), "ArrayIndexOutOfBoundsException");
        (view, before)
    }).join().unwrap();
    assert_eq!(moved.0.java_reference_identity() as usize, identity);
    assert_eq!(moved.1.java_reference_identity() as usize, before_identity);
    assert_eq!(java_erased_reference_identity(&moved.0).unwrap() as usize, identity);
    let reread = java_reference_array_cast_result(Some(&moved.0)).unwrap().unwrap();
    assert_eq!(reread.java_reference_identity() as usize, identity);
    assert_eq!(owner.lock().unwrap()[0].as_ref().unwrap().to_string(), "after".into());
    assert!(owner.lock().unwrap()[1].is_none());
    let local_owner = java_register_local_array_class(std::rc::Rc::new(std::cell::RefCell::new(
        vec![Some(JavaString::fresh("local"))])), "[Ljava.lang.String;");
    let local_original = java_erase_local_final_reference_array(local_owner);
    let local_only = java_reference_array_cast_result(Some(local_original.as_ref())).unwrap().unwrap();
    assert_eq!(JavaSyncReferenceArrayView::from_local_view(&local_only).unwrap_err().class_name(), "ClassCastException");
    assert!(java_sync_reference_array_cast_result(None).unwrap().is_none());
    let integers = java_register_sync_array_class(std::sync::Arc::new(std::sync::Mutex::new(vec![1i32])), "[I");
    let primitive = java_erase_sync_primitive_array_reference(integers);
    assert_eq!(java_sync_reference_array_cast_result(Some(&primitive)).unwrap_err().class_name(), "ClassCastException");
}
"#,
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn erased_domains_cross_generic_calls_escaping_results_and_reentrant_dispatch() {
    std::thread::Builder::new()
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            common::verify_java_fixture_zero_contract(
                "synchronized_object_flow",
                "SynchronizedObjectFlowProbe",
                "tests/fixtures/SynchronizedObjectFlowProbe.java",
                include_str!("fixtures/SynchronizedObjectFlowProbe.java"),
                r#"
trait Value { fn value(self) -> i32; }
impl Value for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> Value for Result<i32, E> {
    fn value(self) -> i32 { self.unwrap() }
}
#[test] fn original_java_mutation_alias_null_and_callback_contracts() {
    assert_eq!(SynchronizedObjectFlowProbe::run().value(), 0);
}
"#,
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn process_wide_erased_references_keep_the_original_mutable_owner() {
    std::thread::Builder::new()
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            common::verify_java_fixture_zero_contract(
                "synchronized_object_boundary",
                "SynchronizedObjectBoundaryProbe",
                "tests/fixtures/SynchronizedObjectBoundaryProbe.java",
                include_str!("fixtures/SynchronizedObjectBoundaryProbe.java"),
                r#"
trait Value { fn value(self) -> i32; }
impl Value for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> Value for Result<i32, E> {
    fn value(self) -> i32 { self.unwrap() }
}
#[test] fn original_java_identity_and_mutation_contract() {
    assert_eq!(SynchronizedObjectBoundaryProbe::run().value(), 0);
    let header = SynchronizedObjectBoundaryProbe::retained();
    fn transferable<T: Send + Sync>(_: &T) {}
    transferable(&header);
    let identity = JavaReferenceIdentity::java_reference_identity(&header) as usize;
    let observed = std::thread::spawn(move || {
        (JavaReferenceIdentity::java_reference_identity(&header) as usize,
            java_checked_value_hash_code(&header).unwrap())
    }).join().unwrap();
    assert_eq!(observed, (identity, 3));
}
"#,
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn platform_object_spelling_keeps_class_method_and_constructor_binders_lexical() {
    std::thread::Builder::new()
        .stack_size(8 * 1024 * 1024)
        .spawn(|| {
            common::verify_java_fixture_zero_contract(
                "scoped_object_binding",
                "ScopedObjectBindingProbe",
                "tests/fixtures/ScopedObjectBindingProbe.java",
                include_str!("fixtures/ScopedObjectBindingProbe.java"),
                r#"
trait Value { fn value(self) -> i32; }
impl Value for i32 { fn value(self) -> i32 { self } }
impl<E: std::fmt::Debug> Value for Result<i32, E> {
    fn value(self) -> i32 { self.unwrap() }
}
#[test] fn original_java_lexical_types_and_reference_values() {
    assert_eq!(ScopedObjectBindingProbe::run().value(), 0);
}
"#,
            );
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn synchronized_local_object_keeps_reentrant_and_labeled_completion() {
    let source = r#"
public class NativePlainObjectMonitorProbe {
    public static int run() {
        final Object monitor = new Object();
        int total = 0;
        scan: while (total < 2) {
            synchronized (monitor) {
                total++;
                if (total == 1) {
                    continue scan;
                }
                break scan;
            }
        }
        synchronized (monitor) {
            synchronized (monitor) {
                return total + 5;
            }
        }
    }
}
"#;
    let (observed, _) = common::cargo_observe_translated_batch_sources_with_original_analysis(
        "native_plain_object_monitor_control",
        &[new_java2rust::BatchSource::new("NativePlainObjectMonitorProbe.java", source)],
        r#"
trait Completion { fn checked_value(self) -> i32; }
impl Completion for i32 { fn checked_value(self) -> i32 { self } }
impl Completion for Result<i32, translated::JavaException> {
    fn checked_value(self) -> i32 { self.unwrap() }
}
fn main() {
    println!("{}", translated::NativePlainObjectMonitorProbe::run().checked_value());
}
"#,
    );
    assert_eq!(observed.stdout, "7\n");
    assert!(observed.stderr.is_empty(), "{}", observed.stderr);
}
