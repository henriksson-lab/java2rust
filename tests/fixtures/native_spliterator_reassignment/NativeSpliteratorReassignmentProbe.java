import java.util.Objects;
import java.util.Spliterator;
import java.util.function.IntConsumer;

/** A user cursor tests assignment semantics, not an RNG algorithm substitute. */
public final class NativeSpliteratorReassignmentProbe {
    static class Bounds {
        long remaining;
        Bounds(long count) { remaining = count; }
    }
    static final class Cursor extends Bounds implements Spliterator.OfInt {
        Cursor(long count) { super(count); }
        public Spliterator.OfInt trySplit() {
            long half = remaining / 2;
            if (half == 0) return null;
            remaining -= half;
            splits++;
            if (fail) { fail = false; throw FAILURE; }
            return new Cursor(half);
        }
        public boolean tryAdvance(IntConsumer action) {
            Objects.requireNonNull(action);
            if (remaining == 0) return false;
            remaining--;
            action.accept(7);
            return true;
        }
        public void forEachRemaining(IntConsumer action) {
            Objects.requireNonNull(action);
            long count = remaining;
            remaining = 0;
            while (count > 0) { action.accept(7); count--; }
        }
        public long estimateSize() { return remaining; }
        public int characteristics() { return Spliterator.SIZED | Spliterator.SUBSIZED; }
    }
    static final IllegalStateException FAILURE = new IllegalStateException("split failure");
    static int splits;
    static int reads;
    static boolean fail;
    static void check(boolean value) { if (!value) throw new AssertionError(); }
    static Spliterator.OfInt read(boolean missing, boolean throwing) {
        reads++;
        if (throwing) throw FAILURE;
        return missing ? null : new Cursor(4);
    }

    static void replacement() {
        splits = 0;
        Spliterator.OfInt parent = new Cursor(8);
        Spliterator.OfInt child = parent.trySplit();
        check(child != null && child.estimateSize() == 4 && parent.estimateSize() == 4);
        Spliterator.OfInt alias = child;
        child = parent.trySplit();
        check(child != null && child != alias && child != parent);
        check(child.estimateSize() == 2 && alias.estimateSize() == 4 && parent.estimateSize() == 2 && splits == 2);
        check(child.tryAdvance((int value) -> check(value == 7)));
        check(child.estimateSize() == 1 && alias.estimateSize() == 4);
    }
    static void nullResult() {
        splits = 0;
        Spliterator.OfInt parent = new Cursor(2);
        Spliterator.OfInt child = parent.trySplit();
        check(child != null && child.estimateSize() == 1);
        Spliterator.OfInt alias = child;
        child = parent.trySplit();
        check(child == null && parent.estimateSize() == 1 && alias.estimateSize() == 1 && splits == 1);
        check(alias.tryAdvance((int value) -> check(value == 7)) && alias.estimateSize() == 0);
    }
    static void throwingSplit() {
        splits = 0;
        Spliterator.OfInt parent = new Cursor(8);
        Spliterator.OfInt child = parent.trySplit();
        check(child != null && child.estimateSize() == 4);
        Spliterator.OfInt alias = child;
        fail = true;
        boolean caught = false;
        try { child = parent.trySplit(); }
        catch (IllegalStateException expected) { caught = expected == FAILURE; }
        check(caught && child == alias && child.estimateSize() == 4);
        check(parent.estimateSize() == 2 && splits == 2 && !fail);
        child = parent.trySplit();
        check(child != null && child != alias && child.estimateSize() == 1);
        check(alias.estimateSize() == 4 && parent.estimateSize() == 1 && splits == 3);
    }
    static void receiverFailure() {
        splits = 0;
        reads = 0;
        Spliterator.OfInt parent = new Cursor(4);
        Spliterator.OfInt child = parent.trySplit();
        check(child != null && child.estimateSize() == 2);
        Spliterator.OfInt alias = child;
        boolean caught = false;
        try { child = read(false, true).trySplit(); }
        catch (IllegalStateException expected) { caught = expected == FAILURE; }
        check(caught && reads == 1 && child == alias && child.estimateSize() == 2 && splits == 1);
        caught = false;
        try { child = read(true, false).trySplit(); }
        catch (NullPointerException expected) { caught = true; }
        check(caught && reads == 2 && child == alias && parent.estimateSize() == 2 && splits == 1);
        child = read(false, false).trySplit();
        check(reads == 3 && child != null && child != alias && child.estimateSize() == 2);
        check(alias.estimateSize() == 2 && parent.estimateSize() == 2 && splits == 2);
    }
    public static int run() {
        replacement(); nullResult(); throwingSplit(); receiverFailure(); return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
