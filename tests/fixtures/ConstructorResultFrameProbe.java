public final class ConstructorResultFrameProbe {
    static int trace;
    static int declarationCalls;
    static int checkedCalls;
    static int bodyCalls;
    static int finallyCalls;
    static Sentinel sentinel;

    static final class Sentinel extends Exception {
        Sentinel() { super("constructor sentinel"); }
    }

    static int declaration() {
        declarationCalls++;
        trace = trace * 10 + 1;
        return 7;
    }

    static int checked(int seed, boolean fail) throws Sentinel {
        checkedCalls++;
        trace = trace * 10 + 2;
        if (fail) throw sentinel;
        return seed + 10;
    }

    static void body() {
        bodyCalls++;
        trace = trace * 10 + 3;
    }

    static void finish() {
        finallyCalls++;
        trace = trace * 10 + 4;
    }

    static void reset(Sentinel chosen) {
        trace = 0;
        declarationCalls = 0;
        checkedCalls = 0;
        bodyCalls = 0;
        finallyCalls = 0;
        sentinel = chosen;
    }

    static void check(boolean condition) {
        if (!condition) throw new AssertionError("constructor result frame");
    }

    static void complete(boolean failed) {
        check(trace == (failed ? 124 : 1234));
        check(declarationCalls == 1 && checkedCalls == 1 && finallyCalls == 1);
        check(bodyCalls == (failed ? 0 : 1));
    }

    static final class Seeded {
        int marker = declaration();
        final int value;
        Seeded(boolean fail) throws Sentinel {
            this.value = checked(7, fail);
            body();
        }
        Seeded() throws Sentinel { this(false); }
    }

    static final class SelfDependent {
        int marker = declaration();
        final int value;
        SelfDependent(boolean fail) throws Sentinel {
            this.value = checked(this.marker, fail);
            body();
        }
    }

    public static int run() throws Sentinel {
        Sentinel chosen = new Sentinel();

        reset(chosen);
        try {
            Seeded value = new Seeded(false);
            check(value.marker == 7 && value.value == 17);
        } finally {
            finish();
        }
        complete(false);

        reset(chosen);
        try {
            new Seeded(true);
            throw new AssertionError("seeded constructor returned");
        } catch (Sentinel actual) {
            check(actual == chosen);
        } finally {
            finish();
        }
        complete(true);

        reset(chosen);
        try {
            Seeded value = new Seeded();
            check(value.marker == 7 && value.value == 17);
        } finally {
            finish();
        }
        complete(false);

        reset(chosen);
        try {
            SelfDependent value = new SelfDependent(false);
            check(value.marker == 7 && value.value == 17);
        } finally {
            finish();
        }
        complete(false);

        reset(chosen);
        try {
            new SelfDependent(true);
            throw new AssertionError("self-dependent constructor returned");
        } catch (Sentinel actual) {
            check(actual == chosen);
        } finally {
            finish();
        }
        complete(true);
        return 0;
    }

    public static void main(String[] args) throws Sentinel {
        check(run() == 0);
        System.out.println(0);
    }
}
