public class NativeThrowableSuperTextProbe {
    static int calls;
    static final String TEXT = "virtual\uD800\u0000\uDC00";
    static Error sentinel = new Error("sentinel");
    static class Fault extends Exception {
        int mode;
        Fault(int mode) { super("stored"); this.mode = mode; }
        @Override public String getMessage() {
            calls++;
            getCause();
            if (mode == 0) return TEXT;
            if (mode == 1) return null;
            throw sentinel;
        }
        @Override public String toString() { return super.toString(); }
        String baseLocalized() { return super.getLocalizedMessage(); }
        String baseMessage() { return super.getMessage(); }
    }
    static class Child extends Fault { Child(int mode) { super(mode); } }
    public static int run() {
        calls = 0;
        Fault fault = new Fault(0);
        if (!fault.toString().endsWith(": " + TEXT) || calls != 1) return 1;
        if (fault.baseLocalized() != TEXT || calls != 2) return 2;
        if (!"stored".equals(fault.baseMessage()) || calls != 2) return 3;
        Child child = new Child(0);
        if (!child.toString().endsWith(": " + TEXT) || calls != 3) return 4;
        if (child.baseLocalized() != TEXT || calls != 4) return 5;
        if (!"stored".equals(child.baseMessage()) || calls != 4) return 6;
        Fault nullText = new Fault(1);
        if (!nullText.toString().endsWith("Fault") || calls != 5) return 7;
        if (nullText.baseLocalized() != null || calls != 6) return 8;
        try { new Fault(2).toString(); return 9; }
        catch (Error actual) { if (actual != sentinel || calls != 7) return 10; }
        try { new Fault(2).baseLocalized(); return 11; }
        catch (Error actual) { if (actual != sentinel || calls != 8) return 12; }
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
