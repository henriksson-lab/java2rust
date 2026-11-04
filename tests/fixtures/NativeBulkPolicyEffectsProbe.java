import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.List;

public class NativeBulkPolicyEffectsProbe {
    static int trace;
    static List<String> receiver(List<String> value) { trace = trace * 10 + 1; return value; }
    static List<String> argument(List<String> value) { trace = trace * 10 + 2; return value; }
    static List<String> throwingArgument() { trace = trace * 10 + 2; throw new IllegalStateException("argument"); }
    public static void main(String[] args) {
        List<String> base = new ArrayList<String>();
        base.add("one");
        List<String> immutable = Collections.unmodifiableList(base);
        List<String> alias = immutable;
        List<String> empty = Collections.emptyList();
        List<String> singleton = Collections.singletonList("single");
        List<String> fixed = Arrays.asList("left", "right");
        try { alias.addAll((List<String>) null); throw new AssertionError(1); }
        catch (UnsupportedOperationException expected) { System.out.println("alias-null:UOE"); }
        try { alias.addAll(empty); throw new AssertionError(2); }
        catch (UnsupportedOperationException expected) { System.out.println("alias-empty:UOE"); }
        try { fixed.addAll((List<String>) null); throw new AssertionError(3); }
        catch (NullPointerException expected) { System.out.println("fixed-null:NPE"); }
        try { empty.addAll((List<String>) null); throw new AssertionError(4); }
        catch (NullPointerException expected) { System.out.println("empty-null:NPE"); }
        try { singleton.addAll((List<String>) null); throw new AssertionError(5); }
        catch (NullPointerException expected) { System.out.println("singleton-null:NPE"); }
        if (fixed.addAll(empty) || empty.addAll(empty) || singleton.addAll(empty)) throw new AssertionError(6);
        System.out.println("fixed-empty:false");
        try { fixed.addAll(singleton); throw new AssertionError(7); }
        catch (UnsupportedOperationException expected) { System.out.println("fixed-nonempty:UOE"); }
        try { empty.addAll(singleton); throw new AssertionError(8); }
        catch (UnsupportedOperationException expected) { System.out.println("empty-nonempty:UOE"); }
        try { singleton.addAll(singleton); throw new AssertionError(9); }
        catch (UnsupportedOperationException expected) { System.out.println("singleton-nonempty:UOE"); }
        trace = 0;
        try { receiver(alias).addAll(argument(empty)); throw new AssertionError(10); }
        catch (UnsupportedOperationException expected) {
            if (trace != 12) throw new AssertionError(11);
            System.out.println("values-before-policy:12:UOE");
        }
        trace = 0;
        try { receiver(alias).addAll(throwingArgument()); throw new AssertionError(12); }
        catch (IllegalStateException expected) {
            if (trace != 12) throw new AssertionError(13);
            System.out.println("argument-before-policy:12:ISE");
        }
        trace = 0;
        try { receiver(null).addAll(throwingArgument()); throw new AssertionError(14); }
        catch (IllegalStateException expected) {
            if (trace != 12) throw new AssertionError(15);
            System.out.println("argument-before-null-receiver:12:ISE");
        }
        List<String> selfAlias = base;
        if (!base.addAll(selfAlias) || base.size() != 2 || !"one".equals(base.get(1))) throw new AssertionError(16);
        System.out.println("self-alias:2");
        if (fixed.size() != 2 || singleton.size() != 1 || !empty.isEmpty()) throw new AssertionError(17);
        System.out.println("policies-preserved");
    }
}
