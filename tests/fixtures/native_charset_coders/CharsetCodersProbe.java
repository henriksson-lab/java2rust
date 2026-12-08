import java.nio.ByteBuffer;
import java.nio.CharBuffer;
import java.nio.charset.Charset;
import java.nio.charset.CharsetEncoder;
import java.nio.charset.CharsetDecoder;
import java.nio.charset.CoderResult;
import java.nio.charset.CodingErrorAction;
import java.nio.charset.StandardCharsets;

// Thin API caller. Codec algorithms remain in the native shared runtime.
public class CharsetCodersProbe {
    static int effects;
    static class Holder {
        CharsetEncoder encoder;
        CharsetDecoder decoder;
        Holder(CharsetEncoder encoder, CharsetDecoder decoder) {
            this.encoder = encoder;
            this.decoder = decoder;
        }
        CharsetEncoder encoder() { return encoder; }
        CharsetDecoder decoder() { return decoder; }
    }
    static void require(boolean value) {
        if (!value) throw new AssertionError("native coder contract");
    }
    static CharBuffer chars(char[] values) {
        CharBuffer buffer = CharBuffer.allocate(values.length);
        for (int i = 0; i < values.length; i++) buffer.put(values[i]);
        buffer.flip();
        return buffer;
    }
    static CharsetEncoder returnedEncoder() { effects++; return StandardCharsets.UTF_16LE.newEncoder(); }
    static CharsetDecoder returnedDecoder() { effects++; return StandardCharsets.UTF_16LE.newDecoder(); }
    static CharsetEncoder nullableEncoder(boolean present) { return present ? returnedEncoder() : null; }
    static CharsetDecoder nullableDecoder(boolean present) { return present ? returnedDecoder() : null; }
    static boolean same(Object first, Object second) { return first == second; }
    static void verify(CharsetEncoder encoder, CharsetDecoder decoder, Charset charset, int kind) throws Exception {
        Holder holder = new Holder(encoder, decoder);
        require(same(encoder, holder.encoder()) && same(decoder, holder.decoder()));
        require(encoder.charset() == charset && decoder.charset() == charset);
        require(encoder.malformedInputAction() == CodingErrorAction.REPORT);
        require(decoder.unmappableCharacterAction() == CodingErrorAction.REPORT);
        require(encoder.maxBytesPerChar() == (kind == 3 ? 4.0f : kind >= 4 ? 2.0f : kind == 2 ? 3.0f : 1.0f));
        require(decoder.averageCharsPerByte() == (kind >= 3 ? 0.5f : 1.0f));
        byte[] replacement = encoder.replacement();
        byte saved = replacement[0];
        replacement[0] = 0;
        require(encoder.replacement()[0] == saved && encoder.replacement() != replacement);
        String decodedReplacement = decoder.replacement();
        require(decodedReplacement == decoder.replacement());
        require(encoder.onMalformedInput(CodingErrorAction.REPLACE) == encoder);
        require(encoder.onUnmappableCharacter(CodingErrorAction.IGNORE) == encoder);
        require(decoder.onMalformedInput(CodingErrorAction.REPLACE) == decoder);
        require(decoder.replaceWith("!") == decoder && decoder.replacement().equals("!"));
        require(decoder.onUnmappableCharacter(CodingErrorAction.IGNORE) == decoder);
        require(encoder.reset() == encoder && decoder.reset() == decoder);

        CharBuffer input = chars(new char[] {'A'});
        ByteBuffer output = ByteBuffer.allocate(0);
        require(encoder.encode(input, output, true).isOverflow());
        require(input.position() == 0 && output.position() == 0);
        output = ByteBuffer.allocate(16);
        require(encoder.encode(input, output, true).isUnderflow());
        require(input.position() == 1);
        int size = output.position();
        require(size == (kind == 3 ? 4 : kind >= 4 ? 2 : 1));
        require(encoder.flush(output).isUnderflow());
        require(encoder.flush(output).isUnderflow());
        try { encoder.encode(chars(new char[0]), output, false); require(false); }
        catch (IllegalStateException expected) { require(expected.getMessage().equals("Current state = FLUSHED, new state = CODING")); }
        require(encoder.encode(chars(new char[0])).remaining() == 0);
        try { encoder.encode(chars(new char[0]), output, false); require(false); }
        catch (IllegalStateException expected) { require(true); }
        output.flip();
        CharBuffer decoded = decoder.decode(output);
        require(decoded.remaining() == 1 && decoded.get() == 'A');
        require(output.position() == size);

        encoder.reset().onMalformedInput(CodingErrorAction.REPORT);
        CharBuffer bad = chars(new char[] {'\ud800'});
        ByteBuffer bytes = ByteBuffer.allocate(16);
        CoderResult malformed = encoder.encode(bad, bytes, true);
        require(malformed.isMalformed() && malformed.length() == 1 && bad.position() == 0);
        require(bytes.position() == (kind == 3 ? 2 : 0));
        encoder.onMalformedInput(CodingErrorAction.IGNORE);
        require(encoder.encode(bad, bytes, true).isUnderflow() && bad.position() == 1);
        encoder.reset().onMalformedInput(CodingErrorAction.REPLACE);
        bad = chars(new char[] {'\ud800', 'Z'});
        bytes = ByteBuffer.allocate(16);
        require(encoder.encode(bad, bytes, true).isUnderflow() && bad.position() == 2);
        require(bytes.position() == (kind == 3 ? 6 : kind >= 4 ? 4 : 2));

        encoder.reset();
        ByteBuffer readonly = ByteBuffer.allocate(8).asReadOnlyBuffer();
        try { encoder.encode(chars(new char[] {'A'}), readonly, true); require(false); }
        catch (java.nio.charset.CoderMalfunctionError expected) {
            require(expected.getCause() instanceof java.nio.ReadOnlyBufferException);
        }
        require(readonly.position() == 0);
        encoder.reset();
        try { encoder.onMalformedInput(null); require(false); }
        catch (IllegalArgumentException expected) { require(expected.getMessage().equals("Null action")); }
        try { encoder.replaceWith(new byte[0]); require(false); }
        catch (IllegalArgumentException expected) { require(expected.getMessage().equals("Empty replacement")); }
        try { decoder.replaceWith(""); require(false); }
        catch (IllegalArgumentException expected) { require(expected.getMessage().equals("Empty replacement")); }
        require(!decoder.isAutoDetecting());
        try { decoder.isCharsetDetected(); require(false); }
        catch (UnsupportedOperationException expected) { require(expected.getMessage() == null); }
        try { decoder.detectedCharset(); require(false); }
        catch (UnsupportedOperationException expected) { require(expected.getMessage() == null); }
        require(encoder.canEncode('A') && !encoder.canEncode('\ud800'));
        if (kind == 1) require(encoder.isLegalReplacement(null));
        else try { encoder.isLegalReplacement(null); require(false); }
        catch (NullPointerException expected) { require(true); }
    }
    public static int run() throws Exception {
        verify(StandardCharsets.US_ASCII.newEncoder(), StandardCharsets.US_ASCII.newDecoder(), StandardCharsets.US_ASCII, 0);
        verify(StandardCharsets.ISO_8859_1.newEncoder(), StandardCharsets.ISO_8859_1.newDecoder(), StandardCharsets.ISO_8859_1, 1);
        verify(StandardCharsets.UTF_8.newEncoder(), StandardCharsets.UTF_8.newDecoder(), StandardCharsets.UTF_8, 2);
        verify(StandardCharsets.UTF_16.newEncoder(), StandardCharsets.UTF_16.newDecoder(), StandardCharsets.UTF_16, 3);
        verify(StandardCharsets.UTF_16BE.newEncoder(), StandardCharsets.UTF_16BE.newDecoder(), StandardCharsets.UTF_16BE, 4);
        verify(StandardCharsets.UTF_16LE.newEncoder(), StandardCharsets.UTF_16LE.newDecoder(), StandardCharsets.UTF_16LE, 5);
        effects = 0;
        CharsetEncoder encoder = nullableEncoder(true);
        CharsetDecoder decoder = nullableDecoder(true);
        require(effects == 2 && encoder.charset() == StandardCharsets.UTF_16LE && decoder.charset() == StandardCharsets.UTF_16LE);
        require(nullableEncoder(false) == null && nullableDecoder(false) == null);
        require(!same(encoder, returnedEncoder()) && !same(decoder, returnedDecoder()));
        return 0;
    }
    public static void main(String[] args) throws Exception { System.out.println(run()); }
}
