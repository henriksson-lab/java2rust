import java.util.function.Supplier;

public class NativeNullableSourceConverterProbe {
    interface Converter<T, E extends Throwable> {
        T apply(String value) throws E;
    }
    static class Token {
        int value;
        Token(int value) { this.value = value; }
    }
    static class Counts {
        int fallback;
    }
    static class Counting implements Converter<Token, RuntimeException> {
        final Token token;
        int calls;
        String seen;
        boolean nullResult;
        IllegalStateException failure;
        Counting(Token token) { this.token = token; }
        public Token apply(String value) {
            calls++;
            seen = value;
            if (failure != null) throw failure;
            if (nullResult) return null;
            token.value++;
            return token;
        }
    }
    static class Option {
        String value;
        final Converter<?, ?> converter;
        int gets;
        IllegalStateException getterFailure;
        Option(String value, Converter<?, ?> converter) {
            this.value = value;
            this.converter = converter;
        }
        Converter<?, ?> getConverter() { return converter; }
    }
    static String getOptionValue(Option option) {
        option.gets++;
        if (option.getterFailure != null) throw option.getterFailure;
        // Direct SOURCE nullable field avoids the separate String[] child read
        // issue while retaining the failing SOURCE getter -> res -> SAM path.
        return option.value;
    }
    static <T> T get(Supplier<T> supplier) {
        return supplier == null ? null : supplier.get();
    }
    @SuppressWarnings("unchecked")
    static <T> T runConverter(Option option, Supplier<T> fallback) {
        if (option == null) return get(fallback);
        final String res = getOptionValue(option);
        try {
            if (res == null) return get(fallback);
            return (T) option.getConverter().apply(res);
        } catch (Throwable error) {
            throw new RuntimeException(error);
        }
    }
    public static int run() {
        Counts counts = new Counts();
        Token fallbackToken = new Token(7);
        Token convertedToken = new Token(20);
        Counting converter = new Counting(convertedToken);
        Option empty = new Option(null, converter);
        Supplier<Token> fallback = () -> {
            counts.fallback++;
            return fallbackToken;
        };
        Token selected = runConverter(empty, fallback);
        if (selected != fallbackToken || selected.value != 7) return 1;
        if (counts.fallback != 1 || converter.calls != 0 || empty.gets != 1) return 2;
        if (runConverter(empty, (Supplier<Token>) null) != null) return 3;
        if (counts.fallback != 1 || converter.calls != 0 || empty.gets != 2) return 4;

        IllegalStateException sentinel = new IllegalStateException("same source fallback");
        Supplier<Token> throwingFallback = () -> {
            counts.fallback++;
            throw sentinel;
        };
        // Absent Option fallback is outside the catch in runConverter.
        try {
            runConverter(null, throwingFallback);
            return 5;
        } catch (IllegalStateException actual) {
            if (actual != sentinel) return 6;
        }
        if (counts.fallback != 2 || empty.gets != 2 || converter.calls != 0) return 7;
        // Present Option with no value calls the same fallback inside the try.
        try {
            runConverter(empty, throwingFallback);
            return 8;
        } catch (RuntimeException actual) {
            if (actual == sentinel || actual.getCause() != sentinel) return 9;
        }
        if (counts.fallback != 3 || empty.gets != 3 || converter.calls != 0) return 10;

        String text = "converted source value";
        Option present = new Option(text, converter);
        Token converted = runConverter(present, fallback);
        if (converted != convertedToken || converted.value != 21 || converter.seen != text) return 11;
        if (converter.calls != 1 || present.gets != 1 || counts.fallback != 3) return 12;
        converter.nullResult = true;
        if (runConverter(present, fallback) != null) return 13;
        if (converter.calls != 2 || present.gets != 2 || counts.fallback != 3) return 14;
        converter.failure = sentinel;
        try {
            runConverter(present, fallback);
            return 15;
        } catch (RuntimeException actual) {
            if (actual == sentinel || actual.getCause() != sentinel) return 16;
        }
        if (converter.calls != 3 || present.gets != 3 || counts.fallback != 3) return 17;

        // Getter invocation is before try: its exact exception must escape.
        present.getterFailure = sentinel;
        try {
            runConverter(present, fallback);
            return 18;
        } catch (IllegalStateException actual) {
            if (actual != sentinel) return 19;
        }
        if (present.gets != 4 || converter.calls != 3 || counts.fallback != 3) return 20;
        return 0;
    }
    public static void main(String[] args) {
        int result = run();
        if (result != 0) throw new AssertionError(result);
        System.out.println(0);
    }
}
