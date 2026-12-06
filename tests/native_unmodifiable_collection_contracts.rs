#[path = "common/mod.rs"]
mod common;

#[test]
fn native_unmodifiable_mutations_preserve_exception_state_evaluation_and_view_policy() {
    let source = include_str!("fixtures/NativeUnmodifiableCollectionProbe.java");
    common::verify_java_sources_zero_contract(
        "NativeUnmodifiableCollectionProbe",
        &[("tests/fixtures/NativeUnmodifiableCollectionProbe.java", source)],
    );
    let harness = r#"use translated::*;
mod unmodifiable_collection_probe {
    use super::*;
    trait Exit { fn code(self) -> i32; }
    impl Exit for i32 { fn code(self) -> i32 { self } }
    impl<E: std::fmt::Debug> Exit for Result<i32, E> {
        fn code(self) -> i32 { self.unwrap() }
    }
    #[derive(Clone)]
    struct PoisonSource;
    impl JavaSharedAllocationAccess for PoisonSource {
        type Value = JavaNativeCollection<i32>;
        fn java_read<R>(&self, _: impl FnOnce(&Self::Value) -> R) -> R {
            panic!("unmodifiable mutation inspected its source")
        }
        fn java_write<R>(&self, _: impl FnOnce(&mut Self::Value) -> R) -> R {
            panic!("unmodifiable mutation wrote its source")
        }
    }
    fn rejected<T>(result: Result<T, JavaException>) {
        let error = match result { Err(error) => error, Ok(_) => panic!("unmodifiable mutation succeeded") };
        assert_eq!(error.class_name(), "UnsupportedOperationException");
        assert!(error.get_message().is_none());
        assert!(error.get_cause().is_none());
    }
    fn rejects_before_source<B, H>(receiver: &H)
    where B: JavaNativeCollectionBacking<i32> + 'static,
          H: JavaSharedAllocationAccess<Value = JavaNativeCollectionStorage<i32, B>> + 'static,
    {
        rejected(java_native_collection_remove_all_projected_checked_result(receiver, &PoisonSource,
            |_: &i32, _: &i32| panic!("unmodifiable equals callback")));
        rejected(java_native_collection_retain_all_projected_checked_result(receiver, &PoisonSource,
            |_: &i32, _: &i32| panic!("unmodifiable equals callback")));
        rejected(java_native_collection_filter_membership_result(receiver, false,
            |_: &i32| panic!("unmodifiable membership callback")));
    }
    fn kernels() {
        use std::{rc::Rc, cell::RefCell, sync::{Arc, Mutex}};
        let local = Rc::new(RefCell::new(JavaNativeCollection::list(vec![1, 2, 3], true)));
        let sync = Arc::new(Mutex::new(JavaSyncNativeCollection::list(vec![2], true)));
        let local_view = Rc::new(RefCell::new(JavaNativeCollection::unmodifiable_from_local_collection(local.clone())));
        let sync_view = Arc::new(Mutex::new(JavaSyncNativeCollection::unmodifiable_from_sync_collection(sync.clone())));
        rejects_before_source(&local_view);
        rejects_before_source(&sync_view);
        assert!(java_native_collection_remove_all_projected_checked_result(&local, &sync,
            |left, right| Ok(left == right)).unwrap());
        assert_eq!(local.borrow().cloned_items(), vec![1, 3]);
        let destination = Arc::new(Mutex::new(JavaSyncNativeCollection::list(vec![1, 2, 3], true)));
        assert!(java_native_collection_retain_all_projected_checked_result(&destination, &local,
            |left, right| Ok(left == right)).unwrap());
        assert_eq!(destination.lock().unwrap().cloned_items(), vec![1, 3]);
        assert!(java_native_collection_filter_membership_result(&local, false, |value| {
            let _current_size = local.borrow().len(); // No allocation loan spans this callback.
            Ok(*value == 1)
        }).unwrap());
        assert_eq!(local.borrow().cloned_items(), vec![3]);
        let fixed = Rc::new(RefCell::new(JavaNativeCollection::list(vec![1], false)));
        assert!(!java_native_collection_retain_all_projected_checked_result(&fixed, &fixed,
            |left, right| Ok(left == right)).unwrap());
        assert!(java_native_collection_all_result(&destination, |value| Ok(*value > 0)).unwrap());
    }
    pub fn check() {
        assert_eq!(std::env::var("RUST_MIN_STACK").as_deref(), Ok("8388608"));
        unsafe {
            std::env::set_var("PATH", "");
            std::env::set_var("JAVA_HOME", "/__native_unmodifiable_no_jvm__");
        }
        JavaNativeClassOriginProfile::Jdk19OrdinaryClasspath.install().unwrap();
        java_class_initialization_register_current_thread_name("main".into());
        assert_eq!(NativeUnmodifiableCollectionProbe::run().code(), 0);
        kernels();
    }
}
fn main() { unmodifiable_collection_probe::check(); println!("0"); }
"#;
    let (observed, _) = common::cargo_observe_translated_batch_sources_with_original_analysis(
        "NativeUnmodifiableCollectionProbe",
        &[new_java2rust::BatchSource::new("NativeUnmodifiableCollectionProbe.java", source)],
        harness,
    );
    assert_eq!(observed.stdout, "0\n");
    assert_eq!(observed.stderr, "");
}
