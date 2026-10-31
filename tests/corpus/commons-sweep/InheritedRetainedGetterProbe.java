import java.nio.charset.Charset;
import java.nio.charset.StandardCharsets;
import java.util.function.Supplier;
class InheritedRetainedGetterBase {
    protected final Charset charset;
    InheritedRetainedGetterBase(Charset value) { charset = value; }
    public Charset getCharset() { return charset; }
}
public class InheritedRetainedGetterProbe extends InheritedRetainedGetterBase {
    InheritedRetainedGetterProbe(Charset value) { super(value); }
    Supplier<Charset> accessor() { return this::getCharset; }
    byte[] encode(String text) { return encode(text, getCharset()); }
    byte[] encode(String text, Charset selected) { return text.getBytes(selected); }
    public static int run() {
        InheritedRetainedGetterProbe value = new InheritedRetainedGetterProbe(StandardCharsets.UTF_8);
        if (value.getCharset() != StandardCharsets.UTF_8) return 1;
        if (value.accessor().get() != StandardCharsets.UTF_8) return 2;
        if (value.encode("\u00e9")[0] != -61) return 3;
        InheritedRetainedGetterProbe absent = new InheritedRetainedGetterProbe(null);
        if (absent.getCharset() != null || absent.accessor().get() != null) return 4;
        try { absent.encode("A"); return 5; }
        catch (NullPointerException expected) {
            if (expected.getMessage() != null) return 6;
        }
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
