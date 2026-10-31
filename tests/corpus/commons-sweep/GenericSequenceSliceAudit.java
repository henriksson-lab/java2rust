import java.util.function.Supplier;
public class GenericSequenceSliceAudit {
    static class Sequence<T> implements CharSequence {
        final T token; final String value; int reads, slices;
        Sequence(T token, String value) { this.token = token; this.value = value; }
        public int length() { return value.length(); }
        public char charAt(int index) { reads++; return value.charAt(index); }
        public Sequence<T> subSequence(int start, int end) {
            slices++;
            if (start != 0 || end != value.length()) throw new IndexOutOfBoundsException("full view only");
            return this;
        }
        public String toString() { return value; }
    }
    static final Sequence<String> GLOBAL = new Sequence<String>("global", "g");
    static <T> Supplier<CharSequence> escaped(Sequence<T> value) {
        return () -> value.subSequence(0, value.length());
    }
    public static void main(String[] args) {
        Object token = new Object();
        Sequence<Object> local = new Sequence<Object>(token, "x");
        Supplier<CharSequence> callback = escaped(local);
        CharSequence view = callback.get();
        System.out.println(view == local);
        System.out.println(local.token == token);
        System.out.println(local.slices);
        System.out.println(view.charAt(0));
        System.out.println(local.reads);
        System.out.println(GLOBAL.subSequence(0, 1) == GLOBAL);
    }
}
