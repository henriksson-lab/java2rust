import java.util.Collection;
import java.util.Comparator;
import java.util.NavigableMap;
import java.util.Set;
import java.util.TreeMap;

public final class CheckedTableViews {
    private final NavigableMap<String, String> table;

    public CheckedTableViews(Comparator<String> comparator) {
        this.table = new TreeMap<>(comparator);
    }

    public void put(String key, String value) {
        table.put(key, value);
    }

    public Set<String> keySet() {
        return table.keySet();
    }

    public Collection<String> values() {
        return table.values();
    }

    public int countWithPrefix(String prefix) {
        int count = 0;
        for (String value : table.values()) {
            if (value.startsWith(prefix)) {
                count++;
            }
        }
        return count;
    }
}
