import java.nio.charset.Charset;
import java.nio.charset.CharsetDecoder;
import java.nio.charset.CharsetEncoder;
import java.nio.charset.IllegalCharsetNameException;

public class NativeCharsetBaseConstructionProbe {
    static int trace;

    static int mark(int digit) {
        trace = trace * 10 + digit;
        return digit;
    }

    static String argument(String value) {
        trace = trace * 10 + 9;
        return value;
    }

    static class Probe extends Charset {
        int first = mark(1);
        { trace = trace * 10 + 2; }
        int second = mark(3);

        Probe(String name) {
            super(name, null);
            trace = trace * 10 + 4;
        }

        // Test-only concrete subclass requirements. This construction probe
        // never invokes these factories and claims no native coder support.
        public boolean contains(Charset other) {
            throw new IllegalStateException("unexpected contains");
        }
        public CharsetEncoder newEncoder() {
            throw new IllegalStateException("unexpected encoder");
        }
        public CharsetDecoder newDecoder() {
            throw new IllegalStateException("unexpected decoder");
        }
    }

    public static int run() {
        // Constructor validation is outside the SOURCE initializer phase.
        // Failure must not poison successful class initialization either.
        trace = 0;
        try { new Probe(""); return 1; }
        catch (IllegalCharsetNameException expected) { }
        if (trace != 0) return 2;

        trace = 0;
        try { new Probe((String) null); return 3; }
        catch (NullPointerException expected) { }
        if (trace != 0) return 4;

        trace = 0;
        try { new Probe(argument("bad/name")); return 5; }
        catch (IllegalCharsetNameException expected) { }
        if (trace != 9) return 6;

        trace = 0;
        try { new Probe(argument(null)); return 7; }
        catch (NullPointerException expected) { }
        if (trace != 9) return 8;

        trace = 0;
        Probe value = new Probe("x-probe");
        if (trace != 1234 || value.first != 1 || value.second != 3) return 9;

        trace = 0;
        Probe again = new Probe(argument("x-again"));
        if (trace != 91234 || again.first != 1 || again.second != 3) return 10;
        return 0;
    }

    public static void main(String[] args) {
        int observed = run();
        if (observed != 0) throw new IllegalStateException("construction contract " + observed);
        System.out.println(0);
    }
}
