public class NumericNarrowingContracts {
    static int calls;
    static double next() { calls++; return 130.0; }
    static byte narrow(double value) { return (byte) value; }
    static int argument(byte value) { return value; }
    static int run() {
        byte local = (byte) next();
        if (local != -126 || calls != 1) return 1;
        if (argument((byte) next()) != -126 || calls != 2) return 2;
        if (((byte) next()) + 1 != -125 || calls != 3) return 3;
        if (narrow(-130.0) != 126) return 4;
        float single = 130.0f;
        if ((byte) single != -126) return 5;
        if ((short) 65540.0 != 4 || (short) (-65540.0) != -4) return 6;
        if ((char) (-1.0) != 65535 || (char) 65537.0 != 1) return 7;
        if ((byte) Double.NaN != 0 || (char) Double.NaN != 0) return 8;
        if (narrow(Double.POSITIVE_INFINITY) != -1 || narrow(Double.NEGATIVE_INFINITY) != 0) return 9;
        if ((short) Double.POSITIVE_INFINITY != -1 || (char) Double.POSITIVE_INFINITY != 65535) return 10;
        if ((byte) 130 != -126 || (char) (-1L) != 65535) return 11;
        if ((int) 130.75 != 130 || (long) (-130.75) != -130L) return 12;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
