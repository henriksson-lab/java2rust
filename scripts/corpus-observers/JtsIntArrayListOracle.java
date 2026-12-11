import java.util.Arrays;
import org.locationtech.jts.util.IntArrayList;

public final class JtsIntArrayListOracle {
    public static void main(String[] args) {
        IntArrayList list = new IntArrayList(2);
        System.out.println("empty=" + list.size() + "|" + list + "|" + list.get(1));
        showException("initial-bounds", () -> list.get(2));
        list.add(-7);
        list.addAll(null);
        list.addAll(new int[0]);
        System.out.println("skip=" + list.size() + "|" + list + "|" + list.get(1));
        list.add(4);
        list.addAll(new int[] {0, Integer.MAX_VALUE, Integer.MIN_VALUE});
        System.out.println("grow=" + list.size() + "|" + list + "|" + list.get(3));
        list.ensureCapacity(7);
        System.out.println("reserve=" + list.get(6) + "|" + list.size());
        int[] detached = list.toArray();
        detached[0] = 99;
        list.add(31);
        System.out.println("detach=" + Arrays.toString(detached) + "|" + list);
        showException("negative-index", () -> list.get(-1));
        showException("negative-capacity", () -> new IntArrayList(-1));
        IntArrayList zero = new IntArrayList(0);
        showException("zero-capacity", () -> zero.get(0));
        zero.addAll(new int[] {8, 9});
        System.out.println("zero-growth=" + Arrays.toString(zero.toArray()));
        IntArrayList standard = new IntArrayList();
        System.out.println("default-capacity=" + standard.get(9));
    }

    private static void showException(String label, Runnable action) {
        try {
            action.run();
            System.out.println(label + "=returned");
        } catch (RuntimeException error) {
            System.out.println(label + "=" + error.getClass().getName());
        }
    }
}
