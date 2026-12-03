#[path = "common/mod.rs"]
mod common;

#[test]
fn native_throwable_cause_initialization_preserves_overloads_aliases_and_source_identity() {
    common::cargo_run_translated_batch_sources(
        "native_throwable_cause_initialization",
        &[new_java2rust::BatchSource::new(
            "ThrowableCauseInventory.java",
            "class ThrowableCauseInventory { static Exception value() { return new Exception(\"inventory\"); } }",
        )],
        r#"
mod throwable_cause_probe {
    use translated::*;
    use std::sync::{Arc, Barrier};

    fn identity(value: &JavaException) -> usize { value.reference_identity() as usize }
    fn text(value: &JavaException) -> String {
        value.get_message().map(|message| String::from_utf16_lossy(
            JavaTextView::java_text_view(&message).units())).unwrap_or_default()
    }
    fn overwrite(error: JavaException, receiver: &JavaException, expected: &str) {
        assert_eq!(error.class_name(), "IllegalStateException");
        assert_eq!(text(&error), expected);
        assert_eq!(error.get_cause().unwrap(), *receiver);
    }

    fn overloads_and_validation_order() {
        let cause = JavaException::new("IllegalArgumentException", "cause");
        let no_message = JavaException::from_open_cause_constructor("Exception", None);
        let message = JavaException::from_open_cause_constructor("Exception", Some("message".into()));
        assert!(no_message.get_message().is_none());
        assert!(message.get_message().is_some());
        for receiver in [&no_message, &message] {
            let old_alias = receiver.clone();
            assert!(receiver.cause().is_none());
            let returned = receiver.init_cause_result(Some(cause.clone())).unwrap();
            assert_eq!(identity(&returned), identity(receiver));
            assert_eq!(old_alias.get_cause().unwrap(), cause);
            assert_eq!(receiver.cause().unwrap(), &cause, "borrowed cause API stays stable");
            overwrite(receiver.init_cause_result(None).unwrap_err(), receiver,
                "Can't overwrite cause with a null");
            assert_eq!(receiver.get_cause().unwrap(), cause, "failed reinitialization never mutates cause");
        }

        let closed = JavaException::from_initialized_cause_constructor("Exception", Some("wrapper".into()), Some(cause.clone()));
        assert_eq!(closed.get_cause().unwrap(), cause);
        assert_eq!(text(&closed), "wrapper");
        let cause_only = JavaException::from_cause_constructor("Exception", Some(cause.clone()));
        assert_eq!(text(&cause_only), "java.lang.IllegalArgumentException: cause");
        assert_eq!(cause_only.get_cause().unwrap(), cause);
        for receiver in [&closed, &cause_only] {
            overwrite(receiver.init_cause_result(Some(cause.clone())).unwrap_err(), receiver,
                "Can't overwrite cause with java.lang.IllegalArgumentException: cause");
        }

        let explicit_null = JavaException::from_initialized_cause_constructor("Exception", None, None);
        let null_cause_only = JavaException::from_cause_constructor("Exception", None);
        for receiver in [&explicit_null, &null_cause_only] {
            assert!(receiver.get_message().is_none());
            assert!(receiver.get_cause().is_none());
            overwrite(receiver.init_cause_result(None).unwrap_err(), receiver,
                "Can't overwrite cause with a null");
            assert_eq!(receiver.init_cause_result(Some(receiver.clone())).unwrap_err().class_name(),
                "IllegalStateException", "initialized-cause validation precedes self-cause validation");
        }

        let open = JavaException::from_open_cause_constructor("Exception", None);
        let error = open.init_cause_result(Some(open.clone())).unwrap_err();
        assert_eq!(error.class_name(), "IllegalArgumentException");
        assert_eq!(text(&error), "Self-causation not permitted");
        assert_eq!(error.get_cause().unwrap(), open);
        assert!(open.get_cause().is_none());
        assert_eq!(open.init_cause_result(None).unwrap(), open, "failed self-cause leaves initialization open");
        assert_eq!(open.init_cause_result(Some(open.clone())).unwrap_err().class_name(), "IllegalStateException");

        let legacy_open = JavaException::from_constructor("Exception", None, None);
        assert!(legacy_open.init_cause_result(None).is_ok(), "legacy absent cause stays open");
        let legacy_closed = JavaException::from_constructor("Exception", None, Some(cause.clone()));
        assert_eq!(legacy_closed.init_cause_result(None).unwrap_err().class_name(), "IllegalStateException");
        let with_cause = JavaException::with_cause("Exception", "legacy wrapper", cause);
        assert_eq!(with_cause.init_cause_result(None).unwrap_err().class_name(), "IllegalStateException");
    }

    struct SourceOwner { base: JavaException }
    fn source_owner_identity_and_lifetime() {
        let base = JavaException::from_open_cause_constructor("Exception", Some("source".into()));
        let owner = Arc::new(SourceOwner { base: base.clone() });
        let weak = Arc::downgrade(&owner);
        let exported = owner.base.clone().with_original_source_owner(owner.clone());
        assert_eq!(identity(&exported), Arc::as_ptr(&owner) as usize);
        assert!(base.cloned_original_source_owner::<Arc<SourceOwner>>().is_none());
        let rejected = base.init_cause_result(Some(exported.clone())).unwrap_err();
        assert_eq!(rejected.class_name(), "IllegalArgumentException", "embedded base recognizes original-owner alias as self");
        drop(rejected);
        let inverse = exported.init_cause_result(Some(base.clone())).unwrap_err();
        assert_eq!(inverse.class_name(), "IllegalArgumentException", "exported alias recognizes its owner-free base as self");
        assert_eq!(inverse.get_cause().unwrap(), exported);
        drop(inverse);
        let cause = JavaException::new("Exception", "cause");
        let returned = exported.init_cause_result(Some(cause.clone())).unwrap();
        assert_eq!(returned, exported);
        assert_eq!(base.get_cause().unwrap(), cause, "owner-free base observes exported mutation");
        assert_eq!(base.init_cause_result(Some(exported.clone())).unwrap_err().class_name(), "IllegalStateException");
        assert_eq!(exported.init_cause_result(Some(base.clone())).unwrap_err().class_name(), "IllegalStateException");
        assert!(Arc::ptr_eq(&owner, &returned.cloned_original_source_owner::<Arc<SourceOwner>>().unwrap()));
        drop(owner);
        assert!(weak.upgrade().is_some());
        drop(returned);
        drop(exported);
        assert!(weak.upgrade().is_none(), "cause mutation never writes an owner cap back into its own base");

        let cause_base = JavaException::new("Exception", "source cause");
        let cause_owner = Arc::new(SourceOwner { base: cause_base.clone() });
        let weak_cause = Arc::downgrade(&cause_owner);
        let cause_view = cause_base.with_original_source_owner(cause_owner.clone());
        let wrapper = JavaException::from_open_cause_constructor("Exception", None);
        wrapper.init_cause_result(Some(cause_view.clone())).unwrap();
        drop(cause_owner);
        drop(cause_view);
        let retained = wrapper.get_cause().unwrap();
        assert!(weak_cause.upgrade().is_some());
        drop(wrapper);
        assert!(weak_cause.upgrade().is_some(), "getCause preserves original owning source header");
        drop(retained);
        assert!(weak_cause.upgrade().is_none());
    }

    fn concurrent_initialization_and_cycle_diagnostics() {
        let receiver = JavaException::from_open_cause_constructor("Exception", None);
        let cause_a = JavaException::new("Exception", "a");
        let cause_b = JavaException::new("Exception", "b");
        let barrier = Arc::new(Barrier::new(3));
        let mut workers = Vec::new();
        for cause in [cause_a.clone(), cause_b.clone()] {
            let alias = receiver.clone();
            let start = barrier.clone();
            workers.push(std::thread::Builder::new().stack_size(8388608).spawn(move || {
                start.wait();
                alias.init_cause_result(Some(cause))
            }).unwrap());
        }
        barrier.wait();
        let mut successes = 0;
        let mut failures = 0;
        for worker in workers {
            match worker.join().unwrap() {
                Ok(returned) => { successes += 1; assert_eq!(returned, receiver); }
                Err(error) => { failures += 1; assert_eq!(error.class_name(), "IllegalStateException"); }
            }
        }
        assert_eq!((successes, failures), (1, 1));
        let selected = receiver.get_cause().unwrap();
        assert!(selected == cause_a || selected == cause_b);
        assert_eq!(receiver.cause().unwrap(), &selected);

        let first = JavaException::from_open_cause_constructor("Exception", Some("first".into()));
        let second = JavaException::from_open_cause_constructor("Exception", Some("second".into()));
        first.init_cause_result(Some(second.clone())).unwrap();
        second.init_cause_result(Some(first.clone())).unwrap();
        assert_eq!(first.get_cause().unwrap(), second);
        assert_eq!(second.get_cause().unwrap(), first);
        let diagnostic = format!("{:?}", first);
        assert!(!diagnostic.is_empty());
        assert!(diagnostic.len() < 2048, "legal cyclic cause graphs are summarized without recursive Debug");
    }

    pub fn run() {
        assert_eq!(std::env::var("RUST_MIN_STACK").as_deref(), Ok("8388608"));
        overloads_and_validation_order();
        source_owner_identity_and_lifetime();
        concurrent_initialization_and_cycle_diagnostics();
    }
}
fn main() { throwable_cause_probe::run(); }
"#,
    );
}
