import java.util.LinkedHashMap;
import java.util.Map;

public final class LinkedEntryGenerationsOracle {
    private static final class Key implements Comparable<Key> {
        final int id;
        final int hash;

        Key(int id, int hash) {
            this.id = id;
            this.hash = hash;
        }
        @Override public int hashCode() { return hash; }
        @Override public boolean equals(Object other) {
            return other instanceof Key && id == ((Key) other).id;
        }
        @Override public int compareTo(Key other) { return Integer.compare(id, other.id); }
    }

    private static final class Reentrant extends LinkedHashMap<Key, Integer> {
        int calls;
        Map.Entry<Key, Integer> retained;

        Reentrant() { super(16, 0.75f, true); }
        @Override protected boolean removeEldestEntry(Map.Entry<Key, Integer> entry) {
            calls++;
            retained = entry;
            if (size() > 1) put(entry.getKey(), 77);
            return false;
        }
    }

    private static Map.Entry<Key, Integer> entry(LinkedHashMap<Key, Integer> map, Key key) {
        for (Map.Entry<Key, Integer> entry : map.entrySet()) {
            if (entry.getKey() == key) return entry;
        }
        throw new AssertionError("missing entry");
    }

    public static void main(String[] args) {
        Key one = new Key(1, 1);
        Key two = new Key(2, 2);
        Reentrant nested = new Reentrant();
        nested.put(one, 10);
        Map.Entry<Key, Integer> old = entry(nested, one);
        nested.put(two, 20);
        System.out.println("nested=" + (nested.retained == old) + "|" + old.getValue()
                + "|" + nested.keySet().iterator().next().id + "|" + nested.calls);

        LinkedHashMap<Key, Integer> compact = new LinkedHashMap<>(64, 1.0f);
        Key[] colliding = new Key[9];
        for (int i = 0; i < colliding.length; i++) colliding[i] = new Key(i, 0);
        compact.put(colliding[0], 10);
        Map.Entry<Key, Integer> beforeTree = entry(compact, colliding[0]);
        for (int i = 1; i < colliding.length; i++) compact.put(colliding[i], i);
        Map.Entry<Key, Integer> afterTree = entry(compact, colliding[0]);
        beforeTree.setValue(-10);
        System.out.println("tree=" + (beforeTree != afterTree) + "|" + beforeTree.getValue()
                + "|" + afterTree.getValue() + "|" + compact.keySet().iterator().next().id);
        int removed = 0;
        for (int i = colliding.length - 1; i > 0 && afterTree == entry(compact, colliding[0]); i--) {
            compact.remove(colliding[i]);
            removed++;
        }
        Map.Entry<Key, Integer> afterCompact = entry(compact, colliding[0]);
        afterTree.setValue(-11);
        System.out.println("untree=" + (afterTree != afterCompact) + "|" + removed + "|"
                + afterTree.getValue() + "|" + afterCompact.getValue());

        LinkedHashMap<Key, Integer> split = new LinkedHashMap<>(64, 1.0f);
        Key lower = new Key(100, 0);
        Key higher = new Key(107, 64);
        split.put(lower, 100);
        for (int i = 1; i < 7; i++) split.put(new Key(100 + i, 0), 100 + i);
        split.put(higher, 107);
        for (int i = 8; i < 10; i++) split.put(new Key(100 + i, 64), 100 + i);
        Map.Entry<Key, Integer> oldLower = entry(split, lower);
        Map.Entry<Key, Integer> oldHigher = entry(split, higher);
        for (int i = 1; split.size() <= 64; i++) split.put(new Key(200 + i, i), i);
        Map.Entry<Key, Integer> newLower = entry(split, lower);
        Map.Entry<Key, Integer> newHigher = entry(split, higher);
        System.out.println("split=" + (oldLower == newLower) + "|" + (oldHigher != newHigher)
                + "|" + newLower.getValue() + "|" + newHigher.getValue() + "|" + split.size());
    }
}
