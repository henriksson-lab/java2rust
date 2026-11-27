/** Runtime JNI mechanics only; no translated SOURCE algorithms. */
public final class DoubleMethodProbe {
    private static int calls;
    private static int selectorInitializations;
    private static final IllegalStateException FAILURE = new IllegalStateException("retained double failure");
    public interface Contract {
        double echo(double value);
        double fail(double value);
    }
    public static class Base implements Contract {
        private final double stored;
        public Base(double value) { calls = calls * 10 + 1; if (Double.isNaN(value)) throw FAILURE; stored = value; }
        public double stored() { return stored; }
        public double echo(double value) { calls = calls * 10 + 2; return value; }
        public double overridden(double value) { return value; }
        public double fail(double value) { calls = calls * 10 + 3; throw FAILURE; }
    }
    public static final class Child extends Base {
        public Child() { super(7.5); }
        @Override public double overridden(double value) { return value + 1.0; }
    }
    public static final class UninitializedSelector extends RuntimeException {
        static { selectorInitializations++; }
        public UninitializedSelector() {}
    }
    public static double identity(double value) { calls = calls * 10 + 4; return value; }
    public static int intIdentity(int value) { return value; }
    public static int calls() { return calls; }
    public static void reset() { calls = 0; }
    public static Throwable failure() { return FAILURE; }
    public static int selectorInitializations() { return selectorInitializations; }
    public static void main(String[] args) {
        Base base = new Base(-0.0);
        if (Double.doubleToRawLongBits(base.stored()) != Double.doubleToRawLongBits(-0.0)) throw new AssertionError();
        for (double value : new double[]{0.0, -0.0, 1.25, Double.POSITIVE_INFINITY, Double.NEGATIVE_INFINITY, Double.NaN}) {
            if (Double.doubleToRawLongBits(identity(value)) != Double.doubleToRawLongBits(value)) throw new AssertionError();
            Contract target = base;
            if (Double.doubleToRawLongBits(target.echo(value)) != Double.doubleToRawLongBits(value)) throw new AssertionError();
        }
        Child child = new Child();
        if (child.overridden(2.5) != 3.5) throw new AssertionError();
        reset();
        try { ((Contract) base).fail(1.0); throw new AssertionError(); }
        catch (IllegalStateException actual) { if (actual != FAILURE || calls != 3) throw new AssertionError(); }
        System.out.println("double-method-mechanics=0");
    }
}
