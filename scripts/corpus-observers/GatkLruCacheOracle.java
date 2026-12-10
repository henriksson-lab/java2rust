import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.Map;
import org.broadinstitute.hellbender.utils.LRUCache;

public final class GatkLruCacheOracle {
    private static void state(String label, Map<?, ?> map) {
        System.out.println(label + "=" + new ArrayList<>(map.entrySet()));
    }

    public static void main(String[] args) {
        LRUCache<String, Integer> cache = new LRUCache<>(2);
        LinkedHashMap<String, Integer> parent = cache;
        Map<String, Integer> map = parent;
        map.put("first", 1);
        map.put("second", null);
        state("insertion", map);
        System.out.println("get=" + map.get("first"));
        state("access", map);
        map.put(null, 3);
        state("eviction", map);
        map.put("first", 4);
        state("replace", parent);
        System.out.println("missing=" + map.getOrDefault("second", -1));
        System.out.println("contains=" + map.containsKey(null));
        state("reads", map);
        map.put("third", null);
        state("nullEntry", map);
        map.get("first");
        state("beforeNullAccess", map);
        System.out.println("nullHit=" + map.getOrDefault("third", -1));
        state("nullAccess", map);
        LRUCache<String, Integer> empty = new LRUCache<>(0);
        empty.put("first", 1);
        state("zero", empty);
        LRUCache<String, Integer> negative = new LRUCache<>(-1);
        negative.put("first", 1);
        state("negativeOne", negative);
        checkCapacity("negativeTwo", -2);
        checkCapacity("overflowCapacity", Integer.MAX_VALUE);
    }

    private static void checkCapacity(String label, int capacity) {
        try {
            new LRUCache<String, Integer>(capacity);
            throw new AssertionError("invalid capacity accepted");
        } catch (IllegalArgumentException ex) {
            System.out.println(label + "=" + ex.getMessage());
        }
    }
}
