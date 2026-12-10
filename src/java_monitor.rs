// Native monitor state has independent entry and Java waiting queues.
fn java_monitor_lock<T>(mutex: &std::sync::Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|error| error.into_inner())
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum JavaMonitorWake {
    Waiting,
    Notified,
    Interrupted,
    TimedOut,
}

struct JavaMonitorWaitTicket {
    wake: std::sync::Mutex<JavaMonitorWake>,
    changed: std::sync::Condvar,
}

impl JavaMonitorWaitTicket {
    fn new() -> Self {
        Self {
            wake: std::sync::Mutex::new(JavaMonitorWake::Waiting),
            changed: std::sync::Condvar::new(),
        }
    }

    fn complete(&self, outcome: JavaMonitorWake) -> bool {
        let mut wake = java_monitor_lock(&self.wake);
        if *wake != JavaMonitorWake::Waiting {
            return false;
        }
        *wake = outcome;
        self.changed.notify_one();
        true
    }

    fn await_wakeup(&self, timeout: Option<std::time::Duration>) -> JavaMonitorWake {
        let started = std::time::Instant::now();
        let mut wake = java_monitor_lock(&self.wake);
        while *wake == JavaMonitorWake::Waiting {
            if let Some(timeout) = timeout {
                let Some(remaining) = timeout.checked_sub(started.elapsed()) else {
                    *wake = JavaMonitorWake::TimedOut;
                    break;
                };
                wake = self
                    .changed
                    .wait_timeout(wake, remaining)
                    .unwrap_or_else(|error| error.into_inner())
                    .0;
            } else {
                wake = self
                    .changed
                    .wait(wake)
                    .unwrap_or_else(|error| error.into_inner());
            }
        }
        *wake
    }
}

#[derive(Default)]
struct JavaMonitorInterruptState {
    pending: bool,
    waiting: Option<std::sync::Weak<JavaMonitorWaitTicket>>,
}

#[derive(Clone)]
pub struct JavaMonitorThread(std::sync::Arc<std::sync::Mutex<JavaMonitorInterruptState>>);

thread_local! {
    static JAVA_MONITOR_THREAD: JavaMonitorThread = JavaMonitorThread(
        std::sync::Arc::new(std::sync::Mutex::new(JavaMonitorInterruptState::default())),
    );
}

impl JavaMonitorThread {
    pub fn current() -> Self {
        JAVA_MONITOR_THREAD.with(Clone::clone)
    }

    pub fn interrupt(&self) {
        let mut state = java_monitor_lock(&self.0);
        state.pending = true;
        if let Some(ticket) = state.waiting.as_ref().and_then(std::sync::Weak::upgrade) {
            ticket.complete(JavaMonitorWake::Interrupted);
        }
    }

    pub fn is_interrupted(&self) -> bool {
        java_monitor_lock(&self.0).pending
    }

    pub fn is_waiting(&self) -> bool {
        let ticket = java_monitor_lock(&self.0)
            .waiting
            .as_ref()
            .and_then(std::sync::Weak::upgrade);
        ticket.is_some_and(|ticket| java_monitor_lock(&ticket.wake).eq(&JavaMonitorWake::Waiting))
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum JavaMonitorWaitError {
    Interrupted,
    InvalidTimeout,
}

pub struct JavaMonitorState {
    owner: Option<std::thread::ThreadId>,
    depth: usize,
    waiters: std::collections::VecDeque<std::sync::Arc<JavaMonitorWaitTicket>>,
}

pub struct JavaMonitor {
    state: std::sync::Mutex<JavaMonitorState>,
    entry: std::sync::Condvar,
}

impl Default for JavaMonitor {
    fn default() -> Self {
        Self::new()
    }
}

impl JavaMonitor {
    pub const fn new() -> Self {
        Self {
            state: std::sync::Mutex::new(JavaMonitorState {
                owner: None,
                depth: 0,
                waiters: std::collections::VecDeque::new(),
            }),
            entry: std::sync::Condvar::new(),
        }
    }

    fn await_entry<'a>(
        &'a self,
        mut state: std::sync::MutexGuard<'a, JavaMonitorState>,
        current: std::thread::ThreadId,
    ) -> std::sync::MutexGuard<'a, JavaMonitorState> {
        while state.owner.is_some_and(|owner| owner != current) {
            state = self
                .entry
                .wait(state)
                .unwrap_or_else(|error| error.into_inner());
        }
        state
    }

    pub fn enter(&self) -> JavaMonitorGuard<'_> {
        let current = std::thread::current().id();
        let mut state = self.await_entry(java_monitor_lock(&self.state), current);
        state.owner = Some(current);
        state.depth += 1;
        JavaMonitorGuard {
            monitor: self,
            owner_thread: std::marker::PhantomData,
        }
    }

    // Intended for Native scheduling and parity observers.
    pub fn pending_waiters(&self) -> usize {
        java_monitor_lock(&self.state)
            .waiters
            .iter()
            .filter(|ticket| *java_monitor_lock(&ticket.wake) == JavaMonitorWake::Waiting)
            .count()
    }
}

pub struct JavaMonitorGuard<'a> {
    monitor: &'a JavaMonitor,
    owner_thread: std::marker::PhantomData<std::rc::Rc<()>>,
}

impl JavaMonitorGuard<'_> {
    fn assert_owner(&self, state: &JavaMonitorState) {
        assert_eq!(
            state.owner,
            Some(std::thread::current().id()),
            "Java monitor operation without ownership"
        );
    }

    pub fn wait_result(&self) -> Result<(), JavaMonitorWaitError> {
        self.wait_millis_result(0)
    }

    pub fn wait_millis_result(&self, millis: i64) -> Result<(), JavaMonitorWaitError> {
        let current = std::thread::current().id();
        let owner = JavaMonitorThread::current();
        let mut state = java_monitor_lock(&self.monitor.state);
        self.assert_owner(&state);
        if millis < 0 {
            return Err(JavaMonitorWaitError::InvalidTimeout);
        }
        let ticket = std::sync::Arc::new(JavaMonitorWaitTicket::new());
        {
            let mut interruption = java_monitor_lock(&owner.0);
            if std::mem::take(&mut interruption.pending) {
                return Err(JavaMonitorWaitError::Interrupted);
            }
            interruption.waiting = Some(std::sync::Arc::downgrade(&ticket));
        }
        let depth = state.depth;
        state.waiters.push_back(ticket.clone());
        state.owner = None;
        state.depth = 0;
        self.monitor.entry.notify_all();
        drop(state);

        let timeout = (millis != 0).then(|| std::time::Duration::from_millis(millis as u64));
        let wake = ticket.await_wakeup(timeout);

        let mut state = self
            .monitor
            .await_entry(java_monitor_lock(&self.monitor.state), current);
        state.owner = Some(current);
        state.depth = depth;
        state
            .waiters
            .retain(|candidate| !std::sync::Arc::ptr_eq(candidate, &ticket));
        let mut interruption = java_monitor_lock(&owner.0);
        interruption.waiting = None;
        if wake == JavaMonitorWake::Interrupted {
            interruption.pending = false;
            return Err(JavaMonitorWaitError::Interrupted);
        }
        Ok(())
    }

    pub fn wait(&self) {
        self.wait_result()
            .expect("unhandled Java Object.wait failure")
    }

    pub fn wait_millis(&self, millis: i64) {
        self.wait_millis_result(millis)
            .expect("unhandled Java Object.wait failure")
    }

    pub fn notify(&self) {
        let state = java_monitor_lock(&self.monitor.state);
        self.assert_owner(&state);
        state
            .waiters
            .iter()
            .any(|ticket| ticket.complete(JavaMonitorWake::Notified));
    }

    pub fn notify_all(&self) {
        let state = java_monitor_lock(&self.monitor.state);
        self.assert_owner(&state);
        for ticket in &state.waiters {
            ticket.complete(JavaMonitorWake::Notified);
        }
    }
}

impl Drop for JavaMonitorGuard<'_> {
    fn drop(&mut self) {
        let mut state = java_monitor_lock(&self.monitor.state);
        self.assert_owner(&state);
        state.depth -= 1;
        if state.depth == 0 {
            state.owner = None;
            self.monitor.entry.notify_all();
        }
    }
}

// A monitor is runtime metadata rather than part of a translated object value.
// Keep the original generated derives neutral to an embedded monitor.
impl std::fmt::Debug for JavaMonitor {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("JavaMonitor")
    }
}
impl PartialEq for JavaMonitor {
    fn eq(&self, _other: &Self) -> bool {
        true
    }
}
impl Eq for JavaMonitor {}
impl std::hash::Hash for JavaMonitor {
    fn hash<H: std::hash::Hasher>(&self, _state: &mut H) {}
}
