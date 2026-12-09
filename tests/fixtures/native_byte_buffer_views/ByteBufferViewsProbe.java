import java.nio.ByteBuffer;
import java.nio.BufferUnderflowException;
import java.nio.ReadOnlyBufferException;

public class ByteBufferViewsProbe {
    static byte[] retained;
    static ByteBuffer saved;
    static ByteBuffer keep(ByteBuffer value) { saved = value; return value; }
    static byte[] expose(ByteBuffer value) { return value.array(); }
    static ByteBuffer consume(ByteBuffer value, byte[] output) { return value.get(output); }
    public static int run() {
        byte[] backing = new byte[]{10,20,30,40,50,60};
        ByteBuffer base = ByteBuffer.wrap(backing);
        ByteBuffer same = keep(base);
        base.position(1); base.limit(5);
        ByteBuffer slice = base.slice();
        if (slice == base || same != base || saved != base) return 1;
        if (slice.position() != 0 || slice.limit() != 4 || slice.capacity() != 4) return 2;
        if (!slice.hasArray() || slice.array() != backing || slice.arrayOffset() != 1) return 3;
        slice.putInt(0x01020304);
        if (base.position() != 1 || slice.position() != 4 || backing[1] != 1 || backing[4] != 4) return 4;
        base.position(2);
        ByteBuffer duplicate = base.duplicate();
        if (duplicate == base || duplicate.array() != backing || duplicate.position() != 2) return 5;
        duplicate.position(3);
        if (base.position() != 2) return 6;
        ByteBuffer readonly = base.asReadOnlyBuffer();
        if (readonly.hasArray() || !readonly.isReadOnly() || readonly.isDirect()) return 7;
        try { readonly.array(); return 8; }
        catch (ReadOnlyBufferException expected) { if (expected.getMessage() != null) return 9; }
        try { readonly.arrayOffset(); return 10; }
        catch (ReadOnlyBufferException expected) { }
        try { readonly.putInt(0); return 11; }
        catch (ReadOnlyBufferException expected) { if (readonly.position() != 2) return 12; }
        retained = new byte[3]; byte[] alias = retained;
        if (consume(readonly, retained) != readonly || readonly.position() != 5 || base.position() != 2) return 13;
        if (alias[0] != 2 || alias[1] != 3 || alias[2] != 4) return 14;
        byte[] unchanged = new byte[]{9};
        try { consume(readonly, unchanged); return 15; }
        catch (BufferUnderflowException expected) {
            if (readonly.position() != 5 || unchanged[0] != 9 || expected.getMessage() != null) return 16;
        }
        try { consume(readonly, null); return 17; }
        catch (NullPointerException expected) { if (readonly.position() != 5) return 18; }
        ByteBuffer direct = ByteBuffer.allocateDirect(4);
        if (direct.hasArray() || !direct.isDirect() || direct.isReadOnly()) return 19;
        direct.putInt(0x11223344); direct.position(0);
        ByteBuffer directRead = direct.asReadOnlyBuffer();
        if (!directRead.isDirect() || !directRead.isReadOnly() || directRead.hasArray()) return 20;
        try { directRead.array(); return 21; }
        catch (ReadOnlyBufferException wrong) { return 22; }
        catch (UnsupportedOperationException expected) { }
        byte[] output = new byte[4]; consume(directRead, output);
        if (output[0] != 17 || output[3] != 68 || direct.position() != 0 || directRead.position() != 4) return 23;
        ByteBuffer allocated = ByteBuffer.allocate(4);
        byte[] allocatedArray = expose(allocated);
        Object erased = allocatedArray;
        if (!(erased instanceof byte[]) || (byte[])erased != allocatedArray) return 24;
        allocated.putInt(0x55667700);
        if (allocatedArray[0] != 85 || allocatedArray[3] != 0) return 25;
        allocated.position(0);
        if (consume(allocated, allocatedArray) != allocated || allocated.position() != 4 || allocatedArray[1] != 102) return 26;
        base.limit(1);
        if (base.position() != 1 || base.remaining() != 0 || same.position() != 1) return 27;
        try { base.position(2); return 28; }
        catch (IllegalArgumentException expected) { if (base.position() != 1) return 29; }
        try { base.limit(-1); return 30; }
        catch (IllegalArgumentException expected) { if (base.limit() != 1) return 31; }
        try { ByteBuffer.allocateDirect(-1); return 32; }
        catch (IllegalArgumentException expected) { }
        ByteBuffer empty = ByteBuffer.wrap(new byte[0]);
        if (consume(empty, new byte[0]) != empty || empty.position() != 0) return 33;
        directRead.position(0);
        byte[] ranged = new byte[]{9,9,9,9};
        if (directRead.get(ranged, 1, 2) != directRead || directRead.position() != 2
                || ranged[0] != 9 || ranged[1] != 17 || ranged[2] != 34 || ranged[3] != 9) return 34;
        try { directRead.get(ranged, -1, 3); return 35; }
        catch (IndexOutOfBoundsException expected) { if (directRead.position() != 2) return 36; }
        try { directRead.get(ranged, 0, 3); return 37; }
        catch (BufferUnderflowException expected) { if (directRead.position() != 2) return 38; }
        allocated.position(0);
        allocated.get(allocatedArray, 1, 3);
        if (allocated.position() != 3 || allocatedArray[0] != 85 || allocatedArray[1] != 85
                || allocatedArray[2] != 102 || allocatedArray[3] != 119) return 39;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
