import java.nio.charset.StandardCharsets;
import java.nio.charset.Charset;
import java.io.UnsupportedEncodingException;
public class StringCharsetEncodeProbe {
    static byte[] encode(String text, String name) throws UnsupportedEncodingException { return text.getBytes(name); }
    static java.util.function.Function<String, byte[]> latinFactory() { return text -> text.getBytes(StandardCharsets.ISO_8859_1); }
    static java.util.function.BiFunction<String, Charset, byte[]> nativeFactory() { return String::getBytes; }
    static java.util.function.Function<String, byte[]> defaultFactory() { return String::getBytes; }
    static int order;
    static String absent() { return null; }
    static String nameEffect() { order = 1; return null; }
    static String selected = "A";
    static String receiverEffect() { order = order * 10 + 1; return selected; }
    static String encodingEffect() { order = order * 10 + 2; selected = "B"; return "UTF-8"; }
    public static int run() throws UnsupportedEncodingException {
        String raw = "A\u00e9\uD800\uD83D\uDE00";
        byte[] utf8 = encode(raw, "utf8");
        if (utf8.length != 8 || utf8[0] != 65 || utf8[1] != -61 || utf8[2] != -87 || utf8[3] != 63 || utf8[4] != -16) return 1;
        byte[] ascii = raw.getBytes(StandardCharsets.US_ASCII);
        if (ascii.length != 4 || ascii[0] != 65 || ascii[1] != 63 || ascii[2] != 63 || ascii[3] != 63) return 2;
        byte[] cp = encode("\u20ac\u00e9", "cp1252");
        if (cp.length != 2 || cp[0] != -128 || cp[1] != -23) return 3;
        byte[] bom = encode("A", "UTF-16");
        if (bom.length != 4 || bom[0] != -2 || bom[1] != -1 || bom[2] != 0 || bom[3] != 65) return 4;
        byte[] euc = encode("\u3042", "EUC-JP");
        if (euc.length != 2 || euc[0] != -92 || euc[1] != -94) return 5;
        java.util.function.Function<String, byte[]> f = latinFactory();
        byte[] latin = f.apply("\u00e9\u20ac");
        if (latin.length != 2 || latin[0] != -23 || latin[1] != 63) return 6;
        byte[] first = encode("", "UTF-16");
        byte[] second = encode("", "UTF-16");
        if (first == second || first.length != 0) return 7;
        try { encode(raw, "bad name"); return 8; }
        catch (UnsupportedEncodingException e) { if (!e.getMessage().equals("bad name")) return 9; }
        try { encode(raw, "\uD800"); return 10; }
        catch (UnsupportedEncodingException e) { if (!e.getMessage().equals("\uD800")) return 11; }
        try { encode(raw, "missing-provider"); return 12; }
        catch (UnsupportedEncodingException e) { if (!e.getMessage().equals("missing-provider")) return 13; }
        try { encode(raw, "x-JISAutoDetect"); return 14; }
        catch (UnsupportedOperationException expected) { if (expected.getMessage() != null) return 15; }
        try { encode(raw, null); return 16; }
        catch (NullPointerException expected) { if (expected.getMessage() != null) return 17; }
        try { raw.getBytes((Charset)null); return 18; }
        catch (NullPointerException expected) { if (expected.getMessage() != null) return 19; }
        order = 0;
        try { absent().getBytes(nameEffect()); return 20; }
        catch (NullPointerException expected) { if (order != 1) return 21; }
        byte[] referenced = nativeFactory().apply("\u00e9", StandardCharsets.ISO_8859_1);
        if (referenced.length != 1 || referenced[0] != -23) return 22;
        byte[] mutable = encode("A", "UTF-8");
        byte[] independent = encode("A", "UTF-8");
        mutable[0] = 90;
        if (independent[0] != 65) return 23;
        byte[] byDefault = defaultFactory().apply(raw);
        if (byDefault.length != 8 || byDefault[1] != -61 || byDefault[3] != 63 || byDefault[4] != -16) return 24;
        byte[] terminal = "\uD800".getBytes();
        if (terminal.length != 1 || terminal[0] != 63) return 25;
        selected = "A"; order = 0;
        byte[] staged = receiverEffect().getBytes(encodingEffect());
        if (order != 12 || staged.length != 1 || staged[0] != 65) return 26;
        String local = "A";
        byte[] rebound = local.getBytes(local = "UTF-8");
        if (rebound.length != 1 || rebound[0] != 65 || !local.equals("UTF-8")) return 27;
        return 0;
    }
    public static void main(String[] args) throws Exception { System.out.println(run()); }
}
