public class ConditionalEffectsProbe {
    static int calls;
    static double value(boolean fail) {
        calls++;
        if (fail) throw new IllegalArgumentException("failure");
        return 3.0;
    }
    static double negated(boolean simple, boolean fail) { return -(simple ? 1.0 : value(fail)); }
    static double arithmetic(boolean simple, boolean fail) { return 4.0 / (simple ? 2.0 : value(fail)); }
    public static int run() {
        calls = 0;
        if (negated(true, true) != -1 || calls != 0) return 1;
        if (negated(false, false) != -3 || calls != 1) return 2;
        if (arithmetic(true, true) != 2 || calls != 1) return 3;
        try { negated(false, true); return 4; }
        catch (IllegalArgumentException expected) { if (calls != 2) return 5; }
        try { arithmetic(false, true); return 6; }
        catch (IllegalArgumentException expected) { if (calls != 3) return 7; }
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
