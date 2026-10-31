public class SharedGenericFieldReadProbe {
    static class Holder<T> { T value; Holder(T value) { this.value = value; } }
    static class Leaf { int value; }
    static final Holder<String> GLOBAL = new Holder<String>("shared");
    static boolean same(Object first, Object second) { return first == second; }
    public static int run() {
        Object token = new Object();
        Holder<Object> erased = new Holder<Object>(token);
        Object first = erased.value;
        Object second = erased.value;
        if (first != token || second != first) return 1;
        if (!same(erased.value, erased.value)) return 2;
        erased.value = null;
        if (erased.value != null) return 3;
        erased.value = first;
        if (erased.value != token) return 4;
        String text = new String("text");
        Holder<String> strings = new Holder<String>(text);
        if (strings.value != text || GLOBAL.value != "shared") return 5;
        Leaf leaf = new Leaf();
        Holder<Leaf> source = new Holder<Leaf>(leaf);
        if (source.value != leaf) return 6;
        source.value.value = 9;
        if (leaf.value != 9) return 7;
        int[] values = {1};
        Holder<int[]> arrays = new Holder<int[]>(values);
        int[] alias = arrays.value;
        if (alias != values) return 8;
        alias[0] = 7;
        if (arrays.value[0] != 7) return 9;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
