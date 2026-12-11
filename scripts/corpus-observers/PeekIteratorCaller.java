import htsjdk.samtools.util.PeekIterator;
import java.util.Iterator;
import java.util.NoSuchElementException;

public final class PeekIteratorCaller {
    private static final class Backing implements Iterator<String>, java.io.Serializable {
        private final String first;
        private final String second;
        private int index;

        Backing(String first, String second) {
            this.first = first;
            this.second = second;
        }

        public boolean hasNext() {
            return index < 2;
        }

        public String next() {
            if (index == 0) {
                index = 1;
                return first;
            }
            if (index == 1) {
                index = 2;
                return second;
            }
            throw new NoSuchElementException("source exhausted");
        }

        public void remove() {
            throw new IllegalStateException("remove reached backing");
        }
    }

    public static boolean interfaceSharesCache() {
        String first = new String("first");
        String second = new String("second");
        Backing backing = new Backing(first, second);
        PeekIterator<String> peek = new PeekIterator<>(backing);
        Iterator<String> view = peek;
        return peek.getUnderlyingIterator() == backing
                && view.hasNext()
                && peek.peek() == first
                && view.next() == first
                && view.next() == second
                && !peek.hasNext();
    }

    public static void interfaceRemove() {
        Iterator<String> view = new PeekIterator<>(new Backing("first", "second"));
        view.remove();
    }

    public static boolean retainsNullBacking() {
        PeekIterator<String> peek = new PeekIterator<>(null);
        return peek.getUnderlyingIterator() == null;
    }

    public static boolean nullBackingHasNext() {
        return new PeekIterator<String>(null).hasNext();
    }
}
