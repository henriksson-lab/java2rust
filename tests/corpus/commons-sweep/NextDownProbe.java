public class NextDownProbe {
    static float correctedFloat(float draw, float bound) {
        float value = draw * bound;
        if (value >= bound) value = Math.nextDown(bound);
        return value;
    }
    static double correctedDouble(double draw, double bound) {
        double value = draw * bound;
        if (value >= bound) value = Math.nextDown(bound);
        return value;
    }
    static float fromFloat(Float value) { return Math.nextDown(value); }
    static double fromDouble(Double value) { return Math.nextDown(value); }
    public static int run() {
        if (Double.doubleToRawLongBits(Math.nextDown(1.0)) != 4607182418800017407L) return 1;
        if (Float.floatToRawIntBits(Math.nextDown(1.0f)) != 1065353215) return 2;
        if (Float.floatToRawIntBits(Math.nextDown(1)) != 1065353215) return 3;
        if (Float.floatToRawIntBits(Math.nextDown(1L)) != 1065353215) return 4;
        if (Double.doubleToRawLongBits(Math.nextDown(0.0)) != -9223372036854775807L) return 5;
        if (Float.floatToRawIntBits(Math.nextDown(-0.0f)) != -2147483647) return 6;
        if (Double.doubleToRawLongBits(Math.nextDown(-1.0)) != -4616189618054758399L) return 7;
        if (Float.floatToRawIntBits(Math.nextDown(-1.0f)) != -1082130431) return 8;
        if (Math.nextDown(Double.NEGATIVE_INFINITY) != Double.NEGATIVE_INFINITY) return 9;
        if (Math.nextDown(Float.POSITIVE_INFINITY) != Float.MAX_VALUE) return 10;
        if (!Double.isNaN(Math.nextDown(Double.NaN))) return 11;
        if (!Float.isNaN(Math.nextDown(Float.NaN))) return 12;
        if (Double.doubleToRawLongBits(StrictMath.nextDown(1.0)) != 4607182418800017407L) return 13;
        // A real bounded-draw correction: multiplication rounds back to the
        // smallest positive bound and the exclusive upper limit must survive.
        float floatDraw = Float.intBitsToFloat(1065353215);
        double doubleDraw = Double.longBitsToDouble(4607182418800017407L);
        if (Float.floatToRawIntBits(correctedFloat(floatDraw, Float.MIN_VALUE)) != 0) return 14;
        if (Double.doubleToRawLongBits(correctedDouble(doubleDraw, Double.MIN_VALUE)) != 0L) return 15;
        if (correctedFloat(0.5f, 10.0f) != 5.0f) return 16;
        if (correctedDouble(0.5, 10.0) != 5.0) return 17;
        if (Float.floatToRawIntBits(fromFloat(Float.valueOf(1.0f))) != 1065353215) return 18;
        if (Double.doubleToRawLongBits(fromDouble(Double.valueOf(1.0))) != 4607182418800017407L) return 19;
        try { fromFloat(null); return 20; } catch (NullPointerException expected) { }
        try { fromDouble(null); return 21; } catch (NullPointerException expected) { }
        return 0;
    }
    public static void main(String[] args) {
        int result = run();
        System.out.println(result);
        if (result != 0) throw new AssertionError(result);
    }
}
