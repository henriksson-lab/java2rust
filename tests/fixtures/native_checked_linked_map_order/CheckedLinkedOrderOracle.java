import java.util.ConcurrentModificationException;
import java.util.Iterator;
import java.util.LinkedHashMap;

public final class CheckedLinkedOrderOracle {
    private static void run(boolean accessOrder) {
        LinkedHashMap<Integer, Integer> map = new LinkedHashMap<>(2, 1.0f, accessOrder);
        map.put(5, null);
        map.put(1, 10);
        map.put(3, 30);
        Iterator<Integer> cursor = map.keySet().iterator();
        boolean nullHit = map.getOrDefault(5, -1) == null;
        System.out.println("hit=" + nullHit + "|" + map.keySet() + "|" + cursor.hasNext());
        try { System.out.println("cursor=" + cursor.next()); }
        catch (ConcurrentModificationException ex) { System.out.println("cursor=invalidated"); }

        cursor = map.keySet().iterator();
        map.containsKey(1);
        map.get(5);
        System.out.println("stable=" + cursor.next() + "|" + map.keySet());
        map.put(1, 11);
        System.out.println("replace=" + map.keySet());
        map.remove(3);
        map.put(7, 70);
        map.put(3, 31);
        System.out.println("reuse=" + map.keySet() + "|" + map.values());
    }

    public static void main(String[] args) {
        run(true);
        run(false);
    }
}
