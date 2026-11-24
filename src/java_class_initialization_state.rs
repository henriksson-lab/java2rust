// java2rust-runtime-component: class-initialization
// Process-wide class initialization. This source fragment shares the actual
// JavaException/JavaExceptionText support domain; it does not reinterpret host
// panics as Java Throwables or execute Java while holding its state lock.
pub mod java_class_initialization_thread_metadata {
    use super::JavaExceptionText;

    std::thread_local! {
        static CURRENT_NAME: std::cell::RefCell<Option<JavaExceptionText>> =
            const { std::cell::RefCell::new(None) };
    }

    pub fn register(name: JavaExceptionText) -> Option<JavaExceptionText> {
        CURRENT_NAME.with(|current| current.replace(Some(name)))
    }

    pub fn current() -> JavaExceptionText {
        let name = CURRENT_NAME.with(|current| current.borrow().clone());
        name.expect("native Java entry did not register actual Java thread-name metadata")
    }

    pub fn clear() -> Option<JavaExceptionText> {
        CURRENT_NAME.with(|current| current.replace(None))
    }
}

/// Native entry adapters supply the actual Java thread-name metadata. Repeated
/// registration updates that metadata; the returned binding permits a nested
/// adapter to restore its caller's context. No Rust thread name is consulted.
pub fn java_class_initialization_register_current_thread_name(
    name: JavaExceptionText,
) -> Option<JavaExceptionText> {
    java_class_initialization_thread_metadata::register(name)
}

/// Read the current Java thread-name metadata at the failure point. An adapter
/// that omitted registration has a host setup error, not a Java Throwable.
pub fn java_class_initialization_current_thread_name() -> JavaExceptionText {
    java_class_initialization_thread_metadata::current()
}

/// Native adapters clear a completed Java entry's context before reusing the
/// host thread for another Java entry. This does not expose a Java Thread API.
pub fn java_class_initialization_clear_current_thread_name() -> Option<JavaExceptionText> {
    java_class_initialization_thread_metadata::clear()
}

enum JavaClassInitializationPhase {
    Uninitialized,
    Initializing(std::thread::ThreadId),
    Initialized,
    Erroneous(JavaException),
    HostFailed,
}

pub struct JavaClassInitializationState {
    binary_name: &'static str,
    phase: std::sync::Mutex<JavaClassInitializationPhase>,
    completed: std::sync::Condvar,
}
impl JavaClassInitializationState {
    pub const fn new(binary_name: &'static str) -> Self {
        Self { binary_name, phase: std::sync::Mutex::new(JavaClassInitializationPhase::Uninitialized),
            completed: std::sync::Condvar::new() }
    }

    /// `initialize` includes the selected superclass/interface obligations and
    /// original body in their Java order. Thread-name metadata is read only on
    /// failure, after that execution, without any initialization lock held.
    pub fn ensure_initialized_result<F, N>(&self, initialize: F, java_thread_name: N)
        -> Result<(), JavaException>
    where F: FnOnce() -> Result<(), JavaException>, N: FnOnce() -> JavaExceptionText,
    {
        let current = std::thread::current().id();
        {
            let mut phase = self.phase.lock().unwrap_or_else(|poison| poison.into_inner());
            loop {
                match &*phase {
                    JavaClassInitializationPhase::Initialized => return Ok(()),
                    JavaClassInitializationPhase::Erroneous(diagnostic) => {
                        let diagnostic = diagnostic.clone();
                        drop(phase);
                        return Err(JavaException::failed_class_initialization(self.binary_name, diagnostic));
                    }
                    JavaClassInitializationPhase::Initializing(owner) if *owner == current => return Ok(()),
                    JavaClassInitializationPhase::Initializing(_) => {
                        phase = self.completed.wait(phase).unwrap_or_else(|poison| poison.into_inner());
                    }
                    JavaClassInitializationPhase::Uninitialized => {
                        *phase = JavaClassInitializationPhase::Initializing(current);
                        break;
                    }
                    JavaClassInitializationPhase::HostFailed => {
                        drop(phase);
                        panic!("host failure during initialization of {}", self.binary_name);
                    }
                }
            }
        }
        // Catch only to complete ownership/waiter bookkeeping. Only Result Err
        // is a Java completion. Rust panic payloads are resumed unchanged.
        let execution = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            match initialize() {
                Ok(()) => (Ok(()), None),
                Err(original) => {
                    let diagnostic = original.class_initialization_diagnostic(&java_thread_name());
                    let first = original.into_class_initialization_first_failure();
                    (Err(first), Some(diagnostic))
                }
            }
        }));
        let mut phase = self.phase.lock().unwrap_or_else(|poison| poison.into_inner());
        match execution {
            Ok((result, diagnostic)) => {
                *phase = match diagnostic {
                    Some(diagnostic) => JavaClassInitializationPhase::Erroneous(diagnostic),
                    None => JavaClassInitializationPhase::Initialized,
                };
                drop(phase);
                self.completed.notify_all();
                result
            }
            Err(payload) => {
                *phase = JavaClassInitializationPhase::HostFailed;
                drop(phase);
                self.completed.notify_all();
                std::panic::resume_unwind(payload)
            }
        }
    }
}
