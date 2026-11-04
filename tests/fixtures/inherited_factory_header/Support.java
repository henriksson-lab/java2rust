package p;
import java.util.Spliterator;
import java.util.Objects;
import java.util.function.Consumer;
class Support {
    static class State {
        long position;
        final long end;
        State(long start,long end) { position=start;this.end=end; }
        public long estimateSize() { return end-position; }
        public int characteristics() { return Spliterator.SIZED | Spliterator.SUBSIZED; }
    }
    static final class Cursor extends State implements Spliterator<Item> {
        final Item source;
        final Item rng;
        Cursor(long start,long end,Item source,Item rng) { super(start,end);this.source=source;this.rng=rng; }
        public Spliterator<Item> trySplit() { return null; }
        public boolean tryAdvance(Consumer<? super Item> action) {
            Objects.requireNonNull(action);
            if(position<end) { position++;action.accept(rng.split(source));return true; }
            return false;
        }
        public void forEachRemaining(Consumer<? super Item> action) {
            Objects.requireNonNull(action);
            long first=position;position=end;
            for(long i=first;i<end;i++) action.accept(rng.split(source));
        }
    }
}
