public class FailableHierarchyProbe {
    interface Converter<T, E extends Throwable> { T apply(String input) throws E; }
    static class Base { int value; }
    static class Left extends Base {}
    static class Right extends Base {}
    static Converter<Left, java.io.IOException> create(Left original, int[] calls) {
        return input -> {
            calls[0]++;
            if ("bad".equals(input)) throw new java.io.IOException("conversion failed");
            return original;
        };
    }
    static Converter<?, ?> erase(Converter<?, ?> converter) { return converter; }
    static Base readBase(Converter<?, ?> converter) throws Throwable {
        return (Base) converter.apply("ok");
    }
    static Left readLeft(Converter<?, ?> converter) throws Throwable {
        return (Left) converter.apply("ok");
    }
    @SuppressWarnings("unchecked")
    public static int run() throws Throwable {
        Left original = new Left();
        int[] calls = new int[] {0};
        Converter<Left, java.io.IOException> typed = create(original, calls);
        Converter<?, ?> erased = erase(typed);
        Converter<?, ?> alias = erased;
        if (erased != typed || alias != typed || calls[0] != 0) return 1;
        Base base = readBase(erased);
        base.value = 17;
        if (base != original || original.value != 17 || calls[0] != 1) return 2;
        Left left = readLeft(alias);
        if (left != original || left.value != 17 || calls[0] != 2) return 3;
        Converter<Right, ?> wrong = (Converter<Right, ?>) erased;
        if (calls[0] != 2) return 4;
        try {
            Right right = wrong.apply("ok");
            return 5;
        } catch (ClassCastException expected) {
            if (calls[0] != 3) return 6;
        }
        try {
            alias.apply("bad");
            return 7;
        } catch (Throwable error) {
            if (!(error instanceof java.io.IOException)
                    || !error.getMessage().equals("conversion failed") || calls[0] != 4) return 8;
        }
        if (readBase(erased) != original || calls[0] != 5) return 9;
        Converter<Base, ?> parentView = (Converter<Base, ?>) erased;
        if (calls[0] != 5 || parentView != erased) return 10;
        Base parent = parentView.apply("ok");
        if (parent != original || parent.value != 17 || calls[0] != 6) return 11;
        parent.value = 19;
        if (original.value != 19) return 12;
        Converter<Object, ?> objectView = (Converter<Object, ?>) erased;
        if (calls[0] != 6 || objectView != erased) return 13;
        Object result = objectView.apply("ok");
        if (result != original || ((Left) result).value != 19 || calls[0] != 7) return 14;
        return 0;
    }
    public static void main(String[] args) throws Throwable { System.out.println(run()); }
}
