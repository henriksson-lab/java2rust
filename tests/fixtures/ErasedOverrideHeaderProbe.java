interface ErasedParent { Object encode(Object value); }
interface ErasedChild extends ErasedParent { byte[] encode(byte[] value); }
class RetainingCodec implements ErasedChild {
    static byte[] retained;
    public byte[] encode(byte[] value) { retained = value; return value; }
    public Object encode(Object value) {
        if (value == null) return null;
        if (value instanceof byte[]) return encode((byte[]) value);
        throw new IllegalArgumentException("wrong source");
    }
}
class PlainCodec implements ErasedParent {
    public Object encode(Object value) { return value; }
}
public class ErasedOverrideHeaderProbe {
    static Object invoke(ErasedParent codec, Object value) { return codec.encode(value); }
    public static int run() {
        RetainingCodec codec = new RetainingCodec();
        byte[] input = new byte[]{1,2};
        Object output = invoke(codec, input);
        if (output != input || codec.encode((Object)null) != null) return 1;
        input[0] = 7; if (RetainingCodec.retained[0] != 7) return 2;
        if (invoke(new PlainCodec(),input) != input) return 3;
        try { invoke(codec,"bad"); return 4; } catch (IllegalArgumentException expected) {}
        return 0;
    }
    public static void main(String[] args) {int code=run();System.out.println(code);if(code!=0)throw new AssertionError(code);}
}
