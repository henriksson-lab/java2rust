
import java.util.Spliterator;
import java.util.Objects;
import java.util.function.IntConsumer;
class Bounds {
    protected long position;
    protected final long end;
    Bounds(long start, long end) { position=start; this.end=end; }
    public long estimateSize() { return end-position; }
    public int characteristics() { return 17728; }
}
class SourceIntCursor extends Bounds implements Spliterator.OfInt {
    SourceIntCursor(long start,long end) { super(start,end); }
    public boolean tryAdvance(IntConsumer action) {
        Objects.requireNonNull(action);
        if (position<end) { position++; action.accept(7); return true; }
        return false;
    }
    public void forEachRemaining(IntConsumer action) {
        Objects.requireNonNull(action);
        long first=position; position=end;
        while (first++<end) { action.accept(7); }
    }
    public Spliterator.OfInt trySplit() {
        long first=position;
        long middle=(first+end)>>>1;
        if (middle<=first) return null;
        position=middle;
        return new SourceIntCursor(first,middle);
    }
}
