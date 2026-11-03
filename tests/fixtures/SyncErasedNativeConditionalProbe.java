public class SyncErasedNativeConditionalProbe {
    static Object saved;
    static int trace;
    static String text(boolean fail) {
        trace = trace * 10 + 1;
        return fail ? "bad" : "17";
    }
    static int after() { trace = trace * 10 + 2; return 7; }
    static void sink(Object value, int marker) {
        trace = trace * 10 + 3;
        if (marker != 7) throw new AssertionError();
        saved = value;
    }
    static void choose(boolean selected, boolean fail, Object fallback) {
        sink(selected ? Integer.valueOf(text(fail)) : fallback, after());
    }
    static void nullable(boolean selected, boolean fail) {
        sink(selected ? Integer.valueOf(text(fail)) : null, after());
    }
    public static int run() {
        trace = 0;
        choose(false, true, null);
        if (trace != 23 || saved != null) return 1;
        trace = 0;
        choose(true, false, null);
        if (trace != 123 || saved == null) return 2;
        Object prior = saved;
        trace = 0;
        try { choose(true, true, null); return 3; }
        catch (NumberFormatException expected) {}
        if (trace != 1 || saved != prior) return 4;
        trace = 0;
        nullable(false, true);
        if (trace != 23 || saved != null) return 5;
        trace = 0;
        nullable(true, false);
        if (trace != 123 || saved == null) return 6;
        trace = 0;
        try { nullable(true, true); return 7; }
        catch (NumberFormatException expected) {}
        if (trace != 1) return 8;
        return 0;
    }
    public static void main(String[] args) {
        if (run() != 0) throw new AssertionError();
        System.out.println(0);
    }
}
