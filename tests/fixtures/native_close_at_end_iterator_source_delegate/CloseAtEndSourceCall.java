import java.util.Iterator;
import java.util.function.Consumer;
import org.broadinstitute.hellbender.utils.iterators.CloseAtEndIterator;

public final class CloseAtEndSourceCall implements Iterator<Integer> {
    private final IllegalStateException failure;

    public CloseAtEndSourceCall(IllegalStateException failure) {
        this.failure = failure;
    }

    public boolean hasNext() { throw failure; }
    public Integer next() { throw failure; }

    public void forEachRemaining(Consumer<? super Integer> action) {
        if (action == null) return;
        action.accept(7);
        throw failure;
    }

    public static Iterator<Integer> delegate(CloseAtEndSourceCall cursor) {
        return cursor;
    }

    public static Iterator<Integer> wrap(Iterator<Integer> cursor, AutoCloseable close) {
        CloseAtEndIterator<Integer> wrapper = new CloseAtEndIterator<Integer>(cursor, close);
        return wrapper;
    }

    public static void drain(Iterator<Integer> cursor, Consumer<Number> action) {
        if (action != null) cursor.forEachRemaining(action);
    }
}
