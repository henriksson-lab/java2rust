import java.io.IOException;
import java.util.function.Supplier;

public class AppendableNullableCallbackProbe {
    static class Source implements Appendable {
        final StringBuilder value = new StringBuilder();
        int calls, mode;
        public Appendable append(CharSequence input) { value.append(input); return this; }
        public Appendable append(CharSequence input, int start, int end) { value.append(input, start, end); return this; }
        public Appendable append(char input) { value.append(input); return this; }
        public String toString() {
            calls++;
            if (mode == 1) return null;
            if (mode == 2) throw new IllegalStateException("text");
            return value.toString();
        }
    }
    public static int run() throws Exception {
        Source source = new Source();
        Appendable view = source;
        Object erased = view;
        if (view.append("ab") != source || !view.toString().equals("ab")) return 1;
        if (!erased.toString().equals("ab") || source.calls != 2) return 2;
        Supplier<String> later = view::toString;
        source.value.append('!');
        if (!later.get().equals("ab!") || source.calls != 3) return 3;
        source.mode = 1;
        if (view.toString() != null || erased.toString() != null) return 4;
        if (!("x" + view).equals("xnull") || source.calls != 6) return 5;
        if (later.get() != null || source.calls != 7) return 10;
        source.mode = 2;
        try { view.toString(); return 6; } catch (IllegalStateException expected) { }
        try { erased.toString(); return 7; } catch (IllegalStateException expected) { }
        try { later.get(); return 8; } catch (IllegalStateException expected) { }
        return source.calls == 10 ? 0 : 9;
    }
    public static void main(String[] args) throws Exception { System.out.println(run()); }
}
