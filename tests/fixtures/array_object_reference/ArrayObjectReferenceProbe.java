public final class ArrayObjectReferenceProbe {
    static Object[] slot;
    static int trace;
    static Object through(Object value) { return value; }
    static boolean same(Object value, Object[] array) { return value == array && array == value; }
    static Object left() { trace = trace * 10 + 1; return slot[0]; }
    static Object[] right(Object[] expected) { trace = trace * 10 + 2; slot[0] = null; return expected; }
    static Object throwingLeft() { trace = trace * 10 + 3; throw new IllegalStateException(); }
    static Object[] skippedRight() { trace = trace * 10 + 4; return null; }
    public static int run() {
        Object[] original = {"kept"};
        Object erased = original;
        if (erased != original || original != erased || !same(erased, original)) return 1;
        Object copied = through(erased);
        if (copied != original || !same(copied, original)) return 2;
        Object[] store = {erased, original, null};
        if (store[0] != original || original != store[1] || store[2] != null) return 3;
        store[2] = original;
        if (store[2] != original || !same(store[2], original)) return 4;
        Object[] restored = (Object[]) store[1];
        restored[0] = null;
        if (original[0] != null || !same(store[0], restored)) return 5;
        Object[] different = {"kept"};
        if (erased == different || different == erased || same(erased, different)) return 6;
        Object absent = null;
        Object[] absentArray = null;
        if (!same(absent, absentArray) || erased == absentArray || absent == original) return 7;
        if ((Object[]) absent != absentArray) return 8;
        try {
            String[] wrong = (String[]) erased;
            return 9;
        } catch (ClassCastException expected) {
            // The original array runtime class survives Object storage.
        }
        Object[] expected = {"saved"};
        slot = new Object[] {expected};
        trace = 0;
        if (left() != right(expected) || trace != 12 || slot[0] != null) return 10;
        slot[0] = expected;
        trace = 0;
        if (right(expected) == left() || trace != 21 || slot[0] != null) return 11;
        trace = 0;
        try {
            boolean ignored = throwingLeft() == skippedRight();
            return 12;
        } catch (IllegalStateException expectedFailure) {
            if (trace != 3) return 13;
        }
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
