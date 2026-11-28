import java.io.StringWriter;

public class NativeStringSearchProbe {
    static java.lang.String saved;
    static int events;
    static int receivers;
    static int failureReads;
    static IllegalStateException receiverFailure;
    static IllegalStateException argumentFailure;

    static java.lang.String checkedLocal() {
        StringWriter writer = new StringWriter();
        writer.write("prefix-middle-suffix");
        java.lang.String text = writer.toString();
        saved = text;
        if (!text.contains("middle") || !text.startsWith("prefix") || !text.endsWith("suffix"))
            throw new AssertionError("first searches");
        if (!text.contains("-") || !text.startsWith("pre") || !text.endsWith("fix"))
            throw new AssertionError("repeated searches");
        return text;
    }

    static java.lang.String receiver(java.lang.String text) {
        receivers++;
        events = events * 10 + 1;
        if (receiverFailure != null) throw receiverFailure;
        return text;
    }
    static java.lang.String argument(java.lang.String text) {
        events = events * 10 + 2;
        if (argumentFailure != null) throw argumentFailure;
        return text;
    }

    static void throwNullable(IllegalStateException failure) { failureReads++; throw failure; }
    static IllegalStateException readFailure(int mode) throws Exception {
        failureReads++;
        if (mode == 0) return null;
        if (mode == 2) throw new Exception("getter-first");
        return argumentFailure;
    }
    static void throwProduced(int mode) throws Exception { throw readFailure(mode); }

    public static int run() {
        events = 0;
        receivers = 0;
        saved = null;
        receiverFailure = null;
        argumentFailure = null;
        java.lang.String text = checkedLocal();
        if (text != saved || !text.contains("middle") || !text.startsWith("prefix") || !text.endsWith("suffix"))
            return 1;
        if (!receiver(text).contains(argument("middle")) || events != 12 || receivers != 1)
            return 2;
        events = 0;
        if (!receiver(text).startsWith(argument("prefix")) || events != 12 || receivers != 2)
            return 3;
        events = 0;
        if (!receiver(text).endsWith(argument("suffix")) || events != 12 || receivers != 3)
            return 4;

        java.lang.String units = new java.lang.String(new char[] {'a', '\ud800', 'x', '\udc00', 'z'});
        java.lang.String high = new java.lang.String(new char[] {'\ud800'});
        java.lang.String low = new java.lang.String(new char[] {'\udc00'});
        if (!units.contains(high) || !units.contains(low) || !units.startsWith("a") || !units.endsWith("z"))
            return 5;
        if (units.length() != 5 || units.charAt(1) != '\ud800' || units.charAt(3) != '\udc00')
            return 6;

        events = 0;
        try {
            receiver(null).contains(argument("x"));
            return 7;
        } catch (NullPointerException expected) {
            if (events != 12 || receivers != 4) return 8;
        }
        events = 0;
        try {
            receiver(null).startsWith(argument("x"));
            return 9;
        } catch (NullPointerException expected) {
            if (events != 12 || receivers != 5) return 10;
        }
        events = 0;
        try {
            receiver(null).endsWith(argument("x"));
            return 11;
        } catch (NullPointerException expected) {
            if (events != 12 || receivers != 6) return 12;
        }
        events = 0;
        try {
            receiver(text).contains(argument(null));
            return 13;
        } catch (NullPointerException expected) {
            if (events != 12 || receivers != 7) return 14;
        }
        if (text != saved) return 15;

        java.lang.String rebound = "old-tail";
        if (rebound.contains((rebound = "new")) || !rebound.equals("new")) return 16;
        rebound = "old-new-tail";
        if (rebound.startsWith((rebound = "new")) || !rebound.equals("new")) return 17;
        rebound = "old-new-tail";
        if (rebound.endsWith((rebound = "new")) || !rebound.equals("new")) return 18;

        IllegalStateException argumentSentinel = new IllegalStateException("argument-first");
        argumentFailure = argumentSentinel;
        events = 0;
        try {
            receiver(null).contains(argument("x"));
            return 19;
        } catch (IllegalStateException actual) {
            if (actual != argumentSentinel || events != 12 || receivers != 8) return 20;
        }
        argumentFailure = null;
        IllegalStateException receiverSentinel = new IllegalStateException("receiver-first");
        receiverFailure = receiverSentinel;
        events = 0;
        try {
            receiver(text).contains(argument("x"));
            return 21;
        } catch (IllegalStateException actual) {
            if (actual != receiverSentinel || events != 1 || receivers != 9) return 22;
        }
        receiverFailure = null;
        if (text != saved) return 23;
        failureReads = 0;
        try { throwNullable(null); return 24; }
        catch (NullPointerException expected) { if (failureReads != 1) return 35; }
        try { throwNullable(argumentSentinel); return 25; }
        catch (IllegalStateException actual) { if (actual != argumentSentinel || failureReads != 2) return 26; }
        argumentFailure = argumentSentinel;
        failureReads = 0;
        try { throwProduced(1); return 27; }
        catch (IllegalStateException actual) { if (actual != argumentSentinel || failureReads != 1) return 28; }
        catch (Exception wrong) { return 29; }
        try { throwProduced(0); return 30; }
        catch (NullPointerException expected) { if (failureReads != 2) return 31; }
        catch (Exception wrong) { return 32; }
        try { throwProduced(2); return 33; }
        catch (Exception expected) {
            if (!"getter-first".equals(expected.getMessage()) || failureReads != 3) return 34;
        }
        return 0;
    }

    public static void main(String[] args) {
        int result = run();
        if (result != 0) throw new AssertionError(result);
        System.out.println(0);
    }
}
