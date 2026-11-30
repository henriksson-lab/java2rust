public final class RetainedVarargsProbe {
    private static final IllegalStateException FAILURE = new IllegalStateException("argument");
    private static int trace;
    private static int evaluations;
    private static int intConstructions;
    private static int longConstructions;
    private static int methodCalls;
    private static int entryTrace;
    private static int[] saved;

    static final class IntHolder {
        private final int[] data;
        IntHolder(int... values) {
            intConstructions++;
            entryTrace = trace;
            data = values;
        }
        int[] values() { return data; }
    }

    static final class LongHolder {
        private final long[] data;
        LongHolder(long... values) {
            longConstructions++;
            entryTrace = trace;
            data = values;
        }
        long[] values() { return data; }
    }

    private static void retain(int... values) {
        methodCalls++;
        entryTrace = trace;
        saved = values;
    }
    private static int integer(int event, int value) {
        trace = trace * 10 + event;
        evaluations++;
        return value;
    }
    private static long wide(int event, long value) {
        trace = trace * 10 + event;
        evaluations++;
        return value;
    }
    private static int failInteger(int event) {
        trace = trace * 10 + event;
        evaluations++;
        throw FAILURE;
    }
    private static long failLong(int event) {
        trace = trace * 10 + event;
        evaluations++;
        throw FAILURE;
    }

    public static int run() {
        trace = 0;
        evaluations = 0;
        intConstructions = 0;
        longConstructions = 0;
        methodCalls = 0;
        entryTrace = -1;
        saved = null;

        IntHolder ints = new IntHolder(integer(1, 10), integer(2, 20), integer(3, 30));
        if (trace != 123 || evaluations != 3 || entryTrace != 123 || intConstructions != 1) return 1;
        if (ints.values().length != 3 || ints.values()[0] != 10 || ints.values()[2] != 30) return 2;
        int[] retained = ints.values();
        retained[1] = 42;
        if (ints.values() != retained || ints.values()[1] != 42) return 3;
        IntHolder empty = new IntHolder();
        IntHolder anotherEmpty = new IntHolder();
        if (empty.values() == null || empty.values().length != 0 || empty.values() == anotherEmpty.values()) return 4;

        trace = 0;
        evaluations = 0;
        LongHolder longs = new LongHolder(wide(1, 4294967296L), wide(2, -4294967297L));
        if (trace != 12 || evaluations != 2 || entryTrace != 12 || longConstructions != 1) return 5;
        if (longs.values().length != 2 || longs.values()[0] != 4294967296L || longs.values()[1] != -4294967297L) return 6;
        long[] retainedLongs = longs.values();
        retainedLongs[0] = 8589934592L;
        if (longs.values() != retainedLongs || longs.values()[0] != 8589934592L) return 7;
        LongHolder emptyLongs = new LongHolder();
        LongHolder anotherEmptyLongs = new LongHolder();
        if (emptyLongs.values() == null || emptyLongs.values().length != 0 || emptyLongs.values() == anotherEmptyLongs.values()) return 8;

        int[] supplied = {4, 5};
        IntHolder suppliedHolder = new IntHolder(supplied);
        if (suppliedHolder.values() != supplied) return 9;
        suppliedHolder.values()[0] = 6;
        supplied[1] = 7;
        if (supplied[0] != 6 || suppliedHolder.values()[1] != 7) return 10;
        long[] suppliedLongs = {4294967298L};
        LongHolder suppliedLongHolder = new LongHolder(suppliedLongs);
        if (suppliedLongHolder.values() != suppliedLongs) return 11;
        suppliedLongHolder.values()[0] = 4294967299L;
        if (suppliedLongs[0] != 4294967299L) return 12;
        if (new IntHolder((int[]) null).values() != null || new LongHolder((long[]) null).values() != null) return 13;

        trace = 0;
        evaluations = 0;
        retain(integer(1, 8), integer(2, 9));
        if (methodCalls != 1 || trace != 12 || evaluations != 2 || entryTrace != 12) return 14;
        if (saved.length != 2 || saved[0] != 8 || saved[1] != 9) return 15;
        int[] expanded = saved;
        expanded[0] = 11;
        if (saved != expanded || saved[0] != 11) return 16;
        retain();
        int[] emptyMethod = saved;
        retain();
        if (emptyMethod == null || emptyMethod.length != 0 || saved == emptyMethod || saved.length != 0) return 17;
        retain(supplied);
        if (saved != supplied) return 18;
        saved[0] = 12;
        if (suppliedHolder.values()[0] != 12) return 19;
        retain((int[]) null);
        if (saved != null) return 20;

        int before = intConstructions;
        trace = 0;
        evaluations = 0;
        try { new IntHolder(integer(1, 1), failInteger(2), integer(3, 3)); return 21; }
        catch (IllegalStateException ex) { if (ex != FAILURE) return 22; }
        if (trace != 12 || evaluations != 2 || intConstructions != before) return 23;
        before = longConstructions;
        trace = 0;
        evaluations = 0;
        try { new LongHolder(wide(1, 1L), failLong(2), wide(3, 3L)); return 24; }
        catch (IllegalStateException ex) { if (ex != FAILURE) return 25; }
        if (trace != 12 || evaluations != 2 || longConstructions != before) return 26;
        before = methodCalls;
        trace = 0;
        evaluations = 0;
        try { retain(integer(1, 1), failInteger(2), integer(3, 3)); return 27; }
        catch (IllegalStateException ex) { if (ex != FAILURE) return 28; }
        if (trace != 12 || evaluations != 2 || methodCalls != before || saved != null) return 29;
        return 0;
    }

    public static void main(String[] args) { System.out.println(run()); }
}
