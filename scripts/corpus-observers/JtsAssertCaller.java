import org.locationtech.jts.util.Assert;

public final class JtsAssertCaller {
    private static int trace;

    private static final class Probe {
        private final int role;
        private final int behavior;

        Probe(int role, int behavior) {
            this.role = role;
            this.behavior = behavior;
        }

        @Override public boolean equals(Object other) {
            trace = 10 * trace + 1;
            if (behavior == 2) throw new IllegalStateException("equals");
            return behavior == 1 && other == null;
        }

        @Override public String toString() {
            trace = 10 * trace + role;
            if (behavior == 3) throw new IllegalStateException("text");
            if (role == 2) return "expected";
            return "actual";
        }
    }

    public static String exercise(int scenario) {
        trace = 0;
        Object expected = new Probe(2, 0);
        Object actual = new Probe(3, 0);
        if (scenario == 1) {
            expected = null;
            actual = new Probe(3, 1);
        }
        if (scenario == 2) actual = new Probe(3, 2);
        if (scenario == 3) expected = new Probe(2, 3);
        if (scenario == 4) actual = null;
        try {
            Assert.equals(expected, actual, "detail");
            return "returned|" + trace;
        } catch (NullPointerException failure) {
            return "null receiver|" + trace;
        } catch (RuntimeException failure) {
            return failure.getMessage() + "|" + trace;
        }
    }
}
