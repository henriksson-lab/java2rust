import htsjdk.samtools.util.Iterables;
import java.util.Iterator;
import java.util.List;

public final class IterablesCaller {
    public static boolean independent(Iterator<String> iterator, String value) {
        List<String> first = Iterables.slurp(iterator);
        List<String> alias = first;
        List<String> second = Iterables.slurp(iterator);
        boolean independent = first == alias && first != second;
        alias.add(value);
        return independent && first.size() == 1 && first.get(0) == value && second.isEmpty();
    }

    public static List<String> nullIterator() {
        return Iterables.slurp((Iterator<String>) null);
    }

    public static List<String> nullIterable() {
        return Iterables.slurp((Iterable<String>) null);
    }

    public static List<String> missingCursor() {
        return Iterables.slurp((Iterable<String>) () -> null);
    }
}
