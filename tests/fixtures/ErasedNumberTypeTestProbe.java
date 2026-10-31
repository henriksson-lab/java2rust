public class ErasedNumberTypeTestProbe {
    static Object retained;
    static final class Mutable extends Number implements CharSequence {
        int calls;
        public int intValue() { calls++; return 7; }
        public long longValue() { calls++; return 7L; }
        public float floatValue() { calls++; return 7.0f; }
        public double doubleValue() { calls++; return 7.0; }
        public int length() { calls++; return 1; }
        public char charAt(int index) { calls++; return '7'; }
        public CharSequence subSequence(int start, int end) { calls++; return this; }
    }
    public static boolean check(Object value) {
        retained = value;
        return value instanceof Number;
    }
    public static int run() {
        if (!check(Byte.valueOf((byte) -1))) return 1;
        if (!check(Short.valueOf((short) 2))) return 2;
        if (!check(Integer.valueOf(3))) return 3;
        if (!check(Long.valueOf(4L))) return 4;
        if (!check(Float.valueOf(-0.0f))) return 5;
        if (!check(Double.valueOf(Double.NaN))) return 6;
        if (check(Boolean.TRUE)) return 7;
        if (check(Character.valueOf('7'))) return 8;
        if (check("7")) return 9;
        if (check(new Object())) return 10;
        if (check(null)) return 11;
        Mutable value = new Mutable();
        if (!check(value) || value.calls != 0) return 12;
        if (!check(retained) || value.calls != 0) return 13;
        if (retained != value) return 14;
        if (!(value instanceof Number) || value.calls != 0) return 15;
        if (check(new StringBuilder("7"))) return 16;
        if (check(new StringBuffer("7"))) return 17;
        if (check(java.nio.CharBuffer.allocate(1))) return 18;
        CharSequence sequence = value;
        if (!check(sequence) || value.calls != 0) return 19;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
