import java.util.function.IntSupplier;

/** Thin caller for constructor failure, callback storage and source identity. */
public final class NativeSamCompletionProbe {
    static final class Source implements IntSupplier {
        private final int value;
        int calls;

        Source(String text) {
            value = text.length();
        }

        public int getAsInt() {
            calls++;
            return value;
        }
    }

    static IntSupplier make(String text) {
        return new Source(text);
    }

    static IntSupplier view(Source source) {
        return source;
    }

    public static int run() {
        final Source source = new Source("abc");
        final IntSupplier first = view(source);
        final IntSupplier second = view(source);
        if (first != second || (Object) first != (Object) source) return 1;
        if (source.calls != 0) return 2;

        IntSupplier stored = first;
        try {
            stored = make(null);
            return 3;
        } catch (NullPointerException expected) { }
        if (stored != first || source.calls != 0) return 4;
        if (stored.getAsInt() != 3 || source.calls != 1) return 5;

        final IntSupplier fresh = make("abcd");
        if (fresh == null || fresh == first || fresh.getAsInt() != 4) return 6;
        if (source.calls != 1) return 7;
        return 0;
    }

    public static void main(String[] args) {
        final int code = run();
        if (code != 0) throw new AssertionError(code);
        System.out.println(0);
    }
}
