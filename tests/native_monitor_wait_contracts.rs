#[path = "../src/java_monitor.rs"]
mod runtime;

use runtime::{JavaMonitor, JavaMonitorThread, JavaMonitorWaitError};
use std::sync::{Arc, mpsc};
use std::thread;
use std::time::{Duration, Instant};

const DEADLINE: Duration = Duration::from_secs(5);
type Outcome = (Result<(), JavaMonitorWaitError>, bool);

fn waiter(
    monitor: Arc<JavaMonitor>,
) -> (
    JavaMonitorThread,
    mpsc::Receiver<Outcome>,
    thread::JoinHandle<()>,
) {
    let (started, owner) = mpsc::sync_channel(0);
    let (finished, outcome) = mpsc::channel();
    let worker = thread::spawn(move || {
        let current = JavaMonitorThread::current();
        started.send(current.clone()).unwrap();
        let outer = monitor.enter();
        let inner = monitor.enter();
        let result = inner.wait_result();
        drop(inner);
        assert_eq!(
            outer.wait_millis_result(-1),
            Err(JavaMonitorWaitError::InvalidTimeout)
        );
        drop(outer);
        finished.send((result, current.is_interrupted())).unwrap();
    });
    let owner = owner.recv_timeout(DEADLINE).unwrap();
    let deadline = Instant::now() + DEADLINE;
    while !owner.is_waiting() {
        assert!(
            Instant::now() < deadline,
            "worker did not join the wait set"
        );
        thread::yield_now();
    }
    (owner, outcome, worker)
}

#[test]
fn notification_wins_and_interruption_stays_pending() {
    let monitor = Arc::new(JavaMonitor::new());
    let (owner, outcome, worker) = waiter(monitor.clone());
    let guard = monitor.enter();
    guard.notify();
    owner.interrupt();
    assert!(matches!(outcome.try_recv(), Err(mpsc::TryRecvError::Empty)));
    drop(guard);
    assert_eq!(outcome.recv_timeout(DEADLINE).unwrap(), (Ok(()), true));
    worker.join().unwrap();
}

#[test]
fn interruption_leaves_another_waiter_eligible_for_notification() {
    let monitor = Arc::new(JavaMonitor::new());
    let (first, interrupted, first_worker) = waiter(monitor.clone());
    let (_, notified, second_worker) = waiter(monitor.clone());
    let guard = monitor.enter();
    first.interrupt();
    assert_eq!(monitor.pending_waiters(), 1);
    guard.notify();
    assert_eq!(monitor.pending_waiters(), 0);
    assert!(matches!(
        interrupted.try_recv(),
        Err(mpsc::TryRecvError::Empty)
    ));
    assert!(matches!(
        notified.try_recv(),
        Err(mpsc::TryRecvError::Empty)
    ));
    drop(guard);
    assert_eq!(
        interrupted.recv_timeout(DEADLINE).unwrap(),
        (Err(JavaMonitorWaitError::Interrupted), false),
    );
    assert_eq!(notified.recv_timeout(DEADLINE).unwrap(), (Ok(()), false));
    first_worker.join().unwrap();
    second_worker.join().unwrap();
}

#[test]
fn preexisting_interrupt_is_checked_before_wait_registration() {
    let monitor = JavaMonitor::new();
    let guard = monitor.enter();
    let owner = JavaMonitorThread::current();
    owner.interrupt();
    assert_eq!(guard.wait_result(), Err(JavaMonitorWaitError::Interrupted));
    assert!(!owner.is_interrupted());
    assert_eq!(monitor.pending_waiters(), 0);
    guard.notify();
}
