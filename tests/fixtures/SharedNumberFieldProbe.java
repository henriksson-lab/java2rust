public final class SharedNumberFieldProbe extends Number {
    private static final long serialVersionUID = 1L;
    public static final SharedNumberFieldProbe ZERO = new SharedNumberFieldProbe(0, 1, 0L);
    private final int numerator;
    private final int denominator;
    private final long whole;
    SharedNumberFieldProbe(int numerator, int denominator, long whole) {
        this.numerator = numerator;
        this.denominator = denominator;
        this.whole = whole;
    }
    @Override public int intValue() { return numerator / denominator; }
    @Override public long longValue() { return whole; }
    @Override public float floatValue() { return (float)numerator / denominator; }
    @Override public double doubleValue() { return (double)numerator / denominator; }
    @Override public boolean equals(Object other) {
        if (this == other) return true;
        if (other instanceof SharedNumberFieldProbe) {
            final SharedNumberFieldProbe rhs = (SharedNumberFieldProbe)other;
            return Math.abs(numerator) == Math.abs(rhs.numerator) &&
                   Math.abs(denominator) == Math.abs(rhs.denominator);
        }
        return false;
    }
    int maxWith(SharedNumberFieldProbe rhs) { return Math.max(numerator, rhs.numerator); }
    int minWith(SharedNumberFieldProbe rhs) { return Math.min(numerator, rhs.numerator); }
    long longMaxWith(SharedNumberFieldProbe rhs) { return Math.max(whole, rhs.whole); }
    boolean explicitWith(SharedNumberFieldProbe rhs) {
        return Math.abs(this.numerator) == Math.abs(rhs.numerator);
    }
    int shadow(int numerator, SharedNumberFieldProbe rhs) { return Math.max(numerator, rhs.numerator); }
    public static int run() {
        SharedNumberFieldProbe first = new SharedNumberFieldProbe(17, 19, 2147483657L);
        SharedNumberFieldProbe second = new SharedNumberFieldProbe(-17, -19, 2147483658L);
        SharedNumberFieldProbe alias = second;
        if (!first.equals(alias)) return 1;
        if (!first.explicitWith(second)) return 2;
        if (first.maxWith(second) != 17 || first.minWith(second) != -17) return 3;
        if (first.longMaxWith(second) != 2147483658L) return 4;
        if (first.shadow(-31, second) != -17) return 5;
        if (!ZERO.equals(new SharedNumberFieldProbe(0, -1, 0L))) return 6;
        SharedNumberFieldProbe minimum = new SharedNumberFieldProbe(Integer.MIN_VALUE, 1, 0L);
        if (!minimum.equals(new SharedNumberFieldProbe(Integer.MIN_VALUE, -1, 0L))) return 7;
        boolean caught = false;
        try { first.maxWith(null); }
        catch (NullPointerException expected) { caught = true; }
        if (!caught) return 8;
        caught = false;
        try { first.minWith(null); }
        catch (NullPointerException expected) { caught = true; }
        if (!caught) return 9;
        if (first.equals(null) || first.equals("other")) return 10;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
