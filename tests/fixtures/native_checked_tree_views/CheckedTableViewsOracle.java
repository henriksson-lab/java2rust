import java.util.Collection;
import java.util.ConcurrentModificationException;
import java.util.Iterator;
import java.util.Set;

public final class CheckedTableViewsOracle {
    public static void main(String[] args) {
        CheckedTableViews table = new CheckedTableViews((left, right) -> right.compareTo(left));
        Set<String> keys = table.keySet();
        Collection<String> values = table.values();
        table.put("a", "trail");
        table.put("b", "head");
        System.out.println("aliases=" + (keys == table.keySet()) + "," + (values == table.values()));
        System.out.println("live=" + values.size() + "," + firstKey(table) + "," + count(table));
        System.out.println("direct=" + table.countWithPrefix("h"));
        Iterator<String> stale = values.iterator();
        Iterator<String> remover = keys.iterator();
        remover.next();
        remover.remove();
        try {
            stale.next();
            System.out.println("stale=none");
        } catch (ConcurrentModificationException error) {
            System.out.println("stale=ConcurrentModificationException");
        }
        System.out.println("removed=" + values.iterator().next());
    }

    public static String firstKey(CheckedTableViews table) {
        for (String key : table.keySet()) {
            return key;
        }
        return "missing";
    }

    public static int count(CheckedTableViews table) {
        Collection<String> alias = table.values();
        int count = 0;
        for (String value : alias) {
            if (value.startsWith("h")) {
                count++;
            }
        }
        return count;
    }
}
