import java.util.ArrayList;
import java.util.Collections;
import java.util.List;

public class NativeBulkPolicyProbe {
    static int trace;
    static List<String> receiver(List<String> value) { trace = trace * 10 + 1; return value; }
    static List<String> argument(List<String> value) { trace = trace * 10 + 2; return value; }
    public static void main(String[] args) {
        List<String> base = new ArrayList<>();
        base.add("one");
        List<String> immutable = Collections.unmodifiableList(base);
        List<String> alias = immutable;
        try { alias.addAll((List<String>) null); throw new AssertionError(1); }
        catch (UnsupportedOperationException expected) { System.out.println("immutable-null:UOE"); }
        try { base.addAll((List<String>) null); throw new AssertionError(2); }
        catch (NullPointerException expected) { System.out.println("mutable-null:NPE"); }
        List<String> absent = null;
        try { absent.addAll((List<String>) null); throw new AssertionError(3); }
        catch (NullPointerException expected) { System.out.println("null-receiver-null:NPE"); }
        trace = 0;
        try { receiver(alias).addAll(argument(null)); throw new AssertionError(4); }
        catch (UnsupportedOperationException expected) { if (trace != 12) throw new AssertionError(trace); System.out.println("immutable-effects:UOE:12"); }
        trace = 0;
        try { receiver(base).addAll(argument(null)); throw new AssertionError(5); }
        catch (NullPointerException expected) { if (trace != 12) throw new AssertionError(trace); System.out.println("mutable-effects:NPE:12"); }
        trace = 0;
        try { receiver(null).addAll(argument(null)); throw new AssertionError(6); }
        catch (NullPointerException expected) { if (trace != 12) throw new AssertionError(trace); System.out.println("null-receiver-effects:NPE:12"); }
        if (base.size() != 1 || !"one".equals(base.get(0))) throw new AssertionError(7);
    }
}
