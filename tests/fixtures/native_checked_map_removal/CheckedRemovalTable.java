import java.util.HashMap;
import java.util.Map;

public final class CheckedRemovalTable<K> {
    private final Map<K, Integer> values = new HashMap<>();

    public void put(K key, Integer value) { values.put(key, value); }
    public Integer remove(Object key) { return values.remove(key); }
    public int size() { return values.size(); }
    public Map<K, Integer> view() { return values; }
}
