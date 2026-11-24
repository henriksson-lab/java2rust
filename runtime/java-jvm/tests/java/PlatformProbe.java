// Independent runtime mechanics fixture; no compiler SOURCE execution grant.
public class PlatformProbe {
    static String events = "";
    static String lastArgument;
    public static final AssertionError FAILURE = new AssertionError("direct constructor identity");
    public static int mutable;
    public Throwable original = new IllegalStateException("same actual Throwable");
    public PlatformProbe() {}
    static int mark(String event) { events += event; return 1; }
    public static void reset() { events = ""; }
    public static String trace() { return events; }
    public static Throwable failure() { return FAILURE; }
    public static int overload(int value) { return 100 + value; }
    public static int overload(char value) { return 200 + value; }
    public static Object identity(Object value) { return value; }
    public static int mutable() { return mutable; }
    public static String argument() { mark("A"); return lastArgument = new String(new char[] {'A', '\ud800', 'B'}); }
    public static class Base {
        public Base() {}
        public int answer() { return 11; }
        public Object covariant() { return "base"; }
    }
    public static class Child extends Base {
        public Child() {}
        @Override public int answer() { return 22; }
        @Override public String covariant() { return "child"; }
        public char unit(char value) { return value; }
        public boolean flag(boolean value) { return !value; }
        public void fail(Throwable error) throws Throwable { throw error; }
    }
    public interface Unready {
        int READY = mark("I");
        int operation();
    }
    public static class Implementor implements Unready {
        public Implementor() {}
        public int operation() { mark("B"); return 7; }
    }
    public static int ordinaryInterface(Object receiver) { return ((Unready) receiver).operation(); }
    public static class StaticFail {
        static { if (mark("E") != 0) throw FAILURE; }
        public static int value;
    }
    public static class StaticOnly {
        static { mark("M"); }
        public static final char[] ADDITIONAL = {'?', '@'};
        public static boolean matches(char unit) { for (char value : ADDITIONAL) if (value == unit) return true; return false; }
        public static void mutate() { ADDITIONAL[1] = '-'; }
    }
    public static class Parent {
        public final int parent;
        public Parent() { mark("S"); parent = 3; observe(); }
        void observe() { mark("P"); }
    }
    public static class Birth extends Parent {
        static { mark("I"); }
        public final String name;
        public int phase = mark("F");
        public Birth(String name, boolean fail) {
            super(); mark("C"); this.name = name;
            if (fail) throw FAILURE;
            phase = 7; mark("Z");
        }
        @Override void observe() { mark(name == null && phase == 0 ? "V0" : "VX"); }
    }
    public static void verifyBirth(Object object) throws Exception {
        Birth value = (Birth) object;
        if (value.parent != 3 || value.phase != 7 || value.name != lastArgument
            || value.name.charAt(1) != '\ud800') throw new AssertionError("birth fields");
        final Throwable[] failure = {null};
        Thread observer = new Thread(() -> {
            if (value.parent != 3 || value.phase != 7 || value.name != lastArgument)
                failure[0] = new AssertionError("published birth fields");
        });
        observer.start(); observer.join();
        if (failure[0] != null) throw new AssertionError(failure[0]);
    }
    public static void main(String[] args) {
        StringBuilder result = new StringBuilder();
        for (char value : new char[] {'A', '-', '?', '\u0301', '\ud800', 0})
            result.append(Character.isJavaIdentifierPart(value) ? '1' : '0');
        System.out.println(result);
    }
}
