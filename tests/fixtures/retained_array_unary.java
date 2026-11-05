class RetainedArrayUnaryProbe {
    static int ownerCalls;
    static int indexCalls;
    static int observed;

    static class Owner {
        int[] values = new int[] {7};
        byte[] bytes = new byte[] {127};
        short[] shorts = new short[] {32767};
        char[] chars = new char[] {(char) 65535};
        int[] ints = new int[] {2147483647};
        long[] longs = new long[] {9223372036854775807L};
        int[] view() { return values; }
        byte[] byteView() { return bytes; }
        short[] shortView() { return shorts; }
        char[] charView() { return chars; }
        int[] intView() { return ints; }
        long[] longView() { return longs; }
    }
    static Owner owner(Owner value) { ownerCalls++; return value; }
    static int index(Owner value) {
        indexCalls++;
        observed = value.values[0];
        value.values = new int[] {99};
        return 0;
    }
    static int plainIndex() { indexCalls++; return 0; }
    static int run() {
        Owner value = new Owner();
        int[] alias = value.view();
        ownerCalls = 0; indexCalls = 0; observed = 0;
        int old = owner(value).values[index(value)]++;
        if (old != 7 || alias[0] != 8 || value.values[0] != 99 ||
                ownerCalls != 1 || indexCalls != 1 || observed != 7) return 1;

        alias[0] = 7; value.values = alias;
        ownerCalls = 0; indexCalls = 0; observed = 0;
        int next = ++owner(value).values[index(value)];
        if (next != 8 || alias[0] != 8 || value.values[0] != 99 ||
                ownerCalls != 1 || indexCalls != 1 || observed != 7) return 2;

        alias[0] = 7; value.values = alias;
        ownerCalls = 0; indexCalls = 0; observed = 0;
        old = owner(value).values[index(value)]--;
        if (old != 7 || alias[0] != 6 || value.values[0] != 99 ||
                ownerCalls != 1 || indexCalls != 1 || observed != 7) return 3;

        alias[0] = 7; value.values = alias;
        ownerCalls = 0; indexCalls = 0; observed = 0;
        next = --owner(value).values[index(value)];
        if (next != 6 || alias[0] != 6 || value.values[0] != 99 ||
                ownerCalls != 1 || indexCalls != 1 || observed != 7) return 4;

        byte[] byteAlias = value.byteView();
        byte oldByte = value.bytes[0]++;
        if (oldByte != 127 || byteAlias[0] != (byte) -128) return 5;
        short[] shortAlias = value.shortView();
        short newShort = ++value.shorts[0];
        if (newShort != (short) -32768 || shortAlias[0] != (short) -32768) return 6;
        char[] charAlias = value.charView();
        char oldChar = value.chars[0]++;
        if (oldChar != (char) 65535 || charAlias[0] != (char) 0) return 7;
        int[] intAlias = value.intView();
        int oldInt = value.ints[0]++;
        if (oldInt != 2147483647 || intAlias[0] != -2147483647 - 1) return 8;
        long[] longAlias = value.longView();
        long newLong = ++value.longs[0];
        if (newLong != -9223372036854775807L - 1 || longAlias[0] != newLong) return 9;

        value.values = null;
        ownerCalls = 0; indexCalls = 0;
        boolean nullCaught = false;
        try { owner(value).values[plainIndex()]++; }
        catch (NullPointerException expected) { nullCaught = true; }
        if (!nullCaught || ownerCalls != 1 || indexCalls != 1 || alias[0] != 6) return 10;

        value.values = new int[0];
        ownerCalls = 0; indexCalls = 0;
        boolean boundsCaught = false;
        try { ++owner(value).values[plainIndex()]; }
        catch (ArrayIndexOutOfBoundsException expected) { boundsCaught = true; }
        if (!boundsCaught || ownerCalls != 1 || indexCalls != 1 ||
                value.values.length != 0 || alias[0] != 6) return 11;
        return 0;
    }
    public static void main(String[] args) {
        int result = run();
        if (result != 0) throw new AssertionError(result);
        System.out.println(0);
    }
}
