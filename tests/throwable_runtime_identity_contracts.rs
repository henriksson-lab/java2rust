#[path = "common/mod.rs"]
mod common;

#[test]
fn native_throwable_identity_and_shared_suppression_preserve_completion_and_panic_abi() {
    common::cargo_run_translated_batch_sources(
        "native_throwable_runtime_identity",
        &[new_java2rust::BatchSource::new(
            "ThrowableRuntimeInventory.java",
            "class ThrowableRuntimeInventory { static Exception value() { return new Exception(\"inventory\"); } }",
        )],
        r#"
mod throwable_runtime_probe {
    use translated::*;
    fn send_sync<T: Send + Sync>() {}
    fn id(value: &JavaException) -> usize { value.reference_identity() as usize }
    struct SourceOwner { base: JavaException, value: i32 }
    struct OtherOwner;
    fn original_owner_seam() {
        use std::sync::{Arc,Mutex};
        let base=JavaException::new("Exception","source base");
        let owner=Arc::new(Mutex::new(SourceOwner{base:base.clone(),value:7}));
        let weak=Arc::downgrade(&owner);
        let original_identity=Arc::as_ptr(&owner) as usize;
        let exported={owner.lock().unwrap().base.clone()}.with_original_source_owner(owner.clone());
        assert_eq!(id(&exported),original_identity);
        assert!(base.cloned_original_source_owner::<Arc<Mutex<SourceOwner>>>().is_none(),"embedded base never points back to its SOURCE owner");
        assert!(exported.cloned_original_source_owner::<Arc<Mutex<OtherOwner>>>().is_none(),"exact header type only");
        assert!(exported.cloned_original_source_owner::<SourceOwnerMarker>().is_none());
        let recovered=exported.cloned_original_source_owner::<Arc<Mutex<SourceOwner>>>().unwrap();
        assert!(Arc::ptr_eq(&owner,&recovered));
        recovered.lock().unwrap().value=23;
        assert_eq!(owner.lock().unwrap().value,23,"recovery retains original mutable payload");
        let repeated=base.clone().with_original_source_owner(owner.clone());
        assert_eq!(repeated,exported,"separate exported views of same owner compare identical");
        let alias=exported.clone();
        let wrapper=JavaException::from_cause_constructor("Exception",Some(alias.clone()));
        let cause=wrapper.get_cause().unwrap();
        assert_eq!(id(&cause),original_identity);
        assert_ne!(id(&wrapper),original_identity,"wrapper is a separate native birth");
        assert!(Arc::ptr_eq(&owner,&cause.cloned_original_source_owner::<Arc<Mutex<SourceOwner>>>().unwrap()));
        let suppressed=JavaException::new("Exception","source suppressed");
        cause.add_suppressed(suppressed.clone());
        assert_eq!(base.get_suppressed(),vec![Some(suppressed)]);
        assert_eq!(base.add_suppressed_result(exported.clone()).unwrap_err().class_name(),"IllegalArgumentException","owner-free base recognizes its exported alias");
        assert_eq!(exported.add_suppressed_result(base.clone()).unwrap_err().class_name(),"IllegalArgumentException");
        assert_eq!(base.get_suppressed().len(),1,"self-suppression creates no owner back-edge");
        let worker=std::thread::Builder::new().stack_size(8388608).spawn(move || {
            let source=alias.cloned_original_source_owner::<Arc<Mutex<SourceOwner>>>().unwrap();
            source.lock().unwrap().value=31;
            alias
        }).unwrap().join().unwrap();
        assert_eq!(id(&worker),original_identity);
        assert_eq!(owner.lock().unwrap().value,31);
        let payload=worker.clone();
        let panic=std::panic::catch_unwind(std::panic::AssertUnwindSafe(move ||std::panic::panic_any(payload))).unwrap_err();
        let panicked=*panic.downcast::<JavaException>().unwrap();
        assert_eq!(id(&panicked),original_identity);
        assert!(panicked.cloned_original_source_owner::<Arc<Mutex<SourceOwner>>>().is_some());
        drop(owner);drop(recovered);drop(exported);drop(repeated);drop(cause);drop(worker);drop(panicked);
        assert!(weak.upgrade().is_some(),"wrapper cause keeps original owner alive");
        let final_cause=wrapper.get_cause().unwrap();drop(wrapper);
        assert!(weak.upgrade().is_some(),"cloned cause keeps original owner alive");
        drop(final_cause);
        assert!(weak.upgrade().is_none(),"exported cap releases owner; embedded base/core has no strong back-edge");
        assert_eq!(base.get_suppressed().len(),1,"native state survives independently of source owner");
    }
    #[derive(Clone)] struct SourceOwnerMarker;
    pub fn run() {
        original_owner_seam();
        send_sync::<JavaException>();
        let original=JavaException::new("Exception", "original");
        let identity=id(&original);
        let alias=original.clone();
        assert_eq!(id(&alias),identity);
        assert_eq!(original,alias,"clones are aliases of one Java Throwable");
        assert_ne!(original,JavaException::new("Exception","original"),"message/class equality is not identity");
        let wrapper=JavaException::from_cause_constructor("Exception",Some(alias.clone()));
        assert_ne!(id(&wrapper),identity,"wrapping creates one distinct Throwable");
        assert_eq!(id(wrapper.cause().unwrap()),identity,"borrowed cause API retains identity");
        let cause=wrapper.get_cause().unwrap();
        assert_eq!(id(&cause),identity);
        let first=JavaException::new("IllegalArgumentException","first");
        cause.add_suppressed(first.clone());
        let old_snapshot=original.get_suppressed();
        assert_eq!(old_snapshot,vec![Some(first.clone())]);
        let second=JavaException::new("IllegalStateException","second");
        alias.add_suppressed(second.clone());
        assert_eq!(original.get_suppressed(),vec![Some(first.clone()),Some(second.clone())]);
        assert_eq!(wrapper.get_cause().unwrap().get_suppressed(),original.get_suppressed());
        assert_eq!(old_snapshot.len(),1,"getSuppressed returns an independent array snapshot");
        let mut changed_snapshot=original.get_suppressed();
        changed_snapshot.clear();
        assert_eq!(original.get_suppressed().len(),2,"mutating returned array does not mutate Throwable");
        assert_eq!(id(&original),identity,"suppression cannot change identity");
        let selected=wrapper.clone().cause_or_self_if_instance(&["Exception"]);
        assert_eq!(id(&selected),identity,"cause selection preserves selected object");
        let retained=wrapper.clone().cause_or_self_if_instance(&["IOException"]);
        assert_eq!(id(&retained),id(&wrapper));
        let retagged=alias.clone().with_runtime_class_info("IllegalArgumentException","java.lang.IllegalArgumentException");
        assert_eq!(id(&retagged),identity,"metadata views retain identity");
        assert_eq!(retagged.class_name(),"IllegalArgumentException");
        assert!(retagged.is_instance(&["RuntimeException"]));
        assert_eq!(retagged.get_message(),original.get_message());
        let _borrowed_message=original.message();
        let fresh_with_cause=JavaException::with_cause("Exception","wrapper",original.clone());
        assert_ne!(id(&fresh_with_cause),identity);
        assert_eq!(id(&fresh_with_cause.get_cause().unwrap()),identity);
        let rendered=format!("{:?} {}",original,original);
        assert!(rendered.contains("suppressed") && rendered.contains("IllegalArgumentException") && rendered.contains("IllegalStateException"));
        original.add_suppressed(JavaException::new("Exception","after formatting"));
        assert_eq!(original.get_suppressed().len(),3,"formatting releases suppression state loan");
        let self_error=original.add_suppressed_result(original.clone()).unwrap_err();
        assert_eq!(self_error.class_name(),"IllegalArgumentException");
        assert_eq!(original.get_suppressed().len(),3,"self-suppression declines without a cycle or mutation");

        let shared=original.clone();
        let worker=std::thread::Builder::new().stack_size(8388608).spawn(move || {
            assert_eq!(id(&shared),identity);
            shared.add_suppressed(JavaException::new("Exception","worker"));
            shared
        }).unwrap().join().unwrap();
        assert_eq!(worker,original);
        assert_eq!(original.get_suppressed().len(),4,"cross-thread alias uses shared synchronized state");
        let payload=original.clone();
        let caught=std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || std::panic::panic_any(payload))).unwrap_err();
        let recovered=*caught.downcast::<JavaException>().expect("real JavaException panic payload");
        assert_eq!(id(&recovered),identity);
        recovered.add_suppressed(JavaException::new("Exception","after panic"));
        assert_eq!(original.get_suppressed().len(),5,"panic completion keeps original shared state");
        assert_eq!(wrapper.get_cause().unwrap().get_suppressed().len(),5);
    }
}
fn main() { throwable_runtime_probe::run(); }
"#,
    );
}

#[test]
fn escaping_throwable_captures_preserve_original_identity_and_shared_state() {
    common::verify_java_fixture_zero_contract(
        "throwable_captured_header",
        "ThrowableCapturedHeaderProbe",
        "tests/fixtures/ThrowableCapturedHeaderProbe.java",
        include_str!("fixtures/ThrowableCapturedHeaderProbe.java"),
        r#"
mod throwable_captured_header_probe {
    use super::*;
    trait ProbeResult { fn value(self) -> i32; }
    impl ProbeResult for i32 { fn value(self) -> i32 { self } }
    impl<E: std::fmt::Debug> ProbeResult for Result<i32,E> { fn value(self) -> i32 { self.unwrap() } }
    #[test] fn retains_original_header() { assert_eq!(ThrowableCapturedHeaderProbe::run().value(), 0); }
}
"#,
    );
}
