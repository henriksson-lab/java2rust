public class BufferScalarProbe {
    static int effects;
    static final Error SIGNAL = new Error("scalar buffer argument");

    static java.nio.ByteBuffer byteReceiver(java.nio.ByteBuffer value) {
        effects = effects * 10 + 1;
        return value;
    }

    static java.nio.CharBuffer charReceiver(java.nio.CharBuffer value) {
        effects = effects * 10 + 1;
        return value;
    }

    static byte byteArgument() {
        effects = effects * 10 + 2;
        return (byte) 91;
    }

    static char charArgument() {
        effects = effects * 10 + 2;
        return '\u00e9';
    }

    static int indexArgument() {
        effects = effects * 10 + 3;
        return 1;
    }

    static byte throwingByte() {
        effects = effects * 10 + 2;
        throw SIGNAL;
    }

    static char throwingChar() {
        effects = effects * 10 + 2;
        throw SIGNAL;
    }

    static int bytes() {
        byte[] backing = {10, 20, 30, 40};
        java.nio.ByteBuffer value = java.nio.ByteBuffer.wrap(backing, 1, 2);
        if (value.array() != backing || value.arrayOffset() != 0) return 101;
        if (value.position() != 1 || value.limit() != 3 || value.capacity() != 4) return 102;
        if (value.get(0) != 10 || value.position() != 1) return 103;
        if (value.get() != 20 || value.position() != 2) return 104;
        if (value.put((byte) -1) != value || backing[2] != -1 || value.position() != 3) return 105;
        if (value.get(2) != -1 || value.position() != 3) return 106;
        try { value.get(); return 107; }
        catch (java.nio.BufferUnderflowException expected) {
            if (expected.getMessage() != null || value.position() != 3) return 108;
        }
        try { value.put((byte) 55); return 109; }
        catch (java.nio.BufferOverflowException expected) {
            if (expected.getMessage() != null || value.position() != 3 || backing[2] != -1) return 110;
        }
        try { value.get(-1); return 111; }
        catch (IndexOutOfBoundsException expected) {
            if (value.position() != 3 || !"Index -1 out of bounds for length 3".equals(expected.getMessage())) return 112;
        }
        try { value.get(3); return 113; }
        catch (IndexOutOfBoundsException expected) {
            if (value.position() != 3 || !"Index 3 out of bounds for length 3".equals(expected.getMessage())) return 114;
        }

        java.nio.ByteBuffer duplicate = value.duplicate();
        if (duplicate.position(0) != duplicate || duplicate.get() != 10) return 115;
        if (duplicate.put((byte) 66) != duplicate || backing[1] != 66) return 116;
        if (duplicate.position() != 2 || value.position() != 3) return 117;

        java.nio.ByteBuffer readOnly = value.asReadOnlyBuffer();
        readOnly.position(0);
        try { readOnly.put((byte) 77); return 118; }
        catch (java.nio.ReadOnlyBufferException expected) {
            if (expected.getMessage() != null || readOnly.position() != 0 || backing[0] != 10) return 119;
        }
        if (readOnly.get() != 10 || readOnly.position() != 1 || value.position() != 3) return 120;
        readOnly.position(readOnly.limit());
        // Read-only failure takes precedence over exhaustion.
        try { readOnly.put((byte) 88); return 121; }
        catch (java.nio.ReadOnlyBufferException expected) {
            if (readOnly.position() != readOnly.limit() || backing[2] != -1) return 122;
        }

        java.nio.ByteBuffer parent = java.nio.ByteBuffer.wrap(backing);
        parent.position(1);
        parent.limit(3);
        java.nio.ByteBuffer slice = parent.slice();
        if (slice.array() != backing || slice.arrayOffset() != 1) return 123;
        if (slice.put((byte) 44) != slice || backing[1] != 44) return 124;
        if (slice.get(0) != 44 || slice.position() != 1 || parent.position() != 1) return 125;

        java.nio.ByteBuffer direct = java.nio.ByteBuffer.allocateDirect(1);
        if (direct.put((byte) -128) != direct || direct.position() != 1) return 126;
        direct.flip();
        if (direct.get() != -128 || direct.position() != 1 || direct.hasArray()) return 127;
        return 0;
    }

    static int chars() {
        java.nio.CharBuffer value = java.nio.CharBuffer.allocate(3);
        if (value.put((char) 0xd800) != value) return 201;
        if (value.put('\u00e9') != value || value.put('Z') != value) return 202;
        if (value.position() != 3 || value.hasRemaining()) return 203;
        try { value.put('X'); return 204; }
        catch (java.nio.BufferOverflowException expected) {
            if (expected.getMessage() != null || value.position() != 3) return 205;
        }
        if (value.position(1) != value) return 206;
        // Buffer.get(index) is absolute; CharSequence.charAt is relative.
        if (value.get(0) != (char) 0xd800 || value.charAt(0) != '\u00e9' || value.position() != 1) return 207;
        if (value.get() != '\u00e9' || value.position() != 2) return 208;
        if (value.get() != 'Z' || value.position() != 3) return 209;
        try { value.get(); return 210; }
        catch (java.nio.BufferUnderflowException expected) {
            if (expected.getMessage() != null || value.position() != 3) return 211;
        }
        try { value.get(-1); return 212; }
        catch (IndexOutOfBoundsException expected) {
            if (value.position() != 3 || !"Index -1 out of bounds for length 3".equals(expected.getMessage())) return 213;
        }
        try { value.get(3); return 214; }
        catch (IndexOutOfBoundsException expected) {
            if (value.position() != 3 || !"Index 3 out of bounds for length 3".equals(expected.getMessage())) return 215;
        }
        try { value.position(4); return 216; }
        catch (IllegalArgumentException expected) {
            if (value.position() != 3) return 217;
        }
        try { value.position(-1); return 218; }
        catch (IllegalArgumentException expected) {
            if (value.position() != 3) return 219;
        }
        java.nio.CharBuffer alias = value;
        alias.position(0);
        if (value.position() != 0 || alias.get() != (char) 0xd800 || value.position() != 1) return 220;
        value.position(3);
        if (value.flip() != value || value.position() != 0 || value.remaining() != 3) return 221;

        java.nio.CharBuffer empty = java.nio.CharBuffer.allocate(0);
        try { empty.put('X'); return 222; }
        catch (java.nio.BufferOverflowException expected) { if (empty.position() != 0) return 223; }
        try { empty.get(); return 224; }
        catch (java.nio.BufferUnderflowException expected) { if (empty.position() != 0) return 225; }
        return 0;
    }

    static int evaluation() {
        java.nio.ByteBuffer bytes = java.nio.ByteBuffer.allocate(2);
        effects = 0;
        if (byteReceiver(bytes).put(byteArgument()) != bytes || effects != 12) return 301;
        if (bytes.position() != 1 || bytes.get(0) != 91) return 302;
        effects = 0;
        if (byteReceiver(bytes).get(indexArgument()) != 0 || effects != 13 || bytes.position() != 1) return 303;
        effects = 0;
        try { byteReceiver(bytes).put(throwingByte()); return 304; }
        catch (Error error) { if (error != SIGNAL || effects != 12 || bytes.position() != 1) return 305; }
        effects = 0;
        try { byteReceiver(null).put(throwingByte()); return 306; }
        catch (Error error) { if (error != SIGNAL || effects != 12) return 307; }
        effects = 0;
        try { byteReceiver(null).put(byteArgument()); return 308; }
        catch (NullPointerException expected) { if (effects != 12) return 309; }

        java.nio.CharBuffer chars = java.nio.CharBuffer.allocate(1);
        effects = 0;
        if (charReceiver(chars).put(charArgument()) != chars || effects != 12) return 310;
        if (chars.position() != 1 || chars.get(0) != '\u00e9') return 311;
        effects = 0;
        try { charReceiver(null).put(throwingChar()); return 312; }
        catch (Error error) { if (error != SIGNAL || effects != 12) return 313; }
        effects = 0;
        try { charReceiver(null).put(charArgument()); return 314; }
        catch (NullPointerException expected) { if (effects != 12) return 315; }
        return 0;
    }

    static class Foreign {
        static class ByteBuffer {
            int seen;
            ByteBuffer put(byte value) { seen = value + 2000; return this; }
        }
    }

    static int sourceLookalikes() {
        class ByteBuffer {
            int seen;
            ByteBuffer put(byte value) { seen = value + 1000; return this; }
        }
        ByteBuffer local = new ByteBuffer();
        if (local.put((byte) 7) != local || local.seen != 1007) return 401;
        Foreign.ByteBuffer foreign = new Foreign.ByteBuffer();
        if (foreign.put((byte) 8) != foreign || foreign.seen != 2008) return 402;
        return 0;
    }

    public static int run() {
        int observed = bytes();
        if (observed != 0) return observed;
        observed = chars();
        if (observed != 0) return observed;
        observed = evaluation();
        if (observed != 0) return observed;
        return sourceLookalikes();
    }

    public static void main(String[] args) {
        int observed = run();
        if (observed != 0) throw new Error("scalar buffer contract " + observed);
        System.out.println(0);
    }
}
