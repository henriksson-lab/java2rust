public class NativeSourceStringCaptureProbe {
    interface Action { void run() throws Exception; }
    static int getterCalls;
    static int callbackCalls;
    static java.lang.String seen;
    static boolean throwInSink;
    static final Exception failure = new Exception("capture-sentinel");

    static java.lang.String checked(java.lang.String value, boolean fail) throws Exception {
        getterCalls++;
        if (fail) throw failure;
        return value;
    }
    static void sink(java.lang.String value) throws Exception {
        callbackCalls++;
        seen = value;
        if (throwInSink) throw failure;
    }
    static void twice(Action action) throws Exception {
        action.run();
        action.run();
    }
    static void reset() {
        getterCalls = 0;
        callbackCalls = 0;
        seen = null;
        throwInSink = false;
    }
    public static int run() throws Exception {
        reset();
        java.lang.String original = new java.lang.String("retained");
        final java.lang.String missing = checked(original, false);
        Action retained = () -> sink(missing);
        if (missing != original || getterCalls != 1 || callbackCalls != 0) return 1;
        twice(retained);
        if (missing != original || seen != missing || callbackCalls != 2 || getterCalls != 1) return 2;

        reset();
        final java.lang.String nullable = checked(null, false);
        Action nullCapture = () -> sink(nullable);
        if (nullable != null || getterCalls != 1 || callbackCalls != 0) return 3;
        twice(nullCapture);
        if (nullable != null || seen != null || callbackCalls != 2 || getterCalls != 1) return 4;

        reset();
        final java.lang.String exceptionCapture = checked(original, false);
        Action throwing = () -> sink(exceptionCapture);
        throwInSink = true;
        boolean sameFailure = false;
        try { throwing.run(); } catch (Exception ex) { sameFailure = ex == failure; }
        if (!sameFailure || exceptionCapture != original || seen != original || callbackCalls != 1 || getterCalls != 1) return 5;
        throwInSink = false;
        throwing.run();
        if (exceptionCapture != original || seen != original || callbackCalls != 2 || getterCalls != 1) return 6;

        reset();
        boolean getterFailed = false;
        try {
            final java.lang.String notCreated = checked(original, true);
            Action unreachable = () -> sink(notCreated);
            unreachable.run();
        } catch (Exception ex) { getterFailed = ex == failure; }
        if (!getterFailed || getterCalls != 1 || callbackCalls != 0 || seen != null) return 7;
        if (original == null) return 8;
        return 0;
    }
    public static void main(String[] args) throws Exception { System.out.println(run()); }
}
