import java.util.ConcurrentModificationException;
import java.util.Iterator;

public final class CheckedRemovalOracle {
    private static void row(String name, Object value) {
        System.out.println(name + "=" + value + "|" + RemovalTraceKey.takeTrace());
    }
    public static void main(String[] args) {
        CheckedRemovalTable<RemovalTraceKey> table = new CheckedRemovalTable<>();
        RemovalTraceKey failingKey = new RemovalTraceKey(-1);
        row("freshGet", table.view().get(failingKey) == null);
        boolean exact = false;
        try { table.remove(failingKey); }
        catch (IllegalStateException thrown) { exact = thrown == RemovalTraceKey.expectedFailure(); }
        row("freshRemove", exact);
        Integer alias = Integer.valueOf(1400);
        for (int n = 0; n < 16; ++n) table.put(new RemovalTraceKey(n), n == 9 ? alias : null);
        RemovalTraceKey.takeTrace();
        Iterator<RemovalTraceKey> previous = table.view().keySet().iterator();
        row("root", (table.remove(new RemovalTraceKey(9)) == alias) + "|" + table.size());
        boolean failFast = false;
        try { previous.next(); }
        catch (ConcurrentModificationException expected) { failFast = true; }
        row("cursor", failFast);
        row("missing", (table.remove(new RemovalTraceKey(40)) == null) + "|" + table.size());
        row("mappedNull", (table.remove(new RemovalTraceKey(8)) == null) + "|" + table.size());
        row("retained", alias);
    }
}
