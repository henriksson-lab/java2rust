package sweep.sinks;
import java.util.function.Function;

public class FieldScopeProbe {
    static String input = "field";
    static int calls;
    static int[] saved;
    static String next(String text) { calls++; return text; }
    static int[] remember(int[] array) { calls++; saved = array; return array; }
    static final Function<String, String> ALIAS = input -> {
        String local = input;
        return next(local);
    };
    static final Function<String, String> DIRECT = input -> next(input);
    static final Function<int[], int[]> KEEP = input -> remember(input);
    final Function<String, String> instance = input -> {
        String local = input;
        return next(local);
    };
    static Function<String, String> escape() { return ALIAS; }
    Function<String, String> getInstance() { return instance; }
    static Function<String, String> instanceEscape() {
        FieldScopeProbe owner = new FieldScopeProbe();
        return owner.getInstance();
    }
    public static int run() {
        Function<String, String> alias = escape();
        if (calls != 0 || alias != ALIAS) return 1;
        String word = new String("identity");
        if (alias.apply(word) != word || alias.apply(null) != null) return 2;
        if (DIRECT.apply(word) != word || !"field".equals(input)) return 3;
        int[] array = {3};
        int[] kept = KEEP.apply(array);
        if (kept != array || saved != array) return 4;
        kept[0] = 8;
        if (array[0] != 8 || saved[0] != 8) return 5;
        if (KEEP.apply(null) != null || saved != null) return 6;
        if (calls != 5) return 7;
        Function<String, String> missing = null;
        try { missing.apply("unused"); return 8; }
        catch (NullPointerException expected) { }
        if (calls != 5) return 9;
        Function<String, String> instanceCopy = instanceEscape();
        if (calls != 5) return 10;
        if (instanceCopy.apply(word) != word || instanceCopy.apply(null) != null) return 11;
        if (calls != 7) return 12;
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
