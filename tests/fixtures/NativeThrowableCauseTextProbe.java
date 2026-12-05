public class NativeThrowableCauseTextProbe {
    static int calls;
    static final String TEXT = "render\uD800\u0000\uDC00";
    static RuntimeException sentinel = new RuntimeException("sentinel");

    static class Cause extends Exception {
        int mode;
        Cause(int mode) { super("stored message must not replace virtual text"); this.mode = mode; }
        @Override public String toString() {
            calls++;
            if (mode == 0) return TEXT;
            if (mode == 1) return null;
            throw sentinel;
        }
    }
    static class Wrapper extends Exception {
        Wrapper(Throwable cause) { super(cause); }
        Wrapper(String message) { super(message); }
        Wrapper(String message, Throwable cause) { super(message, cause); }
        Wrapper(int ignored, Throwable cause) { this(cause); }
    }
    static class Leaf extends Wrapper {
        Leaf(Throwable cause) { super(cause); }
    }
    static class FieldOwner {
        Wrapper value = new Wrapper(new Cause(0));
        Exception direct = new Exception(new Cause(0));
    }
    static class StaticOwner {
        static Exception value = new Exception(new Cause(0));
        static Exception block;
        static { block = new Exception(new Cause(0)); }
    }

    public static int run() {
        calls = 0;
        Cause cause = new Cause(0);
        if (calls != 0) return 1;
        Wrapper wrapper = new Wrapper(cause);
        if (wrapper.getMessage() != TEXT || wrapper.getCause() != cause || calls != 1) return 2;
        Exception direct = new Exception(cause);
        if (direct.getMessage() != TEXT || direct.getCause() != cause || calls != 2) return 3;
        Wrapper chain = new Wrapper(7, cause);
        if (chain.getMessage() != TEXT || chain.getCause() != cause || calls != 3) return 4;
        Leaf leaf = new Leaf(cause);
        if (leaf.getMessage() != TEXT || leaf.getCause() != cause || calls != 4) return 5;
        Wrapper explicit = new Wrapper("explicit", cause);
        if (!"explicit".equals(explicit.getMessage()) || explicit.getCause() != cause || calls != 4) return 6;
        Wrapper nullText = new Wrapper(new Cause(1));
        if (nullText.getMessage() != null || nullText.getCause() == null || calls != 5) return 7;
        Wrapper nullCause = new Wrapper((Throwable)null);
        if (nullCause.getMessage() != null || nullCause.getCause() != null || calls != 5) return 8;
        try { nullCause.initCause(cause); return 9; }
        catch (IllegalStateException expected) { }
        Wrapper nullMessage = new Wrapper((String)null);
        if (nullMessage.getMessage() != null || nullMessage.getCause() != null) return 10;
        nullMessage.initCause(cause);
        if (nullMessage.getCause() != cause || calls != 6) return 11;
        try { new Wrapper(new Cause(2)); return 12; }
        catch (RuntimeException actual) { if (actual != sentinel || calls != 7) return 13; }
        try { new Exception(new Cause(2)); return 14; }
        catch (RuntimeException actual) { if (actual != sentinel || calls != 8) return 15; }
        FieldOwner fields = new FieldOwner();
        if (fields.value.getMessage() != TEXT || fields.direct.getMessage() != TEXT || calls != 10) return 16;
        if (StaticOwner.value.getMessage() != TEXT || StaticOwner.block.getMessage() != TEXT || calls != 12) return 17;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
