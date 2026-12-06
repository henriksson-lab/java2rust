// Diagnostic SOURCE inputs for the unchanged Hex production closure.
// These tiny test coders are not replacements for any Codec algorithm.
import java.nio.ByteBuffer;
import java.nio.CharBuffer;
import java.nio.charset.*;
import org.apache.commons.codec.binary.Hex;

public class CodecHexSuccessfulCharsetOracle {
    static void check(boolean value) {
        if (!value) throw new Error("successful charset probe assertion");
    }

    static class Delegating extends Charset {
        int encoders, decoders;
        Delegating() { super("x-delegating-fixture", null); }
        public boolean contains(Charset other) { return other == this; }
        public CharsetEncoder newEncoder() {
            encoders++;
            return StandardCharsets.UTF_16LE.newEncoder();
        }
        public CharsetDecoder newDecoder() {
            decoders++;
            return StandardCharsets.UTF_16LE.newDecoder();
        }
    }

    static class LoopCharset extends Charset {
        int encoders, decoders, encodeLoops, decodeLoops;
        boolean nullEncoder, nullDecoder;
        CharBuffer lastChars;
        ByteBuffer lastBytes;
        LoopCharset() { super("x-loop-fixture", null); }
        public boolean contains(Charset other) { return other == this; }
        public CharsetEncoder newEncoder() {
            encoders++;
            return nullEncoder ? null : new LoopEncoder(this);
        }
        public CharsetDecoder newDecoder() {
            decoders++;
            return nullDecoder ? null : new LoopDecoder(this);
        }
    }

    static class LoopEncoder extends CharsetEncoder {
        final LoopCharset owner;
        LoopEncoder(LoopCharset owner) { super(owner, 1, 1); this.owner = owner; }
        // Avoid the default legality check's extra decoder factory invocation.
        // This is an explicit test override, not an assumed JDK constructor rule.
        public boolean isLegalReplacement(byte[] replacement) { return true; }
        protected CoderResult encodeLoop(CharBuffer input, ByteBuffer output) {
            owner.encodeLoops++;
            owner.lastChars = input;
            while (input.hasRemaining()) {
                char value = input.get(input.position());
                if (value > 255) return CoderResult.unmappableForLength(1);
                if (!output.hasRemaining()) return CoderResult.OVERFLOW;
                output.put((byte) value);
                input.position(input.position() + 1);
            }
            return CoderResult.UNDERFLOW;
        }
    }

    static class LoopDecoder extends CharsetDecoder {
        final LoopCharset owner;
        LoopDecoder(LoopCharset owner) { super(owner, 1, 1); this.owner = owner; }
        protected CoderResult decodeLoop(ByteBuffer input, CharBuffer output) {
            owner.decodeLoops++;
            owner.lastBytes = input;
            while (input.hasRemaining()) {
                if (!output.hasRemaining()) return CoderResult.OVERFLOW;
                output.put((char) (input.get() & 255));
            }
            return CoderResult.UNDERFLOW;
        }
    }

    public static void main(String[] args) throws Exception {
        Delegating delegate = new Delegating();
        CharsetEncoder encoder = delegate.newEncoder();
        CharsetDecoder decoder = delegate.newDecoder();
        check(encoder.charset() == StandardCharsets.UTF_16LE && encoder.charset() != delegate);
        check(decoder.charset() == StandardCharsets.UTF_16LE && decoder.charset() != delegate);
        Hex delegated = new Hex(delegate);
        check(delegated.getCharset() == delegate);
        byte[] encoded = delegated.encode(new byte[]{1, 2});
        check(encoded.length == 8 && encoded[0] == 48 && encoded[1] == 0
                && encoded[6] == 50 && encoded[7] == 0);
        check(delegated.decode(new byte[]{48, 0, 48, 0})[0] == 0);
        check(delegate.encoders == 2 && delegate.decoders == 2);
        System.out.println("delegate=true");

        LoopCharset source = new LoopCharset();
        CharsetEncoder sourceEncoder = source.newEncoder();
        CharsetDecoder sourceDecoder = source.newDecoder();
        check(sourceEncoder.charset() == source && sourceDecoder.charset() == source);
        Hex loop = new Hex(source);
        byte[] loopEncoded = loop.encode(new byte[]{18});
        check(loopEncoded.length == 2 && loopEncoded[0] == 49 && loopEncoded[1] == 50);
        byte[] original = new byte[]{48, 48};
        check(loop.decode(original)[0] == 0);
        check(source.encoders == 2 && source.decoders == 2);
        check(source.encodeLoops > 0 && source.decodeLoops > 0);
        check(source.lastChars.remaining() == 0 && source.lastBytes.remaining() == 0);
        check(source.lastBytes.array() == original);
        original[0] = 102;
        check(source.lastBytes.get(0) == 102);
        char[] nonAscii = (char[]) loop.encode((Object) "\u00e9");
        check(nonAscii.length == 2 && nonAscii[0] == 'e' && nonAscii[1] == '9');
        System.out.println("source-coder-and-retained-array=true");

        LoopCharset nulls = new LoopCharset();
        nulls.nullEncoder = true;
        nulls.nullDecoder = true;
        Hex nullHex = new Hex(nulls);
        check(nullHex.decode(new byte[0]).length == 0 && nulls.decoders == 0);
        try { nullHex.encode(new byte[0]); throw new Error("missing encoder NPE"); }
        catch (NullPointerException expected) { check(nulls.encoders == 1); }
        try { nullHex.decode(new byte[]{48, 48}); throw new Error("missing decoder NPE"); }
        catch (NullPointerException expected) { check(nulls.decoders == 1); }
        check(nulls.encodeLoops == 0 && nulls.decodeLoops == 0);
        System.out.println("null-factory-order=true");
    }
}
