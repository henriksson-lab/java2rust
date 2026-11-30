import java.util.Objects;
import java.util.Spliterator;
import java.util.function.Consumer;
import java.util.stream.Stream;
import java.util.stream.StreamSupport;

/** Local managed-to-public-READ transport; callback Item recovery is not asserted. */
public final class NativeSourceSpliteratorLocalReadProbe {
    interface SourceItem { int number(); }
    static final class ConcreteCell implements SourceItem {
        final int value;
        ConcreteCell(int value) { this.value = value; }
        public int number() { return value; }
    }
    static class Bounds {
        long position;
        final long end;
        Bounds(long position, long end) { this.position = position; this.end = end; }
        public long estimateSize() { return end - position; }
        public int characteristics() { return Spliterator.SIZED | Spliterator.SUBSIZED; }
    }
    static final class SourceCursor extends Bounds implements Spliterator<SourceItem> {
        static int draws;
        final SourceItem item;
        SourceCursor(long position, long end, SourceItem item) {
            super(position, end); this.item = item;
        }
        public Spliterator<SourceItem> trySplit() {
            long first = position;
            long half = (end - first) / 2;
            if (half == 0) return null;
            position = first + half;
            return new SourceCursor(first, position, item);
        }
        public boolean tryAdvance(Consumer<? super SourceItem> action) {
            Objects.requireNonNull(action);
            if (position == end) return false;
            position++; draws++; action.accept(item); return true;
        }
        public void forEachRemaining(Consumer<? super SourceItem> action) {
            Objects.requireNonNull(action);
            long first = position;
            position = end;
            while (first < end) { first++; draws++; action.accept(item); }
        }
    }
    static void check(boolean value) { if (!value) throw new AssertionError(); }
    static Stream<SourceItem> factory(long count, SourceItem item) {
        return StreamSupport.stream(new SourceCursor(0, count, item), false);
    }
    static Spliterator<SourceItem> relay(Spliterator<SourceItem> value) { return value; }
    static final class Holder {
        Spliterator<SourceItem> stored;
        int reads;
        SourceCursor provider;
        SourceCursor sourceOnce(SourceItem item) {
            reads++; provider = new SourceCursor(0, 2, item); return provider;
        }
    }
    public static int run() {
        Holder h = new Holder();
        SourceItem live = new ConcreteCell(7);
        check(live.number() == 7);
        SourceCursor.draws = 0;
        // This original StreamSupport factory selects the managed WRITE
        // producer. SIZED count must not request any callback payload.
        Stream<SourceItem> selected = factory(3, null);
        check(SourceCursor.draws == 0 && selected.count() == 3 && SourceCursor.draws == 0);
        check(factory(1, live).count() == 1 && SourceCursor.draws == 0);

        SourceCursor original = new SourceCursor(0, 5, null);
        Spliterator<SourceItem> parent = original;
        Spliterator<SourceItem> alias = relay(parent);
        h.stored = alias;
        int flags = Spliterator.SIZED | Spliterator.SUBSIZED;
        check(parent.characteristics() == flags && parent.hasCharacteristics(Spliterator.SIZED));
        check(parent.getExactSizeIfKnown() == 5 && original.position == 0);
        Spliterator<SourceItem> child = parent.trySplit();
        check(child != null && child != parent && alias == parent && h.stored == parent);
        check(child.estimateSize() == 2 && parent.estimateSize() == 3 && original.position == 2);
        int[] calls = {0};
        Consumer<SourceItem> action = unused -> calls[0]++;
        check(child.tryAdvance(action) && child.estimateSize() == 1 && original.position == 2);
        check(child.trySplit() == null);
        check(alias.tryAdvance(action) && original.position == 3 && parent.estimateSize() == 2);
        child.forEachRemaining(action);
        check(calls[0] == 3 && child.estimateSize() == 0 && !child.tryAdvance(action));
        boolean caught = false;
        try { child.tryAdvance((Consumer<SourceItem>) null); }
        catch (NullPointerException expected) { caught = true; }
        check(caught && calls[0] == 3);
        caught = false;
        try { child.forEachRemaining((Consumer<SourceItem>) null); }
        catch (NullPointerException expected) { caught = true; }
        check(caught && child.estimateSize() == 0 && calls[0] == 3);

        IllegalStateException sentinel = new IllegalStateException("read bridge action");
        caught = false;
        try { parent.tryAdvance(unused -> { calls[0]++; throw sentinel; }); }
        catch (IllegalStateException expected) { caught = expected == sentinel; }
        check(caught && calls[0] == 4 && original.position == 4 && h.stored.estimateSize() == 1);
        check(h.stored.tryAdvance(action) && calls[0] == 5 && original.position == 5);
        check(!parent.tryAdvance(action) && parent.trySplit() == null);

        SourceCursor bulkSource = new SourceCursor(0, 3, live);
        Spliterator<SourceItem> bulk = bulkSource;
        caught = false;
        try { bulk.forEachRemaining(unused -> { calls[0]++; throw sentinel; }); }
        catch (IllegalStateException expected) { caught = expected == sentinel; }
        check(caught && calls[0] == 6 && bulkSource.position == 3 && bulk.estimateSize() == 0);
        bulk.forEachRemaining(action);
        check(calls[0] == 6);

        h.reads = 0;
        Spliterator<SourceItem> once = h.sourceOnce(null);
        check(h.reads == 1 && once.estimateSize() == 2);
        check(once.tryAdvance(action) && h.reads == 1 && h.provider.position == 1 && calls[0] == 7);
        check(SourceCursor.draws == 7);
        return 0;
    }
    public static void main(String[] args) { System.out.println(run()); }
}
