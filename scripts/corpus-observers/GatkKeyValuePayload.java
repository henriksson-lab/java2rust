public final class GatkKeyValuePayload {
    private static final StringBuilder calls = new StringBuilder();
    private final String label;
    private final int value;

    public GatkKeyValuePayload(String label, int value) {
        this.label = label;
        this.value = value;
    }

    @Override public boolean equals(Object other) {
        calls.append(label).append(".equals;");
        return other instanceof GatkKeyValuePayload && value == ((GatkKeyValuePayload) other).value;
    }

    @Override public int hashCode() {
        calls.append(label).append(".hash;");
        return value;
    }

    @Override public String toString() {
        calls.append(label).append(".text;");
        return label;
    }

    public static String takeTrace() {
        String trace = calls.toString();
        calls.setLength(0);
        return trace;
    }
}
