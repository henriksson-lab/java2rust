public class NumericReferenceProbe {
    static class Mutable extends Number {
        int value;
        int reads;
        Mutable(int value) { this.value = value; }
        public int intValue() { reads++; return value; }
        public long longValue() { reads++; return value; }
        public float floatValue() { reads++; return value; }
        public double doubleValue() { reads++; return value; }
        public byte byteValue() { reads++; return (byte) (value + 1); }
    }
    static Number retain(Number value) { return value; }
    public static int run() {
        Long boxed = Long.valueOf(17);
        Number left = boxed;
        Number right = boxed;
        if (left != right || left != boxed || retain(left) != boxed) return 1;
        if (left != Long.valueOf(17)) return 2;
        Number integer = Long.valueOf(Long.MAX_VALUE);
        if (integer.getClass() != Long.class || integer.longValue() != Long.MAX_VALUE) return 3;
        Number negativeZero = Double.valueOf(-0.0);
        if (negativeZero.getClass() != Double.class || Double.doubleToRawLongBits(negativeZero.doubleValue()) != Long.MIN_VALUE) return 4;
        if (Long.valueOf(1).equals(Double.valueOf(1.0))) return 5;
        Mutable original = new Mutable(7);
        Number view = retain(original);
        original.value = 11;
        if (view.getClass() != Mutable.class || view.intValue() != 11 || view.byteValue() != 12 || view.doubleValue() != 11.0) return 6;
        if (original.reads != 3) return 7;
        java.util.function.Supplier<Number> escaped = () -> original;
        Number later = escaped.get();
        original.value = 13;
        if (later != view || later.longValue() != 13 || original.reads != 4) return 8;
        Number absent = null;
        boolean caught = false;
        try { absent.intValue(); } catch (NullPointerException expected) { caught = true; }
        if (!caught || original.reads != 4) return 9;
        return 0;
    }
    public static void main(String[] args) {
        int result = run();
        System.out.println(result);
        if (result != 0) throw new AssertionError(result);
    }
}
