public class SharedThrowableExpressionProbe {
    static class Failure extends Exception {
        Failure(String message) { super(message); }
        Failure(Throwable cause) { super(cause); }
    }
    static class Child extends Failure {
        Child(String message) { super(message); }
    }
    static class MutableFailure extends Failure {
        int edits;
        MutableFailure(String message) { super(message); }
        void change() { edits++; }
        int edits() { return edits; }
    }
    static class LocalFailure extends Exception {
        int edits;
        LocalFailure(String message) { super(message); }
        void change() { edits++; }
    }
    static class LocalReadOnly extends Exception {
        LocalReadOnly(String message) { super(message); }
    }
    static final Child SHARED = new Child("child");
    static final Failure BASE = new Failure("parent");
    static final MutableFailure MUTABLE = new MutableFailure("mutable");
    final Throwable nativeField = new IllegalArgumentException("member");
    static int selections;
    static boolean next(boolean value) { selections++; return value; }
    static boolean isFailure(Object value) { return value instanceof Failure; }
    static Failure selected(boolean child) { return child ? SHARED : BASE; }
    static Failure caused() { return new Failure(new IllegalArgumentException("inner")); }
    static Failure absent() { return null; }
    static Throwable nativeFailure() { return new IllegalArgumentException("native"); }
    static Throwable absentNative() { return null; }
    static void call(boolean child) throws Failure { throw selected(child); }
    static void field() throws Failure { throw SHARED; }
    static void conditional(boolean child) throws Failure { throw next(child) ? SHARED : new Failure("other"); }
    static void cause() throws Failure { throw caused(); }
    static void missing() throws Failure { throw absent(); }
    static void nativeCall() throws Throwable { throw nativeFailure(); }
    static void nativeMissing() throws Throwable { throw absentNative(); }
    static void literalMissing() { throw null; }
    static void constructor() throws Failure { throw new Child("direct"); }
    static void changed() throws Failure { MUTABLE.change(); throw MUTABLE; }
    void member() throws Throwable { throw nativeField; }
    static void localChanged() throws LocalFailure {
        LocalFailure first = new LocalFailure("local");
        LocalFailure alias = first;
        alias.change();
        if (first.edits != 1) throw new AssertionError("local alias");
        throw first;
    }
    static void localReadOnly() throws LocalReadOnly {
        LocalReadOnly first = new LocalReadOnly("readonly");
        LocalReadOnly alias = first;
        if (first != alias) throw new AssertionError("readonly alias");
        throw alias;
    }
    public static int run() throws Throwable {
        if (!isFailure(SHARED)) return 16;
        try { call(true); return 1; }
        catch (Failure error) {
            if (!error.getClass().getName().equals("SharedThrowableExpressionProbe$Child")) return 2;
            if (!error.getMessage().equals("child")) return 3;
        }
        try { call(false); return 4; }
        catch (Failure error) { if (!error.getMessage().equals("parent")) return 5; }
        try { field(); return 6; }
        catch (Child error) { if (!error.getMessage().equals("child")) return 7; }
        try { conditional(false); return 8; }
        catch (Failure error) { if (!error.getMessage().equals("other")) return 9; }
        if (selections != 1) return 17;
        try { conditional(true); return 18; }
        catch (Child error) { if (!error.getMessage().equals("child")) return 19; }
        if (selections != 2) return 20;
        try { cause(); return 10; }
        catch (Failure error) {
            if (!error.getMessage().equals("java.lang.IllegalArgumentException: inner")) return 11;
            if (!error.getCause().getMessage().equals("inner")) return 12;
        }
        try { missing(); return 13; }
        catch (NullPointerException expected) { }
        try { nativeCall(); return 14; }
        catch (IllegalArgumentException error) { if (!error.getMessage().equals("native")) return 15; }
        try { nativeMissing(); return 21; }
        catch (NullPointerException expected) { }
        try { literalMissing(); return 22; }
        catch (NullPointerException expected) { }
        try { constructor(); return 23; }
        catch (Child error) { if (!error.getMessage().equals("direct")) return 24; }
        try { new SharedThrowableExpressionProbe().member(); return 25; }
        catch (IllegalArgumentException error) { if (!error.getMessage().equals("member")) return 26; }
        try { changed(); return 27; }
        catch (MutableFailure error) { if (!error.getMessage().equals("mutable")) return 28; }
        if (MUTABLE.edits() != 1) return 29;
        try { localChanged(); return 30; }
        catch (LocalFailure error) { if (!error.getMessage().equals("local")) return 31; }
        try { localReadOnly(); return 32; }
        catch (LocalReadOnly error) { if (!error.getMessage().equals("readonly")) return 33; }
        return 0;
    }
    public static void main(String[] args) throws Throwable { System.out.println(run()); }
}
