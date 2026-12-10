import htsjdk.samtools.util.AbstractIterator;
import java.util.Iterator;
import java.util.NoSuchElementException;

public final class HtsjdkAbstractIteratorOracle {
    private static final class Cursor extends AbstractIterator<String> {
        private final String[] values;
        private int index;
        private int advances;
        private IllegalArgumentException failure;

        private Cursor(String... values) {
            this.values = values;
        }

        @Override
        protected String advance() {
            advances++;
            if (failure != null) {
                IllegalArgumentException current = failure;
                failure = null;
                throw current;
            }
            return index < values.length ? values[index++] : null;
        }

        private String state() {
            return isIterating() + "|" + advances + "|" + peek();
        }
    }

    public static void main(String[] args) {
        String first = new String("first");
        Cursor cursor = new Cursor(first, "second", null, "unreached");
        Iterator<String> view = cursor;
        System.out.println("before=" + cursor.state());
        System.out.println("ready=" + view.hasNext() + "|" + view.hasNext() + "|" + cursor.state());
        System.out.println("first=" + (view.next() == first) + "|" + cursor.state());
        IllegalArgumentException failure = new IllegalArgumentException("advance failed");
        cursor.failure = failure;
        try {
            view.next();
            throw new AssertionError("advance failure was swallowed");
        } catch (IllegalArgumentException ex) {
            System.out.println("failure=" + (ex == failure) + "|" + cursor.state());
        }
        System.out.println("retry=" + view.next() + "|" + cursor.state());
        System.out.println("exhausted=" + view.hasNext() + "|" + cursor.state());
        try {
            view.next();
            throw new AssertionError("next() succeeded after the null sentinel");
        } catch (NoSuchElementException ex) {
            System.out.println("nextFailure=" + cursor.state());
        }
        try {
            view.remove();
            throw new AssertionError("remove() succeeded");
        } catch (UnsupportedOperationException ex) {
            System.out.println("remove=" + ex.getMessage());
        }
    }
}
