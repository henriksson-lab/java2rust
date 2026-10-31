public class CheckedSourceCallbackProbe {
    interface Checked<T, E extends Throwable> { T apply(String input) throws E; }
    interface OptionalChecked { int apply(java.util.Optional<String> input); }
    static int choose(java.util.Optional<String> input) { return 31; }
    static int choose(String input) { return 41; }
    static Checked<String, NumberFormatException> create(int[] calls) {
        return input -> {
            calls[0]++;
            if (input.equals("bad")) throw new NumberFormatException("bad callback");
            return input;
        };
    }
    static Checked<String, java.io.IOException> checkedFactory() {
        return input -> {
            if ("bad".equals(input)) throw new java.io.IOException("checked callback");
            return input;
        };
    }
    public static int run() {
        int[] calls = new int[] {0};
        Checked<String, NumberFormatException> callback = create(calls);
        Checked<String, NumberFormatException> alias = callback;
        if (alias != callback) return 1;
        String input = new String("value");
        if (callback.apply(input) != input || calls[0] != 1) return 2;
        try {
            alias.apply("bad");
            return 3;
        } catch (NumberFormatException error) {
            if (!error.getMessage().equals("bad callback") || calls[0] != 2) return 4;
        }
        if (!alias.apply("ok").equals("ok") || calls[0] != 3) return 5;
        Checked<Integer, NumberFormatException> parse = Integer::valueOf;
        if (parse.apply("17") != 17) return 6;
        try {
            parse.apply("invalid");
            return 7;
        } catch (NumberFormatException expected) {}
        if (parse.apply("１２") != 12) return 8;
        try {
            parse.apply(null);
            return 9;
        } catch (NumberFormatException error) {
            if (!error.getMessage().equals("Cannot parse null string")) return 10;
        }
        try {
            parse.apply("2147483648");
            return 11;
        } catch (NumberFormatException error) {
            if (!error.getMessage().equals("For input string: \"2147483648\"")) return 12;
        }
        Checked<Byte, NumberFormatException> byteParser = Byte::valueOf;
        Checked<Short, NumberFormatException> shortParser = Short::valueOf;
        Checked<Long, NumberFormatException> longParser = Long::valueOf;
        if (byteParser.apply("１２") != 12 || shortParser.apply("１２３") != 123
                || longParser.apply("-9223372036854775808") != Long.MIN_VALUE) return 13;
        OptionalChecked optional = CheckedSourceCallbackProbe::choose;
        if (optional.apply(java.util.Optional.of("inside")) != 31) return 14;
        try {
            Checked<String, java.io.IOException> checked = checkedFactory();
            if (!checked.apply("good").equals("good")) return 15;
            checked.apply("bad");
            return 16;
        } catch (java.io.IOException error) {
            if (!error.getMessage().equals("checked callback")) return 17;
        }
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
