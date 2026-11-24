// Runtime transport fixture; these test observations are not translated SOURCE.
public class CallbackProbe {
    public static native Object invoke(int operation, Object receiver, Object[] slots);
    private static final ThreadLocal<Object> LOCAL = new ThreadLocal<>();
    public Object text = new String(new char[] {'A', '\ud800', 'B'});
    public Throwable original = new IllegalStateException("original callback throwable");
    public Thread callbackThread;
    public Object marker;
    public int count;
    public volatile boolean finished;
    private Thread daemon;

    public CallbackProbe() {}
    private static void check(boolean condition) {
        if (!condition) throw new AssertionError("callback runtime contract");
    }
    public void assertCallbackThread() {
        check(Thread.currentThread() == callbackThread && LOCAL.get() == marker);
    }
    public void reenter() {
        assertCallbackThread();
        check(invoke(4, this, new Object[] {text}) == text);
        assertCallbackThread();
    }
    public void drive() {
        callbackThread = Thread.currentThread();
        marker = new Object();
        LOCAL.set(marker);
        Object[] slots = {original, text, callbackThread, marker};
        check(invoke(1, this, slots) == text);
        try {
            invoke(2, this, slots);
            throw new AssertionError("missing original throwable");
        } catch (Throwable failure) {
            check(failure == original);
        }
        check(invoke(3, this, slots) == null);
        check(invoke(5, this, null) == null);
        check(invoke(6, null, new Object[] {null}) == null);
        check(invoke(7, this, new Object[0]) == null && count == 17);
        assertCallbackThread();
        LOCAL.remove();
    }
    public void driveThread() throws InterruptedException {
        final Throwable[] failure = new Throwable[1];
        Thread worker = new Thread(() -> {
            try { drive(); } catch (Throwable thrown) { failure[0] = thrown; }
        }, "actual-java-callback-worker");
        worker.setDaemon(true);
        worker.start();
        worker.join();
        if (failure[0] != null) throw new AssertionError("Java worker callback failed", failure[0]);
    }
    public void startBlockedDaemon() {
        finished = false;
        daemon = new Thread(() -> { invoke(8, this, new Object[0]); finished = true; }, "blocked-java-callback-worker");
        daemon.setDaemon(true);
        daemon.start();
    }
    public void joinDaemon() throws InterruptedException {
        daemon.join();
        check(finished);
    }
    public void afterClose() {
        try { invoke(1, this, new Object[0]); }
        catch (UnsatisfiedLinkError expected) { return; }
        throw new AssertionError("callback still executable after outer cleanup");
    }
    public void panicEntry() { invoke(99, this, new Object[0]); }
}
