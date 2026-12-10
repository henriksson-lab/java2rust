import java.util.ArrayList;
import java.util.ConcurrentModificationException;
import java.util.Iterator;
import java.util.LinkedHashMap;
import java.util.Map;

public final class EldestCallbackOracle {
    private static final IllegalStateException HOOK_FAILURE = new IllegalStateException("hook");
    private static final IllegalArgumentException HASH_FAILURE = new IllegalArgumentException("hash");

    private static final class Key {
        final int value;
        boolean failHash;
        int hashes;
        Key(int value) { this.value = value; }
        @Override public int hashCode() {
            hashes++;
            if (failHash) throw HASH_FAILURE;
            return value;
        }
        @Override public String toString() { return Integer.toString(value); }
    }

    private static final class Linked extends LinkedHashMap<Key, Integer> {
        Map.Entry<Key, Integer> eldest;
        int calls;
        int mode;

        Linked() { super(2, 1.0f, true); }

        @Override protected boolean removeEldestEntry(Map.Entry<Key, Integer> entry) {
            calls++;
            eldest = entry;
            if (mode == 1) {
                entry.setValue(92);
                throw HOOK_FAILURE;
            }
            return mode == 2;
        }
    }

    public static void main(String[] args) {
        Key one = new Key(1), two = new Key(2), three = new Key(3);
        Linked map = new Linked();
        map.put(one, null);
        map.put(two, 20);
        Iterator<Key> stale = map.keySet().iterator();
        boolean wasNull = map.get(one) == null;
        boolean invalidated = false;
        try { stale.next(); } catch (ConcurrentModificationException ex) { invalidated = true; }
        Iterator<Map.Entry<Key, Integer>> valid = map.entrySet().iterator();
        map.containsKey(two);
        map.get(one);
        Map.Entry<Key, Integer> node = valid.next();
        node.setValue(21);
        System.out.println("access=" + wasNull + "|" + invalidated + "|" + (node == map.eldest)
                + "|" + valid.next().getKey() + "|" + new ArrayList<>(map.keySet()));

        map.mode = 1;
        boolean hookIdentity = false;
        try { map.put(three, 30); } catch (IllegalStateException ex) { hookIdentity = ex == HOOK_FAILURE; }
        System.out.println("throwingHook=" + hookIdentity + "|" + (node == map.eldest)
                + "|" + node.getValue() + "|" + map.size());
        int calls = map.calls;
        map.put(three, 31);
        System.out.println("replace=" + (calls == map.calls));

        map.mode = 2;
        two.failHash = true;
        int count = two.hashes;
        boolean hashIdentity = false;
        try { map.put(new Key(4), 40); }
        catch (IllegalArgumentException ex) { hashIdentity = ex == HASH_FAILURE; }
        two.failHash = false;
        System.out.println("rehash=" + hashIdentity + "|" + (two.hashes - count) + "|" + map.size());

        map.remove(two);
        map.mode = 0;
        map.put(two, 200);
        node.setValue(-5);
        System.out.println("detached=" + node.getValue() + "|" + map.get(two));
    }
}
