public class BufferNestedIndexProbe {
    static int effects;
    static boolean failIndex;
    static final Error SIGNAL = new Error("nested buffer index");

    static void require(boolean value) {
        if (!value) throw new Error("nested buffer index contract");
    }

    static java.nio.ByteBuffer byteReceiver(java.nio.ByteBuffer value) {
        effects = effects * 10 + 1;
        return value;
    }

    static java.nio.CharBuffer charReceiver(java.nio.CharBuffer value) {
        effects = effects * 10 + 3;
        return value;
    }

    // A real SOURCE Result-returning int producer. Failure must complete before
    // indexed access, including when the captured outer receiver is null.
    static int checkedIndex(int value) throws Exception {
        effects = effects * 10 + 2;
        if (failIndex) throw SIGNAL;
        return value;
    }

    // This SOURCE index producer must retain its own methods and effects.
    // Same-leaf native/SOURCE boundaries are covered by compiler unit tests.
    static class SourceIndexBuffer {
        int calls;
        int position() { calls++; return 1; }
        char get(int index) { calls++; return (char) (64 + index); }
    }

    public static int run() throws Exception {
        byte[] backing = {10, -1, 30};
        java.nio.ByteBuffer bytes = java.nio.ByteBuffer.wrap(backing);
        java.nio.CharBuffer chars = java.nio.CharBuffer.allocate(3);
        chars.put('A'); chars.put('\u00e9'); chars.put((char) 0xd800);
        chars.position(1);
        bytes.position(1);

        require(bytes.get(bytes.position()) == -1 && bytes.position() == 1);
        require(chars.get(chars.position()) == '\u00e9' && chars.position() == 1);
        require(bytes.get(chars.position()) == -1 && chars.get(bytes.position()) == '\u00e9');
        // Existing intrinsic logical schemas must remain usable as indices;
        // not every real native operation is described by an effect row.
        require(bytes.get(Math.abs(-1)) == -1);
        require(bytes.get(Integer.parseInt("1")) == -1);
        require(chars.get(Character.digit('1', 10)) == '\u00e9');
        require(bytes.get("x".length()) == -1);
        require(chars.get("01".indexOf('1')) == '\u00e9');
        require(bytes.position() == 1 && chars.position() == 1);
        byte[] destination = {1, 2, 3};
        byte[] cloned = destination.clone();
        require(cloned != destination && cloned[0] == 1 && cloned[1] == 2 && cloned[2] == 3);
        cloned[0] = 99;
        require(destination[0] == 1);
        java.nio.ByteBuffer bulk = java.nio.ByteBuffer.wrap(backing);
        require(bulk.get(destination.clone()) == bulk && bulk.position() == 3);
        require(destination[0] == 1 && destination[1] == 2 && destination[2] == 3);
        require(backing[0] == 10 && backing[1] == -1 && backing[2] == 30);
        effects = 0;
        require(byteReceiver(bytes).get(checkedIndex(charReceiver(chars).position())) == -1);
        require(effects == 132 && bytes.position() == 1 && chars.position() == 1);
        effects = 0;
        require(charReceiver(chars).get(checkedIndex(byteReceiver(bytes).position())) == '\u00e9');
        require(effects == 312 && bytes.position() == 1 && chars.position() == 1);

        failIndex = true;
        effects = 0;
        try { byteReceiver(bytes).get(checkedIndex(chars.position())); throw new Error("missing index failure"); }
        catch (Error error) { require(error == SIGNAL && effects == 12); }
        require(bytes.position() == 1 && chars.position() == 1 && backing[1] == -1);
        effects = 0;
        try { charReceiver(chars).get(checkedIndex(bytes.position())); throw new Error("missing char index failure"); }
        catch (Error error) { require(error == SIGNAL && effects == 32); }
        require(bytes.position() == 1 && chars.position() == 1);
        effects = 0;
        try { byteReceiver(null).get(checkedIndex(chars.position())); throw new Error("missing argument precedence"); }
        catch (Error error) { require(error == SIGNAL && effects == 12); }
        failIndex = false;
        effects = 0;
        try { byteReceiver(null).get(checkedIndex(chars.position())); throw new Error("missing null receiver"); }
        catch (NullPointerException error) { require(effects == 12); }

        bytes.limit(1);
        effects = 0;
        try { byteReceiver(bytes).get(checkedIndex(chars.position())); throw new Error("missing byte bounds"); }
        catch (IndexOutOfBoundsException error) { require(effects == 12); }
        require(bytes.position() == 1 && bytes.limit() == 1 && backing[1] == -1);
        chars.position(3);
        effects = 0;
        try { charReceiver(chars).get(checkedIndex(chars.position())); throw new Error("missing char bounds"); }
        catch (IndexOutOfBoundsException error) { require(effects == 32); }
        require(chars.position() == 3 && chars.get(1) == '\u00e9');
        bytes.limit(3);
        bytes.position(2);
        require(chars.get(bytes.position()) == (char) 0xd800);
        require(bytes.position() == 2 && chars.position() == 3);

        SourceIndexBuffer source = new SourceIndexBuffer();
        require(source.get(source.position()) == 'A' && source.calls == 2);
        return 0;
    }

    public static void main(String[] args) throws Exception { System.out.println(run()); }
}
