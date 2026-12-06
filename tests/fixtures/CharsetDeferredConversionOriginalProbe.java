import java.nio.charset.Charset;
import java.nio.charset.CharsetDecoder;
import java.nio.charset.CharsetEncoder;
import java.nio.charset.StandardCharsets;

// Original-JDK consumer ordering oracle only. The native protocol test does
// not translate this subclass or claim SOURCE Charset factory support.
public class CharsetDeferredConversionOriginalProbe {
    static final Error SIGNAL = new Error("factory sentinel");
    static int arguments;

    static class Scripted extends Charset {
        int encoders;
        int decoders;
        final boolean fail;
        byte[] mutateOnDecoder;

        Scripted(boolean fail) {
            super("UTF-8", null);
            this.fail = fail;
        }

        public boolean contains(Charset value) {
            throw new IllegalStateException("unused contains");
        }

        public CharsetEncoder newEncoder() {
            encoders++;
            if (fail) throw SIGNAL;
            return StandardCharsets.UTF_8.newEncoder();
        }

        public CharsetDecoder newDecoder() {
            decoders++;
            if (mutateOnDecoder != null) mutateOnDecoder[0] = 90;
            if (fail) throw SIGNAL;
            return StandardCharsets.UTF_8.newDecoder();
        }
    }

    static Charset laterArgument(Scripted charset, byte[] bytes) {
        arguments++;
        bytes[0] = 66;
        return charset;
    }

    static void same(Error observed) {
        if (observed != SIGNAL) throw observed;
    }

    public static int run() {
        Scripted throwing = new Scripted(true);
        try { "".getBytes(throwing); return 1; }
        catch (Error error) { same(error); }
        try { "x".getBytes(throwing); return 2; }
        catch (Error error) { same(error); }
        if (throwing.encoders != 2) return 3;

        if (!new String(new byte[0], throwing).isEmpty()) return 4;
        if (!new String(new byte[]{1, 2}, 1, 0, throwing).isEmpty()) return 5;
        if (throwing.decoders != 0) return 6;
        try { new String(new byte[]{65}, -1, 1, throwing); return 7; }
        catch (StringIndexOutOfBoundsException expected) { }
        try { new String(new byte[]{65}, 0, 2, throwing); return 8; }
        catch (StringIndexOutOfBoundsException expected) { }
        try { new String((byte[]) null, throwing); return 9; }
        catch (NullPointerException expected) { }
        try { new String((byte[]) null, 0, 0, throwing); return 10; }
        catch (NullPointerException expected) { }
        if (throwing.decoders != 0) return 11;

        try { new String(new byte[]{65}, throwing); return 12; }
        catch (Error error) { same(error); }
        try { new String(new byte[]{0, 65, 66}, 1, 2, throwing); return 13; }
        catch (Error error) { same(error); }
        if (throwing.decoders != 2) return 14;

        // Whole-array forwarding reads bytes.length before the delegated
        // constructor validates charset; the range overload validates charset
        // first. Neither path invokes a decoder factory here.
        try { new String((byte[]) null, (Charset) null); return 15; }
        catch (NullPointerException expected) {
            if (expected.getMessage() == null) return 16;
        }
        try { new String((byte[]) null, 0, 0, (Charset) null); return 17; }
        catch (NullPointerException expected) {
            if (expected.getMessage() != null) return 18;
        }
        try { new String(new byte[0], -1, 0, (Charset) null); return 19; }
        catch (NullPointerException expected) { }

        Scripted successful = new Scripted(false);
        byte[] bytes = {65};
        arguments = 0;
        String decoded = new String(bytes, laterArgument(successful, bytes));
        if (!decoded.equals("B") || arguments != 1 || successful.decoders != 1) return 20;
        byte[] first = "".getBytes(successful);
        byte[] second = "".getBytes(successful);
        if (first == second || first.length != 0 || second.length != 0) return 21;
        if (successful.encoders != 2) return 22;

        byte[] aliased = {65};
        successful.mutateOnDecoder = aliased;
        arguments = 0;
        String mutated = new String(aliased, laterArgument(successful, aliased));
        if (!mutated.equals("Z") || arguments != 1 || successful.decoders != 2) return 23;
        if (aliased[0] != 90) return 24;
        aliased[0] = 65;
        if (!new String(aliased, 0, 0, successful).isEmpty()) return 25;
        if (aliased[0] != 65 || successful.decoders != 2) return 26;
        return 0;
    }

    public static void main(String[] args) {
        int observed = run();
        if (observed != 0) throw new IllegalStateException("deferred conversion " + observed);
        System.out.println(0);
    }
}
