import java.util.Objects;
import java.util.Spliterator;
import java.util.function.IntConsumer;

/** Small user-defined cursor, not a replacement for any RNG algorithm. */
public final class NativeIntSpliteratorProbe {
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
        public int characteristics() {
            return Spliterator.SIZED | Spliterator.SUBSIZED | Spliterator.NONNULL;
        }
    }
    static final IllegalStateException FAILURE = new IllegalStateException("action sentinel");
    static int reads;
    static int arguments;
    static void check(boolean value) { if (!value) throw new AssertionError(); }
    static Spliterator.OfInt read(boolean missing) {
        reads++;
        return missing ? null : new Cursor(2);
    }
    static IntConsumer throwingArgument() { arguments++; throw FAILURE; }
    static IntConsumer nullArgument() { arguments++; return null; }

    public static int run() {
        Spliterator.OfInt parent = new Cursor(5);
        Spliterator.OfInt child = parent.trySplit();
        check(child != null && parent.estimateSize() == 3 && child.estimateSize() == 2);
        check(parent.getExactSizeIfKnown() == 3 && child.getExactSizeIfKnown() == 2);
        int flags = Spliterator.SIZED | Spliterator.SUBSIZED | Spliterator.NONNULL;
        check(parent.characteristics() == flags && parent.hasCharacteristics(Spliterator.SIZED));
        int[] calls = {0};
        IntConsumer named = value -> { check(value == 7); calls[0]++; };
        check(child.tryAdvance(named) && parent.tryAdvance(named) && calls[0] == 2);
        check(child.estimateSize() == 1 && parent.estimateSize() == 2);
        check(child.trySplit() == null);
        child.forEachRemaining(named);
        check(calls[0] == 3 && child.estimateSize() == 0 && child.trySplit() == null);
        boolean nullAction = false;
        try { child.tryAdvance((IntConsumer) null); }
        catch (NullPointerException expected) { nullAction = true; }
        check(nullAction && child.estimateSize() == 0);
        nullAction = false;
        try { child.forEachRemaining((IntConsumer) null); }
        catch (NullPointerException expected) { nullAction = true; }
        check(nullAction && calls[0] == 3);

        IntConsumer throwing = value -> { throw FAILURE; };
        boolean same = false;
        try { parent.tryAdvance(throwing); }
        catch (IllegalStateException expected) { same = expected == FAILURE; }
        check(same && parent.estimateSize() == 1);
        check(parent.tryAdvance(named) && calls[0] == 4 && parent.estimateSize() == 0);
        Spliterator.OfInt bulk = new Cursor(3);
        same = false;
        try { bulk.forEachRemaining(throwing); }
        catch (IllegalStateException expected) { same = expected == FAILURE; }
        check(same && bulk.estimateSize() == 0 && !bulk.tryAdvance(named));

        Spliterator.OfInt[] holder = {new Cursor(2)};
        int[] nested = {0};
        IntConsumer reenter = value -> {
            check(value == 7 && holder[0].estimateSize() == 1);
            check(holder[0].tryAdvance((int other) -> { check(other == 7); nested[0]++; }));
        };
        check(holder[0].tryAdvance(reenter));
        check(nested[0] == 1 && holder[0].estimateSize() == 0);

        same = false;
        try { read(true).tryAdvance(throwingArgument()); }
        catch (IllegalStateException expected) { same = expected == FAILURE; }
        check(same && reads == 1 && arguments == 1);
        boolean receiverNull = false;
        try { read(true).tryAdvance(nullArgument()); }
        catch (NullPointerException expected) { receiverNull = true; }
        check(receiverNull && reads == 2 && arguments == 2);
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
