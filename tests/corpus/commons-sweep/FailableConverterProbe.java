public class FailableConverterProbe {
    @FunctionalInterface
    interface Converter<T, E extends Throwable> {
        T apply(String input) throws E;
    }
    static Converter<String, NumberFormatException> create(int[] calls) {
        return input -> {
            calls[0]++;
            if (input.equals("bad")) throw new NumberFormatException("bad conversion");
            return input;
        };
    }
    static Converter<?, ?> erase(Converter<?, ?> value) { return value; }
    static String readText(Converter<?, ?> converter, String input) throws Throwable {
        return (String) converter.apply(input);
    }
    static int readInt(Converter<?, ?> converter, String input) throws Throwable {
        return (Integer) converter.apply(input);
    }
    public static int run() throws Throwable {
        int[] calls = new int[] {0};
        Converter<String, NumberFormatException> typed = create(calls);
        Converter<?, ?> erased = erase(typed);
        Converter<?, ?> alias = erased;
        if (erased != typed || alias != typed) return 1;
        String input = new String("value");
        if (readText(erased, input) != input || calls[0] != 1) return 2;
        if (!readText(alias, "next").equals("next") || calls[0] != 2) return 3;
        try {
            readText(alias, "bad");
            return 4;
        } catch (NumberFormatException error) {
            if (!error.getMessage().equals("bad conversion") || calls[0] != 3) return 5;
        }
        Converter<Integer, NumberFormatException> number = Integer::valueOf;
        Converter<?, ?> numeric = erase(number);
        if (readInt(numeric, "17") != 17) return 6;
        try {
            readText(numeric, "17");
            return 7;
        } catch (ClassCastException expected) {
            // A wildcard view must check its actual result, not invent a String.
        }
        if (readInt(numeric, "23") != 23) return 8;
        Converter<?, ?> direct = source -> source;
        if (readText(direct, input) != input) return 9;
        Converter<?, ?> directNumber = Integer::valueOf;
        if (readInt(directNumber, "37") != 37) return 10;
        return 0;
    }
    public static void main(String[] args) throws Throwable { System.out.println(run()); }
}
