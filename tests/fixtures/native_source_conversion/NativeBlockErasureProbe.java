interface ResultProducer<T, E extends Throwable> {
    T apply(String text) throws E;
}

public final class NativeBlockErasureProbe {
    static final class Sentinel extends RuntimeException {
        Sentinel() { super("conversion-sentinel"); }
    }

    static int[] calls;
    static int[] delta;
    static Sentinel sentinel;
    static ResultProducer<Integer, RuntimeException> retained;

    static void install() {
        int[] counts = calls;
        int[] offset = delta;
        Sentinel failure = sentinel;
        retained = text -> {
            counts[0]++;
            if ("sentinel".equals(text)) throw failure;
            if ("null".equals(text)) return null;
            return Integer.valueOf(text) + offset[0];
        };
    }

    static Object boxed(String text) {
        return Integer.valueOf(text) + 1;
    }

    public static int run() {
        calls = new int[]{0};
        delta = new int[]{1};
        sentinel = new Sentinel();
        install();
        if (calls[0] != 0) return 1;
        ResultProducer<Integer, RuntimeException> alias = retained;
        if (alias != retained) return 2;
        Integer first = alias.apply("7");
        if (first != 8 || calls[0] != 1) return 3;
        delta[0] = 5;
        if (retained.apply("7") != 12 || first != 8 || calls[0] != 2) return 4;
        Object absent = alias.apply("null");
        if (absent != null || calls[0] != 3) return 5;
        boolean parseFailure = false;
        try { alias.apply("bad"); }
        catch (NumberFormatException expected) { parseFailure = true; }
        if (!parseFailure || calls[0] != 4) return 6;
        boolean sameFailure = false;
        try { retained.apply("sentinel"); }
        catch (Sentinel actual) { sameFailure = actual == sentinel; }
        if (!sameFailure || calls[0] != 5) return 7;
        ResultProducer<Integer, RuntimeException> expression = text -> Integer.valueOf(text) + 2;
        if (expression.apply("3") != 5 || ((Integer) boxed("4")) != 5) return 8;
        return 0;
    }

    public static void main(String[] args) {
        int result = run();
        if (result != 0) throw new AssertionError(result);
        System.out.println(result);
    }
}
