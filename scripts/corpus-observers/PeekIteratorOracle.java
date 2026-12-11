import htsjdk.samtools.util.PeekIterator;
import java.util.Iterator;
import java.util.NoSuchElementException;

public final class PeekIteratorOracle {
    private static final class Backing implements Iterator<String> {
        private final String[] values;
        private final StringBuilder trace = new StringBuilder();
        private int index;

        Backing(String... values) {
            this.values = values;
        }

        public boolean hasNext() {
            trace.append('H').append(index);
            return index < values.length;
        }

        public String next() {
            trace.append('N').append(index);
            if (index >= values.length) throw new NoSuchElementException("source exhausted");
            return values[index++];
        }

        public void remove() {
            trace.append('R');
            throw new AssertionError("wrapper remove delegated");
        }
    }

    private static void remove(PeekIterator<String> peek, Backing backing) {
        try {
            peek.remove();
            throw new AssertionError("remove was accepted");
        } catch (UnsupportedOperationException failure) {
            System.out.println("remove|" + failure.getClass().getName() + "|" + backing.trace);
        }
    }

    private static void exhausted(String label, boolean usePeek, PeekIterator<String> peek, Backing backing) {
        try {
            if (usePeek) peek.peek();
            else peek.next();
            throw new AssertionError("exhausted iterator returned a value");
        } catch (NoSuchElementException failure) {
            System.out.println(label + "|" + failure.getClass().getName() + "|" + failure.getMessage()
                + "|" + backing.trace);
        }
    }

    public static void main(String[] args) {
        String first = new String("a");
        String second = new String("b");
        String third = new String("c");
        Backing backing = new Backing(first, second, third);
        PeekIterator<String> peek = new PeekIterator<>(backing);
        System.out.println("underlying|" + (peek.getUnderlyingIterator() == backing) + "|" + backing.trace);
        System.out.println("cached|" + (peek.peek() == first) + "|" + (peek.peek() == first)
            + "|" + peek.hasNext() + "|" + backing.trace);
        String aliasNext = peek.getUnderlyingIterator().next();
        String cachedNext = peek.next();
        String normalNext = peek.next();
        System.out.println("alias-consumption|" + (aliasNext == second) + "|" + (cachedNext == first)
            + "|" + (normalNext == third) + "|" + peek.hasNext() + "|" + backing.trace);
        remove(peek, backing);
        exhausted("peek-exhausted", true, peek, backing);
        exhausted("next-exhausted", false, peek, backing);

        Backing withNull = new Backing(null, second);
        PeekIterator<String> peekNull = new PeekIterator<>(withNull);
        boolean nullUncached = peekNull.peek() == null;
        System.out.println("null-peek|" + nullUncached + "|" + withNull.trace);
        System.out.println("null-sentinel|" + (peekNull.peek() == second) + "|"
            + (peekNull.next() == second) + "|" + peekNull.hasNext() + "|" + withNull.trace);

        Backing lastNull = new Backing((String) null);
        PeekIterator<String> peekLastNull = new PeekIterator<>(lastNull);
        System.out.println("final-null|" + (peekLastNull.peek() == null) + "|"
            + peekLastNull.hasNext() + "|" + lastNull.trace);
    }
}
