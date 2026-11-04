import java.util.ArrayList;
import java.util.Collections;
import java.util.List;

public class NativeBulkSyncPolicyProbe {
    static List<String> shared;
    public static void main(String[] args) {
        List<String> base = new ArrayList<String>();
        base.add("sync");
        shared = Collections.unmodifiableList(base);
        List<String> alias = shared;
        try { alias.addAll((List<String>) null); throw new AssertionError(1); }
        catch (UnsupportedOperationException expected) { System.out.println("sync-alias-null:UOE"); }
        List<String> empty = Collections.emptyList();
        try { alias.addAll(empty); throw new AssertionError(2); }
        catch (UnsupportedOperationException expected) { System.out.println("sync-alias-empty:UOE"); }
        if (base.size() != 1 || !"sync".equals(alias.get(0))) throw new AssertionError(3);
        base.add("retained");
        if (alias.size() != 2 || !"retained".equals(alias.get(1))) throw new AssertionError(4);
        System.out.println("sync-backing-alias:2");
    }
}
