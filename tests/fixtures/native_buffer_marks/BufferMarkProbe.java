import java.nio.ByteBuffer;
import java.nio.InvalidMarkException;

public class BufferMarkProbe {
    static int effects;
    static final Error SIGNAL = new Error("buffer mark receiver");
    static void require(boolean value) { if (!value) throw new Error("buffer mark contract"); }
    static ByteBuffer receiver(ByteBuffer value) { effects++; return value; }
    static ByteBuffer throwingReceiver() { effects++; throw SIGNAL; }

    static InvalidMarkException invalid(ByteBuffer value) {
        final int position = value.position();
        final int limit = value.limit();
        try { value.reset(); throw new Error("invalid mark accepted"); }
        catch (InvalidMarkException error) {
            require(value.position() == position && value.limit() == limit);
            require(error.getMessage() == null && error.getCause() == null);
            require(error instanceof IllegalStateException);
            require("java.nio.InvalidMarkException".equals(error.getClass().getName()));
            Object original = error;
            require(original == error);
            return error;
        }
    }

    static void boundaries() {
        ByteBuffer value = ByteBuffer.allocate(4);
        InvalidMarkException first = invalid(value);
        InvalidMarkException second = invalid(value);
        require(first != second);
        value.position(2).mark();
        require(value.reset() == value && value.position() == 2);
        value.position(2);
        require(value.reset().position() == 2);
        value.limit(2);
        require(value.reset().position() == 2);
        value.limit(4).position(3);
        try { value.position(-1); throw new Error("negative position accepted"); }
        catch (IllegalArgumentException error) { require(value.position() == 3 && value.limit() == 4); }
        require(value.reset().position() == 2);
        value.position(3);
        try { value.limit(-1); throw new Error("negative limit accepted"); }
        catch (IllegalArgumentException error) { require(value.position() == 3 && value.limit() == 4); }
        require(value.reset().position() == 2);
        value.position(1);
        invalid(value);
        value.position(2).mark().limit(1);
        require(value.position() == 1 && value.limit() == 1);
        invalid(value);
        value.clear().mark().clear();
        require(value.position() == 0 && value.limit() == 4);
        invalid(value);
        value.mark().flip();
        require(value.position() == 0 && value.limit() == 0);
        invalid(value);
        value.clear().position(1).mark().rewind();
        require(value.position() == 0 && value.limit() == 4);
        invalid(value);
        ByteBuffer empty = ByteBuffer.allocate(0);
        require(empty.mark() == empty && empty.reset() == empty);
    }

    static void viewsAndFailures() {
        ByteBuffer value = ByteBuffer.wrap(new byte[] {10, 20, 30, 40});
        value.position(1).mark().position(3);
        ByteBuffer duplicate = value.duplicate();
        ByteBuffer readonly = value.asReadOnlyBuffer();
        require(duplicate.reset().position() == 1 && value.position() == 3);
        require(readonly.reset().position() == 1 && value.position() == 3);
        duplicate.position(0);
        invalid(duplicate);
        require(value.reset().position() == 1 && readonly.reset().position() == 1);
        value.position(0).mark();
        ByteBuffer slice = value.slice();
        invalid(slice);
        require(value.reset().position() == 0);
        ByteBuffer alias = value;
        alias.position(2).mark().position(3);
        require(value.reset().position() == 2 && alias.position() == 2);
        readonly.clear().mark().position(2);
        require(readonly.reset().position() == 0);
        require(value.position() == 2);
        try { readonly.put((byte) 9); throw new Error("read-only write accepted"); }
        catch (java.nio.ReadOnlyBufferException error) { require(readonly.position() == 0); }
        require(readonly.reset().position() == 0);
        value.position(2).mark();
        require(value.get(0) == 10 && value.reset().position() == 2);
        try { value.get(-1); throw new Error("negative index accepted"); }
        catch (IndexOutOfBoundsException error) { require(value.position() == 2); }
        require(value.reset().position() == 2);
        value.limit(2);
        try { value.get(); throw new Error("underflow accepted"); }
        catch (java.nio.BufferUnderflowException error) { require(value.position() == 2); }
        require(value.reset().position() == 2);
        try { value.put((byte) 7); throw new Error("overflow accepted"); }
        catch (java.nio.BufferOverflowException error) { require(value.position() == 2); }
        require(value.reset().position() == 2);
        ByteBuffer direct = ByteBuffer.allocateDirect(2);
        direct.mark().put((byte) 9).put((byte) 10);
        require(direct.reset() == direct && direct.position() == 0 && direct.get() == 9);
        require(direct.reset().position() == 0);
    }

    static void evaluation() {
        ByteBuffer value = ByteBuffer.allocate(2);
        effects = 0;
        require(receiver(value).mark() == value && effects == 1);
        value.position(1);
        effects = 0;
        require(receiver(value).reset() == value && effects == 1 && value.position() == 0);
        effects = 0;
        require(receiver(value).clear() == value && effects == 1);
        value.position(1);
        effects = 0;
        require(receiver(value).rewind() == value && effects == 1 && value.position() == 0);
        effects = 0;
        try { receiver(null).mark(); throw new Error("null mark accepted"); }
        catch (NullPointerException error) { require(effects == 1); }
        effects = 0;
        try { receiver(null).reset(); throw new Error("null reset accepted"); }
        catch (NullPointerException error) { require(effects == 1); }
        effects = 0;
        try { receiver(null).clear(); throw new Error("null clear accepted"); }
        catch (NullPointerException error) { require(effects == 1); }
        effects = 0;
        try { receiver(null).rewind(); throw new Error("null rewind accepted"); }
        catch (NullPointerException error) { require(effects == 1); }
        effects = 0;
        try { throwingReceiver().reset(); throw new Error("throwing receiver returned"); }
        catch (Error error) { require(error == SIGNAL && effects == 1); }
    }

    public static int run() { boundaries(); viewsAndFailures(); evaluation(); return 0; }
    public static void main(String[] args) { System.out.println(run()); }
}
