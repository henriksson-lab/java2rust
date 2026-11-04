import java.util.ArrayList;
import java.util.Collections;
import java.util.List;
public class NativeBulkPolicyMinimalProbe {
    public static void main(String[] args) {
        List<String> base = new ArrayList<>();
        base.add("one");
        List<String> immutable = Collections.unmodifiableList(base);
        List<String> alias = immutable;
        try { alias.addAll((List<String>) null); throw new AssertionError(1); }
        catch (UnsupportedOperationException expected) { System.out.println("immutable-null:UOE"); }
        try { base.addAll((List<String>) null); throw new AssertionError(2); }
        catch (NullPointerException expected) { System.out.println("mutable-null:NPE"); }
        if (base.size() != 1 || !"one".equals(base.get(0))) throw new AssertionError(3);
    }
}
