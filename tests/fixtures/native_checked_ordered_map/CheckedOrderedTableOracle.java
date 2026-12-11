import java.util.ArrayList;
import java.util.Comparator;
import java.util.List;

public final class CheckedOrderedTableOracle {
    private static final class Lengths implements Comparator<String> {
        final List<String> trace = new ArrayList<>();
        @Override public int compare(String left, String right) {
            trace.add(left + ":" + right);
            return Integer.compare(left == null ? -1 : left.length(), right == null ? -1 : right.length());
        }
        String take() {
            String result = trace.toString();
            trace.clear();
            return result;
        }
    }

    public static void main(String[] args) {
        Lengths lengths = new Lengths();
        CheckedOrderedTable original = new CheckedOrderedTable(lengths);
        String first = new String("first");
        String second = new String("second");
        original.put("a", first);
        System.out.println("first=" + lengths.take());
        System.out.println("replace=" + (original.put("b", second) == first)
                + "|" + (original.get("a") == second) + "|" + original.size());
        lengths.take();
        original.put("cc", "2");
        original.put("ddd", "3");
        original.put("aaaa", "4");
        lengths.take();
        CheckedOrderedTable copy = new CheckedOrderedTable(original);
        System.out.println("copy=" + lengths.take() + "|" + (copy.comparator() == lengths));
        original.get("zzzz");
        String originalPath = lengths.take();
        copy.get("zzzz");
        System.out.println("path=" + originalPath + "|" + lengths.take());
        copy.put(null, first);
        System.out.println("owners=" + (copy.get(null) == first) + "|" + copy.size() + "|" + original.has(null));
        try {
            new CheckedOrderedTable().get(null);
            throw new AssertionError("natural order must reject null");
        } catch (NullPointerException ex) {
            System.out.println("naturalNull=" + ex.getClass().getSimpleName());
        }
    }
}
