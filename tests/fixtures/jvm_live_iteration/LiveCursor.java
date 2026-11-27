import java.util.Iterator;
import java.util.List;
@SuppressWarnings("rawtypes")
public class LiveCursor implements Iterator {
    public List values;
    public int position, hasNextCalls, nextCalls;
    public boolean failHasNext, failNext;
    public RuntimeException failure;
    public boolean hasNext() {
        hasNextCalls = hasNextCalls + 1;
        if (failHasNext) { throw failure; }
        return position < values.size();
    }
    public Object next() {
        nextCalls = nextCalls + 1;
        if (failNext) { throw failure; }
        List receiver = values;
        int previous = position;
        position = previous + 1;
        return receiver.get(previous);
    }
}
