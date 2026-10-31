public class SourceSamResultDomainProbe {
    interface Convert<T> { T apply(String value) throws Exception; }
    static final Convert<Number> NUMBER = Long::valueOf;
    static final Convert<Object> TEXT = value -> value;
    static final Convert<int[]> ARRAY = value -> new int[] { value.length() };
    static class Holder<T> {
        T value;
        Holder(T input) { value = input; }
        T get() { return value; }
    }
    static final Holder<int[]> CACHE = new Holder<int[]>(new int[] { 41 });

    static Convert<Number> factory(boolean shared) {
        if (shared) return NUMBER;
        return Double::valueOf;
    }

    public static int run() throws Exception {
        Convert<Number> first = factory(true);
        Convert<Number> alias = first;
        if (first != NUMBER || alias != first) return 1;
        Number integer = first.apply("17");
        if (integer.longValue() != 17L) return 2;
        Number fraction = factory(false).apply("2.5");
        if (fraction.doubleValue() != 2.5) return 3;
        String input = new String("a\uD83D\uDE03\uD800");
        Object output = TEXT.apply(input);
        if (output != input || !((String) output).equals(input)) return 4;
        if (TEXT.apply(null) != null) return 5;
        try { alias.apply("bad"); return 6; }
        catch (NumberFormatException expected) { }
        if (alias.apply("23").intValue() != 23) return 7;
        int[] one = ARRAY.apply("abc");
        int[] same = one;
        same[0] += 4;
        if (one[0] != 7) return 8;
        int[] two = ARRAY.apply("x");
        if (two == one || two[0] != 1) return 9;
        int[] stored = CACHE.get();
        stored[0] += 1;
        if (CACHE.get() != stored || CACHE.get()[0] != 42) return 10;
        return 0;
    }

    public static void main(String[] args) throws Exception { System.out.println(run()); }
}
