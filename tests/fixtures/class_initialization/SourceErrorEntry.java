class InitializationSourceError extends java.lang.Error {
    static int overrides;
    InitializationSourceError() { super("raw-detail"); }
    public String getMessage() { overrides++; return "virtual-message"; }
    public String toString() { overrides++; return "virtual-string"; }
}
class InitializationErrorStore {
    static final InitializationSourceError FAILURE = new InitializationSourceError();
}
class InitializationBadSource {
    static int value = fail();
    static int fail() { throw InitializationErrorStore.FAILURE; }
}
public class SourceErrorEntry {
    public static int run() {
        InitializationSourceError expected = InitializationErrorStore.FAILURE;
        try { int ignored = InitializationBadSource.value; return 1; }
        catch (InitializationSourceError first) { if (first != expected) return 2; }
        Throwable diagnostic;
        try { int ignored = InitializationBadSource.value; return 3; }
        catch (java.lang.NoClassDefFoundError later) {
            diagnostic = later.getCause();
            if (!(diagnostic instanceof java.lang.ExceptionInInitializerError)) return 4;
            if (diagnostic.getCause() != null) return 5;
            if (diagnostic == expected) return 9;
            if (!"Exception InitializationSourceError: raw-detail [in thread \"main\"]".equals(diagnostic.getMessage())) return 10;
        }
        try { int ignored = InitializationBadSource.value; return 6; }
        catch (java.lang.NoClassDefFoundError later) {
            if (later.getCause() != diagnostic) return 7;
        }
        return InitializationSourceError.overrides == 0 ? 0 : 8;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
