// Included inside a probe-local module with the actual emitted Throwable/text
// support and production initialization engine. No replacement Throwable model.
use super::*;
use std::sync::{Arc, atomic::{AtomicUsize, Ordering}, mpsc};
use std::time::Duration;

fn name() -> JavaExceptionText { "initializer".into() }
fn message(error: &JavaException) -> Vec<u16> {
    error.get_message().unwrap().java_text_view().units().to_vec()
}
fn later(state: &JavaClassInitializationState) -> JavaException {
    state.ensure_initialized_result(|| panic!("erroneous body must not rerun"),
        || panic!("later uses must not reread thread metadata")).unwrap_err()
}

#[test]
fn explicit_java_thread_metadata_is_required_mutable_and_thread_local() {
    java_class_initialization_clear_current_thread_name();
    let absent = std::panic::catch_unwind(java_class_initialization_current_thread_name).unwrap_err();
    assert!(!absent.is::<JavaException>());
    let missing_state = JavaClassInitializationState::new("example.MissingEntryMetadata");
    let missing_failure = std::panic::catch_unwind(std::panic::AssertUnwindSafe(||
        missing_state.ensure_initialized_result(|| Err(JavaException::new("java.lang.Exception", "body")),
            java_class_initialization_current_thread_name))).unwrap_err();
    assert!(!missing_failure.is::<JavaException>(), "missing entry metadata is a host recipe error");
    assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(||
        missing_state.ensure_initialized_result(|| Ok(()), name))).is_err(), "host failure must not rerun the initializer");
    assert!(java_class_initialization_register_current_thread_name("entry".into()).is_none());
    let current = java_class_initialization_current_thread_name();
    assert_eq!(current.java_text_view().units(), "entry".encode_utf16().collect::<Vec<_>>());
    let previous = java_class_initialization_register_current_thread_name("renamed".into()).unwrap();
    assert_eq!(previous.java_text_view().units(), "entry".encode_utf16().collect::<Vec<_>>());
    let peer = std::thread::Builder::new().name("unrelated Rust name".into()).spawn(|| {
        assert!(std::panic::catch_unwind(java_class_initialization_current_thread_name).is_err(),
            "a host thread name does not grant Java metadata");
        java_class_initialization_register_current_thread_name("peer Java name".into());
        let value = java_class_initialization_current_thread_name();
        assert_eq!(value.java_text_view().units(), "peer Java name".encode_utf16().collect::<Vec<_>>());
        java_class_initialization_clear_current_thread_name();
    }).unwrap();
    peer.join().unwrap();
    let state = JavaClassInitializationState::new("example.ThreadNameAtFailure");
    state.ensure_initialized_result(|| {
        java_class_initialization_register_current_thread_name("failure-time name".into());
        Err(JavaException::new("java.lang.Exception", "body"))
    }, java_class_initialization_current_thread_name).unwrap_err();
    assert_eq!(message(&later(&state).get_cause().unwrap()),
        "Exception java.lang.Exception: body [in thread \"failure-time name\"]".encode_utf16().collect::<Vec<_>>());
    java_class_initialization_register_current_thread_name(previous);
    assert_eq!(java_class_initialization_clear_current_thread_name().unwrap().java_text_view().units(),
        "entry".encode_utf16().collect::<Vec<_>>());
    assert!(std::panic::catch_unwind(java_class_initialization_current_thread_name).is_err());
}

#[test]
fn successful_initialization_and_recursive_active_use_run_once() {
    let state = JavaClassInitializationState::new("example.Success");
    let count = AtomicUsize::new(0);
    state.ensure_initialized_result(|| {
        count.fetch_add(1, Ordering::SeqCst);
        state.ensure_initialized_result(|| panic!("recursive body"), || panic!("success name"))?;
        Ok(())
    }, || panic!("success does not need metadata")).unwrap();
    state.ensure_initialized_result(|| panic!("second body"), || panic!("second name")).unwrap();
    assert_eq!(count.load(Ordering::SeqCst), 1);
}

#[test]
fn first_non_error_and_later_uses_have_distinct_jdk_identities() {
    let state = JavaClassInitializationState::new("example.Bad");
    let original = JavaException::new("java.lang.IllegalStateException", "boom");
    let first = state.ensure_initialized_result(|| Err(original.clone()), name).unwrap_err();
    assert!(first.is_instance(&["java.lang.ExceptionInInitializerError", "java.lang.Error"]));
    assert!(first.get_message().is_none());
    assert_eq!(first.get_cause().unwrap(), original);
    let second = later(&state);
    let third = later(&state);
    assert!(second.is_instance(&["java.lang.NoClassDefFoundError", "java.lang.LinkageError"]));
    assert_ne!(second, third);
    assert_eq!(message(&second), "Could not initialize class example.Bad".encode_utf16().collect::<Vec<_>>());
    let saved = second.get_cause().unwrap();
    assert_ne!(saved, first);
    assert!(saved.get_cause().is_none());
    assert_eq!(saved, third.get_cause().unwrap());
    assert_eq!(message(&saved), "Exception java.lang.IllegalStateException: boom [in thread \"initializer\"]".encode_utf16().collect::<Vec<_>>());
    saved.add_suppressed(JavaException::new("java.lang.Exception", "saved"));
    assert_eq!(later(&state).get_cause().unwrap().get_suppressed().len(), 1);
    assert!(original.get_suppressed().is_empty());
}

#[test]
fn first_error_is_retained_and_dependency_diagnostics_are_separate() {
    let error_state = JavaClassInitializationState::new("example.Error");
    let error = JavaException::new("java.lang.AssertionError", "original");
    error.add_suppressed(JavaException::new("java.lang.Exception", "suppressed"));
    assert_eq!(error_state.ensure_initialized_result(|| Err(error.clone()), name).unwrap_err(), error);
    assert_eq!(error.get_suppressed().len(), 1);
    let outer = JavaClassInitializationState::new("example.Outer");
    let inner = JavaClassInitializationState::new("example.Inner");
    let mut inner_first = None;
    let first = outer.ensure_initialized_result(|| {
        let failure = inner.ensure_initialized_result(|| Err(JavaException::new("java.lang.Exception", "inner")), name).unwrap_err();
        inner_first = Some(failure.clone());
        Err(failure)
    }, name).unwrap_err();
    assert_eq!(first, inner_first.unwrap(), "dependency Error is not wrapped again");
    let a = later(&outer).get_cause().unwrap();
    let b = later(&inner).get_cause().unwrap();
    assert_ne!(a, b);
    assert_eq!(message(&a), "Exception java.lang.ExceptionInInitializerError [in thread \"initializer\"]".encode_utf16().collect::<Vec<_>>());
}

#[test]
fn wrapped_first_failure_retains_structured_payload_cause_and_suppression() {
    let state = JavaClassInitializationState::new("example.ParseFailure");
    let original = JavaException::from_text_parse_exception(Some("bad input".into()), 37);
    original.add_suppressed(JavaException::new("java.lang.Exception", "suppressed"));
    let first = state.ensure_initialized_result(|| Err(original.clone()), name).unwrap_err();
    let retained = first.get_cause().unwrap();
    assert_eq!(retained, original);
    assert_eq!(retained.get_error_offset(), 37);
    assert_eq!(retained.get_suppressed().len(), 1);
    assert!(later(&state).get_cause().unwrap().get_cause().is_none());
    let state = JavaClassInitializationState::new("example.CauseFailure");
    let cause = JavaException::new("java.lang.Exception", "cause");
    let original = JavaException::with_cause("java.lang.Exception", "outer", cause.clone());
    let first = state.ensure_initialized_result(|| Err(original), name).unwrap_err();
    assert_eq!(first.get_cause().unwrap().get_cause().unwrap(), cause);
}

#[test]
fn competing_active_uses_observe_completion_and_failure_without_rerunning() {
    for fail in [false, true] {
        let state = Arc::new(JavaClassInitializationState::new("example.Concurrent"));
        let (entered_tx, entered_rx) = mpsc::channel();
        let (finish_tx, finish_rx) = mpsc::channel();
        let initializer_state = state.clone();
        let initializer = std::thread::spawn(move || initializer_state.ensure_initialized_result(|| {
            entered_tx.send(()).unwrap();
            finish_rx.recv_timeout(Duration::from_secs(10)).unwrap();
            if fail { Err(JavaException::new("java.lang.Exception", "peer")) } else { Ok(()) }
        }, name));
        entered_rx.recv_timeout(Duration::from_secs(10)).unwrap();
        let waiter_state = state.clone();
        let (waiting_tx, waiting_rx) = mpsc::channel();
        let (completed_tx, completed_rx) = mpsc::channel();
        let waiter = std::thread::spawn(move || {
            waiting_tx.send(()).unwrap();
            let result = waiter_state.ensure_initialized_result(|| panic!("waiter body"), || panic!("waiter metadata"));
            completed_tx.send(result).unwrap();
        });
        // This announces the competing call, not entry into Condvar::wait.
        // Either scheduling order must observe completion without rerunning;
        // this test does not claim deterministic notification-path coverage.
        waiting_rx.recv_timeout(Duration::from_secs(10)).unwrap();
        finish_tx.send(()).unwrap();
        let first = initializer.join().unwrap();
        let waited = completed_rx.recv_timeout(Duration::from_secs(10)).expect("competing active use must complete");
        waiter.join().unwrap();
        if fail {
            assert!(first.unwrap_err().is_instance(&["java.lang.ExceptionInInitializerError"]));
            assert!(waited.unwrap_err().is_instance(&["java.lang.NoClassDefFoundError"]));
        } else { first.unwrap(); waited.unwrap(); }
    }
}

#[test]
fn host_unwind_payload_is_preserved_and_competing_active_uses_complete() {
    let state = Arc::new(JavaClassInitializationState::new("example.Host"));
    let token = Arc::new(37usize);
    let original = token.clone();
    let (entered_tx, entered_rx) = mpsc::channel();
    let (finish_tx, finish_rx) = mpsc::channel();
    let initializer_state = state.clone();
    let initializer = std::thread::spawn(move || {
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| initializer_state.ensure_initialized_result(|| {
            entered_tx.send(()).unwrap();
            finish_rx.recv_timeout(Duration::from_secs(10)).unwrap();
            std::panic::panic_any(token)
        }, name)))
    });
    entered_rx.recv_timeout(Duration::from_secs(10)).unwrap();
    let waiter_state = state.clone();
    let (completed_tx, completed_rx) = mpsc::channel();
    let waiter = std::thread::spawn(move || {
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(||
            waiter_state.ensure_initialized_result(|| panic!("must not rerun"), name)));
        completed_tx.send(result).unwrap();
    });
    // The competing call may enter before or after host failure publication.
    // Bound completion in both cases without asserting observed wait entry.
    finish_tx.send(()).unwrap();
    let payload = initializer.join().unwrap().unwrap_err();
    assert!(Arc::ptr_eq(payload.downcast_ref::<Arc<usize>>().unwrap(), &original));
    let waiter_payload = completed_rx.recv_timeout(Duration::from_secs(10)).expect("competing host-failure use must complete").unwrap_err();
    waiter.join().unwrap();
    assert!(!waiter_payload.is::<JavaException>(), "host failure cannot become a Java completion");
    let state = JavaClassInitializationState::new("example.NameHost");
    let payload = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| state.ensure_initialized_result(
        || Err(JavaException::new("java.lang.Exception", "body")), || std::panic::panic_any(91u32)))).unwrap_err();
    assert_eq!(*payload.downcast_ref::<u32>().unwrap(), 91);
    assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| later(&state))).is_err());
}

#[test]
fn typed_java_exception_panic_remains_same_host_payload_and_never_becomes_java_completion() {
    let state = JavaClassInitializationState::new("example.TypedHostPanic");
    let original = JavaException::from_text_parse_exception(Some("typed host payload".into()), 41);
    let payload = std::panic::catch_unwind(std::panic::AssertUnwindSafe(||
        state.ensure_initialized_result(|| std::panic::panic_any(original.clone()),
            || panic!("host unwind must not request Java diagnostic metadata")))).unwrap_err();
    let retained = payload.downcast_ref::<JavaException>().expect("original typed panic payload must resume");
    assert_eq!(retained.reference_identity(), original.reference_identity());
    assert_eq!(retained.get_error_offset(), 41);
    retained.add_suppressed(JavaException::new("java.lang.Exception", "alias"));
    assert_eq!(original.get_suppressed().len(), 1);
    let attempts = AtomicUsize::new(0);
    let subsequent = std::panic::catch_unwind(std::panic::AssertUnwindSafe(||
        state.ensure_initialized_result(|| {
            attempts.fetch_add(1, Ordering::SeqCst);
            Ok(())
        }, || panic!("HostFailed must not create a Java diagnostic")))).unwrap_err();
    assert!(!subsequent.is::<JavaException>(), "HostFailed is not NCDFE or another Java completion");
    assert_eq!(attempts.load(Ordering::SeqCst), 0, "host-failed initialization must not rerun");
}

// Run separately only in the real lossless managed-text support domain.
pub fn lossless_diagnostic() {
    let state = JavaClassInitializationState::new("example.Lossless");
    let original = JavaException::from_constructor("java.lang.Exception", Some(java_exception_text_from_utf16(JavaUtf16::from_units(vec![120, 0xd800]))), None);
    let first = state.ensure_initialized_result(|| Err(original.clone()), || {
        // Reentry proves that metadata is read outside the mutex. It is read
        // after the body, while the same thread still owns initialization.
        state.ensure_initialized_result(|| panic!("recursive metadata body"), name).unwrap();
        java_exception_text_from_utf16(JavaUtf16::from_units(vec![0xdc00, 121]))
    }).unwrap_err();
    assert_eq!(first.get_cause().unwrap(), original);
    let mut expected = "Exception java.lang.Exception: ".encode_utf16().collect::<Vec<_>>();
    expected.extend([120, 0xd800]);
    expected.extend(" [in thread \"".encode_utf16());
    expected.extend([0xdc00, 121]);
    expected.extend("\"]".encode_utf16());
    assert_eq!(message(&later(&state).get_cause().unwrap()), expected);
    let name = java_exception_text_from_utf16(JavaUtf16::from_units(vec![0xd800, 120, 0xdc00]));
    java_class_initialization_register_current_thread_name(name);
    assert_eq!(java_class_initialization_current_thread_name().java_text_view().units(), &[0xd800, 120, 0xdc00]);
    java_class_initialization_clear_current_thread_name();
}
