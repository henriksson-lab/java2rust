import java.nio.charset.Charset;
import java.nio.charset.StandardCharsets;
public class GuardedArrayConstructorProbe {
    static byte[] shared;
    static int effects;
    static String encoding() { effects++; shared[0] = (byte)0xf1; shared = new byte[]{66}; return "ISO-8859-1"; }
    static String nativeDecode(byte[] bytes, Charset charset) { return bytes == null ? null : new String(bytes, charset); }
    static String namedDecode(byte[] bytes) throws Exception { return bytes == null ? null : new String(bytes, encoding()); }
    static String charDecode(char[] chars) { return chars == null ? null : new String(chars); }
    public static int run() throws Exception {
        if (nativeDecode(null, null) != null || charDecode(null) != null) return 1;
        byte[] original = "\u00e9A".getBytes(StandardCharsets.ISO_8859_1);
        if (!nativeDecode(original, StandardCharsets.ISO_8859_1).equals("\u00e9A")) return 2;
        shared = original; effects = 0;
        String staged = namedDecode(original);
        if (!staged.equals("\u00f1A") || effects != 1 || shared == original || original[0] != (byte)0xf1) return 3;
        char[] chars = {'a','\ud800'};
        String copy = charDecode(chars); chars[1] = 'b';
        if (copy.charAt(1) != '\ud800') return 4;
        try { nativeDecode(original, null); return 5; }
        catch (NullPointerException expected) { if (expected.getMessage() != null) return 6; }
        return 0;
    }
    public static void main(String[] args) throws Exception { System.out.println(run()); }
}
