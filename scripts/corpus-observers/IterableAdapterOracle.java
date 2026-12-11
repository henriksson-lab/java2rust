import htsjdk.samtools.util.IterableAdapter;
import java.util.ConcurrentModificationException;
import java.util.Iterator;
import java.util.NoSuchElementException;

public final class IterableAdapterOracle {
    private static final class Backing implements Iterator<String> {
        private final String payload;
        private final StringBuilder trace = new StringBuilder();
        private boolean consumed;

        Backing(String payload) {
            this.payload = payload;
        }

        public boolean hasNext() {
            trace.append('H');
            return !consumed;
        }

        public String next() {
            trace.append('N');
            if (consumed) throw new NoSuchElementException("consumed");
            consumed = true;
            return payload;
        }
    }

    private static void second(String label, IterableAdapter<String> adapter) {
        try {
            adapter.iterator();
            throw new AssertionError("a second retrieval was accepted");
        } catch (ConcurrentModificationException failure) {
            System.out.println(label + "|" + failure.getClass().getName() + "|" + failure.getMessage());
        }
    }

    public static void main(String[] args) {
        String payload = new String("payload");
        Backing backing = new Backing(payload);
        IterableAdapter<String> adapter = new IterableAdapter<>(backing);
        Iterator<String> view = adapter.iterator();
        System.out.println("first|" + (view == backing) + "|" + backing.trace);
        boolean start = view.hasNext();
        boolean same = view.next() == payload;
        boolean exhausted = !backing.hasNext();
        System.out.println("shared|" + start + "|" + same + "|" + exhausted + "|" + backing.trace);
        second("repeat", adapter);
        System.out.println("after-repeat|" + backing.trace);

        IterableAdapter<String> nullAdapter = new IterableAdapter<>(null);
        System.out.println("null-first|" + (nullAdapter.iterator() == null));
        second("null-repeat", nullAdapter);
    }
}
