import java.util.function.Supplier;
public class SourceSequenceViewProbe {
    public static class Sequence<T> implements CharSequence {
        final T token;
        final String value;
        int reads, slices, mode;
        public Sequence(T token, String value) { this.token = token; this.value = value; }
        public int length() { return value.length(); }
        public char charAt(int index) { reads++; return value.charAt(index); }
        public Sequence<T> subSequence(int start, int end) {
            slices++;
            if (mode == 2) throw new IllegalStateException("slice failed");
            if (mode == 1) return null;
            if (start != 0 || end != value.length()) throw new IndexOutOfBoundsException("full view only");
            return this;
        }
        public String toString() { return value; }
        public int reads() { return reads; }
        public int slices() { return slices; }
        public void mode(int mode) { this.mode = mode; }
    }
    static final Sequence<String> SHARED = new Sequence<String>("tag", "\uD83D\uDE00");
    public static Sequence<String> shared() { return SHARED; }
    public static <T> Supplier<Sequence<T>> escaped(Sequence<T> value) {
        return () -> value.subSequence(0, value.length());
    }
}
