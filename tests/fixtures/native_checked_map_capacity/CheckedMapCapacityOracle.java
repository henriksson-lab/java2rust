import java.util.HashMap;

public final class CheckedMapCapacityOracle {
    private static void create(int capacity, float load) {
        try {
            HashMap<Integer, Integer> map = new HashMap<>(capacity, load);
            System.out.println("empty=" + map.isEmpty());
        } catch (IllegalArgumentException ex) {
            System.out.println(ex.getMessage());
        }
    }

    private static void order(int capacity, float load) {
        HashMap<Integer, Integer> map = new HashMap<>(capacity, load);
        for (int key : new int[]{5, 1, 21, 17, 13}) {
            map.put(key, key);
            System.out.println(map.keySet());
        }
    }

    public static void main(String[] args) {
        create(-1, 1.0f);
        create(0, -0.0f);
        create(0, Float.NaN);
        create(Integer.MAX_VALUE, Float.POSITIVE_INFINITY);
        order(0, 1.0f);
        order(2, 0.25f);
    }
}
