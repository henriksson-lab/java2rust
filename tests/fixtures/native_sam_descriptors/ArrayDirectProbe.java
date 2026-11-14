import java.util.Comparator;

public class ArrayDirectProbe {
    static int births;
    static class Order implements Comparator<int[]> {
        int calls;
        Order() { births++; }
        public int compare(int[] left, int[] right) {
            calls++;
            if (left == null) return right == null ? calls : -calls;
            if (right == null) return calls;
            left[0]++;
            return left[0] - right[0] + calls;
        }
    }
    public static Comparator<int[]> make() {
        return new Order();
    }
    public static int run() {
        Comparator<int[]> comparator = make();
        Comparator<int[]> alias = comparator;
        int[] left = new int[]{2};
        int[] right = new int[]{4};
        if (comparator.compare(null, right) != -1) return 1;
        if (alias.compare(left, right) != 1) return 2;
        if (comparator.compare(left, left) != 3) return 3;
        if (left[0] != 4 || births != 1) return 4;
        return 0;
    }
    public static void main(String[] args) {
        System.out.println(run());
    }
}
