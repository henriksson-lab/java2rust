import java.util.function.Supplier;
import java.util.function.Function;
import java.util.function.BiFunction;

public class NativeNullableSamProbe {
    static class Source implements Appendable, CharSequence {
        final StringBuilder value = new StringBuilder("ab");
        int mode;
        int texts;
        int slices;
        public Appendable append(CharSequence text) { value.append(text); return this; }
        public Appendable append(CharSequence text, int start, int end) { value.append(text, start, end); return this; }
        public Appendable append(char unit) { value.append(unit); return this; }
        public int length() { return value.length(); }
        public char charAt(int index) { return value.charAt(index); }
        public CharSequence subSequence(int start, int end) {
            slices++;
            if (mode == 1) return null;
            if (mode == 2) throw new IllegalStateException("slice");
            return value.subSequence(start, end);
        }
        public String toString() {
            texts++;
            if (mode == 1) return null;
            if (mode == 2) throw new IllegalStateException("text");
            return value.toString();
        }
    }
    static Supplier<String> factory(Appendable value) { return value::toString; }
    static class Holder {
        final Supplier<String> callback;
        Holder(Supplier<String> callback) { this.callback = callback; }
        String get() { return callback.get(); }
    }
    static Supplier<String> nullableCharsetName(java.nio.charset.Charset value) throws Exception {
        if (value == java.nio.charset.StandardCharsets.UTF_16) throw new Exception("creator");
        return () -> value.name();
    }
    static Supplier<String> caughtCharsetName(java.nio.charset.Charset value) throws Exception {
        if (value == java.nio.charset.StandardCharsets.UTF_16) throw new Exception("creator");
        return () -> {
            try { return value.name(); }
            catch (NullPointerException expected) { return "caught"; }
        };
    }
    public static int run() throws Exception {
        Source source = new Source();
        Appendable view = source;
        CharSequence chars = source;
        Supplier<String> later = factory(view);
        Holder holder = new Holder(later);
        Function<Appendable, String> text = Appendable::toString;
        BiFunction<Integer, Integer, CharSequence> slice = chars::subSequence;
        if (!later.get().equals("ab") || !holder.get().equals("ab") || !text.apply(view).equals("ab")) return 1;
        if (!slice.apply(0, 2).toString().equals("ab")) return 2;
        source.value.append('!');
        if (!holder.get().equals("ab!") || !text.apply(view).equals("ab!") || !slice.apply(1, 3).toString().equals("b!")) return 3;
        source.mode = 1;
        if (later.get() != null || holder.get() != null || text.apply(view) != null || slice.apply(0, 1) != null) return 4;
        source.mode = 2;
        try { later.get(); return 5; } catch (IllegalStateException expected) { }
        try { holder.get(); return 6; } catch (IllegalStateException expected) { }
        try { text.apply(view); return 7; } catch (IllegalStateException expected) { }
        try { slice.apply(0, 1); return 8; } catch (IllegalStateException expected) { }
        try { factory(null); return 9; } catch (NullPointerException expected) { }
        try { text.apply(null); return 10; } catch (NullPointerException expected) { }
        try { slice.apply(null, 1); return 12; } catch (NullPointerException expected) { }
        try { slice.apply(0, null); return 13; } catch (NullPointerException expected) { }
        StringBuilder boxed = new StringBuilder();
        Character marker = null;
        boxed.append(marker);
        if (!boxed.toString().equals("null")) return 14;
        Appendable strict = boxed;
        try { strict.append(marker); return 15; } catch (NullPointerException expected) { }
        if (!boxed.toString().equals("null")) return 16;
        Supplier<String> nullName = nullableCharsetName(null);
        try { nullName.get(); return 17; } catch (NullPointerException expected) { }
        if (!"caught".equals(caughtCharsetName(null).get())) return 18;
        if (!"UTF-8".equals(nullableCharsetName(java.nio.charset.StandardCharsets.UTF_8).get())) return 19;
        return source.texts == 11 && source.slices == 4 ? 0 : 11;
    }
    public static void main(String[] args) throws Exception { System.out.println(run()); }
}
