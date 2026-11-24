public class ConstructorReceiverPhasesProbe {
    interface Converter<T, E extends Throwable> {
        T apply(String input) throws E;
    }

    static class Builder {
        final String option;
        final Converter<?, ?> converter;
        Builder(String option, Converter<?, ?> converter) {
            this.option = option;
            this.converter = converter;
        }
    }

    static int trace;
    static boolean superFail;
    static boolean initFail;
    static boolean earlyReturn;
    static boolean defaultsSeen;
    static int observed;
    static Parent escaped;
    static final RuntimeException cause = new RuntimeException("constructor-phase-cause");
    static final RuntimeException marker = new RuntimeException("constructor-phase-marker", cause);

    static int mark(int digit) {
        trace = trace * 10 + digit;
        return digit;
    }

    static class Parent {
        Parent(int ignored) {
            mark(3);
            escaped = this;
            observed = read();
            if (superFail) throw marker;
        }
        int read() { return -1; }
    }

    static class Child extends Parent {
        int first = mark(4);
        { mark(5); if (initFail) throw marker; }
        Object late = new Object();
        final String option;
        Converter<?, ?> converter;

        Child(Builder builder) {
            this(builder, mark(1));
            mark(7);
        }

        Child(Builder builder, int ignored) {
            super(mark(2));
            option = builder.option;
            converter = builder.converter;
            if (earlyReturn) return;
            mark(6);
        }

        @Override int read() {
            defaultsSeen = first == 0 && late == null && option == null && converter == null;
            return first;
        }
    }

    static void reset(boolean failSuper, boolean failInitializer, boolean returnEarly) {
        trace = 0;
        superFail = failSuper;
        initFail = failInitializer;
        earlyReturn = returnEarly;
        defaultsSeen = false;
        observed = -1;
        escaped = null;
    }

    public static int run() {
        String option = new String("retained-option");
        Converter<String, RuntimeException> converter = input -> input;
        Builder builder = new Builder(option, converter);

        reset(false, false, false);
        Child normal = new Child(builder);
        if (trace != 1234567 || escaped != normal || !defaultsSeen || observed != 0) return 1;
        if (normal.first != 4 || normal.late == null || normal.option != option || normal.converter != converter) return 2;

        reset(false, false, true);
        Child returned = new Child(builder);
        if (trace != 123457 || escaped != returned || returned == normal || !defaultsSeen || observed != 0) return 3;
        if (returned.first != 4 || returned.late == null || returned.late == normal.late
            || returned.option != option || returned.converter != converter) return 4;

        reset(true, false, false);
        try { new Child(builder); return 5; }
        catch (RuntimeException failure) { if (failure != marker || failure.getCause() != cause) return 6; }
        Child superFailed = (Child) escaped;
        if (trace != 123 || superFailed == null || !defaultsSeen || observed != 0) return 7;
        if (superFailed.first != 0 || superFailed.late != null || superFailed.option != null || superFailed.converter != null) return 8;

        reset(false, true, false);
        try { new Child(builder); return 9; }
        catch (RuntimeException failure) { if (failure != marker || failure.getCause() != cause) return 10; }
        Child initializerFailed = (Child) escaped;
        if (trace != 12345 || initializerFailed == null || initializerFailed == superFailed || !defaultsSeen || observed != 0) return 11;
        if (initializerFailed.first != 4 || initializerFailed.late != null
            || initializerFailed.option != null || initializerFailed.converter != null) return 12;

        reset(false, false, false);
        try { new Child(null); return 13; }
        catch (NullPointerException expected) { }
        Child bodyFailed = (Child) escaped;
        if (trace != 12345 || bodyFailed == null || bodyFailed == initializerFailed || !defaultsSeen || observed != 0) return 14;
        if (bodyFailed.first != 4 || bodyFailed.late == null || bodyFailed.option != null || bodyFailed.converter != null) return 15;
        return 0;
    }

    public static void main(String[] args) {
        int result = run();
        if (result != 0) throw new AssertionError(result);
        System.out.println("normal=1234567;earlyReturn=123457;superThrow=123;initializerThrow=12345;bodyNull=12345");
        System.out.println("defaults=true;escapedIdentity=true;phaseNulls=true;retainedAliases=true;originalThrow=true");
    }
}
