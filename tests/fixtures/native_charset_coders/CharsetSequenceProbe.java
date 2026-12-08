import java.nio.ByteBuffer;
import java.nio.CharBuffer;
import java.nio.charset.CharsetEncoder;
import java.nio.charset.StandardCharsets;

public class CharsetSequenceProbe {
    static void check(boolean value) {
        if (!value) throw new Error("charset sequence contract");
    }

    static boolean accepts(CharsetEncoder encoder, CharSequence value) {
        return encoder.canEncode(value);
    }

    public static int run() throws Exception {
        CharsetEncoder utf8 = StandardCharsets.UTF_8.newEncoder();
        CharsetEncoder ascii = StandardCharsets.US_ASCII.newEncoder();
        CharSequence text = "A";
        check(accepts(utf8, text) && accepts(ascii, text));
        check(accepts(utf8, "\u00e9") && !accepts(ascii, "\u00e9"));
        check(!accepts(utf8, "\ud800"));

        CharBuffer input = CharBuffer.allocate(3);
        input.put('x').put('A').put('y').flip();
        input.position(1);
        input.limit(2);
        CharSequence buffer = input;
        check(accepts(utf8, buffer) && accepts(ascii, buffer));
        check(input.position() == 1 && input.limit() == 2);

        try {
            accepts(utf8, null);
            throw new Error("missing sequence null failure");
        } catch (NullPointerException expected) { }
        try {
            utf8.canEncode((CharSequence) null);
            throw new Error("missing cast null failure");
        } catch (NullPointerException expected) { }
        check(accepts(utf8, text));

        utf8.encode(input, ByteBuffer.allocate(8), false);
        try {
            accepts(utf8, text);
            throw new Error("missing active coder state failure");
        } catch (IllegalStateException expected) { }
        // CharSequence conversion still precedes the private state check.
        try {
            accepts(utf8, null);
            throw new Error("missing active null sequence failure");
        } catch (NullPointerException expected) { }
        try {
            accepts(utf8, text);
            throw new Error("null failure changed active coder state");
        } catch (IllegalStateException expected) { }
        utf8.reset();
        check(accepts(utf8, text));
        return 0;
    }

    public static void main(String[] args) throws Exception {
        System.out.println(run());
    }
}
