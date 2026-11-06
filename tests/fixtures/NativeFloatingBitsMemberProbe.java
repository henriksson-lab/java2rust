public class NativeFloatingBitsMemberProbe {
    interface FloatBits { int apply(float value); }
    interface IntFloat { float apply(int value); }
    static int floatCanonical(float value) { return Float.floatToIntBits(value); }
    static int floatRaw(float value) { return Float.floatToRawIntBits(value); }
    static float floatFrom(int value) { return Float.intBitsToFloat(value); }
    static long doubleCanonical(double value) { return Double.doubleToLongBits(value); }
    static long doubleRaw(double value) { return Double.doubleToRawLongBits(value); }
    static double doubleFrom(long value) { return Double.longBitsToDouble(value); }
    static FloatBits floatCanonicalReference() { return Float::floatToIntBits; }
    static FloatBits floatRawReference() { return Float::floatToRawIntBits; }
    static IntFloat floatFromReference() { return Float::intBitsToFloat; }
    static java.util.function.DoubleToLongFunction doubleCanonicalReference() { return Double::doubleToLongBits; }
    static java.util.function.DoubleToLongFunction doubleRawReference() { return Double::doubleToRawLongBits; }
    static java.util.function.LongToDoubleFunction doubleFromReference() { return Double::longBitsToDouble; }
    public static int run() {
        float f = floatFrom(0x7fc01234);
        double d = doubleFrom(0x7ff8000000001234L);
        if (floatRaw(f) != 0x7fc01234) return 1;
        if (floatCanonical(f) != 0x7fc00000) return 2;
        if (floatRawReference().apply(f) != 0x7fc01234) return 3;
        if (floatCanonicalReference().apply(f) != 0x7fc00000) return 4;
        if (floatRaw(floatFromReference().apply(0x3f800000)) != 0x3f800000) return 5;
        if (floatRaw(-0.0f) != Integer.MIN_VALUE) return 6;
        if (floatRawReference().apply(-0.0f) != Integer.MIN_VALUE) return 7;
        if (floatRaw(0.0f) != 0) return 8;
        if (doubleRaw(d) != 0x7ff8000000001234L) return 9;
        if (doubleCanonical(d) != 0x7ff8000000000000L) return 10;
        if (doubleRawReference().applyAsLong(d) != 0x7ff8000000001234L) return 11;
        if (doubleCanonicalReference().applyAsLong(d) != 0x7ff8000000000000L) return 12;
        if (doubleRaw(doubleFromReference().applyAsDouble(0x3ff0000000000000L)) != 0x3ff0000000000000L) return 13;
        if (doubleRaw(-0.0) != Long.MIN_VALUE) return 14;
        if (doubleRawReference().applyAsLong(-0.0) != Long.MIN_VALUE) return 15;
        if (doubleRaw(0.0) != 0L) return 16;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
