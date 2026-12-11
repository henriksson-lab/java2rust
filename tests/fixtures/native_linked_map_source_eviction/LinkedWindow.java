import java.util.LinkedHashMap;
import java.util.Map;

public final class LinkedWindow<K,V> extends LinkedHashMap<K,V> {
    private static int constructions;
    private final int capacity;
    public int callbacks;
    public boolean realEntry;

    public LinkedWindow(int capacity) {
        super(capacity + 1, 1.0f, true);
        this.capacity = capacity;
        constructions++;
    }

    public static int constructions() {
        return constructions;
    }

    @Override protected boolean removeEldestEntry(Map.Entry<K,V> entry) {
        callbacks++;
        realEntry = entry != null;
        return size() > capacity;
    }
}
