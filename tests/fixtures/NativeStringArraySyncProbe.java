public class NativeStringArraySyncProbe {
    static java.lang.String original = new java.lang.String("native");
    static Object[] values;
    static java.lang.String nullable;
    static int calls;
    static java.lang.String next() { calls++; return nullable; }
    static int run() {
        nullable = original;
        values = new Object[]{original, next(), "\uDC00", null};
        if (calls != 1 || values[0] != values[1] || values[3] != null) return 1;
        if ((java.lang.String)values[0] != original) return 2;
        if (!values[0].equals("native") || values[0].hashCode() != original.hashCode()) return 3;
        if (values[0].getClass() != java.lang.String.class) return 4;
        CharSequence sequence = (CharSequence)values[1];
        if (sequence != original || sequence.length() != 6) return 5;
        java.lang.String lone = (java.lang.String)values[2];
        if (lone.length() != 1 || lone.charAt(0) != '\uDC00') return 6;
        nullable = null;
        values = new Object[]{next(), original};
        if (calls != 2 || values[0] != null || values[1] != original) return 7;
        if (!java.lang.String.format("%s:%s", values).equals("null:native")) return 8;
        return 0;
    }
    public static void main(java.lang.String[] args) { System.out.println(run()); }
}
