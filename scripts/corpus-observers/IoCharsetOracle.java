package acceptance;

import java.nio.ByteBuffer;
import java.nio.CharBuffer;
import java.nio.charset.CharacterCodingException;
import java.nio.charset.Charset;
import java.nio.charset.CharsetDecoder;
import java.nio.charset.CharsetEncoder;
import java.nio.charset.CodingErrorAction;
import java.nio.charset.StandardCharsets;
import java.util.function.Supplier;

import org.apache.commons.io.charset.CharsetDecoders;
import org.apache.commons.io.charset.CharsetEncoders;

public class IoCharsetOracle {
    private static void decoder() throws CharacterCodingException {
        CharsetDecoder retained = StandardCharsets.US_ASCII.newDecoder();
        retained.onMalformedInput(CodingErrorAction.REPLACE).replaceWith("!");
        CharsetDecoder selected = CharsetDecoders.toCharsetDecoder(retained);
        System.out.println("decoder-retained|" + (selected == retained) + "|"
                + selected.decode(ByteBuffer.wrap(new byte[] {(byte) 0xff})));
        CharsetDecoder first = CharsetDecoders.toCharsetDecoder(null);
        CharsetDecoder second = CharsetDecoders.toCharsetDecoder(null);
        first.onMalformedInput(CodingErrorAction.IGNORE);
        System.out.println("decoder-default|" + (first == second) + "|" + first.charset().name()
                + "|" + second.malformedInputAction() + "|"
                + (int) second.decode(ByteBuffer.wrap(new byte[] {(byte) 0xc3, (byte) 0xa9})).get());
    }

    private static void encoder() throws CharacterCodingException {
        CharsetEncoder retained = StandardCharsets.US_ASCII.newEncoder();
        retained.onUnmappableCharacter(CodingErrorAction.REPLACE).replaceWith(new byte[] {33});
        CharsetEncoder selected = CharsetEncoders.toCharsetEncoder(retained);
        System.out.println("encoder-retained|" + (selected == retained) + "|"
                + selected.encode(CharBuffer.wrap(new char[] {'\u00e9'})).get());
        CharsetEncoder first = CharsetEncoders.toCharsetEncoder(null);
        CharsetEncoder second = CharsetEncoders.toCharsetEncoder(null);
        first.onUnmappableCharacter(CodingErrorAction.IGNORE);
        ByteBuffer encoded = second.encode(CharBuffer.wrap(new char[] {'\u00e9'}));
        System.out.println("encoder-default|" + (first == second) + "|" + second.charset().name()
                + "|" + second.unmappableCharacterAction() + "|" + (encoded.get() & 255)
                + "|" + (encoded.get() & 255));
    }

    private static void supplier() {
        CharsetEncoder retained = StandardCharsets.US_ASCII.newEncoder();
        CharsetEncoder alternative = StandardCharsets.UTF_16LE.newEncoder();
        int[] calls = {0};
        Supplier<CharsetEncoder> counted = () -> {
            calls[0]++;
            return alternative;
        };
        CharsetEncoder retainedWithSupplier = CharsetEncoders.toCharsetEncoder(retained, counted);
        CharsetEncoder retainedWithNull = CharsetEncoders.toCharsetEncoder(retained, null);
        System.out.println("supplier-lazy|" + (retainedWithSupplier == retained) + "|"
                + (retainedWithNull == retained) + "|" + calls[0]);
        CharsetEncoder supplied = CharsetEncoders.toCharsetEncoder(null, counted);
        System.out.println("supplier-selected|" + (supplied == alternative) + "|" + calls[0]
                + "|" + (CharsetEncoders.toCharsetEncoder(null, () -> null) == null));
        try {
            CharsetEncoders.toCharsetEncoder(null, null);
            System.out.println("supplier-null|returned");
        } catch (NullPointerException ex) {
            System.out.println("supplier-null|threw");
        }
        IllegalStateException failure = new IllegalStateException("supplier failure");
        try {
            CharsetEncoders.toCharsetEncoder(null, () -> { throw failure; });
            System.out.println("supplier-thrown|returned");
        } catch (IllegalStateException ex) {
            System.out.println("supplier-thrown|" + (ex == failure));
        }
    }

    public static void main(String[] args) throws Exception {
        System.out.println("default-charset|" + Charset.defaultCharset().name());
        decoder();
        encoder();
        supplier();
    }
}
