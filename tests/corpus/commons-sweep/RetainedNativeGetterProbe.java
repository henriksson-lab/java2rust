import java.nio.charset.Charset;
import java.nio.charset.StandardCharsets;
import java.util.function.Supplier;
import java.util.function.IntUnaryOperator;
import java.util.function.IntBinaryOperator;
class RetainedNativeGetterBase {
    protected Charset charset;
    RetainedNativeGetterBase(Charset value) { charset = value; }
}
public class RetainedNativeGetterProbe extends RetainedNativeGetterBase {
    int reads;
    int total;
    RetainedNativeGetterProbe(Charset value) { super(value); }
    public Charset getCharset() { reads++; return charset; }
    void setCharset(Charset value) { charset = value; }
    Supplier<Charset> accessor() { return this::getCharset; }
    int add(int amount) { total += amount; return total; }
    int add(int left, int right) { total += left + right; return total; }
    IntUnaryOperator unary() { return this::add; }
    IntBinaryOperator binary() { return this::add; }
    byte[] encode(String text) { return encode(text, getCharset()); }
    byte[] encode(String text, Charset selected) { return text.getBytes(selected); }
    public static int run() {
        RetainedNativeGetterProbe value = new RetainedNativeGetterProbe(StandardCharsets.UTF_8);
        Supplier<Charset> accessor = value.accessor();
        if (value.reads != 0) return 1;
        if (accessor.get() != StandardCharsets.UTF_8 || value.reads != 1) return 2;
        value.setCharset(StandardCharsets.ISO_8859_1);
        if (accessor.get() != StandardCharsets.ISO_8859_1 || value.reads != 2) return 3;
        if (value.encode("\u00e9")[0] != -23 || value.reads != 3) return 4;
        value.setCharset(null);
        if (accessor.get() != null || value.reads != 4) return 5;
        try { value.encode("A"); return 6; }
        catch (NullPointerException expected) {
            if (expected.getMessage() != null || value.reads != 5) return 7;
        }
        IntUnaryOperator unary = value.unary();
        IntBinaryOperator binary = value.binary();
        if (value.total != 0) return 8;
        if (unary.applyAsInt(3) != 3) return 9;
        if (binary.applyAsInt(4, 5) != 12 || value.total != 12) return 10;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
