public class NullableBorrowedReturnProbe {
    static class Label {
        private static final String EMPTY = "";
        private final String value;
        Label(String input) { value = toEmpty(input); }
        private String toEmpty(String input) { return input != null ? input : EMPTY; }
        String get() { return value; }
    }
    static final Label DEFAULT = new Label(null);
    static class Nullable {
        private final String value;
        Nullable(String value) { this.value = value; }
        String get() { return value; }
    }
    static final Nullable NONE = new Nullable(null);
    static class Mutable {
        String value;
        Mutable(String value) { this.value = value; }
        String get() { return value; }
    }
    static final Mutable CONTEXT = new Mutable("before");
    static int calls;
    static String selected(String value) { calls++; return value; }
    static String choose(String value) { return value == null ? selected("fallback") : selected(value); }
    static String mutate() { CONTEXT.value = "after"; calls++; return "before"; }
    static int[] arrayOr(int[] value, int[] fallback) { return value != null ? value : fallback; }

    public static int run() {
        String input = new String("a\uD83D\uDE03\uD800");
        Label first = new Label(input);
        if (first.get() != input) return 1;
        if (DEFAULT.get() != "" || new Label(null).get() != "") return 2;
        if (!first.get().equals(input)) return 3;
        if (choose(input) != input || calls != 1) return 4;
        if (!choose(null).equals("fallback") || calls != 2) return 5;
        try { NONE.get().equals(selected("argument")); return 6; }
        catch (NullPointerException expected) { }
        if (calls != 3) return 7;
        if (!CONTEXT.get().equals(mutate())) return 8;
        if (!CONTEXT.value.equals("after") || calls != 4) return 9;
        int[] data = { 1 };
        int[] chosen = arrayOr(data, null);
        chosen[0] = 2;
        if (data[0] != 2 || chosen != data) return 10;
        if (arrayOr(null, data) != data || arrayOr(null, null) != null) return 11;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
