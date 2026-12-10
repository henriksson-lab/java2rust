import htsjdk.samtools.util.AbstractIterator;
import java.util.Iterator;
import java.util.NoSuchElementException;

public final class VirtualHasNextCursor extends AbstractIterator<String> {
    private final String first;
    private int advances;
    private int queries;
    private boolean ready;

    public VirtualHasNextCursor(String first) { this.first = first; }

    @Override public boolean hasNext() {
        queries++;
        return ready && super.hasNext();
    }

    @Override protected String advance() {
        advances++;
        return advances == 1 ? first : null;
    }

    public static String probe() {
        String first = new String("first");
        VirtualHasNextCursor cursor = new VirtualHasNextCursor(first);
        Iterator<String> view = cursor;
        boolean denied = false;
        try {
            view.next();
        } catch (NoSuchElementException expected) {
            denied = true;
        }
        String before = denied + "|" + cursor.queries + "|" + cursor.advances + "|" + cursor.isIterating();
        cursor.ready = true;
        boolean retained = view.next() == first;
        return before + "|" + retained + "|" + cursor.queries + "|" + cursor.advances + "|" + cursor.peek();
    }
}
