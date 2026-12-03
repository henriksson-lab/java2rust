package org.apache.commons.codec.binary;

import org.apache.commons.codec.BinaryDecoder;
import org.apache.commons.codec.BinaryEncoder;
import org.apache.commons.codec.Decoder;
import org.apache.commons.codec.DecoderException;
import org.apache.commons.codec.Encoder;
import org.apache.commons.codec.EncoderException;

/** Observes original production calls; contains no binary encoding algorithm. */
public final class CodecBinaryOracle {
    private static final class WrongInput {
        private int stringCalls;

        @Override
        public String toString() {
            stringCalls++;
            return "wrong-input";
        }
    }

    private static void row(final String label, final String value) {
        System.out.println(label + "=" + value);
    }

    private static void bytes(final String label, final byte[] value) {
        if (value == null) {
            row(label, "null");
            return;
        }
        String text = "byte[" + value.length + "]:";
        for (int i = 0; i < value.length; i++) {
            text += "," + value[i];
        }
        row(label, text);
    }

    private static void chars(final String label, final char[] value) {
        if (value == null) {
            row(label, "null");
            return;
        }
        String text = "char[" + value.length + "]:";
        for (int i = 0; i < value.length; i++) {
            text += "," + (int) value[i];
        }
        row(label, text);
    }

    private static void object(final String label, final Object value) {
        if (value == null) {
            row(label, "null");
        } else if (value instanceof byte[]) {
            bytes(label, (byte[]) value);
        } else if (value instanceof char[]) {
            chars(label, (char[]) value);
        } else if (value instanceof String) {
            chars(label, ((String) value).toCharArray());
        } else {
            row(label, "other");
        }
    }

    private static void objectEncode(final String label, final Encoder encoder,
                                     final Object input) {
        try {
            object(label, encoder.encode(input));
        } catch (EncoderException ex) {
            row(label, "EncoderException:" + ex.getMessage());
        }
    }

    private static void objectDecode(final String label, final Decoder decoder,
                                     final Object input) {
        try {
            object(label, decoder.decode(input));
        } catch (DecoderException ex) {
            row(label, "DecoderException:" + ex.getMessage());
        }
    }

    private static void rawCase(final String label, final BinaryCodec codec,
                                final byte[] raw) throws EncoderException, DecoderException {
        final BinaryEncoder encoder = codec;
        final BinaryDecoder decoder = codec;
        bytes(label + "/input", raw);
        row(label + "/isEmpty", "" + BinaryCodec.isEmpty(raw));
        final byte[] asciiBytes = BinaryCodec.toAsciiBytes(raw);
        final char[] asciiChars = BinaryCodec.toAsciiChars(raw);
        final String asciiString = BinaryCodec.toAsciiString(raw);
        bytes(label + "/static-bytes", asciiBytes);
        chars(label + "/static-chars", asciiChars);
        chars(label + "/static-string", asciiString.toCharArray());
        bytes(label + "/typed-encode", codec.encode(raw));
        bytes(label + "/binary-encode", encoder.encode(raw));
        object(label + "/binary-object-encode", encoder.encode((Object) raw));
        object(label + "/object-encode", codec.encode((Object) raw));
        objectEncode(label + "/encoder-encode", codec, raw);
        bytes(label + "/static-from-bytes", BinaryCodec.fromAscii(asciiBytes));
        bytes(label + "/static-from-chars", BinaryCodec.fromAscii(asciiChars));
        bytes(label + "/typed-decode", codec.decode(asciiBytes));
        bytes(label + "/binary-decode", decoder.decode(asciiBytes));
        object(label + "/binary-object-decode", decoder.decode((Object) asciiBytes));
        object(label + "/object-decode-bytes", codec.decode((Object) asciiBytes));
        object(label + "/object-decode-chars", codec.decode((Object) asciiChars));
        object(label + "/object-decode-string", codec.decode((Object) asciiString));
        objectDecode(label + "/decoder-decode", codec, asciiBytes);
        bytes(label + "/string-decode", codec.toByteArray(asciiString));
        bytes(label + "/input-after", raw);
        bytes(label + "/ascii-bytes-after", asciiBytes);
        chars(label + "/ascii-chars-after", asciiChars);
    }

    private static void asciiCase(final String label, final BinaryCodec codec,
                                  final byte[] inputBytes, final char[] inputChars)
            throws DecoderException {
        bytes(label + "/bytes-input", inputBytes);
        chars(label + "/chars-input", inputChars);
        bytes(label + "/from-bytes", BinaryCodec.fromAscii(inputBytes));
        bytes(label + "/from-chars", BinaryCodec.fromAscii(inputChars));
        bytes(label + "/typed-decode", codec.decode(inputBytes));
        object(label + "/object-bytes", codec.decode((Object) inputBytes));
        object(label + "/object-chars", codec.decode((Object) inputChars));
        final String inputString = new String(inputChars);
        object(label + "/object-string", codec.decode((Object) inputString));
        bytes(label + "/string-decode", codec.toByteArray(inputString));
        bytes(label + "/bytes-after", inputBytes);
        chars(label + "/chars-after", inputChars);
    }

    private static void identities(final BinaryCodec codec) throws DecoderException {
        final byte[] empty = BinaryCodec.fromAscii((byte[]) null);
        final char[] emptyChars = BinaryCodec.toAsciiChars(null);
        row("identity/from-null-chars", "" + (empty == BinaryCodec.fromAscii((char[]) null)));
        row("identity/from-empty-bytes", "" + (empty == BinaryCodec.fromAscii(new byte[0])));
        row("identity/from-empty-chars", "" + (empty == BinaryCodec.fromAscii(new char[0])));
        row("identity/encode-null-bytes", "" + (empty == codec.encode((byte[]) null)));
        row("identity/decode-null-bytes", "" + (empty == codec.decode((byte[]) null)));
        row("identity/decode-null-object", "" + (empty == codec.decode((Object) null)));
        row("identity/string-null", "" + (empty == codec.toByteArray(null)));
        row("identity/string-empty", "" + (empty == codec.toByteArray("")));
        row("identity/static-bytes-null", "" + (empty == BinaryCodec.toAsciiBytes(null)));
        row("identity/static-bytes-empty", "" + (empty == BinaryCodec.toAsciiBytes(new byte[0])));
        row("identity/static-chars-empty", "" + (emptyChars == BinaryCodec.toAsciiChars(new byte[0])));
        try {
            row("identity/erased-encode-empty", "" + (emptyChars == codec.encode((Object) new byte[0])));
        } catch (EncoderException ex) {
            row("identity/erased-encode-empty", "EncoderException:" + ex.getMessage());
        }
        row("identity/erased-decode-empty-bytes", "" + (empty == codec.decode((Object) new byte[0])));
        row("identity/erased-decode-empty-chars", "" + (empty == codec.decode((Object) new char[0])));
        row("identity/erased-decode-empty-string", "" + (empty == codec.decode((Object) "")));
        final BinaryCodec second = new BinaryCodec();
        row("identity/empty-across-instances", "" + (empty == second.decode((byte[]) null)));
        final String emptyString = BinaryCodec.toAsciiString(null);
        final String nonemptyString = BinaryCodec.toAsciiString(new byte[]{1});
        row("identity/empty-string-fresh", "" + (emptyString == BinaryCodec.toAsciiString(null)));
        row("identity/nonempty-string-fresh", "" + (nonemptyString == BinaryCodec.toAsciiString(new byte[]{1})));
        final byte[] partialBytes = BinaryCodec.fromAscii(new byte[]{'1'});
        final byte[] partialChars = BinaryCodec.fromAscii(new char[]{'1'});
        row("identity/partial-bytes-vs-static", "" + (partialBytes == empty));
        row("identity/partial-chars-vs-static", "" + (partialChars == empty));
        row("identity/partial-fresh-bytes", "" + (partialBytes == BinaryCodec.fromAscii(new byte[]{'1'})));
        row("identity/partial-fresh-chars", "" + (partialChars == BinaryCodec.fromAscii(new char[]{'1'})));
        for (int length = 1; length <= 7; length++) {
            final byte[] partialInput = new byte[length];
            final char[] partialCharInput = new char[length];
            row("identity/partial-bytes/" + length, "" + (BinaryCodec.fromAscii(partialInput) == BinaryCodec.fromAscii(partialInput)));
            row("identity/partial-chars/" + length, "" + (BinaryCodec.fromAscii(partialCharInput) == BinaryCodec.fromAscii(partialCharInput)));
        }
        final byte[] one = new byte[]{1};
        final byte[] encoded = BinaryCodec.toAsciiBytes(one);
        row("identity/nonempty-encode-input", "" + (one == encoded));
        row("identity/nonempty-encode-fresh", "" + (encoded == BinaryCodec.toAsciiBytes(one)));
        final byte[] decoded = BinaryCodec.fromAscii(encoded);
        row("identity/nonempty-decode-input", "" + (decoded == encoded));
        row("identity/nonempty-decode-fresh", "" + (decoded == BinaryCodec.fromAscii(encoded)));
        encoded[0] = 'x';
        bytes("identity/encoded-mutated", encoded);
        bytes("identity/encoded-independent", BinaryCodec.toAsciiBytes(one));
        decoded[0] = 77;
        bytes("identity/decoded-mutated", decoded);
        bytes("identity/decoded-independent", BinaryCodec.fromAscii(BinaryCodec.toAsciiBytes(one)));
    }

    private static void exceptionConstructors() {
        final Throwable cause = new IllegalArgumentException("cause");
        final EncoderException e0 = new EncoderException();
        final EncoderException e1 = new EncoderException("encoder-message");
        final EncoderException e2 = new EncoderException("encoder-wrapper", cause);
        final EncoderException e3 = new EncoderException(cause);
        final EncoderException e4 = new EncoderException((Throwable) null);
        final DecoderException d0 = new DecoderException();
        final DecoderException d1 = new DecoderException("decoder-message");
        final DecoderException d2 = new DecoderException("decoder-wrapper", cause);
        final DecoderException d3 = new DecoderException(cause);
        final DecoderException d4 = new DecoderException((Throwable) null);
        row("constructor/encoder-default", "" + e0.getMessage());
        row("constructor/encoder-message", "" + e1.getMessage());
        row("constructor/encoder-wrapper", "" + e2.getMessage());
        row("constructor/encoder-cause", "" + e3.getMessage());
        row("constructor/encoder-null-cause", "" + e4.getMessage());
        row("constructor/encoder-default-cause-null", "" + (e0.getCause() == null));
        row("constructor/encoder-message-cause-null", "" + (e1.getCause() == null));
        row("constructor/encoder-wrapper-cause", "" + (e2.getCause() == cause));
        row("constructor/encoder-cause-identity", "" + (e3.getCause() == cause));
        row("constructor/encoder-null-cause-null", "" + (e4.getCause() == null));
        row("constructor/decoder-default", "" + d0.getMessage());
        row("constructor/decoder-message", "" + d1.getMessage());
        row("constructor/decoder-wrapper", "" + d2.getMessage());
        row("constructor/decoder-cause", "" + d3.getMessage());
        row("constructor/decoder-null-cause", "" + d4.getMessage());
        row("constructor/decoder-default-cause-null", "" + (d0.getCause() == null));
        row("constructor/decoder-message-cause-null", "" + (d1.getCause() == null));
        row("constructor/decoder-wrapper-cause", "" + (d2.getCause() == cause));
        row("constructor/decoder-cause-identity", "" + (d3.getCause() == cause));
        row("constructor/decoder-null-cause-null", "" + (d4.getCause() == null));
        final EncoderException e5 = new EncoderException((String) null);
        final EncoderException e6 = new EncoderException(null, cause);
        final EncoderException e7 = new EncoderException(null, null);
        final DecoderException d5 = new DecoderException((String) null);
        final DecoderException d6 = new DecoderException(null, cause);
        final DecoderException d7 = new DecoderException(null, null);
        row("constructor/encoder-null-message", "" + e5.getMessage());
        row("constructor/encoder-null-message-cause", "" + e6.getMessage());
        row("constructor/encoder-null-message-null-cause", "" + e7.getMessage());
        row("constructor/encoder-null-message-cause-identity", "" + (e6.getCause() == cause));
        row("constructor/decoder-null-message", "" + d5.getMessage());
        row("constructor/decoder-null-message-cause", "" + d6.getMessage());
        row("constructor/decoder-null-message-null-cause", "" + d7.getMessage());
        row("constructor/decoder-null-message-cause-identity", "" + (d6.getCause() == cause));
        row("constructor/encoder-toString", e1.toString());
        row("constructor/decoder-toString", d1.toString());
        row("constructor/source-cause-message", new DecoderException(e1).getMessage());
        final EncoderException e8 = new EncoderException("explicit-null", null);
        final DecoderException d8 = new DecoderException("explicit-null", null);
        row("constructor/encoder-explicit-null-message", e8.getMessage());
        row("constructor/decoder-explicit-null-message", d8.getMessage());
        row("constructor/encoder-initCause-result", "" + (e0.initCause(cause) == e0));
        row("constructor/encoder-initCause-identity", "" + (e0.getCause() == cause));
        row("constructor/decoder-initCause-result", "" + (d1.initCause(cause) == d1));
        row("constructor/decoder-initCause-identity", "" + (d1.getCause() == cause));
        try {
            e0.initCause(null);
            row("constructor/encoder-reinit", "returned");
        } catch (IllegalStateException ex) {
            row("constructor/encoder-reinit", "IllegalStateException:" + ex.getMessage());
        }
        try {
            d4.initCause(cause);
            row("constructor/decoder-null-cause-reinit", "returned");
        } catch (IllegalStateException ex) {
            row("constructor/decoder-null-cause-reinit", "IllegalStateException:" + ex.getMessage());
        }
        try { e8.initCause(cause); row("constructor/encoder-explicit-null-reinit", "returned"); }
        catch (IllegalStateException ex) { row("constructor/encoder-explicit-null-reinit", "IllegalStateException:" + ex.getMessage()); }
        try { d8.initCause(cause); row("constructor/decoder-explicit-null-reinit", "returned"); }
        catch (IllegalStateException ex) { row("constructor/decoder-explicit-null-reinit", "IllegalStateException:" + ex.getMessage()); }
        final EncoderException self = new EncoderException("self");
        try { self.initCause(self); row("constructor/self-cause", "returned"); }
        catch (IllegalArgumentException ex) { row("constructor/self-cause", "IllegalArgumentException:" + ex.getMessage()); }
        row("constructor/self-cause-still-open", "" + (self.initCause(cause) == self));
        try { self.initCause(self); row("constructor/closed-self-cause", "returned"); }
        catch (IllegalStateException ex) { row("constructor/closed-self-cause", "IllegalStateException:" + ex.getMessage()); }
    }

    public static void run() throws EncoderException, DecoderException {
        final BinaryCodec codec = new BinaryCodec();
        rawCase("empty", codec, new byte[0]);
        for (int value = 0; value < 256; value++) {
            rawCase("single/" + value, codec, new byte[]{(byte) value});
        }
        rawCase("ordered", codec, new byte[]{0, 1, -128, -1, 85, -86, 2, 127});
        object("roundtrip/erased", codec.decode(codec.encode((Object) new byte[]{0, 1, -128, -1, 85})));
        int state = 173;
        for (int length = 1; length <= 17; length++) {
            final byte[] raw = new byte[length];
            for (int i = 0; i < length; i++) {
                state = state * 1664525 + 1013904223;
                raw[i] = (byte) (state >>> 24);
            }
            rawCase("random/" + length, codec, raw);
        }
        final char[] alphabet = new char[]{'0', '1', 'x', '\u0031', '\u0131', '\uff11', '\u0000', '\ud800', '\udfff'};
        for (int length = 0; length <= 17; length++) {
            final byte[] asciiBytes = new byte[length];
            final char[] asciiChars = new char[length];
            for (int i = 0; i < length; i++) {
                asciiChars[i] = alphabet[(i + length) % alphabet.length];
                asciiBytes[i] = (byte) asciiChars[i];
            }
            asciiCase("ascii/" + length, codec, asciiBytes, asciiChars);
        }
        bytes("null/from-bytes", BinaryCodec.fromAscii((byte[]) null));
        bytes("null/from-chars", BinaryCodec.fromAscii((char[]) null));
        bytes("null/to-bytes", BinaryCodec.toAsciiBytes(null));
        chars("null/to-chars", BinaryCodec.toAsciiChars(null));
        chars("null/to-string", BinaryCodec.toAsciiString(null).toCharArray());
        bytes("null/typed-encode", codec.encode((byte[]) null));
        bytes("null/typed-decode", codec.decode((byte[]) null));
        bytes("null/string-decode", codec.toByteArray(null));
        objectEncode("null/object-encode", codec, null);
        objectDecode("null/object-decode", codec, null);
        objectEncode("wrong/string-encode", codec, "10101010");
        objectEncode("wrong/chars-encode", codec, new char[]{'1'});
        objectEncode("wrong/ints-encode", codec, new int[]{1});
        objectEncode("wrong/byte-matrix-encode", codec, new byte[][]{{1}});
        objectEncode("wrong/object-encode", codec, new Object());
        objectDecode("wrong/ints-decode", codec, new int[]{1});
        objectDecode("wrong/byte-matrix-decode", codec, new byte[][]{{1}});
        objectDecode("wrong/object-decode", codec, new Object());
        final WrongInput wrong = new WrongInput();
        objectEncode("wrong/counter-encode", codec, wrong);
        objectDecode("wrong/counter-decode", codec, wrong);
        row("wrong/toString-count", "" + wrong.stringCalls);
        identities(codec);
        exceptionConstructors();
    }

    public static void main(final String[] args) throws EncoderException, DecoderException {
        run();
    }
}
