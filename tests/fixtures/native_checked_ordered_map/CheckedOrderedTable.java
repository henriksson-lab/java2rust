import java.util.Comparator;
import java.util.NavigableMap;
import java.util.TreeMap;

public final class CheckedOrderedTable {
    private final NavigableMap<String,String> backing;

    public CheckedOrderedTable() {
        backing = new TreeMap<>();
    }

    public CheckedOrderedTable(Comparator<String> comparator) {
        backing = new TreeMap<>(comparator);
    }

    public CheckedOrderedTable(CheckedOrderedTable original) {
        backing = new TreeMap<>(original.backing);
    }

    public String put(String key, String value) { return backing.put(key, value); }
    public String get(String key) { return backing.get(key); }
    public boolean has(String key) { return backing.containsKey(key); }
    public int size() { return backing.size(); }
    public Comparator<? super String> comparator() { return backing.comparator(); }
}
