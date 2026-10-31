import java.nio.charset.Charset;
import java.nio.charset.StandardCharsets;

public class NativeStaticOwnerProbe {
    private final Charset charset;
    private final StringBuilder StringBuilder;
    NativeStaticOwnerProbe(String name) { this(Charset.forName(name)); }
    NativeStaticOwnerProbe(Charset value) {
        charset = value;
        StringBuilder = new StringBuilder("A");
    }
    Charset stored() { return charset; }
    byte[] encode(String text) { return text.getBytes(Charset.forName("utf8")); }
    String touchField() {
        StringBuilder.append("B");
        return StringBuilder.toString();
    }
    public static int run() {
        NativeStaticOwnerProbe value = new NativeStaticOwnerProbe("utf8");
        if (value.stored() != StandardCharsets.UTF_8) return 1;
        if (value.encode("\u00e9")[0] != -61) return 2;
        if (!value.touchField().equals("AB")) return 3;
        Charset Charset = value.stored();
        if (!Charset.name().equals("UTF-8")) return 4;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
