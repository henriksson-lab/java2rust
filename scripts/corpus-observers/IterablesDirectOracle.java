import htsjdk.samtools.util.Iterables;
import java.util.Iterator;
import java.util.List;
import java.util.NoSuchElementException;

public final class IterablesDirectOracle {
    private static final class Backing implements Iterator<String> {
        private final String[] values;
        private final StringBuilder trace;
        private final IllegalStateException failure;
        private final boolean failInHasNext;
        private int index;

        Backing(String[] values, StringBuilder trace) {
            this(values, trace, null, false);
        }

        Backing(String[] values, StringBuilder trace, IllegalStateException failure, boolean failInHasNext) {
            this.values = values;
            this.trace = trace;
            this.failure = failure;
            this.failInHasNext = failInHasNext;
        }

        public boolean hasNext() {
            trace.append('H').append(index);
            if (failure != null && failInHasNext && index == 1) throw failure;
            return index < values.length;
        }

        public String next() {
            trace.append('N').append(index);
            if (failure != null && !failInHasNext && index == 1) throw failure;
            if (index >= values.length) throw new NoSuchElementException("consumed");
            return values[index++];
        }
    }

    private static void runFailure(String name, boolean hasNextFailure) {
        StringBuilder trace = new StringBuilder();
        IllegalStateException marker = new IllegalStateException("callback failure");
        Backing backing = new Backing(new String[] { "first", "second" }, trace, marker, hasNextFailure);
        try {
            Iterables.slurp(backing);
            throw new AssertionError("callback exception was lost");
        } catch (IllegalStateException observed) {
            System.out.println(name + "|" + (observed == marker) + "|" + trace + "|" + backing.index);
        }
    }

    public static void main(String[] args) {
        String first = new String("a");
        String last = new String("b");
        StringBuilder trace = new StringBuilder();
        Backing backing = new Backing(new String[] { first, null, last }, trace);
        Iterable<String> iterable = () -> {
            trace.append('I');
            return backing;
        };

        List<String> fromIterable = Iterables.slurp(iterable);
        System.out.println("iterable|" + fromIterable.size() + "|" + (fromIterable.get(0) == first)
            + "|" + (fromIterable.get(1) == null) + "|" + (fromIterable.get(2) == last)
            + "|" + trace);
        fromIterable.add("extra");
        List<String> fromExhaustedIterator = Iterables.slurp(backing);
        System.out.println("exhausted|" + fromExhaustedIterator.isEmpty() + "|"
            + fromIterable.size() + "|" + trace);

        StringBuilder directTrace = new StringBuilder();
        Backing direct = new Backing(new String[] { first, last }, directTrace);
        String consumed = direct.next();
        List<String> fromPartial = Iterables.slurp(direct);
        System.out.println("partial|" + (consumed == first) + "|" + (fromPartial.get(0) == last)
            + "|" + fromPartial.size() + "|" + directTrace);

        runFailure("has-next-failure", true);
        runFailure("next-failure", false);

        StringBuilder factoryTrace = new StringBuilder();
        IllegalStateException factoryFailure = new IllegalStateException("factory failure");
        try {
            Iterables.slurp((Iterable<String>) () -> {
                factoryTrace.append('I');
                throw factoryFailure;
            });
            throw new AssertionError("iterator factory exception was lost");
        } catch (IllegalStateException observed) {
            System.out.println("factory-failure|" + (observed == factoryFailure) + "|" + factoryTrace);
        }
    }
}
