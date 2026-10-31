public class ErasedValueProtocolProbe {
    static int calls;
    public boolean equals(Object other) { calls++; return other != null; }
    public int hashCode() { calls++; return 77; }
    static void resetCalls() { calls = 0; }
    static int callCount() { return calls; }
    static Object source() { return new ErasedValueProtocolProbe(); }
    static int run() {
        Object left = new Integer(192), right = new Integer(192);
        if (!left.equals(right) || left.hashCode() != 192) return 1;
        if (left.equals(new Long(192))) return 2;
        Object negative = new Double(-0.0), positive = new Double(0.0);
        if (negative.equals(positive) || negative.hashCode() != Integer.MIN_VALUE) return 3;
        Object nan = new Double(Double.NaN), anotherNan = new Double(Double.NaN);
        if (!nan.equals(anotherNan) || nan.hashCode() != 2146959360) return 4;
        Object first = new String("x"), second = new String("x");
        if (!first.equals(second) || first.hashCode() != 120) return 5;
        resetCalls();
        Object value = source();
        if (value.equals(null) || !value.equals(value)) return 6;
        if (value.hashCode() != 77 || callCount() != 3) return 7;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
