import java.util.Spliterator;
import java.util.function.Consumer;
import java.util.Objects;
public class SourceProtocolItemProjectionProbe {
    public interface Item { int add(int delta); }
    static class Bounds {
        long position;
        final long end;
        Bounds(long start, long end) { position=start; this.end=end; }
    }
    public static class Cursor extends Bounds implements Spliterator<Item> {
        final Item item;
        final boolean fail;
        public Cursor(long start, long end, Item item, boolean fail) {
            super(start,end); this.item=item; this.fail=fail;
        }
        public Spliterator<Item> trySplit() {
            long start=position;
            long middle=(start+end) >>> 1;
            if (middle<=start) return null;
            position=middle;
            return new Cursor(start,middle,item,fail);
        }
        public boolean tryAdvance(Consumer<? super Item> action) {
            Objects.requireNonNull(action,"action");
            long pos=position;
            if (pos<end) {
                position=pos+1;
                if (fail) throw new IllegalStateException("producer");
                action.accept(item);
                return true;
            }
            return false;
        }
        public void forEachRemaining(Consumer<? super Item> action) {
            Objects.requireNonNull(action,"action");
            long pos=position;
            long last=end;
            if (pos<last) {
                position=last;
                do {
                    if (fail) throw new IllegalStateException("producer");
                    action.accept(item);
                } while (++pos<last);
            }
        }
        public long estimateSize() { return end-position; }
        public int characteristics() { return Spliterator.SIZED|Spliterator.SUBSIZED|Spliterator.NONNULL; }
    }
}
