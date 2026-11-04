import java.util.Objects;
import java.util.Spliterator;
import java.util.function.Consumer;
import java.util.stream.Stream;
import java.util.stream.StreamSupport;
interface FactoryItem { int value(); }
class FactoryCell implements FactoryItem {
    final int number;
    FactoryCell(int number) { this.number=number; }
    public int value() { return number; }
}
class FactoryState {
    long position;
    final long end;
    FactoryState(long start,long end) { position=start;this.end=end; }
    public long estimateSize() { return end-position; }
    public int characteristics() { return Spliterator.SIZED | Spliterator.SUBSIZED; }
}
class FactoryCursor extends FactoryState implements Spliterator<FactoryItem> {
    static int draws;
    final FactoryItem item;
    FactoryCursor(long start,long end,FactoryItem item) { super(start,end);this.item=item; }
    public Spliterator<FactoryItem> trySplit() { return null; }
    public boolean tryAdvance(Consumer<? super FactoryItem> action) {
        Objects.requireNonNull(action);
        if(position<end) { position++;draws++;action.accept(item);return true; }
        return false;
    }
    public void forEachRemaining(Consumer<? super FactoryItem> action) {
        Objects.requireNonNull(action);
        long first=position;position=end;
        for(long i=first;i<end;i++) { draws++;action.accept(item); }
    }
}
public class KnownManagedFactoryProbe {
    static Stream<FactoryItem> make(long size,FactoryItem item) {
        return StreamSupport.stream(new FactoryCursor(0,size,item),false);
    }
    public static int run() {
        FactoryCursor.draws=0;
        Stream<FactoryItem> stream=make(3,new FactoryCell(7));
        if(FactoryCursor.draws!=0) return 1;
        if(stream.count()!=3) return 2;
        if(FactoryCursor.draws!=0) return 3;
        return 0;
    }
    public static void main(String[] args) { int code=run();if(code!=0)throw new AssertionError(code);System.out.println("known-managed-factory=0"); }
}
