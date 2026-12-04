import java.nio.charset.StandardCharsets;

public class NativeStringGuardedCastProbe {
    static final class String {
        private final int marker;
        String(int marker) { this.marker = marker; }
        int marker() { return marker; }
    }

    // Keep this Object parameter non-null in its actual callers: the legacy
    // exact-instanceof inline shortcut is selected only for a required carrier.
    static int guarded(Object value, java.lang.String original) {
        if (value instanceof java.lang.String) {
            java.lang.String alias = (java.lang.String) value;
            byte[] encoded = ((java.lang.String) value).getBytes(StandardCharsets.UTF_8);
            if (encoded.length != 3 || encoded[0] != 97 || encoded[2] != 99) return 1;
            if (alias != original || ((java.lang.String) value) != original) return 2;
            if (((java.lang.String) value).length() != 3) return 3;
            java.lang.String again = (java.lang.String) value;
            if (again != alias || value != original) return 4;
            return 0;
        }
        return -1;
    }

    static java.lang.String nullable(Object value) {
        if (value instanceof java.lang.String) {
            java.lang.String alias = (java.lang.String) value;
            if (alias != (java.lang.String) value) throw new AssertionError("header changed");
            return alias;
        }
        return (java.lang.String) value;
    }

    static int sourceShadow(Object value) {
        if (value instanceof String) {
            String alias = (String) value;
            return alias.marker();
        }
        return -1;
    }

    public static int run() {
        java.lang.String original = new java.lang.String("abc");
        if (guarded(original, original) != 0) return 10;
        String source = new String(7);
        if (guarded(source, original) != -1) return 11;
        if (sourceShadow(source) != 7 || sourceShadow(original) != -1) return 12;
        if (nullable(original) != original || nullable(null) != null) return 13;
        try {
            nullable(source);
            return 14;
        } catch (ClassCastException expected) { }
        // All casts leave both the owning String and erased references usable.
        if (guarded(original, original) != 0 || !original.equals("abc")) return 15;
        return 0;
    }

    public static void main(java.lang.String[] args) {
        int result = run();
        if (result != 0) throw new AssertionError(result);
        System.out.println(0);
    }
}
