public final class RemovalTraceKey implements Comparable<RemovalTraceKey> {
    private static final StringBuilder trace = new StringBuilder();
    private static final IllegalStateException failure = new IllegalStateException("hash failed");
    private final int value;

    public RemovalTraceKey(int value) { this.value = value; }
    @Override public int hashCode() {
        trace.append('h').append(value).append(';');
        if (value == -1) throw failure;
        return 0;
    }
    public static IllegalStateException expectedFailure() { return failure; }
    @Override public boolean equals(Object input) {
        if (!(input instanceof RemovalTraceKey)) return false;
        RemovalTraceKey other = (RemovalTraceKey) input;
        trace.append('e').append(value).append(':').append(other.value).append(';');
        return value == other.value;
    }
    @Override public int compareTo(RemovalTraceKey other) {
        trace.append('c').append(value).append(':').append(other.value).append(';');
        return Integer.compare(value, other.value);
    }
    public static String takeTrace() {
        String result = trace.toString();
        trace.setLength(0);
        return result;
    }
}
