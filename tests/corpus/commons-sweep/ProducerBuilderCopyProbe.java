public class ProducerBuilderCopyProbe {
    interface Converter<T, E extends Throwable> { T apply(String input) throws E; }
    static class Builder {
        String label;
        Converter<?, ?> converter;
    }
    static class Built {
        String label;
        Converter<?, ? extends Throwable> converter;
        Built(Builder builder) {
            this.label = builder.label;
            this.converter = builder.converter;
        }
    }
    static Converter<String, java.io.IOException> create(int[] calls) {
        return input -> { calls[0]++; return input; };
    }
    public static int run() throws Throwable {
        int[] calls = new int[] {0};
        Converter<String, java.io.IOException> first = create(calls);
        Converter<String, java.io.IOException> second = create(calls);
        Builder builder = new Builder();
        Builder alias = builder;
        String original = new String("original");
        builder.label = original;
        builder.converter = first;
        Built copied = new Built(builder);
        if (builder != alias || copied.converter != first || calls[0] != 0) return 1;
        String input = new String("input");
        if (copied.converter.apply(input) != input || calls[0] != 1) return 2;
        alias.converter = second;
        alias.label = "changed";
        if (copied.converter != first || builder.converter != second) return 3;
        if (copied.label != original || !copied.label.equals("original")) return 4;
        if (copied.converter.apply(input) != input || calls[0] != 2) return 5;
        builder.converter = null;
        builder.label = null;
        Built empty = new Built(alias);
        if (empty.converter != null || empty.label != null || calls[0] != 2) return 6;
        if (copied.converter.apply(input) != input || calls[0] != 3) return 7;
        return 0;
    }
    public static void main(String[] args) throws Throwable { System.out.println(run()); }
}
