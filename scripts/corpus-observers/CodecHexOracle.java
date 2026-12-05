package org.apache.commons.codec.binary;

import java.nio.ByteBuffer;
import java.nio.charset.Charset;
import java.nio.charset.StandardCharsets;
import org.apache.commons.codec.BinaryDecoder;
import org.apache.commons.codec.BinaryEncoder;
import org.apache.commons.codec.CharEncoding;
import org.apache.commons.codec.Decoder;
import org.apache.commons.codec.DecoderException;
import org.apache.commons.codec.Encoder;
import org.apache.commons.codec.EncoderException;

/** Observes original production calls; contains no hex conversion algorithm. */
public final class CodecHexOracle {
    private static final class WrongInput {
        private int stringCalls;
        @Override public String toString() { stringCalls++; return "wrong-input"; }
    }

    private static void row(final String label, final String value) {
        System.out.println(label + "=" + value);
    }
    private static void bytes(final String label, final byte[] value) {
        if (value == null) { row(label, "null"); return; }
        String text = "byte[" + value.length + "]:";
        for (int i = 0; i < value.length; i++) text += "," + value[i];
        row(label, text);
    }
    private static void chars(final String label, final char[] value) {
        if (value == null) { row(label, "null"); return; }
        String text = "char[" + value.length + "]:";
        for (int i = 0; i < value.length; i++) text += "," + (int) value[i];
        row(label, text);
    }
    private static void text(final String label, final String value) {
        if (value == null) row(label, "null"); else chars(label, value.toCharArray());
    }
    private static void object(final String label, final Object value) {
        if (value == null) row(label, "null");
        else if (value instanceof byte[]) bytes(label, (byte[]) value);
        else if (value instanceof char[]) chars(label, (char[]) value);
        else if (value instanceof String) text(label, (String) value);
        else row(label, "other");
    }
    private static void failure(final String label, final Throwable error) {
        text(label + "/error", error.toString());
        text(label + "/message", error.getMessage());
        row(label + "/cause", "" + (error.getCause() != null));
        if (error.getCause() != null) text(label + "/cause-text", error.getCause().toString());
    }
    private static void erasedEncode(final String label, final Encoder codec, final Object input) {
        try { object(label, codec.encode(input)); }
        catch (EncoderException error) { failure(label, error); }
        catch (RuntimeException error) { failure(label, error); }
    }
    private static void erasedDecode(final String label, final Decoder codec, final Object input) {
        try { object(label, codec.decode(input)); }
        catch (DecoderException error) { failure(label, error); }
        catch (RuntimeException error) { failure(label, error); }
    }
    private static void rawCase(final String label, final Hex codec, final byte[] raw) throws Exception {
        final BinaryEncoder encoder = codec;
        final BinaryDecoder decoder = codec;
        bytes(label + "/input", raw);
        final char[] lower = Hex.encodeHex(raw);
        final char[] upper = Hex.encodeHex(raw, false);
        chars(label + "/static-default", lower);
        chars(label + "/static-lower", Hex.encodeHex(raw, true));
        chars(label + "/static-upper", upper);
        text(label + "/string-default", Hex.encodeHexString(raw));
        text(label + "/string-lower", Hex.encodeHexString(raw, true));
        text(label + "/string-upper", Hex.encodeHexString(raw, false));
        bytes(label + "/decode-lower", Hex.decodeHex(lower));
        bytes(label + "/decode-upper", Hex.decodeHex(upper));
        bytes(label + "/decode-string", Hex.decodeHex(new String(lower)));
        bytes(label + "/typed-encode", codec.encode(raw));
        bytes(label + "/binary-encode", encoder.encode(raw));
        erasedEncode(label + "/object-encode", codec, raw);
        erasedEncode(label + "/binary-object-encode", encoder, raw);
        final byte[] encoded = codec.encode(raw);
        bytes(label + "/typed-decode", codec.decode(encoded));
        bytes(label + "/binary-decode", decoder.decode(encoded));
        erasedDecode(label + "/object-bytes", codec, encoded);
        erasedDecode(label + "/binary-object-decode", decoder, encoded);
        erasedDecode(label + "/object-chars", codec, lower);
        erasedDecode(label + "/object-string", codec, new String(lower));
        chars(label + "/protected-alphabet", Hex.encodeHex(raw, "abcdefghijklmnop".toCharArray()));
        bytes(label + "/input-after", raw);
        row(label + "/char-result-fresh", "" + (lower != Hex.encodeHex(raw)));
        row(label + "/byte-result-fresh", "" + (encoded != codec.encode(raw)));
    }
    private static void decodeRange(final String label, final char[] input, final byte[] output,
                                    final int offset) {
        try { row(label + "/count", "" + Hex.decodeHex(input, output, offset)); }
        catch (DecoderException error) { failure(label, error); }
        catch (RuntimeException error) { failure(label, error); }
        bytes(label + "/output-after", output);
        chars(label + "/input-after", input);
    }
    private static void encodeRange(final String label, final byte[] input, final int offset,
                                    final int length, final char[] output, final int outOffset) {
        try { Hex.encodeHex(input, offset, length, false, output, outOffset); row(label + "/ok", "true"); }
        catch (RuntimeException error) { failure(label, error); }
        chars(label + "/output-after", output);
        bytes(label + "/input-after", input);
    }
    private static void ranges() {
        final byte[] raw = new byte[]{0, 1, -128, -1, 16};
        chars("range/allocated-lower", Hex.encodeHex(raw, 1, 3, true));
        chars("range/allocated-upper", Hex.encodeHex(raw, 1, 3, false));
        encodeRange("range/output", raw, 1, 3, "...........".toCharArray(), 2);
        encodeRange("range/short-output", raw, 1, 3, ".....".toCharArray(), 0);
        encodeRange("range/source-past-end", raw, 4, 2, ".......".toCharArray(), 1);
        encodeRange("range/negative-source", raw, -1, 1, "....".toCharArray(), 0);
        encodeRange("range/negative-output", raw, 0, 1, "....".toCharArray(), -1);
        encodeRange("range/empty-negative-output", raw, 0, 0, "....".toCharArray(), -1);
        encodeRange("range/negative-length-output", raw, 0, -1, "....".toCharArray(), 0);
        try { chars("range/negative-length-allocated", Hex.encodeHex(raw, 0, -1, true)); }
        catch (RuntimeException error) { failure("range/negative-length-allocated", error); }
        decodeRange("decode/output", "0080fF".toCharArray(), new byte[]{9,9,9,9,9}, 1);
        decodeRange("decode/short-output", "0080ff".toCharArray(), new byte[]{9,9}, 0);
        decodeRange("decode/odd-first", "00z".toCharArray(), new byte[]{9,9}, 0);
        decodeRange("decode/invalid-first", "z080".toCharArray(), new byte[]{9,9}, 0);
        decodeRange("decode/invalid-second", "0z80".toCharArray(), new byte[]{9,9}, 0);
        decodeRange("decode/partial-write", "0080xz".toCharArray(), new byte[]{9,9,9,9}, 0);
        decodeRange("decode/negative-offset", "0080".toCharArray(), new byte[]{9,9}, -1);
        decodeRange("decode/empty-negative-offset", new char[0], new byte[]{9,9}, -1);
        decodeRange("decode/null-input", null, new byte[]{9,9}, 0);
        decodeRange("decode/null-output", "00".toCharArray(), null, 0);
        try { chars("alphabet/short", Hex.encodeHex(new byte[]{1, -1}, "012".toCharArray())); }
        catch (RuntimeException error) { failure("alphabet/short", error); }
        try { chars("alphabet/null", Hex.encodeHex(new byte[]{1}, (char[]) null)); }
        catch (RuntimeException error) { failure("alphabet/null", error); }
    }
    private static ByteBuffer buffer(final int kind, final byte[] raw) {
        if (kind == 0) return ByteBuffer.wrap(raw);
        if (kind == 1) return ByteBuffer.wrap(raw, 1, raw.length - 2);
        if (kind == 2) {
            // Fixture construction only: pad the final word, then expose exactly raw.length bytes.
            final ByteBuffer direct = ByteBuffer.allocateDirect((raw.length + 3) & ~3);
            for (int i = 0; i < raw.length; i += 4) {
                int word = (raw[i] & 255) << 24;
                if (i + 1 < raw.length) word |= (raw[i + 1] & 255) << 16;
                if (i + 2 < raw.length) word |= (raw[i + 2] & 255) << 8;
                if (i + 3 < raw.length) word |= raw[i + 3] & 255;
                direct.putInt(word);
            }
            direct.position(0);
            direct.limit(raw.length);
            return direct;
        }
        if (kind == 3) return ByteBuffer.wrap(raw).asReadOnlyBuffer();
        if (kind == 5) return buffer(2, raw).asReadOnlyBuffer();
        return ByteBuffer.wrap(raw, 1, raw.length - 2).slice();
    }
    private static void state(final String label, final ByteBuffer value) {
        row(label, "" + value.position() + "," + value.limit() + "," + value.remaining());
    }
    private static void buffers(final Hex codec) throws Exception {
        for (int kind = 0; kind < 6; kind++) {
            final byte[] raw = new byte[]{0, 1, -128, -1, 16};
            final String label = "buffer/" + kind;
            ByteBuffer input = buffer(kind, raw);
            chars(label + "/static-default", Hex.encodeHex(input)); state(label + "/default-state", input);
            input = buffer(kind, raw);
            chars(label + "/static-upper", Hex.encodeHex(input, false)); state(label + "/upper-state", input);
            input = buffer(kind, raw);
            chars(label + "/static-lower", Hex.encodeHex(input, true)); state(label + "/lower-state", input);
            input = buffer(kind, raw);
            chars(label + "/protected", Hex.encodeHex(input, "abcdefghijklmnop".toCharArray())); state(label + "/protected-state", input);
            input = buffer(kind, raw);
            text(label + "/string-default", Hex.encodeHexString(input)); state(label + "/string-state", input);
            input = buffer(kind, raw);
            text(label + "/string-upper", Hex.encodeHexString(input, false)); state(label + "/string-upper-state", input);
            input = buffer(kind, raw);
            text(label + "/string-lower", Hex.encodeHexString(input, true)); state(label + "/string-lower-state", input);
            input = buffer(kind, raw);
            bytes(label + "/typed-encode", codec.encode(input)); state(label + "/encode-state", input);
            input = buffer(kind, raw);
            erasedEncode(label + "/object-encode", codec, input); state(label + "/object-encode-state", input);
            input = buffer(kind, raw);
            object(label + "/concrete-object-encode", codec.encode((Object) input));
            state(label + "/concrete-object-encode-state", input);
            bytes(label + "/backing-after", raw);
            final byte[] ascii = "0080ff".getBytes(StandardCharsets.UTF_8);
            input = buffer(kind, ascii);
            try { bytes(label + "/typed-decode", codec.decode(input)); }
            catch (Exception error) { failure(label + "/typed-decode", error); }
            state(label + "/decode-state", input);
            input = buffer(kind, ascii);
            erasedDecode(label + "/object-decode", codec, input); state(label + "/object-decode-state", input);
            input = buffer(kind, ascii);
            object(label + "/concrete-object-decode", codec.decode((Object) input));
            state(label + "/concrete-object-decode-state", input);
            input = buffer(kind, "00xzff".getBytes(StandardCharsets.UTF_8));
            try { bytes(label + "/invalid-decode", codec.decode(input)); }
            catch (Exception error) { failure(label + "/invalid-decode", error); }
            state(label + "/invalid-state", input);
            input = buffer(kind, "00xzff".getBytes(StandardCharsets.UTF_8));
            try { object(label + "/invalid-concrete-object-decode", codec.decode((Object) input)); }
            catch (Exception error) { failure(label + "/invalid-concrete-object-decode", error); }
            state(label + "/invalid-concrete-object-state", input);
            input = buffer(kind, "00xzff".getBytes(StandardCharsets.UTF_8));
            erasedDecode(label + "/invalid-interface-decode", codec, input);
            state(label + "/invalid-interface-state", input);
        }
        final ByteBuffer empty = ByteBuffer.wrap(new byte[0]);
        chars("buffer/empty", Hex.encodeHex(empty)); state("buffer/empty-state", empty);
    }
    private static void nativeWrongInput(final String label, final Hex codec, final Object input) {
        erasedEncode(label + "/interface-encode", codec, input);
        erasedDecode(label + "/interface-decode", codec, input);
        try { object(label + "/concrete-encode", codec.encode(input)); }
        catch (Exception error) { failure(label + "/concrete-encode", error); }
        try { object(label + "/concrete-decode", codec.decode(input)); }
        catch (Exception error) { failure(label + "/concrete-decode", error); }
    }

    private static void charsetCase(final String name) throws Exception {
        final Hex named = new Hex(name);
        final Charset charset = Charset.forName(name);
        final Hex typed = new Hex(charset);
        final String label = "charset/" + name;
        text(label + "/name", named.getCharsetName());
        row(label + "/typed-identity", "" + (typed.getCharset() == charset));
        row(label + "/named-identity", "" + (named.getCharset() == charset));
        final Object erasedCharset = charset;
        final Object erasedAgain = named.getCharset();
        row(label + "/object-identity", "" + (erasedCharset == erasedAgain));
        text(label + "/object-class", erasedCharset.getClass().getName());
        row(label + "/object-equals", "" + erasedCharset.equals(erasedAgain));
        row(label + "/object-hash", "" + erasedCharset.hashCode());
        row(label + "/object-text-identity", "" + (erasedCharset.toString() == charset.name()));
        nativeWrongInput(label + "/invalid-native", named, charset);
        final byte[] raw = new byte[]{0, 1, -128, -1};
        row(label + "/can-encode", "" + charset.canEncode());
        try { bytes(label + "/encode", named.encode(raw)); }
        catch (RuntimeException error) { failure(label + "/encode", error); }
        try { bytes(label + "/decode", named.decode("0080ff".getBytes(charset))); }
        catch (Exception error) { failure(label + "/decode", error); }
        // Observe the decoder even for the registered auto-detect profile with no encoder.
        try { bytes(label + "/decode-fixed-bytes", named.decode(new byte[]{48,48,56,48,102,102})); }
        catch (Exception error) { failure(label + "/decode-fixed-bytes", error); }
        erasedEncode(label + "/object-string", named, "A\u00e9\ud800");
        erasedDecode(label + "/object-string", named, "0080ff");
        row(label + "/text-contract", "" + named.toString().equals(
            "org.apache.commons.codec.binary.Hex@" + Integer.toHexString(System.identityHashCode(named))
            + "[charsetName=" + named.getCharsetName() + "]"));
        row(label + "/text-stable", "" + named.toString().equals(named.toString()));
    }
    private static void charsets() throws Exception {
        // Every pinned builtin canonical profile and alias appears below as fixed input.
        allProfiles();
        charsetCase("utf8");
        text("charset/default-name", new Hex().getCharsetName());
        row("charset/default-identity", "" + (new Hex().getCharset() == Hex.DEFAULT_CHARSET));
        text("charset/default-constant", Hex.DEFAULT_CHARSET_NAME);
        text("charset/constant-ascii", CharEncoding.US_ASCII);
        text("charset/constant-latin1", CharEncoding.ISO_8859_1);
        text("charset/constant-utf8", CharEncoding.UTF_8);
        text("charset/constant-utf16be", CharEncoding.UTF_16BE);
        text("charset/constant-utf16le", CharEncoding.UTF_16LE);
        text("charset/constant-utf16", CharEncoding.UTF_16);
        final CharEncoding constants = new CharEncoding();
        row("charset/constants-constructor", "" + (constants != null));
        try { new Hex("not-a-real-charset"); row("charset/unknown", "accepted"); }
        catch (RuntimeException error) { failure("charset/unknown", error); }
        try { new Hex("bad name"); row("charset/illegal", "accepted"); }
        catch (RuntimeException error) { failure("charset/illegal", error); }
        try { new Hex((String) null); row("charset/null-name", "accepted"); }
        catch (RuntimeException error) { failure("charset/null-name", error); }
        final Hex nullCharset = new Hex((Charset) null);
        row("charset/null-retained", "" + (nullCharset.getCharset() == null));
        try { text("charset/null-get-name", nullCharset.getCharsetName()); }
        catch (RuntimeException error) { failure("charset/null-get-name", error); }
        try { bytes("charset/null-encode", nullCharset.encode(new byte[]{1})); }
        catch (RuntimeException error) { failure("charset/null-encode", error); }
        try { bytes("charset/null-decode", nullCharset.decode(new byte[]{48,48})); }
        catch (Exception error) { failure("charset/null-decode", error); }
    }
    private static void digits() {
        final char[] values = new char[]{'0','9','a','f','A','F','g','/',':', '\u0661','\u0968',
            '\uff10','\uff19','\uff21','\uff26','\uff41','\uff46','\uff47','\ud800','\udfff'};
        for (int i = 0; i < values.length; i++) {
            try { row("digit/" + i, "" + Hex.toDigit(values[i], i + 7)); }
            catch (DecoderException error) { failure("digit/" + i, error); }
        }
        try { bytes("digit/unicode-decode", Hex.decodeHex("\u0661\uff26\uff41\u0968")); }
        catch (DecoderException error) { failure("digit/unicode-decode", error); }
    }
    private static void wrongInputs(final Hex codec) {
        final WrongInput wrong = new WrongInput();
        erasedEncode("wrong/source-encode", codec, wrong);
        erasedDecode("wrong/source-decode", codec, wrong);
        row("wrong/toString-calls", "" + wrong.stringCalls);
        erasedEncode("wrong/chars-encode", codec, new char[]{'0','0'});
        erasedDecode("wrong/int-array-decode", codec, new int[]{0});
        erasedEncode("null/object-encode", codec, null);
        erasedDecode("null/object-decode", codec, null);
        try { bytes("null/typed-encode", codec.encode((byte[]) null)); }
        catch (RuntimeException error) { failure("null/typed-encode", error); }
        try { bytes("null/typed-decode", codec.decode((byte[]) null)); }
        catch (Exception error) { failure("null/typed-decode", error); }
        try { chars("null/buffer-static", Hex.encodeHex((ByteBuffer) null)); }
        catch (RuntimeException error) { failure("null/buffer-static", error); }
    }

    private static void charsetAlias(final String alias, final String canonical) {
        final Hex codec = new Hex(alias);
        final Charset expected = Charset.forName(canonical);
        text("alias/" + alias + "/name", codec.getCharsetName());
        row("alias/" + alias + "/identity", "" + (codec.getCharset() == expected));
        row("alias/" + alias + "/canonical", "" + codec.getCharsetName().equals(canonical));
    }

    private static void nullCharsetPaths() throws Exception {
        final Hex codec = new Hex((Charset) null);
        final byte[] raw = new byte[]{1, -1};
        erasedEncode("null-charset/object-bytes", codec, raw);
        erasedEncode("null-charset/object-string", codec, "abc");
        erasedDecode("null-charset/object-string", codec, "01ff");
        erasedDecode("null-charset/object-chars", codec, new char[]{'0','1','f','f'});
        erasedDecode("null-charset/object-bytes", codec, new byte[]{48,49,102,102});
        final ByteBuffer encode = buffer(0, raw);
        try { bytes("null-charset/buffer-typed-encode", codec.encode(encode)); }
        catch (RuntimeException error) { failure("null-charset/buffer-typed-encode", error); }
        state("null-charset/buffer-typed-encode-state", encode);
        final ByteBuffer object = buffer(0, raw);
        erasedEncode("null-charset/buffer-object-encode", codec, object);
        state("null-charset/buffer-object-encode-state", object);
        final ByteBuffer decode = buffer(0, new byte[]{48,49,102,102});
        try { bytes("null-charset/buffer-decode", codec.decode(decode)); }
        catch (Exception error) { failure("null-charset/buffer-decode", error); }
        state("null-charset/buffer-decode-state", decode);
        row("null-charset/text-contract", "" + codec.toString().equals(
            "org.apache.commons.codec.binary.Hex@" + Integer.toHexString(System.identityHashCode(codec))
            + "[charsetName=null]"));
        try { bytes("null-charset/null-buffer-decode", codec.decode((ByteBuffer) null)); }
        catch (Exception error) { failure("null-charset/null-buffer-decode", error); }
        try { bytes("null-charset/null-array-encode", codec.encode((byte[]) null)); }
        catch (Exception error) { failure("null-charset/null-array-encode", error); }
    }

    private static void aliases(final Hex codec) throws Exception {
        final byte[] raw = new byte[]{0, -128, -1};
        final Object retainedRaw = raw;
        final byte[] first = codec.encode(raw);
        final byte[] second = codec.encode(raw);
        row("alias/encode-fresh", "" + (first != second && first != raw));
        first[0] = 88;
        bytes("alias/source-after-result-mutation", raw);
        bytes("alias/second-after-first-mutation", second);
        row("alias/input-header", "" + ((byte[]) retainedRaw == raw));
        final char[] encoded = new char[]{'0','0','8','0','f','f'};
        final Object retainedChars = encoded;
        final byte[] decoded = Hex.decodeHex(encoded);
        final byte[] decodedAgain = Hex.decodeHex(encoded);
        row("alias/decode-fresh", "" + (decoded != decodedAgain));
        encoded[0] = 'f';
        bytes("alias/decoded-after-input-mutation", decoded);
        decoded[0] = 77;
        bytes("alias/second-decode-after-first-mutation", decodedAgain);
        row("alias/chars-header", "" + ((char[]) retainedChars == encoded));
        final char[] output = "..........".toCharArray();
        final Object retainedOutput = output;
        Hex.encodeHex(raw, 0, raw.length, true, output, 2);
        chars("alias/encode-output", (char[]) retainedOutput);
        row("alias/output-header", "" + ((char[]) retainedOutput == output));
        final byte[] decodedOutput = new byte[]{9,9,9,9,9};
        final Object retainedDecoded = decodedOutput;
        row("alias/decode-output-count", "" + Hex.decodeHex("0080ff".toCharArray(), decodedOutput, 1));
        bytes("alias/decode-output", (byte[]) retainedDecoded);
        row("alias/decode-output-header", "" + ((byte[]) retainedDecoded == decodedOutput));
        row("alias/empty-char-fresh", "" + (Hex.encodeHex(new byte[0]) != Hex.encodeHex(new byte[0])));
        row("alias/empty-byte-fresh", "" + (Hex.decodeHex(new char[0]) != Hex.decodeHex(new char[0])));
        final ByteBuffer base = ByteBuffer.wrap(raw);
        final ByteBuffer same = base;
        final ByteBuffer view = base.duplicate();
        Hex.encodeHex(base);
        row("alias/buffer-reference-cursor", "" + same.position());
        row("alias/buffer-view-independent-cursor", "" + view.position());
        bytes("alias/buffer-backing-preserved", raw);
    }

    private static void rangeOrder() {
        decodeRange("order/odd-before-null-output", "00z".toCharArray(), null, 0);
        decodeRange("order/empty-null-output", new char[0], null, 0);
        decodeRange("order/both-null", null, null, 0);
        decodeRange("order/insufficient-before-invalid", "zz".toCharArray(), new byte[0], 0);
        decodeRange("order/invalid-before-negative-output", "zz".toCharArray(), new byte[]{9}, -1);
        decodeRange("order/offset-min-empty", new char[0], new byte[0], Integer.MIN_VALUE);
        decodeRange("order/offset-max-empty", new char[0], new byte[0], Integer.MAX_VALUE);
        encodeRange("order/null-empty-void", null, 0, 0, null, -1);
        encodeRange("order/length-overflow", new byte[]{1}, Integer.MAX_VALUE, 1, new char[]{'.','.'}, 0);
        try { chars("order/null-empty-allocated", Hex.encodeHex((byte[]) null, 0, 0, true)); }
        catch (RuntimeException error) { failure("order/null-empty-allocated", error); }
        try { chars("order/null-negative-allocated", Hex.encodeHex((byte[]) null, 0, -1, true)); }
        catch (RuntimeException error) { failure("order/null-negative-allocated", error); }
        try { chars("order/empty-null-alphabet", Hex.encodeHex(new byte[0], (char[]) null)); }
        catch (RuntimeException error) { failure("order/empty-null-alphabet", error); }
        try { chars("alphabet/raw-units", Hex.encodeHex(new byte[]{1, -1},
            new char[]{0,'1','2','3','4','5','6','7','8','9','a','b','c','d','e','\ud800'})); }
        catch (RuntimeException error) { failure("alphabet/raw-units", error); }
    }

    private static void bufferLengths() throws Exception {
        for (int length = 0; length <= 9; length++) {
            final byte[] raw = new byte[length];
            for (int i = 0; i < length; i++) raw[i] = (byte) (i * 37 + length);
            final ByteBuffer heap = buffer(0, raw);
            final ByteBuffer direct = buffer(2, raw);
            chars("buffer-length/" + length + "/heap", Hex.encodeHex(heap));
            chars("buffer-length/" + length + "/direct", Hex.encodeHex(direct));
            state("buffer-length/" + length + "/heap-state", heap);
            state("buffer-length/" + length + "/direct-state", direct);
            bytes("buffer-length/" + length + "/source", raw);
        }
        final ByteBuffer readonly = buffer(3, new byte[]{0,1,-1});
        Hex.encodeHex(readonly);
        try { readonly.putLong(1); row("buffer/read-only-before-overflow", "accepted"); }
        catch (RuntimeException error) { failure("buffer/read-only-before-overflow", error); }
        state("buffer/read-only-before-overflow-state", readonly);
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
        text("constructor/encoder-default", e0.getMessage());
        row("constructor/encoder-message", "" + e1.getMessage());
        row("constructor/encoder-wrapper", "" + e2.getMessage());
        row("constructor/encoder-cause", "" + e3.getMessage());
        text("constructor/encoder-null-cause", e4.getMessage());
        row("constructor/encoder-default-cause-null", "" + (e0.getCause() == null));
        row("constructor/encoder-message-cause-null", "" + (e1.getCause() == null));
        row("constructor/encoder-wrapper-cause", "" + (e2.getCause() == cause));
        row("constructor/encoder-cause-identity", "" + (e3.getCause() == cause));
        row("constructor/encoder-null-cause-null", "" + (e4.getCause() == null));
        text("constructor/decoder-default", d0.getMessage());
        row("constructor/decoder-message", "" + d1.getMessage());
        row("constructor/decoder-wrapper", "" + d2.getMessage());
        row("constructor/decoder-cause", "" + d3.getMessage());
        text("constructor/decoder-null-cause", d4.getMessage());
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
        text("constructor/encoder-null-message", e5.getMessage());
        text("constructor/encoder-null-message-cause", e6.getMessage());
        text("constructor/encoder-null-message-null-cause", e7.getMessage());
        row("constructor/encoder-null-message-cause-identity", "" + (e6.getCause() == cause));
        text("constructor/decoder-null-message", d5.getMessage());
        text("constructor/decoder-null-message-cause", d6.getMessage());
        text("constructor/decoder-null-message-null-cause", d7.getMessage());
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


    // Fixed inputs from the independent pinned JDK19 metadata census; no discovery at runtime.
    private static void allProfiles() throws Exception {
        charsetCase("Big5");
        charsetCase("Big5-HKSCS");
        charsetCase("CESU-8");
        charsetCase("EUC-JP");
        charsetCase("EUC-KR");
        charsetCase("GB18030");
        charsetCase("GB2312");
        charsetCase("GBK");
        charsetCase("IBM-Thai");
        charsetCase("IBM00858");
        charsetCase("IBM01140");
        charsetCase("IBM01141");
        charsetCase("IBM01142");
        charsetCase("IBM01143");
        charsetCase("IBM01144");
        charsetCase("IBM01145");
        charsetCase("IBM01146");
        charsetCase("IBM01147");
        charsetCase("IBM01148");
        charsetCase("IBM01149");
        charsetCase("IBM037");
        charsetCase("IBM1026");
        charsetCase("IBM1047");
        charsetCase("IBM273");
        charsetCase("IBM277");
        charsetCase("IBM278");
        charsetCase("IBM280");
        charsetCase("IBM284");
        charsetCase("IBM285");
        charsetCase("IBM290");
        charsetCase("IBM297");
        charsetCase("IBM420");
        charsetCase("IBM424");
        charsetCase("IBM437");
        charsetCase("IBM500");
        charsetCase("IBM775");
        charsetCase("IBM850");
        charsetCase("IBM852");
        charsetCase("IBM855");
        charsetCase("IBM857");
        charsetCase("IBM860");
        charsetCase("IBM861");
        charsetCase("IBM862");
        charsetCase("IBM863");
        charsetCase("IBM864");
        charsetCase("IBM865");
        charsetCase("IBM866");
        charsetCase("IBM868");
        charsetCase("IBM869");
        charsetCase("IBM870");
        charsetCase("IBM871");
        charsetCase("IBM918");
        charsetCase("ISO-2022-CN");
        charsetCase("ISO-2022-JP");
        charsetCase("ISO-2022-JP-2");
        charsetCase("ISO-2022-KR");
        charsetCase("ISO-8859-1");
        charsetCase("ISO-8859-13");
        charsetCase("ISO-8859-15");
        charsetCase("ISO-8859-16");
        charsetCase("ISO-8859-2");
        charsetCase("ISO-8859-3");
        charsetCase("ISO-8859-4");
        charsetCase("ISO-8859-5");
        charsetCase("ISO-8859-6");
        charsetCase("ISO-8859-7");
        charsetCase("ISO-8859-8");
        charsetCase("ISO-8859-9");
        charsetCase("JIS_X0201");
        charsetCase("JIS_X0212-1990");
        charsetCase("KOI8-R");
        charsetCase("KOI8-U");
        charsetCase("Shift_JIS");
        charsetCase("TIS-620");
        charsetCase("US-ASCII");
        charsetCase("UTF-16");
        charsetCase("UTF-16BE");
        charsetCase("UTF-16LE");
        charsetCase("UTF-32");
        charsetCase("UTF-32BE");
        charsetCase("UTF-32LE");
        charsetCase("UTF-8");
        charsetCase("windows-1250");
        charsetCase("windows-1251");
        charsetCase("windows-1252");
        charsetCase("windows-1253");
        charsetCase("windows-1254");
        charsetCase("windows-1255");
        charsetCase("windows-1256");
        charsetCase("windows-1257");
        charsetCase("windows-1258");
        charsetCase("windows-31j");
        charsetCase("x-Big5-HKSCS-2001");
        charsetCase("x-Big5-Solaris");
        charsetCase("x-euc-jp-linux");
        charsetCase("x-EUC-TW");
        charsetCase("x-eucJP-Open");
        charsetCase("x-IBM1006");
        charsetCase("x-IBM1025");
        charsetCase("x-IBM1046");
        charsetCase("x-IBM1097");
        charsetCase("x-IBM1098");
        charsetCase("x-IBM1112");
        charsetCase("x-IBM1122");
        charsetCase("x-IBM1123");
        charsetCase("x-IBM1124");
        charsetCase("x-IBM1129");
        charsetCase("x-IBM1166");
        charsetCase("x-IBM1364");
        charsetCase("x-IBM1381");
        charsetCase("x-IBM1383");
        charsetCase("x-IBM29626C");
        charsetCase("x-IBM300");
        charsetCase("x-IBM33722");
        charsetCase("x-IBM737");
        charsetCase("x-IBM833");
        charsetCase("x-IBM834");
        charsetCase("x-IBM856");
        charsetCase("x-IBM874");
        charsetCase("x-IBM875");
        charsetCase("x-IBM921");
        charsetCase("x-IBM922");
        charsetCase("x-IBM930");
        charsetCase("x-IBM933");
        charsetCase("x-IBM935");
        charsetCase("x-IBM937");
        charsetCase("x-IBM939");
        charsetCase("x-IBM942");
        charsetCase("x-IBM942C");
        charsetCase("x-IBM943");
        charsetCase("x-IBM943C");
        charsetCase("x-IBM948");
        charsetCase("x-IBM949");
        charsetCase("x-IBM949C");
        charsetCase("x-IBM950");
        charsetCase("x-IBM964");
        charsetCase("x-IBM970");
        charsetCase("x-ISCII91");
        charsetCase("x-ISO-2022-CN-CNS");
        charsetCase("x-ISO-2022-CN-GB");
        charsetCase("x-iso-8859-11");
        charsetCase("x-JIS0208");
        charsetCase("x-JISAutoDetect");
        charsetCase("x-Johab");
        charsetCase("x-MacArabic");
        charsetCase("x-MacCentralEurope");
        charsetCase("x-MacCroatian");
        charsetCase("x-MacCyrillic");
        charsetCase("x-MacDingbat");
        charsetCase("x-MacGreek");
        charsetCase("x-MacHebrew");
        charsetCase("x-MacIceland");
        charsetCase("x-MacRoman");
        charsetCase("x-MacRomania");
        charsetCase("x-MacSymbol");
        charsetCase("x-MacThai");
        charsetCase("x-MacTurkish");
        charsetCase("x-MacUkraine");
        charsetCase("x-MS932_0213");
        charsetCase("x-MS950-HKSCS");
        charsetCase("x-MS950-HKSCS-XP");
        charsetCase("x-mswin-936");
        charsetCase("x-PCK");
        charsetCase("x-SJIS_0213");
        charsetCase("x-UTF-16LE-BOM");
        charsetCase("X-UTF-32BE-BOM");
        charsetCase("X-UTF-32LE-BOM");
        charsetCase("x-windows-50220");
        charsetCase("x-windows-50221");
        charsetCase("x-windows-874");
        charsetCase("x-windows-949");
        charsetCase("x-windows-950");
        charsetCase("x-windows-iso2022jp");
        allAliases();
    }
    private static void allAliases() {
        charsetAlias("csBig5", "Big5");
        charsetAlias("Big5_HKSCS", "Big5-HKSCS");
        charsetAlias("big5-hkscs", "Big5-HKSCS");
        charsetAlias("big5hk", "Big5-HKSCS");
        charsetAlias("big5hkscs", "Big5-HKSCS");
        charsetAlias("CESU8", "CESU-8");
        charsetAlias("csCESU-8", "CESU-8");
        charsetAlias("Extended_UNIX_Code_Packed_Format_for_Japanese", "EUC-JP");
        charsetAlias("csEUCPkdFmtjapanese", "EUC-JP");
        charsetAlias("euc_jp", "EUC-JP");
        charsetAlias("eucjis", "EUC-JP");
        charsetAlias("eucjp", "EUC-JP");
        charsetAlias("x-euc-jp", "EUC-JP");
        charsetAlias("x-eucjp", "EUC-JP");
        charsetAlias("5601", "EUC-KR");
        charsetAlias("csEUCKR", "EUC-KR");
        charsetAlias("euc_kr", "EUC-KR");
        charsetAlias("euckr", "EUC-KR");
        charsetAlias("ks_c_5601-1987", "EUC-KR");
        charsetAlias("ksc5601", "EUC-KR");
        charsetAlias("ksc5601-1987", "EUC-KR");
        charsetAlias("ksc5601_1987", "EUC-KR");
        charsetAlias("ksc_5601", "EUC-KR");
        charsetAlias("gb18030-2000", "GB18030");
        charsetAlias("EUC_CN", "GB2312");
        charsetAlias("euc-cn", "GB2312");
        charsetAlias("euccn", "GB2312");
        charsetAlias("gb2312", "GB2312");
        charsetAlias("gb2312-1980", "GB2312");
        charsetAlias("gb2312-80", "GB2312");
        charsetAlias("x-EUC-CN", "GB2312");
        charsetAlias("CP936", "GBK");
        charsetAlias("windows-936", "GBK");
        charsetAlias("838", "IBM-Thai");
        charsetAlias("cp838", "IBM-Thai");
        charsetAlias("ibm-838", "IBM-Thai");
        charsetAlias("ibm838", "IBM-Thai");
        charsetAlias("858", "IBM00858");
        charsetAlias("PC-Multilingual-850+euro", "IBM00858");
        charsetAlias("ccsid00858", "IBM00858");
        charsetAlias("cp00858", "IBM00858");
        charsetAlias("cp858", "IBM00858");
        charsetAlias("ibm-858", "IBM00858");
        charsetAlias("ibm858", "IBM00858");
        charsetAlias("1140", "IBM01140");
        charsetAlias("ccsid01140", "IBM01140");
        charsetAlias("cp01140", "IBM01140");
        charsetAlias("cp1140", "IBM01140");
        charsetAlias("ebcdic-us-037+euro", "IBM01140");
        charsetAlias("ibm-1140", "IBM01140");
        charsetAlias("ibm1140", "IBM01140");
        charsetAlias("1141", "IBM01141");
        charsetAlias("ccsid01141", "IBM01141");
        charsetAlias("cp01141", "IBM01141");
        charsetAlias("cp1141", "IBM01141");
        charsetAlias("ebcdic-de-273+euro", "IBM01141");
        charsetAlias("ibm-1141", "IBM01141");
        charsetAlias("ibm1141", "IBM01141");
        charsetAlias("1142", "IBM01142");
        charsetAlias("ccsid01142", "IBM01142");
        charsetAlias("cp01142", "IBM01142");
        charsetAlias("cp1142", "IBM01142");
        charsetAlias("ebcdic-dk-277+euro", "IBM01142");
        charsetAlias("ebcdic-no-277+euro", "IBM01142");
        charsetAlias("ibm-1142", "IBM01142");
        charsetAlias("ibm1142", "IBM01142");
        charsetAlias("1143", "IBM01143");
        charsetAlias("ccsid01143", "IBM01143");
        charsetAlias("cp01143", "IBM01143");
        charsetAlias("cp1143", "IBM01143");
        charsetAlias("ebcdic-fi-278+euro", "IBM01143");
        charsetAlias("ebcdic-se-278+euro", "IBM01143");
        charsetAlias("ibm-1143", "IBM01143");
        charsetAlias("ibm1143", "IBM01143");
        charsetAlias("1144", "IBM01144");
        charsetAlias("ccsid01144", "IBM01144");
        charsetAlias("cp01144", "IBM01144");
        charsetAlias("cp1144", "IBM01144");
        charsetAlias("ebcdic-it-280+euro", "IBM01144");
        charsetAlias("ibm-1144", "IBM01144");
        charsetAlias("ibm1144", "IBM01144");
        charsetAlias("1145", "IBM01145");
        charsetAlias("ccsid01145", "IBM01145");
        charsetAlias("cp01145", "IBM01145");
        charsetAlias("cp1145", "IBM01145");
        charsetAlias("ebcdic-es-284+euro", "IBM01145");
        charsetAlias("ibm-1145", "IBM01145");
        charsetAlias("ibm1145", "IBM01145");
        charsetAlias("1146", "IBM01146");
        charsetAlias("ccsid01146", "IBM01146");
        charsetAlias("cp01146", "IBM01146");
        charsetAlias("cp1146", "IBM01146");
        charsetAlias("ebcdic-gb-285+euro", "IBM01146");
        charsetAlias("ibm-1146", "IBM01146");
        charsetAlias("ibm1146", "IBM01146");
        charsetAlias("1147", "IBM01147");
        charsetAlias("ccsid01147", "IBM01147");
        charsetAlias("cp01147", "IBM01147");
        charsetAlias("cp1147", "IBM01147");
        charsetAlias("ebcdic-fr-277+euro", "IBM01147");
        charsetAlias("ibm-1147", "IBM01147");
        charsetAlias("ibm1147", "IBM01147");
        charsetAlias("1148", "IBM01148");
        charsetAlias("ccsid01148", "IBM01148");
        charsetAlias("cp01148", "IBM01148");
        charsetAlias("cp1148", "IBM01148");
        charsetAlias("ebcdic-international-500+euro", "IBM01148");
        charsetAlias("ibm-1148", "IBM01148");
        charsetAlias("ibm1148", "IBM01148");
        charsetAlias("1149", "IBM01149");
        charsetAlias("ccsid01149", "IBM01149");
        charsetAlias("cp01149", "IBM01149");
        charsetAlias("cp1149", "IBM01149");
        charsetAlias("ebcdic-s-871+euro", "IBM01149");
        charsetAlias("ibm-1149", "IBM01149");
        charsetAlias("ibm1149", "IBM01149");
        charsetAlias("037", "IBM037");
        charsetAlias("cp037", "IBM037");
        charsetAlias("cpibm37", "IBM037");
        charsetAlias("cs-ebcdic-cp-ca", "IBM037");
        charsetAlias("cs-ebcdic-cp-nl", "IBM037");
        charsetAlias("cs-ebcdic-cp-us", "IBM037");
        charsetAlias("cs-ebcdic-cp-wt", "IBM037");
        charsetAlias("csIBM037", "IBM037");
        charsetAlias("ebcdic-cp-ca", "IBM037");
        charsetAlias("ebcdic-cp-nl", "IBM037");
        charsetAlias("ebcdic-cp-us", "IBM037");
        charsetAlias("ebcdic-cp-wt", "IBM037");
        charsetAlias("ibm-037", "IBM037");
        charsetAlias("ibm-37", "IBM037");
        charsetAlias("ibm037", "IBM037");
        charsetAlias("1026", "IBM1026");
        charsetAlias("cp1026", "IBM1026");
        charsetAlias("ibm-1026", "IBM1026");
        charsetAlias("ibm1026", "IBM1026");
        charsetAlias("1047", "IBM1047");
        charsetAlias("cp1047", "IBM1047");
        charsetAlias("ibm-1047", "IBM1047");
        charsetAlias("273", "IBM273");
        charsetAlias("cp273", "IBM273");
        charsetAlias("ibm-273", "IBM273");
        charsetAlias("ibm273", "IBM273");
        charsetAlias("277", "IBM277");
        charsetAlias("cp277", "IBM277");
        charsetAlias("ibm-277", "IBM277");
        charsetAlias("ibm277", "IBM277");
        charsetAlias("278", "IBM278");
        charsetAlias("cp278", "IBM278");
        charsetAlias("csIBM278", "IBM278");
        charsetAlias("ebcdic-cp-se", "IBM278");
        charsetAlias("ebcdic-sv", "IBM278");
        charsetAlias("ibm-278", "IBM278");
        charsetAlias("ibm278", "IBM278");
        charsetAlias("280", "IBM280");
        charsetAlias("cp280", "IBM280");
        charsetAlias("ibm-280", "IBM280");
        charsetAlias("ibm280", "IBM280");
        charsetAlias("284", "IBM284");
        charsetAlias("cp284", "IBM284");
        charsetAlias("cpibm284", "IBM284");
        charsetAlias("csIBM284", "IBM284");
        charsetAlias("ibm-284", "IBM284");
        charsetAlias("ibm284", "IBM284");
        charsetAlias("285", "IBM285");
        charsetAlias("cp285", "IBM285");
        charsetAlias("cpibm285", "IBM285");
        charsetAlias("csIBM285", "IBM285");
        charsetAlias("ebcdic-cp-gb", "IBM285");
        charsetAlias("ebcdic-gb", "IBM285");
        charsetAlias("ibm-285", "IBM285");
        charsetAlias("ibm285", "IBM285");
        charsetAlias("290", "IBM290");
        charsetAlias("EBCDIC-JP-kana", "IBM290");
        charsetAlias("cp290", "IBM290");
        charsetAlias("csIBM290", "IBM290");
        charsetAlias("ibm-290", "IBM290");
        charsetAlias("ibm290", "IBM290");
        charsetAlias("297", "IBM297");
        charsetAlias("cp297", "IBM297");
        charsetAlias("cpibm297", "IBM297");
        charsetAlias("csIBM297", "IBM297");
        charsetAlias("ebcdic-cp-fr", "IBM297");
        charsetAlias("ibm-297", "IBM297");
        charsetAlias("ibm297", "IBM297");
        charsetAlias("420", "IBM420");
        charsetAlias("cp420", "IBM420");
        charsetAlias("csIBM420", "IBM420");
        charsetAlias("ebcdic-cp-ar1", "IBM420");
        charsetAlias("ibm-420", "IBM420");
        charsetAlias("ibm420", "IBM420");
        charsetAlias("424", "IBM424");
        charsetAlias("cp424", "IBM424");
        charsetAlias("csIBM424", "IBM424");
        charsetAlias("ebcdic-cp-he", "IBM424");
        charsetAlias("ibm-424", "IBM424");
        charsetAlias("ibm424", "IBM424");
        charsetAlias("437", "IBM437");
        charsetAlias("cp437", "IBM437");
        charsetAlias("cspc8codepage437", "IBM437");
        charsetAlias("ibm-437", "IBM437");
        charsetAlias("ibm437", "IBM437");
        charsetAlias("windows-437", "IBM437");
        charsetAlias("500", "IBM500");
        charsetAlias("cp500", "IBM500");
        charsetAlias("csIBM500", "IBM500");
        charsetAlias("ebcdic-cp-bh", "IBM500");
        charsetAlias("ebcdic-cp-ch", "IBM500");
        charsetAlias("ibm-500", "IBM500");
        charsetAlias("ibm500", "IBM500");
        charsetAlias("775", "IBM775");
        charsetAlias("cp775", "IBM775");
        charsetAlias("ibm-775", "IBM775");
        charsetAlias("ibm775", "IBM775");
        charsetAlias("850", "IBM850");
        charsetAlias("cp850", "IBM850");
        charsetAlias("cspc850multilingual", "IBM850");
        charsetAlias("ibm-850", "IBM850");
        charsetAlias("ibm850", "IBM850");
        charsetAlias("852", "IBM852");
        charsetAlias("cp852", "IBM852");
        charsetAlias("csPCp852", "IBM852");
        charsetAlias("ibm-852", "IBM852");
        charsetAlias("ibm852", "IBM852");
        charsetAlias("855", "IBM855");
        charsetAlias("cp855", "IBM855");
        charsetAlias("cspcp855", "IBM855");
        charsetAlias("ibm-855", "IBM855");
        charsetAlias("ibm855", "IBM855");
        charsetAlias("857", "IBM857");
        charsetAlias("cp857", "IBM857");
        charsetAlias("csIBM857", "IBM857");
        charsetAlias("ibm-857", "IBM857");
        charsetAlias("ibm857", "IBM857");
        charsetAlias("860", "IBM860");
        charsetAlias("cp860", "IBM860");
        charsetAlias("csIBM860", "IBM860");
        charsetAlias("ibm-860", "IBM860");
        charsetAlias("ibm860", "IBM860");
        charsetAlias("861", "IBM861");
        charsetAlias("cp-is", "IBM861");
        charsetAlias("cp861", "IBM861");
        charsetAlias("csIBM861", "IBM861");
        charsetAlias("ibm-861", "IBM861");
        charsetAlias("ibm861", "IBM861");
        charsetAlias("862", "IBM862");
        charsetAlias("cp862", "IBM862");
        charsetAlias("csIBM862", "IBM862");
        charsetAlias("cspc862latinhebrew", "IBM862");
        charsetAlias("ibm-862", "IBM862");
        charsetAlias("ibm862", "IBM862");
        charsetAlias("863", "IBM863");
        charsetAlias("cp863", "IBM863");
        charsetAlias("csIBM863", "IBM863");
        charsetAlias("ibm-863", "IBM863");
        charsetAlias("ibm863", "IBM863");
        charsetAlias("864", "IBM864");
        charsetAlias("cp864", "IBM864");
        charsetAlias("csIBM864", "IBM864");
        charsetAlias("ibm-864", "IBM864");
        charsetAlias("ibm864", "IBM864");
        charsetAlias("865", "IBM865");
        charsetAlias("cp865", "IBM865");
        charsetAlias("csIBM865", "IBM865");
        charsetAlias("ibm-865", "IBM865");
        charsetAlias("ibm865", "IBM865");
        charsetAlias("866", "IBM866");
        charsetAlias("cp866", "IBM866");
        charsetAlias("csIBM866", "IBM866");
        charsetAlias("ibm-866", "IBM866");
        charsetAlias("ibm866", "IBM866");
        charsetAlias("868", "IBM868");
        charsetAlias("cp-ar", "IBM868");
        charsetAlias("cp868", "IBM868");
        charsetAlias("csIBM868", "IBM868");
        charsetAlias("ibm-868", "IBM868");
        charsetAlias("ibm868", "IBM868");
        charsetAlias("869", "IBM869");
        charsetAlias("cp-gr", "IBM869");
        charsetAlias("cp869", "IBM869");
        charsetAlias("csIBM869", "IBM869");
        charsetAlias("ibm-869", "IBM869");
        charsetAlias("ibm869", "IBM869");
        charsetAlias("870", "IBM870");
        charsetAlias("cp870", "IBM870");
        charsetAlias("csIBM870", "IBM870");
        charsetAlias("ebcdic-cp-roece", "IBM870");
        charsetAlias("ebcdic-cp-yu", "IBM870");
        charsetAlias("ibm-870", "IBM870");
        charsetAlias("ibm870", "IBM870");
        charsetAlias("871", "IBM871");
        charsetAlias("cp871", "IBM871");
        charsetAlias("csIBM871", "IBM871");
        charsetAlias("ebcdic-cp-is", "IBM871");
        charsetAlias("ibm-871", "IBM871");
        charsetAlias("ibm871", "IBM871");
        charsetAlias("918", "IBM918");
        charsetAlias("cp918", "IBM918");
        charsetAlias("ebcdic-cp-ar2", "IBM918");
        charsetAlias("ibm-918", "IBM918");
        charsetAlias("ISO2022CN", "ISO-2022-CN");
        charsetAlias("csISO2022CN", "ISO-2022-CN");
        charsetAlias("csISO2022JP", "ISO-2022-JP");
        charsetAlias("csjisencoding", "ISO-2022-JP");
        charsetAlias("iso2022jp", "ISO-2022-JP");
        charsetAlias("jis", "ISO-2022-JP");
        charsetAlias("jis_encoding", "ISO-2022-JP");
        charsetAlias("csISO2022JP2", "ISO-2022-JP-2");
        charsetAlias("iso2022jp2", "ISO-2022-JP-2");
        charsetAlias("ISO2022KR", "ISO-2022-KR");
        charsetAlias("csISO2022KR", "ISO-2022-KR");
        charsetAlias("819", "ISO-8859-1");
        charsetAlias("8859_1", "ISO-8859-1");
        charsetAlias("IBM-819", "ISO-8859-1");
        charsetAlias("IBM819", "ISO-8859-1");
        charsetAlias("ISO8859-1", "ISO-8859-1");
        charsetAlias("ISO8859_1", "ISO-8859-1");
        charsetAlias("ISO_8859-1", "ISO-8859-1");
        charsetAlias("ISO_8859-1:1987", "ISO-8859-1");
        charsetAlias("ISO_8859_1", "ISO-8859-1");
        charsetAlias("cp819", "ISO-8859-1");
        charsetAlias("csISOLatin1", "ISO-8859-1");
        charsetAlias("iso-ir-100", "ISO-8859-1");
        charsetAlias("l1", "ISO-8859-1");
        charsetAlias("latin1", "ISO-8859-1");
        charsetAlias("8859_13", "ISO-8859-13");
        charsetAlias("ISO8859-13", "ISO-8859-13");
        charsetAlias("iso8859_13", "ISO-8859-13");
        charsetAlias("iso_8859-13", "ISO-8859-13");
        charsetAlias("8859_15", "ISO-8859-15");
        charsetAlias("923", "ISO-8859-15");
        charsetAlias("IBM-923", "ISO-8859-15");
        charsetAlias("IBM923", "ISO-8859-15");
        charsetAlias("ISO-8859-15", "ISO-8859-15");
        charsetAlias("ISO8859-15", "ISO-8859-15");
        charsetAlias("ISO8859_15", "ISO-8859-15");
        charsetAlias("ISO8859_15_FDIS", "ISO-8859-15");
        charsetAlias("ISO_8859-15", "ISO-8859-15");
        charsetAlias("L9", "ISO-8859-15");
        charsetAlias("LATIN0", "ISO-8859-15");
        charsetAlias("LATIN9", "ISO-8859-15");
        charsetAlias("Latin-9", "ISO-8859-15");
        charsetAlias("cp923", "ISO-8859-15");
        charsetAlias("csISO885915", "ISO-8859-15");
        charsetAlias("csISOlatin0", "ISO-8859-15");
        charsetAlias("csISOlatin9", "ISO-8859-15");
        charsetAlias("ISO8859_16", "ISO-8859-16");
        charsetAlias("ISO_8859-16", "ISO-8859-16");
        charsetAlias("ISO_8859-16:2001", "ISO-8859-16");
        charsetAlias("csISO885916", "ISO-8859-16");
        charsetAlias("iso-ir-226", "ISO-8859-16");
        charsetAlias("l10", "ISO-8859-16");
        charsetAlias("latin10", "ISO-8859-16");
        charsetAlias("8859_2", "ISO-8859-2");
        charsetAlias("912", "ISO-8859-2");
        charsetAlias("ISO8859-2", "ISO-8859-2");
        charsetAlias("ISO_8859-2", "ISO-8859-2");
        charsetAlias("ISO_8859-2:1987", "ISO-8859-2");
        charsetAlias("cp912", "ISO-8859-2");
        charsetAlias("csISOLatin2", "ISO-8859-2");
        charsetAlias("ibm-912", "ISO-8859-2");
        charsetAlias("ibm912", "ISO-8859-2");
        charsetAlias("iso-ir-101", "ISO-8859-2");
        charsetAlias("iso8859_2", "ISO-8859-2");
        charsetAlias("l2", "ISO-8859-2");
        charsetAlias("latin2", "ISO-8859-2");
        charsetAlias("8859_3", "ISO-8859-3");
        charsetAlias("913", "ISO-8859-3");
        charsetAlias("ISO8859-3", "ISO-8859-3");
        charsetAlias("ISO_8859-3", "ISO-8859-3");
        charsetAlias("ISO_8859-3:1988", "ISO-8859-3");
        charsetAlias("cp913", "ISO-8859-3");
        charsetAlias("csISOLatin3", "ISO-8859-3");
        charsetAlias("ibm-913", "ISO-8859-3");
        charsetAlias("ibm913", "ISO-8859-3");
        charsetAlias("iso-ir-109", "ISO-8859-3");
        charsetAlias("iso8859_3", "ISO-8859-3");
        charsetAlias("l3", "ISO-8859-3");
        charsetAlias("latin3", "ISO-8859-3");
        charsetAlias("8859_4", "ISO-8859-4");
        charsetAlias("914", "ISO-8859-4");
        charsetAlias("ISO_8859-4", "ISO-8859-4");
        charsetAlias("ISO_8859-4:1988", "ISO-8859-4");
        charsetAlias("cp914", "ISO-8859-4");
        charsetAlias("csISOLatin4", "ISO-8859-4");
        charsetAlias("ibm-914", "ISO-8859-4");
        charsetAlias("ibm914", "ISO-8859-4");
        charsetAlias("iso-ir-110", "ISO-8859-4");
        charsetAlias("iso8859-4", "ISO-8859-4");
        charsetAlias("iso8859_4", "ISO-8859-4");
        charsetAlias("l4", "ISO-8859-4");
        charsetAlias("latin4", "ISO-8859-4");
        charsetAlias("8859_5", "ISO-8859-5");
        charsetAlias("915", "ISO-8859-5");
        charsetAlias("ISO8859-5", "ISO-8859-5");
        charsetAlias("ISO_8859-5", "ISO-8859-5");
        charsetAlias("ISO_8859-5:1988", "ISO-8859-5");
        charsetAlias("cp915", "ISO-8859-5");
        charsetAlias("csISOLatinCyrillic", "ISO-8859-5");
        charsetAlias("cyrillic", "ISO-8859-5");
        charsetAlias("ibm-915", "ISO-8859-5");
        charsetAlias("ibm915", "ISO-8859-5");
        charsetAlias("iso-ir-144", "ISO-8859-5");
        charsetAlias("iso8859_5", "ISO-8859-5");
        charsetAlias("1089", "ISO-8859-6");
        charsetAlias("8859_6", "ISO-8859-6");
        charsetAlias("ASMO-708", "ISO-8859-6");
        charsetAlias("ECMA-114", "ISO-8859-6");
        charsetAlias("ISO8859-6", "ISO-8859-6");
        charsetAlias("ISO_8859-6", "ISO-8859-6");
        charsetAlias("ISO_8859-6:1987", "ISO-8859-6");
        charsetAlias("arabic", "ISO-8859-6");
        charsetAlias("cp1089", "ISO-8859-6");
        charsetAlias("csISOLatinArabic", "ISO-8859-6");
        charsetAlias("ibm-1089", "ISO-8859-6");
        charsetAlias("ibm1089", "ISO-8859-6");
        charsetAlias("iso-ir-127", "ISO-8859-6");
        charsetAlias("iso8859_6", "ISO-8859-6");
        charsetAlias("813", "ISO-8859-7");
        charsetAlias("8859_7", "ISO-8859-7");
        charsetAlias("ECMA-118", "ISO-8859-7");
        charsetAlias("ELOT_928", "ISO-8859-7");
        charsetAlias("ISO_8859-7", "ISO-8859-7");
        charsetAlias("ISO_8859-7:1987", "ISO-8859-7");
        charsetAlias("cp813", "ISO-8859-7");
        charsetAlias("csISOLatinGreek", "ISO-8859-7");
        charsetAlias("greek", "ISO-8859-7");
        charsetAlias("greek8", "ISO-8859-7");
        charsetAlias("ibm-813", "ISO-8859-7");
        charsetAlias("ibm813", "ISO-8859-7");
        charsetAlias("iso-ir-126", "ISO-8859-7");
        charsetAlias("iso8859-7", "ISO-8859-7");
        charsetAlias("iso8859_7", "ISO-8859-7");
        charsetAlias("sun_eu_greek", "ISO-8859-7");
        charsetAlias("8859_8", "ISO-8859-8");
        charsetAlias("916", "ISO-8859-8");
        charsetAlias("ISO8859-8", "ISO-8859-8");
        charsetAlias("ISO_8859-8", "ISO-8859-8");
        charsetAlias("ISO_8859-8:1988", "ISO-8859-8");
        charsetAlias("cp916", "ISO-8859-8");
        charsetAlias("csISOLatinHebrew", "ISO-8859-8");
        charsetAlias("hebrew", "ISO-8859-8");
        charsetAlias("ibm-916", "ISO-8859-8");
        charsetAlias("ibm916", "ISO-8859-8");
        charsetAlias("iso-ir-138", "ISO-8859-8");
        charsetAlias("iso8859_8", "ISO-8859-8");
        charsetAlias("8859_9", "ISO-8859-9");
        charsetAlias("920", "ISO-8859-9");
        charsetAlias("ISO8859-9", "ISO-8859-9");
        charsetAlias("ISO_8859-9", "ISO-8859-9");
        charsetAlias("ISO_8859-9:1989", "ISO-8859-9");
        charsetAlias("cp920", "ISO-8859-9");
        charsetAlias("csISOLatin5", "ISO-8859-9");
        charsetAlias("ibm-920", "ISO-8859-9");
        charsetAlias("ibm920", "ISO-8859-9");
        charsetAlias("iso-ir-148", "ISO-8859-9");
        charsetAlias("iso8859_9", "ISO-8859-9");
        charsetAlias("l5", "ISO-8859-9");
        charsetAlias("latin5", "ISO-8859-9");
        charsetAlias("JIS0201", "JIS_X0201");
        charsetAlias("JIS_X0201", "JIS_X0201");
        charsetAlias("X0201", "JIS_X0201");
        charsetAlias("csHalfWidthKatakana", "JIS_X0201");
        charsetAlias("JIS0212", "JIS_X0212-1990");
        charsetAlias("csISO159JISX02121990", "JIS_X0212-1990");
        charsetAlias("iso-ir-159", "JIS_X0212-1990");
        charsetAlias("jis_x0212-1990", "JIS_X0212-1990");
        charsetAlias("x0212", "JIS_X0212-1990");
        charsetAlias("cskoi8r", "KOI8-R");
        charsetAlias("koi8", "KOI8-R");
        charsetAlias("koi8_r", "KOI8-R");
        charsetAlias("koi8_u", "KOI8-U");
        charsetAlias("csShiftJIS", "Shift_JIS");
        charsetAlias("ms_kanji", "Shift_JIS");
        charsetAlias("shift-jis", "Shift_JIS");
        charsetAlias("shift_jis", "Shift_JIS");
        charsetAlias("sjis", "Shift_JIS");
        charsetAlias("x-sjis", "Shift_JIS");
        charsetAlias("tis620", "TIS-620");
        charsetAlias("tis620.2533", "TIS-620");
        charsetAlias("646", "US-ASCII");
        charsetAlias("ANSI_X3.4-1968", "US-ASCII");
        charsetAlias("ANSI_X3.4-1986", "US-ASCII");
        charsetAlias("ASCII", "US-ASCII");
        charsetAlias("IBM367", "US-ASCII");
        charsetAlias("ISO646-US", "US-ASCII");
        charsetAlias("ISO_646.irv:1991", "US-ASCII");
        charsetAlias("ascii7", "US-ASCII");
        charsetAlias("cp367", "US-ASCII");
        charsetAlias("csASCII", "US-ASCII");
        charsetAlias("iso-ir-6", "US-ASCII");
        charsetAlias("iso_646.irv:1983", "US-ASCII");
        charsetAlias("us", "US-ASCII");
        charsetAlias("UTF_16", "UTF-16");
        charsetAlias("UnicodeBig", "UTF-16");
        charsetAlias("unicode", "UTF-16");
        charsetAlias("utf16", "UTF-16");
        charsetAlias("ISO-10646-UCS-2", "UTF-16BE");
        charsetAlias("UTF_16BE", "UTF-16BE");
        charsetAlias("UnicodeBigUnmarked", "UTF-16BE");
        charsetAlias("X-UTF-16BE", "UTF-16BE");
        charsetAlias("UTF_16LE", "UTF-16LE");
        charsetAlias("UnicodeLittleUnmarked", "UTF-16LE");
        charsetAlias("X-UTF-16LE", "UTF-16LE");
        charsetAlias("UTF32", "UTF-32");
        charsetAlias("UTF_32", "UTF-32");
        charsetAlias("UTF_32BE", "UTF-32BE");
        charsetAlias("X-UTF-32BE", "UTF-32BE");
        charsetAlias("UTF_32LE", "UTF-32LE");
        charsetAlias("X-UTF-32LE", "UTF-32LE");
        charsetAlias("UTF8", "UTF-8");
        charsetAlias("unicode-1-1-utf-8", "UTF-8");
        charsetAlias("cp1250", "windows-1250");
        charsetAlias("cp5346", "windows-1250");
        charsetAlias("ansi-1251", "windows-1251");
        charsetAlias("cp1251", "windows-1251");
        charsetAlias("cp5347", "windows-1251");
        charsetAlias("cp1252", "windows-1252");
        charsetAlias("cp5348", "windows-1252");
        charsetAlias("ibm-1252", "windows-1252");
        charsetAlias("ibm1252", "windows-1252");
        charsetAlias("cp1253", "windows-1253");
        charsetAlias("cp5349", "windows-1253");
        charsetAlias("cp1254", "windows-1254");
        charsetAlias("cp5350", "windows-1254");
        charsetAlias("cp1255", "windows-1255");
        charsetAlias("cp1256", "windows-1256");
        charsetAlias("cp1257", "windows-1257");
        charsetAlias("cp5353", "windows-1257");
        charsetAlias("cp1258", "windows-1258");
        charsetAlias("MS932", "windows-31j");
        charsetAlias("csWindows31J", "windows-31j");
        charsetAlias("windows-932", "windows-31j");
        charsetAlias("Big5_HKSCS_2001", "x-Big5-HKSCS-2001");
        charsetAlias("big5-hkscs-2001", "x-Big5-HKSCS-2001");
        charsetAlias("big5-hkscs:unicode3.0", "x-Big5-HKSCS-2001");
        charsetAlias("big5hk-2001", "x-Big5-HKSCS-2001");
        charsetAlias("big5hkscs-2001", "x-Big5-HKSCS-2001");
        charsetAlias("Big5_Solaris", "x-Big5-Solaris");
        charsetAlias("euc-jp-linux", "x-euc-jp-linux");
        charsetAlias("euc_jp_linux", "x-euc-jp-linux");
        charsetAlias("EUC-TW", "x-EUC-TW");
        charsetAlias("cns11643", "x-EUC-TW");
        charsetAlias("euc_tw", "x-EUC-TW");
        charsetAlias("euctw", "x-EUC-TW");
        charsetAlias("EUC_JP_Solaris", "x-eucJP-Open");
        charsetAlias("eucJP-open", "x-eucJP-Open");
        charsetAlias("1006", "x-IBM1006");
        charsetAlias("cp1006", "x-IBM1006");
        charsetAlias("ibm-1006", "x-IBM1006");
        charsetAlias("ibm1006", "x-IBM1006");
        charsetAlias("1025", "x-IBM1025");
        charsetAlias("cp1025", "x-IBM1025");
        charsetAlias("ibm-1025", "x-IBM1025");
        charsetAlias("ibm1025", "x-IBM1025");
        charsetAlias("1046", "x-IBM1046");
        charsetAlias("cp1046", "x-IBM1046");
        charsetAlias("ibm-1046", "x-IBM1046");
        charsetAlias("ibm1046", "x-IBM1046");
        charsetAlias("1097", "x-IBM1097");
        charsetAlias("cp1097", "x-IBM1097");
        charsetAlias("ibm-1097", "x-IBM1097");
        charsetAlias("ibm1097", "x-IBM1097");
        charsetAlias("1098", "x-IBM1098");
        charsetAlias("cp1098", "x-IBM1098");
        charsetAlias("ibm-1098", "x-IBM1098");
        charsetAlias("ibm1098", "x-IBM1098");
        charsetAlias("1112", "x-IBM1112");
        charsetAlias("cp1112", "x-IBM1112");
        charsetAlias("ibm-1112", "x-IBM1112");
        charsetAlias("ibm1112", "x-IBM1112");
        charsetAlias("1122", "x-IBM1122");
        charsetAlias("cp1122", "x-IBM1122");
        charsetAlias("ibm-1122", "x-IBM1122");
        charsetAlias("ibm1122", "x-IBM1122");
        charsetAlias("1123", "x-IBM1123");
        charsetAlias("cp1123", "x-IBM1123");
        charsetAlias("ibm-1123", "x-IBM1123");
        charsetAlias("ibm1123", "x-IBM1123");
        charsetAlias("1124", "x-IBM1124");
        charsetAlias("cp1124", "x-IBM1124");
        charsetAlias("ibm-1124", "x-IBM1124");
        charsetAlias("ibm1124", "x-IBM1124");
        charsetAlias("1129", "x-IBM1129");
        charsetAlias("cp1129", "x-IBM1129");
        charsetAlias("ibm-1129", "x-IBM1129");
        charsetAlias("ibm1129", "x-IBM1129");
        charsetAlias("1166", "x-IBM1166");
        charsetAlias("cp1166", "x-IBM1166");
        charsetAlias("ibm-1166", "x-IBM1166");
        charsetAlias("ibm1166", "x-IBM1166");
        charsetAlias("1364", "x-IBM1364");
        charsetAlias("cp1364", "x-IBM1364");
        charsetAlias("ibm-1364", "x-IBM1364");
        charsetAlias("ibm1364", "x-IBM1364");
        charsetAlias("1381", "x-IBM1381");
        charsetAlias("cp1381", "x-IBM1381");
        charsetAlias("ibm-1381", "x-IBM1381");
        charsetAlias("ibm1381", "x-IBM1381");
        charsetAlias("1383", "x-IBM1383");
        charsetAlias("cp1383", "x-IBM1383");
        charsetAlias("cpeuccn", "x-IBM1383");
        charsetAlias("ibm-1383", "x-IBM1383");
        charsetAlias("ibm-euccn", "x-IBM1383");
        charsetAlias("ibm1383", "x-IBM1383");
        charsetAlias("ibmeuccn", "x-IBM1383");
        charsetAlias("29626c", "x-IBM29626C");
        charsetAlias("cp29626c", "x-IBM29626C");
        charsetAlias("ibm-29626c", "x-IBM29626C");
        charsetAlias("ibm-eucjp", "x-IBM29626C");
        charsetAlias("ibm29626c", "x-IBM29626C");
        charsetAlias("300", "x-IBM300");
        charsetAlias("cp300", "x-IBM300");
        charsetAlias("ibm-300", "x-IBM300");
        charsetAlias("ibm300", "x-IBM300");
        charsetAlias("33722", "x-IBM33722");
        charsetAlias("cp33722", "x-IBM33722");
        charsetAlias("ibm-33722", "x-IBM33722");
        charsetAlias("ibm-33722_vascii_vpua", "x-IBM33722");
        charsetAlias("ibm-5050", "x-IBM33722");
        charsetAlias("ibm33722", "x-IBM33722");
        charsetAlias("737", "x-IBM737");
        charsetAlias("cp737", "x-IBM737");
        charsetAlias("ibm-737", "x-IBM737");
        charsetAlias("ibm737", "x-IBM737");
        charsetAlias("833", "x-IBM833");
        charsetAlias("cp833", "x-IBM833");
        charsetAlias("ibm-833", "x-IBM833");
        charsetAlias("ibm833", "x-IBM833");
        charsetAlias("834", "x-IBM834");
        charsetAlias("cp834", "x-IBM834");
        charsetAlias("ibm-834", "x-IBM834");
        charsetAlias("ibm834", "x-IBM834");
        charsetAlias("856", "x-IBM856");
        charsetAlias("cp856", "x-IBM856");
        charsetAlias("ibm-856", "x-IBM856");
        charsetAlias("ibm856", "x-IBM856");
        charsetAlias("874", "x-IBM874");
        charsetAlias("cp874", "x-IBM874");
        charsetAlias("ibm-874", "x-IBM874");
        charsetAlias("ibm874", "x-IBM874");
        charsetAlias("875", "x-IBM875");
        charsetAlias("cp875", "x-IBM875");
        charsetAlias("ibm-875", "x-IBM875");
        charsetAlias("ibm875", "x-IBM875");
        charsetAlias("921", "x-IBM921");
        charsetAlias("cp921", "x-IBM921");
        charsetAlias("ibm-921", "x-IBM921");
        charsetAlias("ibm921", "x-IBM921");
        charsetAlias("922", "x-IBM922");
        charsetAlias("cp922", "x-IBM922");
        charsetAlias("ibm-922", "x-IBM922");
        charsetAlias("ibm922", "x-IBM922");
        charsetAlias("930", "x-IBM930");
        charsetAlias("cp930", "x-IBM930");
        charsetAlias("ibm-930", "x-IBM930");
        charsetAlias("ibm930", "x-IBM930");
        charsetAlias("933", "x-IBM933");
        charsetAlias("cp933", "x-IBM933");
        charsetAlias("ibm-933", "x-IBM933");
        charsetAlias("ibm933", "x-IBM933");
        charsetAlias("935", "x-IBM935");
        charsetAlias("cp935", "x-IBM935");
        charsetAlias("ibm-935", "x-IBM935");
        charsetAlias("ibm935", "x-IBM935");
        charsetAlias("937", "x-IBM937");
        charsetAlias("cp937", "x-IBM937");
        charsetAlias("ibm-937", "x-IBM937");
        charsetAlias("ibm937", "x-IBM937");
        charsetAlias("939", "x-IBM939");
        charsetAlias("cp939", "x-IBM939");
        charsetAlias("ibm-939", "x-IBM939");
        charsetAlias("ibm939", "x-IBM939");
        charsetAlias("942", "x-IBM942");
        charsetAlias("cp942", "x-IBM942");
        charsetAlias("ibm-942", "x-IBM942");
        charsetAlias("ibm942", "x-IBM942");
        charsetAlias("932", "x-IBM942C");
        charsetAlias("942C", "x-IBM942C");
        charsetAlias("cp932", "x-IBM942C");
        charsetAlias("cp942C", "x-IBM942C");
        charsetAlias("ibm-932", "x-IBM942C");
        charsetAlias("ibm-942C", "x-IBM942C");
        charsetAlias("ibm932", "x-IBM942C");
        charsetAlias("ibm942C", "x-IBM942C");
        charsetAlias("x-ibm932", "x-IBM942C");
        charsetAlias("943", "x-IBM943");
        charsetAlias("cp943", "x-IBM943");
        charsetAlias("ibm-943", "x-IBM943");
        charsetAlias("ibm943", "x-IBM943");
        charsetAlias("943C", "x-IBM943C");
        charsetAlias("cp943C", "x-IBM943C");
        charsetAlias("ibm-943C", "x-IBM943C");
        charsetAlias("ibm943C", "x-IBM943C");
        charsetAlias("948", "x-IBM948");
        charsetAlias("cp948", "x-IBM948");
        charsetAlias("ibm-948", "x-IBM948");
        charsetAlias("ibm948", "x-IBM948");
        charsetAlias("949", "x-IBM949");
        charsetAlias("cp949", "x-IBM949");
        charsetAlias("ibm-949", "x-IBM949");
        charsetAlias("ibm949", "x-IBM949");
        charsetAlias("949C", "x-IBM949C");
        charsetAlias("cp949C", "x-IBM949C");
        charsetAlias("ibm-949C", "x-IBM949C");
        charsetAlias("ibm949C", "x-IBM949C");
        charsetAlias("950", "x-IBM950");
        charsetAlias("cp950", "x-IBM950");
        charsetAlias("ibm-950", "x-IBM950");
        charsetAlias("ibm950", "x-IBM950");
        charsetAlias("964", "x-IBM964");
        charsetAlias("cp964", "x-IBM964");
        charsetAlias("ibm-964", "x-IBM964");
        charsetAlias("ibm-euctw", "x-IBM964");
        charsetAlias("ibm964", "x-IBM964");
        charsetAlias("970", "x-IBM970");
        charsetAlias("cp970", "x-IBM970");
        charsetAlias("ibm-970", "x-IBM970");
        charsetAlias("ibm-eucKR", "x-IBM970");
        charsetAlias("ibm970", "x-IBM970");
        charsetAlias("ISCII91", "x-ISCII91");
        charsetAlias("ST_SEV_358-88", "x-ISCII91");
        charsetAlias("csISO153GOST1976874", "x-ISCII91");
        charsetAlias("iscii", "x-ISCII91");
        charsetAlias("iso-ir-153", "x-ISCII91");
        charsetAlias("ISO-2022-CN-CNS", "x-ISO-2022-CN-CNS");
        charsetAlias("ISO2022CN_CNS", "x-ISO-2022-CN-CNS");
        charsetAlias("ISO-2022-CN-GB", "x-ISO-2022-CN-GB");
        charsetAlias("ISO2022CN_GB", "x-ISO-2022-CN-GB");
        charsetAlias("iso-8859-11", "x-iso-8859-11");
        charsetAlias("iso8859_11", "x-iso-8859-11");
        charsetAlias("JIS0208", "x-JIS0208");
        charsetAlias("JIS_C6226-1983", "x-JIS0208");
        charsetAlias("JIS_X0208-1983", "x-JIS0208");
        charsetAlias("csISO87JISX0208", "x-JIS0208");
        charsetAlias("iso-ir-87", "x-JIS0208");
        charsetAlias("x0208", "x-JIS0208");
        charsetAlias("JISAutoDetect", "x-JISAutoDetect");
        charsetAlias("johab", "x-Johab");
        charsetAlias("ksc5601-1992", "x-Johab");
        charsetAlias("ksc5601_1992", "x-Johab");
        charsetAlias("ms1361", "x-Johab");
        charsetAlias("MacArabic", "x-MacArabic");
        charsetAlias("MacCentralEurope", "x-MacCentralEurope");
        charsetAlias("MacCroatian", "x-MacCroatian");
        charsetAlias("MacCyrillic", "x-MacCyrillic");
        charsetAlias("MacDingbat", "x-MacDingbat");
        charsetAlias("MacGreek", "x-MacGreek");
        charsetAlias("MacHebrew", "x-MacHebrew");
        charsetAlias("MacIceland", "x-MacIceland");
        charsetAlias("MacRoman", "x-MacRoman");
        charsetAlias("MacRomania", "x-MacRomania");
        charsetAlias("MacSymbol", "x-MacSymbol");
        charsetAlias("MacThai", "x-MacThai");
        charsetAlias("MacTurkish", "x-MacTurkish");
        charsetAlias("MacUkraine", "x-MacUkraine");
        charsetAlias("MS932-0213", "x-MS932_0213");
        charsetAlias("MS932:2004", "x-MS932_0213");
        charsetAlias("MS932_0213", "x-MS932_0213");
        charsetAlias("windows-932-0213", "x-MS932_0213");
        charsetAlias("windows-932:2004", "x-MS932_0213");
        charsetAlias("MS950_HKSCS", "x-MS950-HKSCS");
        charsetAlias("MS950_HKSCS_XP", "x-MS950-HKSCS-XP");
        charsetAlias("ms936", "x-mswin-936");
        charsetAlias("ms_936", "x-mswin-936");
        charsetAlias("pck", "x-PCK");
        charsetAlias("shift_jis:2004", "x-SJIS_0213");
        charsetAlias("shift_jis_0213:2004", "x-SJIS_0213");
        charsetAlias("sjis-0213", "x-SJIS_0213");
        charsetAlias("sjis:2004", "x-SJIS_0213");
        charsetAlias("sjis_0213", "x-SJIS_0213");
        charsetAlias("sjis_0213:2004", "x-SJIS_0213");
        charsetAlias("UnicodeLittle", "x-UTF-16LE-BOM");
        charsetAlias("UTF-32BE-BOM", "X-UTF-32BE-BOM");
        charsetAlias("UTF_32BE_BOM", "X-UTF-32BE-BOM");
        charsetAlias("UTF-32LE-BOM", "X-UTF-32LE-BOM");
        charsetAlias("UTF_32LE_BOM", "X-UTF-32LE-BOM");
        charsetAlias("cp50220", "x-windows-50220");
        charsetAlias("ms50220", "x-windows-50220");
        charsetAlias("cp50221", "x-windows-50221");
        charsetAlias("ms50221", "x-windows-50221");
        charsetAlias("ms-874", "x-windows-874");
        charsetAlias("ms874", "x-windows-874");
        charsetAlias("windows-874", "x-windows-874");
        charsetAlias("ms949", "x-windows-949");
        charsetAlias("ms_949", "x-windows-949");
        charsetAlias("windows-949", "x-windows-949");
        charsetAlias("windows949", "x-windows-949");
        charsetAlias("ms950", "x-windows-950");
        charsetAlias("windows-950", "x-windows-950");
        charsetAlias("windows-iso2022jp", "x-windows-iso2022jp");
    }


    private static void backingRelation(final String label, final ByteBuffer view, final byte[] original) {
        state(label + "/before", view);
        row(label + "/has-array", "" + view.hasArray());
        try { row(label + "/array-offset", "" + view.arrayOffset()); }
        catch (RuntimeException error) { failure(label + "/array-offset", error); }
        try { row(label + "/array-identity", "" + (view.array() == original)); }
        catch (RuntimeException error) { failure(label + "/array-identity", error); }
        state(label + "/after", view);
    }

    private static void bufferBackingRelations() {
        final byte[] raw = new byte[]{0,1,2,3,4,5,6,7};
        final ByteBuffer heap = ByteBuffer.wrap(raw);
        final ByteBuffer base = ByteBuffer.wrap(raw, 1, 6);
        final ByteBuffer slice = base.slice();
        final ByteBuffer duplicate = slice.duplicate();
        duplicate.position(1);
        duplicate.limit(5);
        final ByteBuffer nested = duplicate.slice();
        backingRelation("backing/heap", heap, raw);
        backingRelation("backing/range", base, raw);
        backingRelation("backing/slice", slice, raw);
        backingRelation("backing/duplicate", duplicate, raw);
        backingRelation("backing/nested-slice", nested, raw);
        raw[1] = 127;
        chars("backing/array-mutation-read-through-hex", Hex.encodeHex(slice.duplicate()));
        state("backing/slice-after-read-through", slice);
        nested.putInt(0x11223344);
        bytes("backing/after-nested-view-write", raw);
        row("backing/nested-array-still-original", "" + (nested.array() == raw));
        chars("backing/view-mutation-read-through-hex", Hex.encodeHex(slice));
        state("backing/base-after-view-write", base);
        state("backing/slice-after-view-write", slice);
        state("backing/duplicate-after-view-write", duplicate);
        state("backing/nested-after-view-write", nested);
        backingRelation("backing/read-only", heap.asReadOnlyBuffer(), raw);
        backingRelation("backing/direct", ByteBuffer.allocateDirect(4), raw);
    }

    private static void alphabetBufferFailure(final String label, final ByteBuffer input, final char[] alphabet) {
        state(label + "/before", input);
        try { chars(label + "/result", Hex.encodeHex(input, alphabet)); }
        catch (RuntimeException error) { failure(label, error); }
        state(label + "/after", input);
    }

    private static void bufferAlphabetFailures() {
        for (int kind = 0; kind < 5; kind++) {
            alphabetBufferFailure("buffer-alphabet/" + kind + "/short",
                buffer(kind, new byte[]{1,1,-1,1,1}), "012".toCharArray());
            alphabetBufferFailure("buffer-alphabet/" + kind + "/null",
                buffer(kind, new byte[]{1,1,-1,1,1}), null);
        }
        alphabetBufferFailure("buffer-alphabet/empty-heap-null", ByteBuffer.wrap(new byte[0]), null);
        alphabetBufferFailure("buffer-alphabet/empty-direct-null", ByteBuffer.allocateDirect(0), null);
        alphabetBufferFailure("buffer-alphabet/empty-read-only-null",
            ByteBuffer.wrap(new byte[0]).asReadOnlyBuffer(), null);
    }

    private static void malformedDecodeCase(final String label, final Charset charset, final byte[] input) {
        final Hex codec = new Hex(charset);
        bytes(label + "/input", input);
        try { bytes(label + "/array-result", codec.decode(input)); }
        catch (Exception error) { failure(label + "/array", error); }
        final ByteBuffer view = ByteBuffer.wrap(input);
        state(label + "/buffer-before", view);
        try { bytes(label + "/buffer-result", codec.decode(view)); }
        catch (Exception error) { failure(label + "/buffer", error); }
        state(label + "/buffer-after", view);
        bytes(label + "/input-after", input);
    }

    private static void malformedDecoders() {
        malformedDecodeCase("malformed/ascii-high-byte", StandardCharsets.US_ASCII,
            new byte[]{-128,48});
        malformedDecodeCase("malformed/latin1-high-byte", StandardCharsets.ISO_8859_1,
            new byte[]{-1,48});
        malformedDecodeCase("malformed/utf8-continuation", StandardCharsets.UTF_8,
            new byte[]{-128,48});
        malformedDecodeCase("malformed/utf8-overlong-after-pair", StandardCharsets.UTF_8,
            new byte[]{48,48,-64,-81});
        malformedDecodeCase("malformed/utf8-truncated", StandardCharsets.UTF_8,
            new byte[]{48,-30,-126});
        malformedDecodeCase("malformed/utf16-bom-be", StandardCharsets.UTF_16,
            new byte[]{-2,-1,0,48,0,48});
        malformedDecodeCase("malformed/utf16-bom-le", StandardCharsets.UTF_16,
            new byte[]{-1,-2,48,0,48,0});
        malformedDecodeCase("malformed/utf16-truncated-bom", StandardCharsets.UTF_16,
            new byte[]{-2});
        malformedDecodeCase("malformed/utf16be-odd-tail", StandardCharsets.UTF_16BE,
            new byte[]{0,48,0});
        malformedDecodeCase("malformed/utf16le-odd-tail", StandardCharsets.UTF_16LE,
            new byte[]{48,0,0});
        malformedDecodeCase("malformed/utf16be-opposite-bom", StandardCharsets.UTF_16BE,
            new byte[]{-1,-2,48,0,48,0});
        malformedDecodeCase("malformed/utf16le-opposite-bom", StandardCharsets.UTF_16LE,
            new byte[]{-2,-1,0,48,0,48});
    }

    private static void supplementalNullsAndDigitIndices(final Hex codec) {
        try { bytes("null/static-string-decode", Hex.decodeHex((String) null)); }
        catch (Exception error) { failure("null/static-string-decode", error); }
        try { bytes("null/typed-buffer-encode", codec.encode((ByteBuffer) null)); }
        catch (RuntimeException error) { failure("null/typed-buffer-encode", error); }
        final int[] indices = new int[]{-1, Integer.MIN_VALUE, Integer.MAX_VALUE};
        for (int i = 0; i < indices.length; i++) {
            try { row("digit/index/" + i, "" + Hex.toDigit('g', indices[i])); }
            catch (DecoderException error) { failure("digit/index/" + i, error); }
        }
    }

    public static void run() throws Exception {
        final Hex codec = new Hex();
        rawCase("empty", codec, new byte[0]);
        rawCase("mixed", codec, new byte[]{0, 1, 15, 16, 127, -128, -1});
        for (int i = 0; i < 256; i++) rawCase("single/" + i, codec, new byte[]{(byte) i});
        int randomState = 173;
        for (int length = 1; length <= 33; length++) {
            final byte[] raw = new byte[length];
            for (int i = 0; i < length; i++) {
                randomState = randomState * 1664525 + 1013904223;
                raw[i] = (byte) (randomState >>> 24);
            }
            rawCase("random/" + length, codec, raw);
        }
        ranges(); rangeOrder(); digits(); buffers(codec); bufferLengths();
        charsets(); nullCharsetPaths(); aliases(codec); wrongInputs(codec); exceptionConstructors();
        bufferBackingRelations(); bufferAlphabetFailures(); malformedDecoders(); supplementalNullsAndDigitIndices(codec);
        nativeWrongInput("wrong/native-throwable", codec, new IllegalArgumentException("bad"));
        nativeWrongInput("wrong/native-date", codec, new java.util.Date(0L));
    }
    public static void main(final String[] args) throws Exception { run(); }
}
