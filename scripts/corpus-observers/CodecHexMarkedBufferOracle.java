package org.apache.commons.codec.binary;

import java.nio.ByteBuffer;
import java.nio.InvalidMarkException;
import org.apache.commons.codec.DecoderException;

/** Thin state observations around unchanged production Hex calls. */
public final class CodecHexMarkedBufferOracle {
    private static void require(final boolean condition) {
        if (!condition) throw new Error("marked buffer contract");
    }

    private static ByteBuffer marked(final int kind, final byte first, final byte second) {
        final ByteBuffer value;
        if (kind == 0) {
            value = ByteBuffer.wrap(new byte[] {first, second});
        } else if (kind == 1) {
            value = ByteBuffer.wrap(new byte[] {99, first, second, 100}, 1, 2);
        } else if (kind == 2) {
            value = ByteBuffer.allocateDirect(2);
            value.put(first).put(second).flip();
        } else {
            value = ByteBuffer.wrap(new byte[] {first, second}).asReadOnlyBuffer();
        }
        require(value.mark() == value);
        return value;
    }

    private static void consumedThenReset(final ByteBuffer value, final int position) {
        require(value.position() == value.limit());
        require(value.reset() == value);
        require(value.position() == position);
    }

    private static void success(final int kind) throws Exception {
        final Hex codec = new Hex();
        final int start = kind == 1 ? 1 : 0;
        ByteBuffer value = marked(kind, (byte) 97, (byte) 98);
        final byte[] encoded = codec.encode(value);
        require(encoded.length == 4 && encoded[0] == 54 && encoded[1] == 49
                && encoded[2] == 54 && encoded[3] == 50);
        consumedThenReset(value, start);
        System.out.println("encode-" + kind + "=true");

        value = marked(kind, (byte) 97, (byte) 98);
        final char[] encodedObject = (char[]) codec.encode((Object) value);
        require(encodedObject.length == 4 && encodedObject[0] == '6'
                && encodedObject[1] == '1' && encodedObject[2] == '6' && encodedObject[3] == '2');
        consumedThenReset(value, start);
        System.out.println("object-encode-" + kind + "=true");

        value = marked(kind, (byte) 54, (byte) 49);
        final byte[] decoded = codec.decode(value);
        require(decoded.length == 1 && decoded[0] == 97);
        consumedThenReset(value, start);
        System.out.println("decode-" + kind + "=true");

        value = marked(kind, (byte) 54, (byte) 49);
        final byte[] decodedObject = (byte[]) codec.decode((Object) value);
        require(decodedObject.length == 1 && decodedObject[0] == 97);
        consumedThenReset(value, start);
        System.out.println("object-decode-" + kind + "=true");
    }

    private static void failedDecode(final int kind) throws Exception {
        final ByteBuffer value = marked(kind, (byte) 54, (byte) 103);
        try {
            new Hex().decode(value);
            throw new Error("invalid hexadecimal input accepted");
        } catch (final DecoderException expected) {
            require("Illegal hexadecimal character g at index 1".equals(expected.getMessage()));
        }
        consumedThenReset(value, kind == 1 ? 1 : 0);
        System.out.println("failed-decode-" + kind + "=true");
    }

    private static void invalidMark(final ByteBuffer value) {
        try {
            value.reset();
            throw new Error("invalid mark accepted");
        } catch (final InvalidMarkException expected) {
            require(expected.getMessage() == null);
        }
    }

    private static void invalidationAndPriority() {
        final ByteBuffer value = ByteBuffer.allocate(3);
        value.position(2).mark();
        try {
            value.position(-1);
            throw new Error("negative position accepted");
        } catch (final IllegalArgumentException expected) {
            require(value.position() == 2);
        }
        require(value.reset().position() == 2);
        value.position(1);
        invalidMark(value);
        value.position(2).mark().limit(1);
        require(value.position() == 1);
        invalidMark(value);
        value.clear().mark().clear();
        invalidMark(value);
        value.mark().flip();
        invalidMark(value);
        value.clear().position(1).mark().rewind();
        invalidMark(value);
        System.out.println("invalidation-and-priority=true");
    }

    public static void main(final String[] args) throws Exception {
        for (int kind = 0; kind < 4; kind++) {
            success(kind);
            failedDecode(kind);
        }
        invalidationAndPriority();
    }
}
