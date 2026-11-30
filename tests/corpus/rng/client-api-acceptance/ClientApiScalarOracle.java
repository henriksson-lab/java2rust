import org.apache.commons.rng.UniformRandomProvider;

/** Scripted inputs exercise the unchanged client-api algorithms and dispatch. */
public final class ClientApiScalarOracle {
    static void check(boolean condition) {
        if (!condition) throw new AssertionError();
    }

    static final class LongScript implements UniformRandomProvider {
        final long[] words;
        int cursor;
        int calls;
        int throwOnCall;
        IllegalStateException failure;
        byte[] touched;
        boolean reenter;
        boolean inside;
        int nested;

        LongScript(long... words) { this.words = words; }

        @Override public long nextLong() {
            calls++;
            if (calls == throwOnCall) throw failure;
            if (touched != null) touched[0] = 42;
            if (reenter && !inside) {
                inside = true;
                nested = nextInt(1);
                inside = false;
            }
            return words[cursor++];
        }
    }

    static final class IntScript implements UniformRandomProvider {
        final int[] words;
        int cursor;
        int calls;
        int longCalls;
        int throwOnCall;
        IllegalStateException failure;

        IntScript(int... words) { this.words = words; }

        @Override public int nextInt() {
            calls++;
            if (calls == throwOnCall) throw failure;
            return words[cursor++];
        }

        @Override public long nextLong() {
            longCalls++;
            throw new AssertionError("overridden nextInt must be selected");
        }
    }

    static void defaultsAndAliases() {
        LongScript source = new LongScript(0x89abcdef01234567L, Long.MIN_VALUE, -1L, -1L);
        UniformRandomProvider view = source;
        check(view.nextInt() == 0x89abcdef);
        check(view.nextBoolean());
        check(view.nextFloat() == 0x1.fffffep-1f);
        check(view.nextDouble() == 0x1.fffffffffffffp-1);
        check(source.calls == 4 && source.cursor == 4);

        IntScript override = new IntScript(Integer.MIN_VALUE, -1);
        check(override.nextBoolean());
        check(override.nextFloat() == 0x1.fffffep-1f);
        check(override.calls == 2 && override.longCalls == 0);

        LongScript falseLong = new LongScript(0L);
        UniformRandomProvider falseLongView = falseLong;
        check(!falseLongView.nextBoolean());
        check(falseLong.calls == 1 && falseLong.cursor == 1);
        IntScript falseInt = new IntScript(0);
        UniformRandomProvider falseIntView = falseInt;
        check(!falseIntView.nextBoolean());
        check(falseInt.calls == 1 && falseInt.cursor == 1 && falseInt.longCalls == 0);

        IntScript state = new IntScript(0, -1, 0x40000000, 7);
        UniformRandomProvider first = state;
        UniformRandomProvider alias = first;
        check(first == alias);
        check(first.nextInt(10) == 9);
        check(state.calls == 2 && state.cursor == 2 && state.longCalls == 0);
        check(alias.nextInt(8) == 2);
        check(first.nextInt() == 7);
        check(state.calls == 4 && state.cursor == 4 && state.longCalls == 0);
    }

    static void boundsAndRejection() {
        IntScript one = new IntScript(0);
        check(one.nextInt(1) == 0 && one.calls == 1);
        LongScript longs = new LongScript(-1L, 0L, 123L);
        check(longs.nextLong(10) == 0 && longs.calls == 2 && longs.cursor == 2);
        check(longs.nextLong(1) == 0 && longs.calls == 3 && longs.cursor == 3);
        IntScript ints = new IntScript(Integer.MAX_VALUE, Integer.MIN_VALUE);
        check(ints.nextInt(Integer.MIN_VALUE, Integer.MAX_VALUE) == Integer.MIN_VALUE);
        check(ints.calls == 2 && ints.cursor == 2 && ints.longCalls == 0);
        LongScript range = new LongScript(Long.MAX_VALUE, Long.MIN_VALUE);
        check(range.nextLong(Long.MIN_VALUE, Long.MAX_VALUE) == Long.MIN_VALUE);
        check(range.calls == 2 && range.cursor == 2);
    }

    static void ordinaryRanges() {
        // Power-of-two widths avoid rejection: one original draw per call.
        IntScript ints = new IntScript(Integer.MIN_VALUE);
        check(ints.nextInt(10, 18) == 14);
        check(ints.calls == 1 && ints.cursor == 1 && ints.longCalls == 0);
        LongScript longs = new LongScript(8L);
        check(longs.nextLong(10, 18) == 14);
        check(longs.calls == 1 && longs.cursor == 1);
        IntScript floats = new IntScript(Integer.MIN_VALUE, Integer.MIN_VALUE);
        check(floats.nextFloat(8f) == 4f);
        check(floats.nextFloat(-4f, 8f) == 2f);
        check(floats.calls == 2 && floats.cursor == 2 && floats.longCalls == 0);
    }

    static void bytes() {
        for (int length : new int[] {0, 1, 7, 8, 9}) {
            LongScript source = new LongScript(0x0807060504030201L, 0x1817161514131211L);
            byte[] output = new byte[length];
            source.nextBytes(output);
            for (int i = 0; i < length; i++) check(output[i] == (i < 8 ? i + 1 : 17));
            check(source.calls == (length + 7) / 8 && source.cursor == source.calls);
        }
        LongScript signed = new LongScript(0x80ff7f0100fe0203L);
        byte[] signedBytes = new byte[8];
        signed.nextBytes(signedBytes);
        byte[] expected = {3, 2, -2, 0, 1, 127, -1, -128};
        for (int i = 0; i < 8; i++) check(signedBytes[i] == expected[i]);

        LongScript offset = new LongScript(0x0807060504030201L, 0x1817161514131211L);
        byte[] buffer = new byte[12];
        for (int i = 0; i < buffer.length; i++) buffer[i] = 99;
        byte[] alias = buffer;
        offset.nextBytes(buffer, 2, 9);
        check(alias == buffer && alias[0] == 99 && alias[1] == 99 && alias[11] == 99);
        for (int i = 0; i < 9; i++) check(alias[i + 2] == (i < 8 ? i + 1 : 17));
        check(offset.calls == 2);
        offset.nextBytes(buffer, buffer.length, 0);
        check(offset.calls == 2);

        LongScript touching = new LongScript(1L);
        touching.touched = new byte[1];
        touching.nextBytes(touching.touched);
        check(touching.touched[0] == 1 && touching.calls == 1);
    }

    static void invalidBeforeDraw() {
        LongScript source = new LongScript(0L);
        for (int test = 0; test < 11; test++) {
            boolean caught = false;
            try {
                switch (test) {
                case 0: source.nextInt(0); break;
                case 1: source.nextLong(-1); break;
                case 2: source.nextInt(3, 3); break;
                case 3: source.nextLong(4, 2); break;
                case 4: source.nextFloat(0f); break;
                case 5: source.nextDouble(Double.NaN); break;
                case 6: source.nextFloat(Float.POSITIVE_INFINITY); break;
                case 7: source.nextDouble(-1, Double.POSITIVE_INFINITY); break;
                case 8: source.nextFloat(2f, 1f); break;
                case 9: source.nextDouble(2, 2); break;
                default: source.nextInt(-1); break;
                }
            } catch (IllegalArgumentException expected) {
                caught = true;
                if (test == 0) check("Upper bound must be above zero: 0".equals(expected.getMessage()));
                if (test == 2) check("Invalid range: [3, 3)".equals(expected.getMessage()));
            }
            check(caught && source.calls == 0 && source.cursor == 0);
        }
        boolean nullArray = false;
        try { source.nextBytes(null); }
        catch (NullPointerException expected) { nullArray = true; }
        check(nullArray && source.calls == 0);
        byte[] data = new byte[3];
        boolean badRange = false;
        try { source.nextBytes(data, -1, 1); }
        catch (IndexOutOfBoundsException expected) {
            badRange = true;
            check("Range [-1, -1 + 1) out of bounds for length 3".equals(expected.getMessage()));
        }
        check(badRange && source.calls == 0 && data[0] == 0);

        LongScript invalidBytes = new LongScript(7L);
        byte[] preserved = {91, 92, 93};
        int[] starts = {0, 2, Integer.MAX_VALUE};
        int[] sizes = {-1, 2, 1};
        for (int test = 0; test < starts.length; test++) {
            boolean rejected = false;
            try { invalidBytes.nextBytes(preserved, starts[test], sizes[test]); }
            catch (IndexOutOfBoundsException expected) { rejected = true; }
            check(rejected && invalidBytes.calls == 0 && invalidBytes.cursor == 0);
            check(preserved[0] == 91 && preserved[1] == 92 && preserved[2] == 93);
        }
        boolean nullWins = false;
        try { invalidBytes.nextBytes(null, -1, -1); }
        catch (NullPointerException expected) { nullWins = true; }
        check(nullWins && invalidBytes.calls == 0 && invalidBytes.cursor == 0);
    }

    static void floatingBounds() {
        LongScript ordinary = new LongScript(Long.MIN_VALUE, Long.MIN_VALUE);
        check(ordinary.nextDouble(8) == 4);
        check(ordinary.nextDouble(-4, 8) == 2);
        check(ordinary.calls == 2);
        LongScript tiny = new LongScript(-1L);
        check(tiny.nextDouble(Double.MIN_VALUE) == 0 && tiny.calls == 1);
        IntScript small = new IntScript(-1);
        check(small.nextFloat(Float.MIN_VALUE) == 0 && small.calls == 1 && small.longCalls == 0);
        LongScript adjacent = new LongScript(-1L);
        check(adjacent.nextDouble(1, 0x1.0000000000001p0) == 1 && adjacent.calls == 1);
        LongScript wide = new LongScript(Long.MIN_VALUE);
        check(wide.nextDouble(-Double.MAX_VALUE, Double.MAX_VALUE) == 0 && wide.calls == 1);
    }

    static void failureAndReentry() {
        IllegalStateException sentinel = new IllegalStateException("scripted retry");
        IntScript source = new IntScript(0, -1);
        source.failure = sentinel;
        source.throwOnCall = 2;
        boolean caught = false;
        try { source.nextInt(10); }
        catch (IllegalStateException failure) { caught = failure == sentinel; }
        check(caught && source.calls == 2 && source.cursor == 1 && source.longCalls == 0);
        source.throwOnCall = 0;
        check(source.nextInt(10) == 9 && source.calls == 3 && source.cursor == 2);

        LongScript partial = new LongScript(0x0807060504030201L, 17L);
        partial.failure = sentinel;
        partial.throwOnCall = 2;
        byte[] bytes = new byte[9];
        for (int i = 0; i < bytes.length; i++) bytes[i] = 99;
        caught = false;
        try { partial.nextBytes(bytes); }
        catch (IllegalStateException failure) { caught = failure == sentinel; }
        check(caught && partial.calls == 2 && partial.cursor == 1 && bytes[8] == 99);
        for (int i = 0; i < 8; i++) check(bytes[i] == i + 1);
        partial.throwOnCall = 0;
        check(partial.nextLong() == 17L && partial.calls == 3 && partial.cursor == 2);

        LongScript recursive = new LongScript(0L, 123L);
        recursive.reenter = true;
        check(recursive.nextLong() == 123L);
        check(recursive.nested == 0 && recursive.calls == 2 && recursive.cursor == 2 && !recursive.inside);
    }

    public static int run() {
        defaultsAndAliases();
        boundsAndRejection();
        ordinaryRanges();
        bytes();
        invalidBeforeDraw();
        floatingBounds();
        failureAndReentry();
        return 0;
    }

    public static void main(String[] args) { System.out.println(run()); }
}
