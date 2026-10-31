import java.nio.charset.Charset;
import java.nio.charset.StandardCharsets;
import java.nio.charset.IllegalCharsetNameException;
import java.nio.charset.UnsupportedCharsetException;
import java.util.function.Supplier;
public class NativeCharsetProbe {
    static Charset stored = Charset.forName("utf8");
    static Charset resolve(String name) { return Charset.forName(name); }
    static Supplier<Charset> factory(String name) { return () -> Charset.forName(name); }
    static String name(Charset value) { return value.name(); }
    static Charset absent() { return null; }
    public static int run() throws Exception {
        Charset a = resolve("utf8");
        if (a != StandardCharsets.UTF_8 || a != stored) return 1;
        if (java.nio.charset.Charset.forName("UTF-8") != a) return 2;
        if (Charset.defaultCharset() != a) return 3;
        if (!name(a).equals("UTF-8") || !a.toString().equals("UTF-8")) return 4;
        if (a.name() != a.name() || a.name() != "UTF-8") return 5;
        if (factory("utf8").get() != a) return 6;
        Charset sjis = resolve("SJIS");
        if (sjis != resolve("Shift_JIS") || sjis == a) return 7;
        if (!sjis.name().equals("Shift_JIS")) return 8;
        if (!a.canEncode() || resolve("x-JISAutoDetect").canEncode()) return 9;
        if (!Charset.isSupported("utf8") || Charset.isSupported("missing-provider")) return 10;
        try { resolve(null); return 11; }
        catch (IllegalArgumentException e) { if (!e.getMessage().equals("Null charset name")) return 12; }
        try { resolve("bad name"); return 13; }
        catch (IllegalCharsetNameException e) { if (!e.getMessage().equals("bad name")) return 14; }
        try { resolve("missing-provider"); return 15; }
        catch (UnsupportedCharsetException e) { if (!e.getMessage().equals("missing-provider")) return 16; }
        try { resolve("\uD800"); return 17; }
        catch (IllegalCharsetNameException e) { if (!e.getMessage().equals("\uD800")) return 18; }
        try { Charset.isSupported("bad name"); return 19; }
        catch (IllegalCharsetNameException e) { if (!e.getMessage().equals("bad name")) return 20; }
        if (new String("\u00e9").getBytes(resolve("cp1252"))[0] != -23) return 21;
        java.nio.charset.Charset qualified = a;
        Charset shortReference = a;
        if (qualified == (shortReference = (qualified = sjis))) return 22;
        if (qualified != shortReference || shortReference != sjis) return 23;
        if (java.nio.charset.Charset.forName("utf8") == absent()) return 24;
        if (absent() == java.nio.charset.Charset.forName("utf8")) return 25;
        return 0;
    }
    public static void main(String[] args) throws Exception { System.out.println(run()); }
}
