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
    pub fn run() {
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
