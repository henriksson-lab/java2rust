public final class NativeThrowableIdentityProbe {
    static Throwable left;
    static Throwable saved;
    static int calls;
    static Throwable replace() { calls++; left = new Exception("other"); return saved; }
    public static int run() throws Exception {
        Exception original = new Exception("same");
        Throwable alias = original;
        if (alias != original) return 1;
        if (new Exception("same") == original) return 2;
        if (new Exception("same") == new Exception("same")) return 3;
        Exception wrapper = new Exception(alias);
        if (wrapper == original || wrapper.getCause() != original) return 4;
        Exception suppressed = new Exception("suppressed");
        alias.addSuppressed(suppressed);
        if (original.getSuppressed().length != 1) return 5;
        if (wrapper.getCause().getSuppressed()[0] != suppressed) return 6;
        Throwable[] snapshot = original.getSuppressed();
        Exception second = new Exception("second");
        wrapper.getCause().addSuppressed(second);
        if (snapshot.length != 1 || original.getSuppressed().length != 2) return 7;
        if (original.getSuppressed()[1] != second) return 8;
        snapshot[0] = null;
        if (original.getSuppressed()[0] != suppressed) return 9;
        try { throw original; }
        catch (Exception caught) { if (caught != original) return 10; }
        left = original; saved = original;
        if (left != replace() || calls != 1 || left == saved) return 11;
        Throwable absent = null;
        if (absent == original || original == absent || absent != null) return 12;
        return 0;
    }
    public static void main(String[] args) throws Exception { System.out.println(run()); }
}
