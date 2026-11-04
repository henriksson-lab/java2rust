import org.apache.commons.rng.UniformRandomProvider;

/** Original caller: all algorithms under observation are the pinned defaults. */
public class RngScalarDefaultsProbe {
    static final class Counter implements UniformRandomProvider {
        long state;
        int draws;
        Counter(long seed) { state = seed; }
        public long nextLong() {
            draws++;
            state = state * 6364136223846793005L + 1442695040888963407L;
            return state;
        }
    }
    static int rows;
    static void require(boolean condition, String label) {
        if (!condition) throw new AssertionError(label);
    }
    static void row(String label, String value, Counter counter) {
        rows++;
        System.out.println(label + "|" + value + "|draws=" + counter.draws + "|state=" + counter.state);
    }
    static String bytes(byte[] values) {
        String result = "";
        for (int index = 0; index < values.length; index++) {
            if (index != 0) result += ",";
            result += values[index];
        }
        return result;
    }
    static void byteCases() {
        int[] lengths = {0, 1, 7, 8, 9, 16, 17};
        for (int length : lengths) {
            Counter counter = new Counter(123456789L);
            UniformRandomProvider first = counter;
            UniformRandomProvider alias = first;
            byte[] values = new byte[length];
            alias.nextBytes(values);
            require(counter.draws == (length + 7) / 8, "whole-byte draws");
            row("bytes-whole-" + length, bytes(values), counter);
        }
        Counter counter = new Counter(-7L);
        UniformRandomProvider source = counter;
        byte[] values = {99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99};
        byte[] alias = values;
        source.nextBytes(alias, 2, 10);
        require(values == alias && values[0] == 99 && values[1] == 99
                && values[12] == 99 && values[13] == 99 && counter.draws == 2, "slice alias");
        row("bytes-slice", bytes(values), counter);
        source.nextBytes(values, values.length, 0);
        require(counter.draws == 2, "empty tail draws");
        row("bytes-empty-tail", bytes(values), counter);
        UniformRandomProvider same = source;
        long observed = same.nextLong();
        require(source == same && counter.draws == 3, "provider alias");
        row("provider-alias-nextLong", "" + observed, counter);
    }
    static void integerCases() {
        Counter counter = new Counter(0L);
        UniformRandomProvider source = counter;
        for (int index = 0; index < 4; index++) row("int-raw-" + index, "" + source.nextInt(), counter);
        int[] bounds = {1, 2, 16, 17, 1073741825, Integer.MAX_VALUE};
        for (int bound : bounds) {
            for (int index = 0; index < 6; index++) {
                int value = source.nextInt(bound);
                require(value >= 0 && value < bound, "int bound");
                row("int-bound-" + bound + "-" + index, "" + value, counter);
            }
        }
        int[][] ranges = {{-7, 11}, {-1, 0}, {Integer.MIN_VALUE, Integer.MAX_VALUE},
                {Integer.MIN_VALUE, 1}, {-100, Integer.MAX_VALUE}};
        for (int[] range : ranges) {
            for (int index = 0; index < 3; index++) {
                int value = source.nextInt(range[0], range[1]);
                require(value >= range[0] && value < range[1], "int range");
                row("int-range-" + range[0] + ":" + range[1] + "-" + index, "" + value, counter);
            }
        }
        for (int index = 0; index < 4; index++) row("long-raw-" + index, "" + source.nextLong(), counter);
        long[] longBounds = {1L, 2L, 16L, 17L, 4611686018427387905L, Long.MAX_VALUE};
        for (long bound : longBounds) {
            for (int index = 0; index < 6; index++) {
                long value = source.nextLong(bound);
                require(value >= 0 && value < bound, "long bound");
                row("long-bound-" + bound + "-" + index, "" + value, counter);
            }
        }
        long[][] longRanges = {{-7L, 11L}, {-1L, 0L}, {Long.MIN_VALUE, Long.MAX_VALUE},
                {Long.MIN_VALUE, 1L}, {-100L, Long.MAX_VALUE}};
        for (long[] range : longRanges) {
            for (int index = 0; index < 3; index++) {
                long value = source.nextLong(range[0], range[1]);
                require(value >= range[0] && value < range[1], "long range");
                row("long-range-" + range[0] + ":" + range[1] + "-" + index, "" + value, counter);
            }
        }
    }
    static void floatingCases() {
        Counter counter = new Counter(987654321L);
        UniformRandomProvider source = counter;
        for (int index = 0; index < 8; index++) row("boolean-" + index, "" + source.nextBoolean(), counter);
        for (int index = 0; index < 4; index++) {
            float value = source.nextFloat();
            require(value >= 0 && value < 1, "float raw");
            row("float-raw-" + index, "" + Float.floatToRawIntBits(value), counter);
        }
        float[] bounds = {Float.MIN_VALUE, 1.0f, 17.25f, Float.MAX_VALUE};
        for (float bound : bounds) {
            float value = source.nextFloat(bound);
            require(value >= 0 && value < bound, "float bound");
            row("float-bound-bits-" + Float.floatToRawIntBits(bound), "" + Float.floatToRawIntBits(value), counter);
        }
        float[][] ranges = {{-7.5f, 11.25f}, {-0.0f, Float.MIN_VALUE}, {-Float.MAX_VALUE, Float.MAX_VALUE}};
        for (float[] range : ranges) {
            float value = source.nextFloat(range[0], range[1]);
            require(value >= range[0] && value < range[1], "float range");
            row("float-range-bits-" + Float.floatToRawIntBits(range[0]) + ":" + Float.floatToRawIntBits(range[1]), "" + Float.floatToRawIntBits(value), counter);
        }
        for (int index = 0; index < 4; index++) {
            double value = source.nextDouble();
            require(value >= 0 && value < 1, "double raw");
            row("double-raw-" + index, "" + Double.doubleToRawLongBits(value), counter);
        }
        double[] doubleBounds = {Double.MIN_VALUE, 1.0, 17.25, Double.MAX_VALUE};
        for (double bound : doubleBounds) {
            double value = source.nextDouble(bound);
            require(value >= 0 && value < bound, "double bound");
            row("double-bound-bits-" + Double.doubleToRawLongBits(bound), "" + Double.doubleToRawLongBits(value), counter);
        }
        double[][] doubleRanges = {{-7.5, 11.25}, {-0.0, Double.MIN_VALUE}, {-Double.MAX_VALUE, Double.MAX_VALUE}};
        for (double[] range : doubleRanges) {
            double value = source.nextDouble(range[0], range[1]);
            require(value >= range[0] && value < range[1], "double range");
            row("double-range-bits-" + Double.doubleToRawLongBits(range[0]) + ":" + Double.doubleToRawLongBits(range[1]), "" + Double.doubleToRawLongBits(value), counter);
        }
    }
    static void errorCase(int code, int expected) {
        Counter counter = new Counter(42L);
        UniformRandomProvider source = counter;
        byte[] values = {11, 22, 33};
        int observed = 0;
        try {
            switch (code) {
                case 0: source.nextBytes(null); break;
                case 1: source.nextBytes(null, -1, -1); break;
                case 2: source.nextBytes(values, -1, 1); break;
                case 3: source.nextBytes(values, 0, -1); break;
                case 4: source.nextBytes(values, 2, 2); break;
                case 5: source.nextBytes(values, Integer.MAX_VALUE, Integer.MAX_VALUE); break;
                case 6: source.nextInt(0); break;
                case 7: source.nextInt(-1); break;
                case 8: source.nextInt(7, 7); break;
                case 9: source.nextInt(8, -8); break;
                case 10: source.nextLong(0L); break;
                case 11: source.nextLong(-1L); break;
                case 12: source.nextLong(7L, 7L); break;
                case 13: source.nextLong(8L, -8L); break;
                case 14: source.nextFloat(0.0f); break;
                case 15: source.nextFloat(-0.0f); break;
                case 16: source.nextFloat(-1.0f); break;
                case 17: source.nextFloat(Float.NaN); break;
                case 18: source.nextFloat(Float.POSITIVE_INFINITY); break;
                case 19: source.nextFloat(7.0f, 7.0f); break;
                case 20: source.nextFloat(8.0f, -8.0f); break;
                case 21: source.nextFloat(Float.NEGATIVE_INFINITY, 1.0f); break;
                case 22: source.nextFloat(1.0f, Float.POSITIVE_INFINITY); break;
                case 23: source.nextFloat(Float.NaN, 1.0f); break;
                case 24: source.nextFloat(1.0f, Float.NaN); break;
                case 25: source.nextDouble(0.0); break;
                case 26: source.nextDouble(-0.0); break;
                case 27: source.nextDouble(-1.0); break;
                case 28: source.nextDouble(Double.NaN); break;
                case 29: source.nextDouble(Double.POSITIVE_INFINITY); break;
                case 30: source.nextDouble(7.0, 7.0); break;
                case 31: source.nextDouble(8.0, -8.0); break;
                case 32: source.nextDouble(Double.NEGATIVE_INFINITY, 1.0); break;
                case 33: source.nextDouble(1.0, Double.POSITIVE_INFINITY); break;
                case 34: source.nextDouble(Double.NaN, 1.0); break;
                case 35: source.nextDouble(1.0, Double.NaN); break;
                default: throw new AssertionError("unknown case");
            }
        } catch (NullPointerException expectedNull) {
            observed = 1;
        } catch (IndexOutOfBoundsException expectedIndex) {
            observed = 2;
        } catch (IllegalArgumentException expectedArgument) {
            observed = 3;
        }
        require(observed == expected, "error class " + code);
        require(counter.draws == 0 && counter.state == 42L, "invalid call consumed state " + code);
        require(values[0] == 11 && values[1] == 22 && values[2] == 33, "invalid call mutated bytes " + code);
        row("error-" + code, "class=" + observed + ",bytes=" + bytes(values), counter);
    }
    public static void main(String[] args) {
        byteCases();
        integerCases();
        floatingCases();
        for (int code = 0; code < 36; code++) errorCase(code, code < 2 ? 1 : code < 6 ? 2 : 3);
        System.out.println("scalar-rows=" + rows);
    }
}
