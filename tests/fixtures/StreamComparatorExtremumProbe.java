import java.util.*;
import java.util.stream.*;

public class StreamComparatorExtremumProbe {
    static int effects;
    static final class Item {
        final int rank;
        Item(int rank) { this.rank = rank; }
        int compareTo(Item other) { return rank < other.rank ? -1 : rank == other.rank ? 0 : 1; }
    }
    static int compareItems(Item left, Item right) { return left.compareTo(right); }
    static Comparator<Integer> countedComparator() {
        effects++;
        return Integer::compareTo;
    }
    static int fallback() { effects += 10; return 17; }
    public static int run() {
        if (Arrays.asList("a", "four", "xy").stream().map(s -> s.length())
                .max(Integer::compareTo).orElse(7) != 4) return 1;
        if (Arrays.asList(Integer.MIN_VALUE, 0, Integer.MAX_VALUE).stream()
                .max(Integer::compareTo).orElse(7) != Integer.MAX_VALUE) return 2;
        if (Arrays.asList(Integer.MIN_VALUE, 0, Integer.MAX_VALUE).stream()
                .min(Integer::compareTo).orElse(7) != Integer.MIN_VALUE) return 3;
        List<Integer> empty = new ArrayList<Integer>();
        effects = 0;
        if (empty.stream().max(countedComparator()).orElse(fallback()) != 17 || effects != 11) return 4;
        try { empty.stream().max((Comparator<Integer>) null); return 5; }
        catch (NullPointerException expected) {}
        Item first = new Item(5), second = new Item(5), lower = new Item(1);
        Item winner = Arrays.asList(first, second, lower).stream()
                .max((a,b) -> a.rank < b.rank ? -1 : a.rank == b.rank ? 0 : 1).get();
        if (winner != first) return 6;
        if (Arrays.asList(first, second, lower).stream().max(Item::compareTo).get() != first) return 14;
        if (Arrays.asList(first, second, lower).stream().max(StreamComparatorExtremumProbe::compareItems).get() != first) return 15;
        Comparator<Integer> nullsFirst = (a,b) -> a == null ? (b == null ? 0 : -1) : b == null ? 1 : a.compareTo(b);
        if (Arrays.asList((Integer)null, 9).stream().max(nullsFirst).get() != 9) return 7;
        try { Arrays.asList((Integer)null).stream().max(nullsFirst); return 8; }
        catch (NullPointerException expected) {}
        Stream<Integer> once = Arrays.asList(1, 2).stream();
        if (once.max(Integer::compareTo).get() != 2) return 9;
        try { once.max(Integer::compareTo); return 10; }
        catch (IllegalStateException expected) {}
        effects = 0;
        if (Arrays.asList(3,1,2).stream().max((a,b) -> {
            effects = effects * 10 + b;
            return a.compareTo(b);
        }).get() != 3 || effects != 12) return 13;
        RuntimeException sentinel = new RuntimeException("comparator sentinel");
        effects = 0;
        try {
            Arrays.asList(1,2,3).stream().max((a,b) -> { effects++; throw sentinel; });
            return 11;
        } catch (RuntimeException expected) { if (expected != sentinel || effects != 1) return 12; }
        return 0;
    }
    public static void main(String[] args) {
        int result = run();
        if (result != 0) throw new AssertionError(result);
        System.out.println(0);
    }
}
