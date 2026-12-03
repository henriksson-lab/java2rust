public final class ErasedArrayArgumentProbe {
    static Object input;
    static byte[] savedBytes;
    static char[] savedChars;
    static int events;
    static boolean fail;

    static Object next() {
        events = events * 10 + 1;
        if (fail) { throw new IllegalStateException("source-failure"); }
        return input;
    }
    static int mark() { events = events * 10 + 2; return 7; }
    static int readBytes(byte[] value, int marker) {
        return value == null ? marker : value[0] + marker;
    }
    static int readChars(char[] value, int marker) {
        return value == null ? marker : value[0] + marker;
    }
    static int bytes(byte[] value, int marker) {
        if (value == null) { return marker; }
        if (value != savedBytes) { return -101; }
        value[0]++;
        return value[0] + marker;
    }
    static int chars(char[] value, int marker) {
        if (value == null) { return marker; }
        if (value != savedChars) { return -102; }
        value[0]++;
        return value[0] + marker;
    }

    public static int run() {
        byte[] originalBytes = new byte[] { 4 };
        savedBytes = originalBytes;
        input = originalBytes;
        events = 0;
        if (readBytes((byte[]) next(), mark()) != 11 || events != 12) { return 15; }
        events = 0;
        if (bytes((byte[]) next(), mark()) != 12) { return 1; }
        if (events != 12 || savedBytes != originalBytes || originalBytes[0] != 5) { return 2; }
        char[] originalChars = new char[] { 'a' };
        savedChars = originalChars;
        input = originalChars;
        events = 0;
        if (readChars((char[]) next(), mark()) != 104 || events != 12) { return 16; }
        events = 0;
        if (chars((char[]) next(), mark()) != 105) { return 3; }
        if (events != 12 || savedChars != originalChars || originalChars[0] != 'b') { return 4; }
        input = null;
        events = 0;
        if (readBytes((byte[]) next(), mark()) != 7 || events != 12) { return 5; }
        if (readChars((char[]) next(), mark()) != 7) { return 6; }
        input = originalChars;
        events = 0;
        try { readBytes((byte[]) next(), mark()); return 7; }
        catch (ClassCastException expected) { if (events != 1) { return 8; } }
        input = originalBytes;
        events = 0;
        try { readChars((char[]) next(), mark()); return 9; }
        catch (ClassCastException expected) { if (events != 1) { return 10; } }
        input = new Object();
        events = 0;
        try { readBytes((byte[]) next(), mark()); return 11; }
        catch (ClassCastException expected) { if (events != 1) { return 12; } }
        fail = true;
        events = 0;
        try { readBytes((byte[]) next(), mark()); return 13; }
        catch (IllegalStateException expected) {
            if (events != 1 || !"source-failure".equals(expected.getMessage())) { return 14; }
        }
        fail = false;
        return 0;
    }
}
