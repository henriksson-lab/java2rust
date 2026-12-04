import java.nio.charset.Charset;
import java.nio.charset.StandardCharsets;

public final class NativeStringByteFactoryProbe {
    static final class String {
        byte[] getBytes() { return new byte[] { 9 }; }
        byte[] getBytes(Charset ignored) { return new byte[] { 8 }; }
    }

    byte[] field;
    static byte[] stored;
    static int events;

    NativeStringByteFactoryProbe(java.lang.String text) {
        field = text.getBytes(StandardCharsets.UTF_8);
    }

    static byte[] defaults(java.lang.String text) { return text.getBytes(); }
    static byte[] named(java.lang.String text) throws Exception { return text.getBytes("UTF-8"); }
    static byte[] charset(java.lang.String text) { return text.getBytes(StandardCharsets.UTF_8); }
    static int mutate(byte[] bytes) { bytes[0] = 90; return bytes.length; }
    static java.lang.String receiver(java.lang.String text) { events = events * 10 + 1; return text; }
    static Charset selectedCharset() { events = events * 10 + 2; return StandardCharsets.UTF_8; }
    static byte[] ordered(java.lang.String text) { return receiver(text).getBytes(selectedCharset()); }

    // Deliberately no byte[] Object cast or erasure in this fixture: a native
    // factory must publish its own layout even in a typed-only source packet.
    public static int run() throws Exception {
        java.lang.String text = new java.lang.String("abc");
        byte[] local = text.getBytes(StandardCharsets.UTF_8);
        byte[] alias = local;
        if (mutate(alias) != 3 || local[0] != 90 || local[2] != 99) return 1;
        byte[] fresh = text.getBytes(StandardCharsets.UTF_8);
        if (fresh == local || fresh[0] != 97 || text.charAt(0) != 'a') return 2;
        byte[] defaultLocal = text.getBytes();
        if (mutate(defaultLocal) != 3 || defaultLocal[0] != 90) return 3;
        byte[] returned = defaults(text);
        if (mutate(returned) != 3 || returned[0] != 90) return 4;
        byte[] byName = named(text);
        if (byName.length != 3 || byName[0] != 97) return 5;
        stored = charset(text);
        byte[] storedAlias = stored;
        mutate(storedAlias);
        if (stored[0] != 90) return 6;
        NativeStringByteFactoryProbe holder = new NativeStringByteFactoryProbe(text);
        byte[] fieldAlias = holder.field;
        mutate(fieldAlias);
        if (holder.field[0] != 90 || local[0] != 90 || fresh[0] != 97) return 7;
        if (mutate(text.getBytes()) != 3 || mutate(text.getBytes(StandardCharsets.UTF_8)) != 3) return 8;
        byte[] emptyOne = "".getBytes();
        byte[] emptyTwo = "".getBytes();
        if (emptyOne == emptyTwo || emptyOne.length != 0 || emptyTwo.length != 0) return 9;
        if (!fresh.getClass().getName().equals("[B")) return 10;
        if (!defaultLocal.getClass().getName().equals("[B")) return 11;

        String source = new String();
        byte[] decoy = source.getBytes();
        byte[] decoyWithCharset = source.getBytes(StandardCharsets.UTF_8);
        if (decoy[0] != 9 || decoyWithCharset[0] != 8) return 12;
        events = 0;
        byte[] observed = ordered(text);
        if (events != 12 || observed[0] != 97) return 13;
        events = 0;
        try { ordered(null); return 14; }
        catch (NullPointerException expected) { if (events != 12) return 15; }
        Charset absentCharset = null;
        try { text.getBytes(absentCharset); return 16; }
        catch (NullPointerException expected) { }
        java.lang.String absentName = null;
        try { text.getBytes(absentName); return 17; }
        catch (NullPointerException expected) { }
        try { text.getBytes("no-such-encoding"); return 18; }
        catch (java.io.UnsupportedEncodingException expected) { }
        if (text.charAt(0) != 'a' || fresh[0] != 97) return 19;
        return 0;
    }

    public static void main(java.lang.String[] args) throws Exception {
        int code = run();
        if (code != 0) throw new AssertionError(code);
        System.out.println(0);
    }
}
