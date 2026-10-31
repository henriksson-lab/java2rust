import java.util.function.Supplier;
public class ErasedSequenceCastProbe {
    public static class Sequence<T> implements CharSequence {
        final T token;
        final StringBuilder text;
        int reads, slices, mode;
        public Sequence(T token, String text) { this.token = token; this.text = new StringBuilder(text); }
        public int length() { return text.length(); }
        public char charAt(int index) {
            reads++;
            if (mode == 3) throw new IllegalStateException("read");
            return text.charAt(index);
        }
        public Sequence<T> subSequence(int start, int end) {
            slices++;
            if (mode == 1) return null;
            if (mode == 2) throw new IllegalStateException("slice");
            return this;
        }
        public String toString() { return text.toString(); }
        public void first(char value) { text.setCharAt(0, value); }
        public void mode(int value) { mode = value; }
    }
    static final Sequence<String> SHARED = new Sequence<String>("tag", "abc");
    static Object retained;
    public static Object retain(Object value) { retained = value; return value; }
    public static boolean test(Object value) { return value instanceof CharSequence; }
    public static CharSequence cast(Object value) { return (CharSequence) value; }
    public static <T> CharSequence localCast(Sequence<T> value) {
        Object erased = value;
        if (!(erased instanceof CharSequence)) throw new AssertionError("missing sequence");
        return (CharSequence) erased;
    }
    public static Supplier<CharSequence> escaped(Object value) { return () -> (CharSequence) value; }
    public static int run() {
        if (test(null) || cast(null) != null) return 1;
        Object text = retain("abc");
        if (!test(text) || cast(text).charAt(1) != 'b') return 2;
        StringBuilder builder = new StringBuilder("abc");
        Object erasedBuilder = retain(builder);
        CharSequence builderView = cast(erasedBuilder);
        builder.setCharAt(0, 'z');
        if (builderView.charAt(0) != 'z' || builderView != erasedBuilder) return 3;
        Object source = retain(SHARED);
        if (!test(source) || SHARED.reads != 0 || SHARED.slices != 0) return 4;
        if ((Sequence<String>) source != SHARED) return 16;
        CharSequence view = cast(source);
        if (view != SHARED || SHARED.reads != 0 || SHARED.slices != 0) return 5;
        SHARED.first('q');
        if (view.charAt(0) != 'q' || SHARED.reads != 1) return 6;
        SHARED.mode(1);
        if (view.subSequence(0, 1) != null || SHARED.slices != 1) return 7;
        SHARED.mode(2);
        try { view.subSequence(0, 1); return 8; } catch (IllegalStateException expected) { }
        if (SHARED.slices != 2) return 9;
        SHARED.mode(0);
        Supplier<CharSequence> callback = escaped(source);
        SHARED.first('r');
        if (callback.get() != SHARED || callback.get().charAt(0) != 'r') return 10;
        SHARED.mode(3);
        try { view.charAt(0); return 11; } catch (IllegalStateException expected) { }
        SHARED.mode(0);
        if (test(Integer.valueOf(3))) return 12;
        try { cast(Integer.valueOf(3)); return 13; } catch (ClassCastException expected) { }
        if (test(new Object())) return 14;
        Sequence<String> local = new Sequence<String>("local", "xy");
        if (localCast(local) != local) return 15;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
