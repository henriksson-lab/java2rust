public class NativeThrowableGetterProbe {
    static int calls;
    static final String TEXT = "virtual\uD800\u0000\uDC00";
    static Error sentinel = new Error("sentinel");
    static class MessageFault extends Exception {
        MessageFault() { super("stored"); }
        @Override public String getMessage() { calls++; getCause(); return TEXT; }
    }
    static class LocalizedFault extends MessageFault {
        int mode;
        LocalizedFault(int mode) { super(); this.mode = mode; }
        @Override public String getLocalizedMessage() {
            calls++;
            getCause();
            if (mode == 0) return TEXT;
            if (mode == 1) return null;
            throw sentinel;
        }
    }
    static class TextResultFault extends Exception {
        final int mode;
        TextResultFault(int mode) { this.mode = mode; }
        @Override public String toString() {
            calls++;
            if (mode == 0) return TEXT;
            if (mode == 1) return null;
            throw sentinel;
        }
    }
    static class FreshFault extends Exception {
        FreshFault(Throwable cause) { super(cause); }
    }
    static boolean isNullText(String value) { return value == null; }
    static boolean endsInText(String value) { return value != null && value.endsWith(TEXT); }
    static class ReentrantFault extends Exception {
        int depth;
        ReentrantFault() { super("stored"); }
        @Override public String getMessage() {
            calls++;
            depth++;
            if (depth == 1) return getLocalizedMessage();
            return TEXT;
        }
    }
    interface Text { String get(); }
    interface Action { void invoke(); }
    static Text deferred(Throwable value) { return () -> value.getLocalizedMessage(); }
    static Action deferredVoid(Throwable value) { return () -> { value.getLocalizedMessage(); }; }
    static Text narrow(Throwable value) { return () -> {
        try { return value.getLocalizedMessage(); }
        catch (Exception caught) { return null; }
    }; }
    static Text broad(Throwable value) { return () -> {
        try { return value.getLocalizedMessage(); }
        catch (Throwable caught) { return caught == sentinel ? TEXT : "wrong error"; }
    }; }
    static java.util.function.Supplier<String> nativeDeferred(Throwable value) {
        return () -> value.getLocalizedMessage();
    }
    public static int run() {
        calls = 0;
        MessageFault fault = new MessageFault();
        if (!fault.toString().endsWith(": " + TEXT) || calls != 1) return 1;
        Throwable envelope = fault;
        if (envelope.getMessage() != TEXT || calls != 2) return 2;
        if (envelope.getLocalizedMessage() != TEXT || calls != 3) return 3;
        if (!envelope.toString().endsWith(": " + TEXT) || calls != 4) return 4;
        LocalizedFault localized = new LocalizedFault(0);
        if (!localized.toString().endsWith(": " + TEXT) || calls != 5) return 5;
        Throwable nullText = new LocalizedFault(1);
        if (nullText.getLocalizedMessage() != null || calls != 6) return 6;
        if (!nullText.toString().endsWith("LocalizedFault") || calls != 7) return 7;
        Throwable throwing = new LocalizedFault(2);
        try { throwing.toString(); return 8; }
        catch (Error actual) { if (actual != sentinel || calls != 8) return 9; }
        try { throwing.getLocalizedMessage(); return 10; }
        catch (Error actual) { if (actual != sentinel || calls != 9) return 11; }
        calls = 0;
        Text text = deferred(new LocalizedFault(0));
        if (calls != 0 || text.get() != TEXT || calls != 1) return 12;
        Text nullable = deferred(new LocalizedFault(1));
        if (calls != 1 || nullable.get() != null || calls != 2) return 13;
        Action action = deferredVoid(new LocalizedFault(2));
        if (calls != 2) return 14;
        try { action.invoke(); return 15; }
        catch (Error actual) { if (actual != sentinel || calls != 3) return 16; }
        Text narrow = narrow(new LocalizedFault(2));
        try { narrow.get(); return 17; }
        catch (Error actual) { if (actual != sentinel || calls != 4) return 18; }
        Text broad = broad(new LocalizedFault(2));
        if (broad.get() != TEXT || calls != 5) return 19;
        java.util.function.Supplier<String> nativeText = nativeDeferred(new LocalizedFault(0));
        if (calls != 5 || nativeText.get() != TEXT || calls != 6) return 20;
        java.util.function.Supplier<String> nativeNull = nativeDeferred(new LocalizedFault(1));
        if (nativeNull.get() != null || calls != 7) return 21;
        java.util.function.Supplier<String> nativeThrow = nativeDeferred(new LocalizedFault(2));
        if (calls != 7) return 22;
        try { nativeThrow.get(); return 23; }
        catch (Error actual) { if (actual != sentinel || calls != 8) return 24; }
        ReentrantFault reentrant = new ReentrantFault();
        Throwable reentrantView = reentrant;
        if (reentrantView.getMessage() != TEXT || reentrant.depth != 2 || calls != 10) return 25;
        calls = 0;
        Throwable result = new TextResultFault(0);
        if (isNullText(result.toString()) || calls != 1) return 26;
        Throwable nullableResult = new TextResultFault(1);
        if (!isNullText(nullableResult.toString()) || calls != 2) return 27;
        Throwable holder = new Exception();
        holder.initCause(nullableResult);
        if (!isNullText(holder.getCause().toString()) || calls != 3) return 28;
        Throwable throwingResult = new TextResultFault(2);
        try { isNullText(throwingResult.toString()); return 29; }
        catch (Error actual) { if (actual != sentinel || calls != 4) return 30; }
        calls = 0;
        Throwable cause = new TextResultFault(0);
        if (!endsInText(new FreshFault(cause).getMessage()) || calls != 1) return 31;
        if (!endsInText(new FreshFault(cause).getLocalizedMessage()) || calls != 2) return 32;
        if (!endsInText(new FreshFault(cause).toString()) || calls != 3) return 33;
        Throwable badCause = new TextResultFault(2);
        try { new FreshFault(badCause).getMessage(); return 34; }
        catch (Error actual) { if (actual != sentinel || calls != 4) return 35; }
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
