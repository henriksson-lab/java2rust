import java.nio.ByteBuffer;
import java.nio.BufferOverflowException;
import java.nio.charset.StandardCharsets;
public class ByteBufferWrapProbe {
    static byte[] shared;
    static int order;
    static int offset() { order = order * 10 + 1; shared[0] = 33; return 2; }
    static int count() { order = order * 10 + 2; shared = new byte[]{9}; return 3; }
    static int recordedOffset() { order = order * 10 + 1; return -1; }
    static int recordedCount() { order = order * 10 + 2; return 3; }
    public static int run() {
        byte[] bytes = "ABCDEFGH".getBytes(StandardCharsets.UTF_8);
        ByteBuffer buffer = ByteBuffer.wrap(bytes);
        if (buffer.array() != bytes || buffer.position() != 0 || buffer.capacity() != 8 || buffer.remaining() != 8) return 1;
        bytes[0] = 90;
        if (buffer.array()[0] != 90) return 2;
        ByteBuffer alias = buffer;
        ByteBuffer other = ByteBuffer.wrap(bytes);
        if (buffer != alias || buffer == other) return 3;
        alias.putInt(0x01020304);
        if (buffer.position() != 4 || bytes[0] != 1 || bytes[3] != 4 || other.position() != 0) return 4;
        ByteBuffer range = ByteBuffer.wrap(bytes, 2, 3);
        if (range.array() != bytes || range.capacity() != 8 || range.position() != 2 || range.remaining() != 3) return 5;
        try { range.putInt(0); return 6; }
        catch (BufferOverflowException expected) { if (range.position() != 2 || bytes[3] != 4) return 7; }
        shared = bytes; order = 0;
        ByteBuffer staged = ByteBuffer.wrap(shared, offset(), count());
        if (order != 12 || staged.array() != bytes || staged.position() != 2 || staged.remaining() != 3 || bytes[0] != 33 || shared == bytes) return 8;
        try { ByteBuffer.wrap((byte[])null); return 9; }
        catch (NullPointerException expected) { if (!expected.getMessage().equals("Cannot read the array length because \"array\" is null")) return 10; }
        try { ByteBuffer.wrap((byte[])null, -1, 3); return 11; }
        catch (NullPointerException expected) { if (!expected.getMessage().equals("Cannot read the array length because \"buf\" is null")) return 12; }
        try { ByteBuffer.wrap(bytes, -1, 3); return 13; }
        catch (IndexOutOfBoundsException expected) { if (expected.getMessage() != null) return 14; }
        try { ByteBuffer.wrap(bytes, 0, Integer.MAX_VALUE); return 15; }
        catch (IndexOutOfBoundsException expected) { if (expected.getMessage() != null) return 16; }
        short smallOffset = 2;
        byte smallLength = 3;
        ByteBuffer widened = ByteBuffer.wrap(bytes, smallOffset, smallLength);
        if (widened.limit() != 5 || widened.position() != 2 || widened.remaining() != 3) return 17;
        order = 0;
        try { ByteBuffer.wrap((byte[])null, recordedOffset(), recordedCount()); return 18; }
        catch (NullPointerException expected) {
            if (order != 12 || !expected.getMessage().equals("Cannot read the array length because \"buf\" is null")) return 19;
        }
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
