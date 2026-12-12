public final class NativeFloatingClassificationProbe {
    private static boolean doubleInfinite(java.lang.Double value) {
        return java.lang.Double.isInfinite(value);
    }

    private static boolean doubleFinite(int value) {
        return java.lang.Double.isFinite(value);
    }

    private static boolean floatInfinite(float value) {
        return java.lang.Float.isInfinite(value);
    }

    private static boolean floatFinite(float value) {
        return java.lang.Float.isFinite(value);
    }

    private static final class Double {
        static boolean isInfinite(double value) { return value == 7.0; }
    }

    public static void main(String[] args) {
        System.out.println(doubleInfinite((-1.0 / 0.0)) + "|"
                + doubleInfinite((0.0 / 0.0)) + "|" + doubleFinite(Integer.MAX_VALUE) + "|"
                + floatInfinite((1.0f / 0.0f)) + "|" + floatFinite((0.0f / 0.0f))
                + "|" + floatFinite(-0.0f));
        try {
            doubleInfinite(null);
        } catch (NullPointerException expected) {
            System.out.println("null-unboxing");
        }
        System.out.println(Double.isInfinite(7.0) + "|" + Double.isInfinite((1.0 / 0.0)));
    }
}
