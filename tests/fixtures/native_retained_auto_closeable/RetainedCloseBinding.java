public final class RetainedCloseBinding {
    private static AutoCloseable failing(IllegalStateException failure) {
        return () -> { throw failure; };
    }

    public static String probe() throws Exception {
        int[] calls = {0};
        AutoCloseable close = () -> calls[0]++;
        AutoCloseable alias = close;
        close.close();
        alias.close();
        IllegalStateException failure = new IllegalStateException("close failed");
        boolean exact = false;
        try { failing(failure).close(); }
        catch (IllegalStateException thrown) { exact = thrown == failure; }
        return calls[0] + "|" + exact;
    }
}
