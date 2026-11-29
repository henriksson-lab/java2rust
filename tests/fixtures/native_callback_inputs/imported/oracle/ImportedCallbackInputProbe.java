package oracle;

import org.apache.commons.cli.Option;
import java.util.function.Consumer;
import java.util.Comparator;

public class ImportedCallbackInputProbe {
    static int calls;
    static int nulls;
    static int comparisons;
    static Option observed;
    static IllegalStateException failure;

    public static int run() {
        calls = 0;
        nulls = 0;
        comparisons = 0;
        observed = null;
        failure = new IllegalStateException("imported-callback");
        Option original = new Option(4);
        Option.Builder builder = new Option.Builder();
        builder.handler(o -> {
            calls++;
            if (o == null) { nulls++; observed = null; return; }
            observed = o;
            if (o != original) throw new AssertionError("wrong owner");
            o.value++;
            if (o.value == 7) throw failure;
        });
        builder.comparator((a, b) -> { comparisons++; throw failure; });
        if (calls != 0 || comparisons != 0) return 1;
        Consumer<Option> handler = builder.handler();
        if (handler != builder.handler()) return 2;
        handler.accept(null);
        if (calls != 1 || nulls != 1 || observed != null || original.value != 4) return 3;
        handler.accept(original);
        builder.handler().accept(original);
        if (calls != 3 || observed != original || original.value != 6) return 4;
        try { handler.accept(original); return 5; }
        catch (IllegalStateException actual) { if (actual != failure) return 6; }
        if (calls != 4 || observed != original || original.value != 7) return 7;
        handler.accept(null);
        if (calls != 5 || nulls != 2 || observed != null) return 8;
        Comparator<Option> compare = builder.comparator();
        if (compare != builder.comparator()) return 9;
        try { compare.compare(null, null); return 10; }
        catch (IllegalStateException actual) { if (actual != failure) return 11; }
        try { compare.compare(original, original); return 12; }
        catch (IllegalStateException actual) { if (actual != failure) return 13; }
        return comparisons == 2 && original.value == 7 ? 0 : 14;
    }

    public static void main(String[] args) {
        int result = run();
        if (result != 0) throw new AssertionError(result);
        System.out.println(0);
    }
}
