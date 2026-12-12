import htsjdk.samtools.util.IterableOnceIterator;
import java.io.Closeable;
import java.io.IOException;
import java.util.NoSuchElementException;

public final class IterableOnceCloseCaller {
    private static final class Closing extends IterableOnceIterator<String> {
        private int closes;

        @Override public boolean hasNext() {
            return false;
        }

        @Override public String next() {
            throw new NoSuchElementException("source exhausted");
        }

        @Override public void close() {
            closes = closes + 1;
        }
    }

    public static boolean closesOriginalReceiver() throws IOException {
        Closing backing = new Closing();
        Closeable closeable = backing;
        IterableOnceIterator<String> base = backing;
        closeable.close();
        boolean first = backing.closes == 1;
        base.close();
        return first && backing.closes == 2;
    }
}
