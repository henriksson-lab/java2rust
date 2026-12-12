import htsjdk.samtools.util.IterableOnceIterator;
import java.io.Closeable;
import java.io.IOException;
import java.util.Iterator;
import java.util.NoSuchElementException;

public final class IterableOnceCaller {
    private static final class Backing extends IterableOnceIterator<String> {
        private final String[] values;
        private String trace = "";
        private int index;

        Backing(String[] values) {
            this.values = values;
        }

        @Override public boolean hasNext() {
            trace = trace + "H" + index;
            return index < values.length;
        }

        @Override public String next() {
            trace = trace + "N" + index;
            if (index >= values.length) throw new NoSuchElementException("source exhausted");
            int position = index;
            index = index + 1;
            return values[position];
        }
    }

    private static String repeat(Iterable<String> view) {
        try {
            view.iterator();
            return "accepted";
        } catch (IllegalStateException failure) {
            return failure.getClass().getName() + "|" + failure.getMessage();
        }
    }

    private static String remove(Iterator<String> view) {
        try {
            view.remove();
            return "accepted";
        } catch (UnsupportedOperationException failure) {
            return failure.getClass().getName() + "|" + failure.getMessage();
        }
    }

    public static String direct() throws IOException {
        String first = new String("a");
        String last = new String("b");
        Backing backing = new Backing(new String[] {first, null, last});
        Closeable closeable = backing;
        closeable.close();
        String output = "close-before|" + backing.trace + "|" + (backing.next() == first) + "\n";
        Iterator<String> alias = backing.iterator();
        output = output + "iterator|" + (alias == backing) + "|" + alias.hasNext()
                + "|" + backing.trace + "\n";
        output = output + "repeat|" + repeat(backing) + "|" + backing.trace + "\n";
        output = output + "remove|" + remove(alias) + "|" + backing.trace + "\n";
        closeable.close();
        return output + "close-after|null=" + (alias.next() == null)
                + "|last=" + (alias.next() == last) + "|has=" + alias.hasNext()
                + "|" + backing.trace + "\n";
    }

    public static String forLoop() {
        Backing backing = new Backing(new String[] {"a", "b"});
        Iterable<String> iterable = backing;
        String values = "";
        for (String value : iterable) values = values + value;
        String output = "for-loop|" + values + "|" + backing.trace + "\n";
        return output + "for-loop-repeat|" + repeat(iterable) + "|" + backing.trace + "\n";
    }
}
