
public final class SelectedObjectVarargsProbe {
    static int trace;
    static Object[] pack(Object... values) { return values; }
    static int step(int value) { trace = trace * 10 + value; return value; }
    static Object[] prefixed(int first, Object... values) {
        if (first != 1) throw new IllegalArgumentException();
        return values;
    }
    public static int run() {
        Object[] mixed = pack(1, null, 2L, 3.0);
        if (mixed.length != 4 || mixed[1] != null) return 1;
        if (((Integer)mixed[0]).intValue() != 1) return 2;
        if (((Long)mixed[2]).longValue() != 2L) return 3;
        if (((Double)mixed[3]).doubleValue() != 3.0) return 4;
        Object[] existing = {"kept"};
        Object[] same = pack(existing);
        if (same != existing) return 5;
        same[0] = null;
        if (existing[0] != null) return 6;
        Object[] empty = pack();
        Object[] another = pack();
        if (empty.length != 0 || another.length != 0 || empty == another) return 7;
        trace = 0;
        Object[] ordered = prefixed(step(1), step(2), null, step(3));
        if (trace != 123 || ordered.length != 3 || ordered[1] != null) return 8;
        Object[] nested = pack("first", existing);
        if (nested.length != 2 || nested[1] != existing) return 9;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
