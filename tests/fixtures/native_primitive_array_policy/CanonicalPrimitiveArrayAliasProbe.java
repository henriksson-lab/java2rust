public final class CanonicalPrimitiveArrayAliasProbe {
    static Object stored;
    static byte[] saved;
    static final byte[] EMPTY = new byte[0];
    static int events;
    static boolean fail;

    static Object relay(Object value) {
        stored = value;
        Object local = stored;
        return local;
    }

    static Object inlineBytes() { return new byte[] {3, 4}; }
    static Object inlineEmpty() { return new byte[0]; }
    static byte[] typedRelay(byte[] value) { saved = value; return saved; }
    static Object erasedByteFormal(byte[] value) { return relay(value); }
    static int read(byte[] value, int marker) { return value == null ? marker : value[0] + marker; }
    static int bump(byte[] value) { value[0]++; return value[0]; }
    static Object next() {
        events = events * 10 + 1;
        if (fail) { throw new IllegalStateException("source-failure"); }
        return stored;
    }
    static int marker() { events = events * 10 + 2; return 7; }

    static int byteAliases() {
        byte[] first = (byte[]) relay(inlineBytes());
        byte[] second = (byte[]) erasedByteFormal(typedRelay(first));
        if (first != second || saved != first) { return 11; }
        if (read(second, 2) != 5 || bump(second) != 4 || first[0] != 4) { return 12; }
        byte[] fresh = (byte[]) inlineBytes();
        if (fresh == first || fresh[0] != 3 || fresh[1] != 4) { return 13; }
        fresh[1] = 9;
        if (first[1] != 4 || second[1] != 4) { return 14; }
        Object original = first;
        Object other = fresh;
        if ((byte[]) relay(original) != first || (byte[]) relay(other) != fresh) { return 15; }
        return 0;
    }

    static int primitiveKinds() {
        char[] chars = new char[] {'a', '\ud800', '\uffff'};
        char[] charsAlias = (char[]) relay(chars);
        if (charsAlias != chars) { return 21; }
        charsAlias[0]++;
        if (chars[0] != 'b' || chars[1] != '\ud800' || chars[2] != '\uffff') { return 22; }
        int[] ints = new int[] {1234567};
        int[] intsAlias = (int[]) relay(ints);
        if (intsAlias != ints) { return 23; }
        intsAlias[0]++;
        if (ints[0] != 1234568) { return 24; }
        boolean[] bools = new boolean[] {true, false};
        boolean[] boolsAlias = (boolean[]) relay(bools);
        if (boolsAlias != bools) { return 25; }
        boolsAlias[0] = !boolsAlias[0];
        if (bools[0] || bools[1]) { return 26; }
        short[] shorts = new short[] {1024};
        short[] shortsAlias = (short[]) relay(shorts);
        if (shortsAlias != shorts) { return 27; }
        shortsAlias[0]++;
        if (shorts[0] != 1025) { return 28; }
        long[] longs = new long[] {1234567890123L};
        long[] longsAlias = (long[]) relay(longs);
        if (longsAlias != longs) { return 29; }
        longsAlias[0]++;
        if (longs[0] != 1234567890124L) { return 30; }
        float[] floats = new float[] {1.5f};
        float[] floatsAlias = (float[]) relay(floats);
        if (floatsAlias != floats) { return 31; }
        floatsAlias[0] += 1.0f;
        if (floats[0] != 2.5f) { return 32; }
        double[] doubles = new double[] {2.5};
        double[] doublesAlias = (double[]) relay(doubles);
        if (doublesAlias != doubles) { return 33; }
        doublesAlias[0] += 1.0;
        if (doubles[0] != 3.5) { return 34; }
        return 0;
    }

    static int emptyHeaders() {
        byte[] emptyAlias = (byte[]) relay(EMPTY);
        if (emptyAlias != EMPTY || emptyAlias.length != 0) { return 41; }
        byte[] freshOne = (byte[]) inlineEmpty();
        byte[] freshTwo = (byte[]) inlineEmpty();
        if (freshOne == EMPTY || freshTwo == EMPTY || freshOne == freshTwo) { return 42; }
        if (freshOne.length != 0 || freshTwo.length != 0) { return 43; }
        if ((byte[]) relay(freshOne) != freshOne || (byte[]) relay(freshTwo) != freshTwo) { return 44; }
        return 0;
    }

    static int orderedCasts() {
        relay(new byte[] {4});
        events = 0;
        if (read((byte[]) next(), marker()) != 11 || events != 12) { return 51; }
        relay(null);
        events = 0;
        if (read((byte[]) next(), marker()) != 7 || events != 12) { return 52; }
        relay(new char[] {'x'});
        events = 0;
        try { read((byte[]) next(), marker()); return 53; }
        catch (ClassCastException expected) { if (events != 1) { return 54; } }
        relay(new int[] {1});
        events = 0;
        try { read((byte[]) next(), marker()); return 55; }
        catch (ClassCastException expected) { if (events != 1) { return 56; } }
        relay(new Object());
        events = 0;
        try { read((byte[]) next(), marker()); return 57; }
        catch (ClassCastException expected) { if (events != 1) { return 58; } }
        fail = true;
        events = 0;
        try { read((byte[]) next(), marker()); return 59; }
        catch (IllegalStateException expected) {
            if (events != 1 || !"source-failure".equals(expected.getMessage())) { return 60; }
        }
        fail = false;
        return 0;
    }

    public static int run() {
        int status = byteAliases();
        if (status != 0) { return status; }
        status = primitiveKinds();
        if (status != 0) { return status; }
        status = emptyHeaders();
        if (status != 0) { return status; }
        return orderedCasts();
    }
}
