import java.nio.ByteBuffer;
class RawWrapHolder {
    final byte[] bytes;
    RawWrapHolder(byte[] value) { bytes = value; }
    ByteBuffer view() { return ByteBuffer.wrap(bytes); }
}
public class ByteBufferRawWrapProbe {
    static ByteBuffer view(byte[] bytes) { return ByteBuffer.wrap(bytes); }
    static ByteBuffer fresh() { return ByteBuffer.wrap(new byte[]{11,12}); }
    public static int run() {
        byte[] original = {1,2,3,4};
        RawWrapHolder holder = new RawWrapHolder(original);
        ByteBuffer byParameter = view(original);
        ByteBuffer byField = holder.view();
        if (byParameter.array() != original || byField.array() != original || holder.bytes != original) return 1;
        byParameter.putInt(0x10203040);
        if (original[0] != 16 || original[3] != 64 || byField.array()[0] != 16 || byField.position() != 0) return 2;
        ByteBuffer allocated = fresh();
        if (allocated.capacity() != 2 || allocated.array()[1] != 12) return 3;
        try { view(null); return 4; }
        catch (NullPointerException expected) { if (!expected.getMessage().equals("Cannot read the array length because \"array\" is null")) return 5; }
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
