import java.util.Collection;
import java.util.HashMap;
import java.util.Iterator;
import java.util.Map;
import java.util.Set;

public class IdentitySetSnapshotProbe {
    static final class Key {
        int value;
        Key(int value) { this.value = value; }
    }
    Collection<Key> saved;
    private final Map<Integer, Key> retained;
    IdentitySetSnapshotProbe(Map<Integer, Key> values) { retained = values; }
    Collection<Key> snapshotField() {
        return new java.util.HashSet<Key>(retained.values());
    }
    static <T> Collection<T> forward(Collection<T> values) { return values; }
    static Collection<Key> snapshot(Map<Integer, Key> values) {
        return new java.util.HashSet<Key>(values.values());
    }
    void remember(Map<Integer, Key> values) {
        saved = new java.util.HashSet<Key>(values.values());
    }
    static Collection<Key> rebound(Collection<Key> previous, Map<Integer, Key> values) {
        previous = new java.util.HashSet<Key>(values.values());
        return previous;
    }
    public static int run() {
        Key first = new Key(7);
        Key distinct = new Key(7);
        Map<Integer, Key> values = new HashMap<Integer, Key>();
        values.put(1, first);
        values.put(2, first);
        values.put(3, distinct);
        values.put(4, null);
        values.put(5, null);
        Collection<Key> keys = snapshot(values);
        if (keys.size() != 3 || !keys.contains(first) || !keys.contains(distinct) || !keys.contains(null)) return 1;
        Collection<Key> alias = forward(keys);
        if (alias != keys || alias.add(first)) return 2;
        if (!alias.remove(null) || keys.size() != 2 || !keys.add(null) || alias.size() != 3) return 3;
        first.value = 99;
        if (!keys.contains(first) || keys.contains(new Key(99))) return 4;
        values.put(6, new Key(8));
        if (keys.size() != 3 || snapshot(values).size() != 4 || snapshot(values) == keys) return 5;
        if (new java.util.HashSet<Key>(values.values()).size() != 4) return 6;
        IdentitySetSnapshotProbe holder = new IdentitySetSnapshotProbe(values);
        Collection<Key> fieldSnapshot = holder.snapshotField();
        if (fieldSnapshot.size() != 4 || !fieldSnapshot.contains(first) || !fieldSnapshot.contains(null)) return 12;
        holder.remember(values);
        Collection<Key> fieldAlias = forward(holder.saved);
        if (fieldAlias != holder.saved || fieldAlias.add(first) || holder.saved.size() != 4) return 7;
        Collection<Key> replaced = rebound(keys, values);
        if (replaced == keys || replaced.size() != 4 || keys.size() != 3) return 8;
        // Callback reentry must release the collection loan. Duplicate add is
        // nonstructural and observes the very same retained Set allocation.
        keys.forEach(key -> { if (alias.add(key)) throw new AssertionError("duplicate became structural"); });
        if (keys.size() != 3) return 9;
        Iterator<Key> cursor = keys.iterator();
        Key observed = cursor.next();
        if (!keys.contains(observed)) return 10;
        cursor.remove();
        if (alias.size() != 2 || alias.contains(observed)) return 11;
        values.put(7, new Key(12));
        if (fieldSnapshot.size() != 4 || holder.snapshotField().size() != 5) return 13;
        return 0;
    }
    public static void main(String[] args) {
        int result = run();
        if (result != 0) throw new AssertionError(result);
        System.out.println(result);
    }
}
