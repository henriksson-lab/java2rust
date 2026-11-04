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
    static int queries;
    public int characteristics() { queries++;throw new IllegalStateException("characteristics"); }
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
public class KnownFactoryCharacteristicsThrowProbe {
    static Stream<FactoryItem> make(long size,FactoryItem item) {
        return StreamSupport.stream(new FactoryCursor(0,size,item),false);
    }
    public static int run() {
        FactoryCursor.draws=0;FactoryState.queries=0;
        try {
            make(3,new FactoryCell(7));
            return 1;
        } catch(IllegalStateException failure) {
            if(!"characteristics".equals(failure.getMessage())) return 2;
        }
        if(FactoryState.queries!=1 || FactoryCursor.draws!=0) return 3;
        return 0;
    }
    public static void main(String[] args) { int code=run();if(code!=0)throw new AssertionError(code);System.out.println("characteristics-effect=0"); }
}
