import java.nio.charset.Charset;
import java.nio.charset.StandardCharsets;
import java.io.UnsupportedEncodingException;
import java.util.function.Function;
import java.util.function.BiFunction;
interface ByteRangeDecoder {
    String decode(byte[] bytes, int offset, int count, Charset charset);
}
public class StringByteConstructorProbe {
    static byte[] shared = {(byte)0xe9, 65};
    static int order;
    static int offset() { order = order * 10 + 1; shared[0] = (byte)0xf1; return 0; }
    static int count() { order = order * 10 + 2; shared = new byte[] {66}; return 2; }
    static String encoding() { order = order * 10 + 3; return "ISO-8859-1"; }
    static String named(byte[] bytes, String name) throws UnsupportedEncodingException { return new String(bytes, name); }
    static String nativeCharset(byte[] bytes, Charset charset) { return new String(bytes, charset); }
    static Function<byte[], String> factory() { return String::new; }
    static BiFunction<byte[], Charset, String> nativeFactory() { return String::new; }
    static ByteRangeDecoder rangeFactory() { return String::new; }
    public static int run() throws Exception {
        byte[] latin = {(byte)0xe9, 65};
        String text = named(latin, "ISO-8859-1");
        if (!text.equals("\u00e9A") || !nativeCharset(latin, StandardCharsets.ISO_8859_1).equals(text)) return 1;
        latin[0] = 66;
        if (!text.equals("\u00e9A")) return 2;
        if (!new String(new byte[]{65, (byte)0xe9, 66}, 1, 1, "ISO-8859-1").equals("\u00e9")) return 3;
        if (!new String(new byte[]{65, (byte)0xe9, 66}, 1, 1, StandardCharsets.ISO_8859_1).equals("\u00e9")) return 4;
        byte[] utf8 = {(byte)0xc3, (byte)0xa9};
        if (!new String(utf8).equals("\u00e9") || !new String(utf8, 0, 2).equals("\u00e9")) return 5;
        byte[] malformed = {(byte)0xed, (byte)0xa0, (byte)0x80};
        if (!new String(malformed).equals("\ufffd") || !nativeCharset(malformed, StandardCharsets.UTF_8).equals("\ufffd")) return 6;
        String high = new String(new byte[]{0, (byte)0xff}, 0xd8);
        if (high.length() != 2 || high.charAt(0) != '\ud800' || high.charAt(1) != '\ud8ff') return 7;
        if (new String(new byte[]{65, (byte)0xff, 66}, 0x101, 1, 1).charAt(0) != '\u01ff') return 8;
        if (new String(new byte[0]) == new String(new byte[0])) return 9;
        if (nativeCharset(new byte[0], StandardCharsets.UTF_8) == nativeCharset(new byte[0], StandardCharsets.UTF_8)) return 10;
        shared = new byte[]{(byte)0xe9, 65}; byte[] original = shared; order = 0;
        String staged = new String(shared, offset(), count(), encoding());
        if (order != 123 || !staged.equals("\u00f1A") || shared == original || original[0] != (byte)0xf1) return 11;
        if (!named(new byte[]{(byte)0x80}, "windows-1252").equals("\u20ac")) return 31;
        if (!named(new byte[]{(byte)0xe9, 65}, "x-JISAutoDetect").equals("\u9874")) return 32;
        String supplementary = new String(new byte[]{0, 65, (byte)0xd8, 61, (byte)0xde, 0}, StandardCharsets.UTF_16BE);
        if (!supplementary.equals("A\ud83d\ude00") || supplementary.length() != 3) return 33;
        String retainedName = "ISO-8859-1";
        String retainedNameResult = new String(new byte[]{(byte)0xe9}, retainedName);
        if (!retainedNameResult.equals("\u00e9") || !retainedName.equals("ISO-8859-1")) return 34;
        short start = 1;
        byte length = 1;
        char highByte = '\u00d8';
        if (new String(new byte[]{65, (byte)0xff, 66}, highByte, start, length).charAt(0) != '\ud8ff') return 39;
        if (!new String(new byte[]{65, (byte)0xe9, 66}, start, length, "ISO-8859-1").equals("\u00e9")) return 40;
        return callbackAndErrorChecks(utf8);
    }
    static int callbackAndErrorChecks(byte[] utf8) throws Exception {
        Function<byte[], String> escaped = factory();
        if (!escaped.apply(utf8).equals("\u00e9")) return 12;
        try { escaped.apply(null); return 13; }
        catch (NullPointerException expected) { if (!expected.getMessage().equals("Cannot read the array length because \"bytes\" is null")) return 14; }
        try { named(null, "bad name"); return 15; }
        catch (NullPointerException expected) { if (!expected.getMessage().equals("Cannot read the array length because \"bytes\" is null")) return 16; }
        try { new String((byte[])null, -1, 3, "bad name"); return 17; }
        catch (UnsupportedEncodingException expected) { if (!expected.getMessage().equals("bad name")) return 18; }
        try { new String((byte[])null, -1, 3, (Charset)null); return 19; }
        catch (NullPointerException expected) { if (expected.getMessage() != null) return 20; }
        try { new String(new byte[]{65}, -1, 3, "UTF-8"); return 21; }
        catch (StringIndexOutOfBoundsException expected) { if (!expected.getMessage().equals("Range [-1, -1 + 3) out of bounds for length 1")) return 22; }
        try { named(new byte[]{65}, "\ud800"); return 23; }
        catch (UnsupportedEncodingException expected) { if (!expected.getMessage().equals("\ud800")) return 24; }
        try { nativeCharset(null, null); return 25; }
        catch (NullPointerException expected) { if (!expected.getMessage().equals("Cannot read the array length because \"bytes\" is null")) return 26; }
        try { nativeCharset(new byte[]{65}, null); return 27; }
        catch (NullPointerException expected) { if (expected.getMessage() != null) return 28; }
        try { new String((byte[])null, 0); return 29; }
        catch (NullPointerException expected) { if (!expected.getMessage().equals("Cannot read the array length because \"ascii\" is null")) return 30; }
        BiFunction<byte[], Charset, String> twoInputs = nativeFactory();
        if (!twoInputs.apply(new byte[]{(byte)0xe9}, StandardCharsets.ISO_8859_1).equals("\u00e9")) return 35;
        ByteRangeDecoder fourInputs = rangeFactory();
        if (!fourInputs.decode(new byte[]{65, (byte)0xe9, 66}, 1, 1, StandardCharsets.ISO_8859_1).equals("\u00e9")) return 36;
        try { fourInputs.decode(null, -1, 3, null); return 37; }
        catch (NullPointerException expected) { if (expected.getMessage() != null) return 38; }
        return 0;
    }
    public static void main(String[] args) throws Exception { System.out.println(run()); }
}
