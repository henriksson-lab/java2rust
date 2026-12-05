import java.nio.charset.Charset;

class UnsupportedCharsetException extends IllegalStateException {
    UnsupportedCharsetException() { super("source-unsupported"); }
}
class IllegalCharsetNameException extends IllegalStateException {
    IllegalCharsetNameException() { super("source-illegal"); }
}

public class NativeCharsetExceptionProbe {
    static Throwable unknown() {
        try { Charset.forName("not-a-real-charset"); }
        catch (RuntimeException expected) { return expected; }
        return null;
    }
    static Throwable illegal() {
        try { Charset.forName("bad name"); }
        catch (IllegalArgumentException expected) { return expected; }
        return null;
    }
    static int check(Throwable value, String name, String message) {
        if (value == null) return 1;
        if (!value.getClass().getName().equals(name)) return 2;
        if (!value.getMessage().equals(message)) return 3;
        if (!value.toString().equals(name + ": " + message)) return 4;
        if (value.getCause() != null) return 5;
        if (!(value instanceof IllegalArgumentException)
            || !(value instanceof RuntimeException) || !(value instanceof Exception)) return 6;
        if (value instanceof IllegalStateException
            || value instanceof UnsupportedCharsetException
            || value instanceof IllegalCharsetNameException) return 7;
        return 0;
    }
    public static int run() {
        Throwable unsupported = unknown();
        if (check(unsupported, "java.nio.charset.UnsupportedCharsetException", "not-a-real-charset") != 0) return 10;
        if (!(unsupported instanceof java.nio.charset.UnsupportedCharsetException)) return 11;
        Throwable invalid = illegal();
        if (check(invalid, "java.nio.charset.IllegalCharsetNameException", "bad name") != 0) return 12;
        if (!(invalid instanceof java.nio.charset.IllegalCharsetNameException)) return 13;
        try { Charset.forName("not-a-real-charset"); return 14; }
        catch (UnsupportedCharsetException wrong) { return 15; }
        catch (java.nio.charset.UnsupportedCharsetException expected) { }
        try { Charset.forName("bad name"); return 16; }
        catch (IllegalCharsetNameException wrong) { return 17; }
        catch (java.nio.charset.IllegalCharsetNameException expected) { }
        try { Charset.forName("not-a-real-charset"); return 18; }
        catch (Exception expected) { }
        try { Charset.forName("bad name"); return 19; }
        catch (Throwable expected) { }
        Throwable ownUnsupported = new UnsupportedCharsetException();
        Throwable ownInvalid = new IllegalCharsetNameException();
        if (!ownUnsupported.getClass().getName().equals("UnsupportedCharsetException")) return 20;
        if (!ownInvalid.getClass().getName().equals("IllegalCharsetNameException")) return 21;
        if (!(ownUnsupported instanceof IllegalStateException)
            || !(ownInvalid instanceof IllegalStateException)) return 22;
        if (ownUnsupported instanceof IllegalArgumentException
            || ownInvalid instanceof IllegalArgumentException) return 23;
        if (ownUnsupported instanceof java.nio.charset.UnsupportedCharsetException
            || ownInvalid instanceof java.nio.charset.IllegalCharsetNameException) return 24;
        try { throw new UnsupportedCharsetException(); }
        catch (java.nio.charset.UnsupportedCharsetException wrong) { return 25; }
        catch (UnsupportedCharsetException expected) {
            if (!expected.getMessage().equals("source-unsupported")) return 26;
        }
        try { throw new IllegalCharsetNameException(); }
        catch (java.nio.charset.IllegalCharsetNameException wrong) { return 27; }
        catch (IllegalCharsetNameException expected) {
            if (!expected.getMessage().equals("source-illegal")) return 28;
        }
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
