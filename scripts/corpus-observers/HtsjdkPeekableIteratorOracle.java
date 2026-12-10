import htsjdk.samtools.util.CloserUtil;
import htsjdk.samtools.util.PeekableIterator;
import java.io.Closeable;
import java.io.IOException;
import java.util.Arrays;
import java.util.Iterator;
import java.util.List;
import java.util.stream.Collectors;
import java.util.stream.Stream;

public final class HtsjdkPeekableIteratorOracle {
    private static final class ClosingCursor implements Iterator<String>, Closeable {
        private final Iterator<String> source;
        private final boolean fail;
        private int closes;

        private ClosingCursor(List<String> values, boolean fail) {
            this.source = values.iterator();
            this.fail = fail;
        }

        public boolean hasNext() { return source.hasNext(); }
        public String next() { return source.next(); }
        public void close() throws IOException {
            closes++;
            if (fail) {
                throw new IOException("close failed");
            }
        }
    }

    public static final class PublicCloseMethod {
        private int closes;
        public void close() { closes++; }
    }

    public static void main(String[] args) {
        String first = new String("first");
        ClosingCursor delegate = new ClosingCursor(Arrays.asList(first, null, "last"), true);
        PeekableIterator<String> peekable = new PeekableIterator<>(delegate);
        System.out.println("peek=" + (peekable.peek() == first && peekable.peek() == first)
                + "|" + (peekable.next() == first));
        System.out.println("storedNull=" + peekable.hasNext() + "|" + peekable.peek() + "|" + peekable.next());
        System.out.println("afterNull=" + peekable.hasNext() + "|" + peekable.next());
        System.out.println("exhausted=" + peekable.hasNext() + "|" + peekable.next());
        try {
            peekable.remove();
            throw new AssertionError("remove succeeded");
        } catch (UnsupportedOperationException ex) {
            System.out.println("remove=" + ex.getMessage());
        }
        peekable.close();
        System.out.println("checkedClose=" + delegate.closes);

        ClosingCursor listSource = new ClosingCursor(List.of("a", "b"), false);
        System.out.println("list=" + new PeekableIterator<>(listSource).toList() + "|" + listSource.closes);
        ClosingCursor streamSource = new ClosingCursor(List.of("c", "d"), false);
        Stream<String> stream = new PeekableIterator<>(streamSource).stream();
        System.out.println("stream=" + stream.collect(Collectors.toList()) + "|" + streamSource.closes);
        stream.close();
        stream.close();
        System.out.println("streamClose=" + streamSource.closes);

        PublicCloseMethod reflective = new PublicCloseMethod();
        CloserUtil.close(Arrays.asList(null, "plain", reflective, delegate));
        System.out.println("knownClose=" + reflective.closes + "|" + delegate.closes);
    }
}
